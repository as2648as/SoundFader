//! 把插槽的接孔切成聲音，再把接通的點分給推桿。
//!
//! 接孔是 Matrix 的聲道編號；聲音是一段連續的接孔，來源與輸出是同一種東西。
//! 同一個插槽的聲音不會重疊，所以每個接通的點只屬於一支推桿。
//!
//! - VAIO、Windows 與 VBAN 的插槽是一個裝置，整個插槽是一個聲音。
//! - ASIO 的接孔由接法判斷 ([`learn`])，判斷一次就記住，還沒接過的不列出。
//! - 使用者指定的一律優先。
//!
//! 這裡不碰網路；讀到的點只拿來分組，不會產生任何寫入。

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use sf_protocol::KnownRoute;

use crate::devices::ActiveSide;
use crate::vban::{Channel, Diagonal, Point, Side, parse_channel_number};

/// 左右兩個接孔。
const STEREO: u16 = 2;

/// 一段連續的接孔，包含頭尾。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span {
    first: u16,
    last: u16,
}

impl Span {
    /// 接孔從 1 開始；順序相反時是 `None`。
    pub fn new(first: u16, last: u16) -> Option<Self> {
        (1 <= first && first <= last).then_some(Self { first, last })
    }

    fn contains(self, jack: u16) -> bool {
        (self.first..=self.last).contains(&jack)
    }

    /// 去掉 `other` 之後，前面與後面剩下的。
    fn without(self, other: Self) -> impl Iterator<Item = Self> {
        let before = Self::new(self.first, self.last.min(other.first - 1));
        let after = Self::new(self.first.max(other.last.saturating_add(1)), self.last);
        let is_apart = other.last < self.first || self.last < other.first;
        let parts = if is_apart {
            [Some(self), None]
        } else {
            [before, after]
        };
        parts.into_iter().flatten()
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.first == self.last {
            write!(f, "{}", self.first)
        } else {
            write!(f, "{}-{}", self.first, self.last)
        }
    }
}

/// 依接孔排列而且不重疊的聲音。設定裡寫成 `1,2,3-4`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spans(Vec<Span>);

impl Spans {
    /// 空白是沒有聲音。格式不對或重疊時是 `None`。
    pub fn parse(text: &str) -> Option<Self> {
        if text.trim().is_empty() {
            return Some(Self::default());
        }
        let span = |text: &str| {
            let text = text.trim();
            let (first, last) = text.split_once('-').unwrap_or((text, text));
            Span::new(parse_channel_number(first)?, parse_channel_number(last)?)
        };
        let mut spans: Vec<Span> = text.split(',').map(span).collect::<Option<_>>()?;
        spans.sort();
        let is_apart = spans.windows(2).all(|pair| pair[0].last < pair[1].first);
        is_apart.then_some(Self(spans))
    }

    fn owner(&self, jack: u16) -> Option<usize> {
        self.0.iter().position(|span| span.contains(jack))
    }

    /// 決定新出現的接孔：連著已有的聲音時把它加寬，否則另成一個。已有的聲音之間不合併。
    /// `is_joined` 是這個接孔和下一個是不是同一個聲音。
    fn add(&mut self, jacks: &BTreeSet<u16>, is_joined: impl Fn(u16) -> bool) {
        let mut added: Vec<Span> = Vec::new();
        for &jack in jacks.iter().filter(|jack| self.owner(**jack).is_none()) {
            match added.last_mut() {
                Some(span) if span.last + 1 == jack && is_joined(span.last) => span.last = jack,
                _ => added.push(Span {
                    first: jack,
                    last: jack,
                }),
            }
        }
        for new in added {
            let before = new.first.checked_sub(1).and_then(|jack| self.owner(jack));
            let after = self.owner(new.last + 1);
            if let Some(index) = before.filter(|_| is_joined(new.first - 1)) {
                self.0[index].last = new.last;
            } else if let Some(index) = after.filter(|_| is_joined(new.last)) {
                self.0[index].first = new.first;
            } else {
                self.0.push(new);
            }
            self.0.sort();
        }
    }
}

impl fmt::Display for Spans {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, span) in self.0.iter().enumerate() {
            let comma = if index > 0 { "," } else { "" };
            write!(f, "{comma}{span}")?;
        }
        Ok(())
    }
}

/// 一個插槽的一側怎麼切。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Split {
    /// 使用者指定的，設定的 `values`
    pub chosen: Spans,
    /// 由接法判斷並記住的，設定的 `learned`；還沒判斷時沒有
    pub learned: Option<Spans>,
}

pub type Splits = BTreeMap<Side, Split>;

/// 設定頁的 `auto`：不看使用者指定的，自動會切成什麼樣子。還沒判斷時是 `None`。
pub fn auto(active: &ActiveSide, splits: &Splits) -> Option<Spans> {
    if active.side.is_asio() {
        splits.get(&active.side)?.learned.clone()
    } else {
        Some(Spans(Span::new(1, active.channels).into_iter().collect()))
    }
}

/// 依接法決定 ASIO 新出現的接孔，已經決定的不變。回傳 [`auto`] 有沒有改變。
///
/// `is_settled` 是這個插槽的接法是不是整個讀完了，見 [`crate::find::Finder::is_settled`]；
/// 沒讀完就決定會切錯，而且會一直記住。
pub fn learn<'a>(
    splits: &mut Splits,
    sides: &[ActiveSide],
    linked: impl IntoIterator<Item = &'a Point>,
    is_settled: impl Fn(&Side) -> bool,
) -> bool {
    let links: BTreeSet<&Point> = linked.into_iter().collect();
    let mut has_changed = false;
    for side in sides.iter().map(|active| &active.side) {
        if !side.is_asio() || !is_settled(side) {
            continue;
        }
        let ends = links.iter().map(|point| {
            if side.is_input {
                &point.input
            } else {
                &point.output
            }
        });
        let jacks = ends.filter(|channel| channel.side == *side);
        let jacks: BTreeSet<u16> = jacks.map(|channel| channel.number).collect();
        let is_joined = |jack| {
            if side.is_input {
                are_sources_joined(&links, side, jack)
            } else {
                are_outputs_joined(&links, side, jack)
            }
        };
        let split = splits.entry(side.clone()).or_default();
        let mut learned = split.learned.clone().unwrap_or_default();
        learned.add(&jacks, is_joined);
        if split.learned.as_ref() != Some(&learned) {
            split.learned = Some(learned);
            has_changed = true;
        }
    }
    has_changed
}

/// 移動接點的兩端，超出範圍時是 `None`。
fn moved(point: &Point, input: i16, output: i16) -> Option<Point> {
    let channel = |channel: &Channel, by| {
        let number = channel.number.checked_add_signed(by)?;
        Some(channel.side.channel(number))
    };
    Some(Point {
        input: channel(&point.input, input)?,
        output: channel(&point.output, output)?,
    })
}

/// 來源 `jack` 的每個去處，下一個來源接孔都接在它的下一個，反過來也成立。
fn are_sources_joined(links: &BTreeSet<&Point>, side: &Side, jack: u16) -> bool {
    let has = |point: Option<Point>| point.is_some_and(|point| links.contains(&point));
    let from = |jack| {
        let of = move |point: &&&Point| point.input.side == *side && point.input.number == jack;
        links.iter().filter(of)
    };
    from(jack).count() > 0
        && from(jack).all(|point| has(moved(point, 1, 1)))
        && from(jack + 1).all(|point| has(moved(point, -1, -1)))
}

/// 輸出 `jack` 的每個來源接孔，都有同一個 (單聲道) 或下一個接到下一個輸出接孔，反過來也成立。
fn are_outputs_joined(links: &BTreeSet<&Point>, side: &Side, jack: u16) -> bool {
    let has = |point: Option<Point>| point.is_some_and(|point| links.contains(&point));
    let to = |jack| {
        let of = move |point: &&&Point| point.output.side == *side && point.output.number == jack;
        links.iter().filter(of)
    };
    to(jack).count() > 0
        && to(jack).all(|point| has(moved(point, 0, 1)) || has(moved(point, 1, 1)))
        && to(jack + 1).all(|point| has(moved(point, 0, -1)) || has(moved(point, -1, -1)))
}

/// 使用者指定的優先，自動的只剩下沒有重疊的部分。
fn spans(active: &ActiveSide, splits: &Splits) -> Vec<Span> {
    let split = splits.get(&active.side);
    let mut spans = split.map_or_else(Vec::new, |split| split.chosen.0.clone());
    let mut rest = auto(active, splits).unwrap_or_default().0;
    for chosen in &spans {
        rest = rest.iter().flat_map(|span| span.without(*chosen)).collect();
    }
    spans.extend(rest);
    spans.sort();
    spans
}

/// 一個來源或輸出。
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub side: Side,
    span: Span,
    /// 插槽目前有幾個接孔
    jacks: u16,
    /// 裝置在執行，而且至少還有一個接孔
    pub is_active: bool,
    /// 同一個插槽列出不只一個時，接在名稱後面的接孔，例如 `3/4`
    pub suffix: Option<String>,
}

impl Sound {
    /// 插槽加上起點，從第 1 個接孔開始的省略。寬度不在裡面，所以改寬度後仍是同一個聲音。
    pub fn id(&self) -> String {
        sound_id(&self.side, self.span)
    }

    pub fn first(&self) -> Channel {
        self.side.channel(self.span.first)
    }

    /// 目前存在的接孔。
    pub fn jacks(&self) -> impl Iterator<Item = u16> + use<> {
        self.span.first..=self.span.last.min(self.jacks)
    }

    /// 從 SoundFader 新增或重新接通時要接的點：依序對接到較窄的那一邊為止，單聲道接到左右兩個。
    pub fn connect(&self, output: &Self) -> Vec<Point> {
        let point = |(from, to)| Point {
            input: self.side.channel(from),
            output: output.side.channel(to),
        };
        let mut inputs = self.jacks();
        match (inputs.next(), inputs.next()) {
            (Some(only), None) => {
                let outputs = output.jacks().take(STEREO.into());
                outputs.map(|to| point((only, to))).collect()
            }
            _ => self.jacks().zip(output.jacks()).map(point).collect(),
        }
    }

    /// 和 `output` 之間的每個點，用來確認有沒有接通。
    pub fn diagonals(&self, output: &Self) -> Vec<Diagonal> {
        let (Some(first), Some(to)) = (self.jacks().next(), output.jacks().next()) else {
            return Vec::new();
        };
        let (inputs, outputs) = (self.jacks().count() as u16, output.jacks().count() as u16);
        let from_first = (0..outputs).map(|to| (0, to));
        let starts = from_first.chain((1..inputs).map(|from| (from, 0)));
        let diagonals = starts.map(|(from, skipped)| Diagonal {
            first: Point {
                input: self.side.channel(first + from),
                output: output.side.channel(to + skipped),
            },
            length: (inputs - from).min(outputs - skipped),
        });
        diagonals.collect()
    }

    fn name_suffix(&self) -> String {
        let Span { first, last } = self.span;
        match last - first {
            0 => first.to_string(),
            1 => format!("{first}/{last}"),
            _ => format!("{first}–{last}"),
        }
    }
}

fn sound_id(side: &Side, span: Span) -> String {
    match span.first {
        1 => side.to_string(),
        first => format!("{side}/{first}"),
    }
}

/// 一個來源在一個輸出，內容是兩者之間接通的點。
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    /// 來源的代號，見 [`Sound::id`]
    pub source: String,
    pub output: String,
    pub points: Vec<Point>,
}

/// 依切分得到的來源、輸出與推桿。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sounds {
    pub sources: Vec<Sound>,
    pub outputs: Vec<Sound>,
    /// 至少接通一點的；沒有接通的由 [`Sound::connect`] 知道要接哪些
    pub routes: Vec<Route>,
}

impl Sounds {
    /// 這條路由的來源與輸出。
    pub fn ends(&self, route: &KnownRoute) -> Option<(&Sound, &Sound)> {
        let find = |sounds: &'_ [Sound], id: &str| sounds.iter().position(|sound| sound.id() == id);
        let source = &self.sources[find(&self.sources, &route.source)?];
        Some((source, &self.outputs[find(&self.outputs, &route.group)?]))
    }

    /// 已經接通的。
    pub fn find(&self, route: &KnownRoute) -> Option<&Route> {
        let mut routes = self.routes.iter();
        routes.find(|it| it.source == route.source && it.output == route.group)
    }

    /// `sides` 包含停止的裝置，順序就是列出的順序；`linked` 是確定接通的點。
    pub fn new<'a>(
        sides: &[ActiveSide],
        splits: &Splits,
        linked: impl IntoIterator<Item = &'a Point>,
    ) -> Self {
        let split: BTreeMap<&Side, Vec<Span>> = sides
            .iter()
            .map(|active| (&active.side, spans(active, splits)))
            .collect();
        let owner = |channel: &Channel| {
            let mut spans = split.get(&channel.side)?.iter();
            spans.find(|span| span.contains(channel.number)).copied()
        };
        let mut used: BTreeSet<(&Side, Span)> = BTreeSet::new();
        let mut routes: BTreeMap<_, Vec<Point>> = BTreeMap::new();
        for point in linked {
            let (input, output) = (&point.input, &point.output);
            let (Some(from), Some(to)) = (owner(input), owner(output)) else {
                continue;
            };
            used.extend([(&input.side, from), (&output.side, to)]);
            routes
                .entry(((&input.side, from), (&output.side, to)))
                .or_default()
                .push(point.clone());
        }
        let list = |is_input: bool| -> Vec<Sound> {
            sides
                .iter()
                .filter(|active| active.side.is_input == is_input)
                .flat_map(|active| {
                    let chosen = splits.get(&active.side).map(|split| &split.chosen.0);
                    // 裝置沒有接線時只列第一個聲音；ASIO 的都是接過或指定的
                    let is_listed = |span: &&Span| {
                        active.side.is_asio()
                            || span.first == 1
                            || used.contains(&(&active.side, **span))
                            || chosen.is_some_and(|chosen| chosen.contains(span))
                    };
                    let spans = split[&active.side].iter().filter(is_listed);
                    let listed: Vec<Span> = spans.copied().collect();
                    let is_split = listed.len() > 1;
                    listed.into_iter().map(move |span| {
                        let sound = Sound {
                            side: active.side.clone(),
                            span,
                            jacks: active.channels,
                            is_active: active.running && span.first <= active.channels,
                            suffix: None,
                        };
                        let suffix = is_split.then(|| sound.name_suffix());
                        Sound { suffix, ..sound }
                    })
                })
                .collect()
        };
        Self {
            sources: list(true),
            outputs: list(false),
            routes: routes
                .into_iter()
                .map(|((input, output), points)| Route {
                    source: sound_id(input.0, input.1),
                    output: sound_id(output.0, output.1),
                    points,
                })
                .collect(),
        }
    }
}
