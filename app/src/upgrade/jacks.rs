//! 第 1 版的推桿記著 Matrix 的聲道，第 2 版由插件把接孔切成來源與輸出。
//!
//! 這裡只決定舊的推桿各屬於哪個來源與輸出，並把結果交給插件的設定，之後切出來的代號才會相同。
//! 判斷的規則和插件相同 (`plugins/matrix/src/split.rs`)，由 `tests/upgrade.rs` 比對。

use std::collections::{BTreeMap, BTreeSet};

use sf_protocol::Label;

pub const PLUGIN: &str = "soundfader.matrix";

/// 一條接線：來源的第幾個接孔接到輸出的第幾個。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Point {
    pub from: u16,
    pub to: u16,
}

impl Point {
    /// 由音量、靜音或電平的代號取得，例如 `g:VAIO1.IN/1>ASIO32.OUT/2`。
    pub fn parse(item: &str) -> Option<Self> {
        let (_, point) = item.split_once(':')?;
        let (from, to) = point.split_once('>')?;
        let jack = |channel: &str| channel.rsplit_once('/')?.1.parse().ok();
        Some(Self {
            from: jack(from)?,
            to: jack(to)?,
        })
    }
}

/// 一段連續的接孔，包含頭尾。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span {
    pub first: u16,
    pub last: u16,
}

impl Span {
    const ALL: Self = Self {
        first: 1,
        last: u16::MAX,
    };

    fn contains(self, jack: u16) -> bool {
        (self.first..=self.last).contains(&jack)
    }

    fn text(self) -> String {
        match self {
            Self { first, last } if first == last => first.to_string(),
            Self { first, last } => format!("{first}-{last}"),
        }
    }

    /// 接在名稱後面的接孔，寫法和插件相同。
    fn suffix(self) -> String {
        let Self { first, last } = self;
        match last - first {
            0 => first.to_string(),
            1 => format!("{first}/{last}"),
            _ => format!("{first}–{last}"),
        }
    }
}

/// 舊的推桿在一個來源與一個輸出之間的接線。
#[derive(Clone, Debug)]
pub struct Wiring {
    pub source: String,
    pub output: String,
    pub points: BTreeSet<Point>,
    /// 使用者改過這支推桿，或按鈕、場景有用到，所以不能和別支合併
    pub is_custom: bool,
}

/// 一支推桿落在同一個來源與同一個輸出的部分。
pub struct Piece {
    pub source: Span,
    pub output: Span,
    pub points: BTreeSet<Point>,
}

/// 每個插槽的一側怎麼切。
#[derive(Default)]
pub struct Splits {
    /// 沒有記的是整個插槽
    spans: BTreeMap<String, Vec<Span>>,
    /// 依接法判斷的，和插件自己判斷後記住的相同
    pub learned: BTreeMap<String, String>,
    /// 為了保留使用者改過的推桿而切開的，和使用者自己指定的相同
    pub chosen: BTreeMap<String, String>,
}

impl Splits {
    pub fn new(wirings: &[Wiring]) -> Self {
        let mut splits = Self::default();
        let links: BTreeSet<Link> = wirings
            .iter()
            .flat_map(|wiring| {
                let (source, output) = (wiring.source.as_str(), wiring.output.as_str());
                wiring.points.iter().map(move |point| Link {
                    source,
                    output,
                    point: *point,
                })
            })
            .collect();
        let sources = links.iter().map(|link| (link.source, true));
        let outputs = links.iter().map(|link| (link.output, false));
        let sides: BTreeSet<(&str, bool)> = sources.chain(outputs).collect();
        for (side, is_source) in sides {
            // 其他插槽是一個裝置，整組就是一個聲音
            if side.contains("ASIO") {
                let spans = learn(&links, side, is_source);
                splits.learned.insert(setting(side), text(&spans));
                splits.spans.insert(side.to_owned(), spans);
            }
        }
        while let Some((side, spans, chosen)) = splits.find_cut(wirings) {
            splits.spans.insert(side.clone(), spans);
            let text = text(&chosen);
            let own = splits.chosen.entry(setting(&side)).or_default();
            if !own.is_empty() {
                own.push(',');
            }
            own.push_str(&text);
        }
        splits
    }

    fn spans(&self, side: &str) -> &[Span] {
        self.spans.get(side).map_or(&[Span::ALL], Vec::as_slice)
    }

    fn owner(&self, side: &str, jack: u16) -> Span {
        let mut spans = self.spans(side).iter();
        let own = spans.find(|span| span.contains(jack));
        own.copied().unwrap_or(Span::ALL)
    }

    /// 依接孔由前到後。
    pub fn pieces(&self, wiring: &Wiring) -> Vec<Piece> {
        let mut pieces: BTreeMap<(Span, Span), BTreeSet<Point>> = BTreeMap::new();
        for point in &wiring.points {
            let source = self.owner(&wiring.source, point.from);
            let output = self.owner(&wiring.output, point.to);
            pieces.entry((source, output)).or_default().insert(*point);
        }
        let pieces = pieces.into_iter();
        pieces
            .map(|((source, output), points)| Piece {
                source,
                output,
                points,
            })
            .collect()
    }

    /// 好幾支推桿會變成同一支，而且使用者改過其中一支時，把來源切開來保留每一支。
    ///
    /// 會切到別的推桿，或是依輸出的接孔分開的，不能這樣切，只能合併。
    /// 回傳哪一側、切完的結果，以及要寫進設定的部分。
    fn find_cut(&self, wirings: &[Wiring]) -> Option<(String, Vec<Span>, Vec<Span>)> {
        let mut same: BTreeMap<_, Vec<(&Wiring, Span)>> = BTreeMap::new();
        for wiring in wirings {
            for piece in self.pieces(wiring) {
                let mut jacks = piece.points.iter().map(|point| point.from);
                let first = jacks.next()?;
                let last = jacks.fold(first, u16::max);
                let key = (&wiring.source, piece.source, &wiring.output, piece.output);
                same.entry(key)
                    .or_default()
                    .push((wiring, Span { first, last }));
            }
        }
        same.into_iter().find_map(|((side, span, ..), users)| {
            if users.len() < 2 || users.iter().all(|(wiring, _)| !wiring.is_custom) {
                return None;
            }
            let mut chosen: Vec<Span> = users.into_iter().map(|(_, used)| used).collect();
            chosen.sort();
            if chosen.windows(2).any(|pair| pair[1].first <= pair[0].last) {
                return None;
            }
            let cut = cut(span, &chosen);
            let is_whole = |wiring: &&Wiring| {
                let jacks = wiring.points.iter().map(|point| point.from);
                let owner = |jack| cut.iter().position(|span| span.contains(jack));
                let owners: BTreeSet<_> = jacks.filter_map(owner).collect();
                owners.len() <= 1
            };
            let mut others = wirings.iter().filter(|wiring| wiring.source == *side);
            if !others.all(|wiring| is_whole(&wiring)) {
                return None;
            }
            let spans = self.spans(side).iter().copied();
            let mut spans: Vec<Span> = spans.filter(|other| *other != span).chain(cut).collect();
            spans.sort();
            Some((side.clone(), spans, chosen))
        })
    }
}

/// 插件的代號：從第 1 個接孔開始的省略起點。
pub fn code(side: &str, span: Span) -> String {
    match span.first {
        1 => side.to_owned(),
        first => format!("{side}/{first}"),
    }
}

/// 不是從第 1 個接孔開始時，離線期間也要分得出來。插件連上後改用它的名稱。
/// 以前沒有名稱時用插槽的代號，改成插件現在的預設名稱；使用者取的名稱不在這裡，不受影響。
pub fn default_name(name: &Label, code: &str) -> Label {
    let is_code = matches!(name, Label::Literal(name) if name == code);
    let new = code.split_once('.').filter(|_| is_code);
    let new = new.and_then(|(slot, direction)| {
        let direction = match direction {
            "IN" => "In",
            "OUT" => "Out",
            _ => return None,
        };
        let names = [("VAIO", "Matrix"), ("VBAN", "VBAN"), ("WIN", "WIN")];
        let numbered = names.iter().find_map(|(prefix, name)| {
            let number: u16 = slot.strip_prefix(prefix)?.parse().ok()?;
            Some(format!("{name} {direction} {number}"))
        });
        Some(numbered.unwrap_or_else(|| format!("{slot} {direction}")))
    });
    new.map_or_else(|| name.clone(), Label::from)
}

pub fn suffix(span: Span) -> Option<String> {
    (span.first > 1).then(|| span.suffix())
}

fn setting(side: &str) -> String {
    format!("split.{side}")
}

fn text(spans: &[Span]) -> String {
    let spans: Vec<String> = spans.iter().map(|span| span.text()).collect();
    spans.join(",")
}

/// `chosen` 是 `span` 裡不重疊的幾段，由前到後；回傳切完的全部，包含剩下的。
fn cut(span: Span, chosen: &[Span]) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut next = span.first;
    for part in chosen {
        if next < part.first {
            spans.push(Span {
                first: next,
                last: part.first - 1,
            });
        }
        spans.push(*part);
        next = part.last.saturating_add(1);
    }
    if next <= span.last && chosen.last().is_some_and(|part| part.last < span.last) {
        spans.push(Span {
            first: next,
            last: span.last,
        });
    }
    spans
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Link<'a> {
    source: &'a str,
    output: &'a str,
    point: Point,
}

impl Link<'_> {
    fn moved(self, from: i16, to: i16) -> Option<Self> {
        let point = Point {
            from: self.point.from.checked_add_signed(from)?,
            to: self.point.to.checked_add_signed(to)?,
        };
        Some(Self { point, ..self })
    }
}

/// 相鄰的接孔每一條接線都一起移動時，才是同一個聲音。
fn learn(links: &BTreeSet<Link>, side: &str, is_source: bool) -> Vec<Span> {
    let has = |link: Option<Link>| link.is_some_and(|link| links.contains(&link));
    let jack = |link: &Link| {
        if is_source {
            link.point.from
        } else {
            link.point.to
        }
    };
    let own = links.iter().copied().filter(|link| {
        let own = if is_source { link.source } else { link.output };
        own == side
    });
    let own: Vec<Link> = own.collect();
    let at = |number| own.iter().filter(move |link| jack(link) == number).copied();
    let is_joined = |number: u16| {
        let follows = |link: Link, by| {
            // 單聲道的來源同時接到左右兩個輸出
            has(link.moved(by, by)) || !is_source && has(link.moved(0, by))
        };
        at(number).all(|link| follows(link, 1)) && at(number + 1).all(|link| follows(link, -1))
    };
    let jacks: BTreeSet<u16> = own.iter().map(jack).collect();
    let mut spans: Vec<Span> = Vec::new();
    for number in jacks {
        match spans.last_mut() {
            Some(span) if span.last + 1 == number && is_joined(span.last) => span.last = number,
            _ => spans.push(Span {
                first: number,
                last: number,
            }),
        }
    }
    spans
}
