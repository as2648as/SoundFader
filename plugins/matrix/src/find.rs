//! 尋找已經接通、但 SoundFader 還不知道的路由。
//!
//! Matrix 不會通知，只能輪流查詢每個交叉點。這裡只決定下一個查什麼，以及回覆能不能採用，
//! 不碰網路與時鐘，也不管封包怎麼寫，所以一次能查多少由外部決定。呼叫端要重複：
//! 用 [`Finder::next`] 取得要查的對角線，再把每個點的結果交給 [`Finder::finish`]。
//!
//! - 大多數接法只用前兩個輸入與前兩個輸出聲道，所以那四格比其他的常查。
//! - 單聲道的來源會接到左右兩邊，所以相鄰的四格全部讀到才交出，推桿才不會先出現只有單邊的。
//!   這四格只是查詢的單位，和推桿怎麼分無關。
//! - ASIO 的接孔依接法切成來源與輸出 (見 [`crate::split`])，要看整個插槽。接法改變後把那個插槽
//!   全部重讀一次，中途沒有再改變才算讀完，套用整組預設時才不會用到新舊混在一起的接法。
//! - 裝置停止時，每個點的回覆都和沒有接通相同，而且要等下一次裝置掃描才知道它停止了。
//!   所以「有接通」可以直接採用，「沒有接通」要等之後的掃描確認裝置還在，再查一次才算數。

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

use crate::devices::Devices;
use crate::vban::{Channel, Diagonal, Point, Side};

const VISIBLE_INTERVAL: Duration = Duration::from_millis(200);
/// 沒有人在看時放慢。
const HIDDEN_INTERVAL: Duration = Duration::from_secs(1);
/// 其他查詢排滿時仍保證的間隔，否則永遠找不到。
const BUSY_INTERVAL: Duration = Duration::from_millis(750);
/// 每幾次有一次查常用的四格，其餘查別的。
const COMMON_TURNS: u32 = 3;
/// 查詢時把相鄰的兩個聲道當成一對，通常是左右。
const PAIR: u16 = 2;
/// 沒有收到回覆時最多查幾次，之後等下一輪。
const ATTEMPTS: u32 = 3;

/// 一對輸入聲道與一對輸出聲道之間的四格，只是查詢與確認的單位。內容是最前面的那一點。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Block(Point);

impl Block {
    fn of(point: &Point) -> Self {
        let first = |channel: &Channel| {
            let number = channel.number - (channel.number - 1) % PAIR;
            channel.side.channel(number)
        };
        Self(Point {
            input: first(&point.input),
            output: first(&point.output),
        })
    }

    /// 裝置在執行的點。
    fn points(&self, devices: &Devices) -> Vec<Point> {
        self.diagonals()
            .iter()
            .flat_map(Diagonal::points)
            .filter(|point| devices.has_point(point))
            .collect()
    }

    /// 左對左與右對右，再加上兩條交叉的。
    fn diagonals(&self) -> [Diagonal; 3] {
        let Point { input, output } = &self.0;
        let diagonal = |from, to, length| Diagonal {
            first: Point {
                input: input.side.channel(input.number + from),
                output: output.side.channel(output.number + to),
            },
            length,
        };
        [diagonal(0, 0, PAIR), diagonal(0, 1, 1), diagonal(1, 0, 1)]
    }

    /// 每個聲道都有接通，不會是只讀到左右其中一邊。
    fn is_covered(&self, devices: &Devices, linked: &BTreeSet<Point>) -> bool {
        self.points(devices).iter().all(|point| {
            linked.iter().any(|other| other.input == point.input)
                && linked.iter().any(|other| other.output == point.output)
        })
    }
}

struct Entry {
    diagonal: Diagonal,
    attempt: u32,
}

impl Entry {
    fn new(diagonal: Diagonal) -> Self {
        Self {
            diagonal,
            attempt: 0,
        }
    }
}

#[derive(Default)]
struct State {
    /// 確定已經接通的點
    linked: BTreeSet<Point>,
    /// 最後一次讀到有接通的點
    seen: BTreeSet<Point>,
    doubt: Option<Doubt>,
}

/// 讀到的和確定的不同，還不能採用。
enum Doubt {
    /// 同一對裡還沒讀到的點
    Reading(BTreeSet<Point>),
    /// 等這個時間之後開始的裝置掃描
    Since(Duration),
    /// 掃描確認裝置還在，這些點再讀到相同的結果就採用
    Checked(BTreeSet<Point>),
}

/// 決定下一次查詢時的情況。
#[derive(Clone, Copy)]
pub struct Situation {
    pub now: Duration,
    pub is_visible: bool,
    /// 其他查詢還有沒有要送的
    pub is_busy: bool,
    /// 一次最多查多少，單位和 [`Finder::next`] 的 `cost` 相同；至少會查一條
    pub budget: usize,
}

pub struct Finder {
    /// 上一次掃描時，執行中的裝置與聲道數
    available: BTreeMap<Side, u16>,
    /// 要確認的，以及沒有收到回覆的
    urgent: VecDeque<Entry>,
    /// 裝置開始執行後還沒查過的
    fresh: VecDeque<Entry>,
    /// 接法改變後，還沒重讀的 ASIO 插槽
    review: BTreeMap<Side, VecDeque<Entry>>,
    /// 這一輪還沒查的，每一對插槽常用的四格
    common: VecDeque<Entry>,
    /// 這一輪還沒查的其他對角線
    others: VecDeque<Entry>,
    turn: u32,
    asked: Vec<Entry>,
    /// 沒有接通的不記
    blocks: BTreeMap<Block, State>,
    /// 剛連上的第一輪不限制頻率
    is_first: bool,
    is_searching: bool,
    has_changed: bool,
    sent_at: Option<Duration>,
}

impl Default for Finder {
    fn default() -> Self {
        Self {
            available: BTreeMap::new(),
            urgent: VecDeque::new(),
            fresh: VecDeque::new(),
            review: BTreeMap::new(),
            common: VecDeque::new(),
            others: VecDeque::new(),
            turn: 0,
            asked: Vec::new(),
            blocks: BTreeMap::new(),
            is_first: true,
            is_searching: true,
            has_changed: false,
            sent_at: None,
        }
    }
}

impl Finder {
    /// 還有沒查過的點，或還沒確認的結果。
    pub fn is_searching(&self) -> bool {
        self.is_searching
    }

    /// 上次呼叫到現在，接通的路由或 [`Finder::is_searching`] 有沒有改變。
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.has_changed)
    }

    pub fn is_linked(&self, point: &Point) -> bool {
        let state = self.blocks.get(&Block::of(point));
        state.is_some_and(|state| state.linked.contains(point))
    }

    /// 確定接通的點，包含停止的裝置，不含已經移除的。怎麼分成推桿見 [`crate::split`]。
    pub fn linked(&self, devices: &Devices) -> impl Iterator<Item = &Point> {
        let exists = |channel: &Channel| {
            let side = devices.find(&channel.side);
            side.is_some_and(|side| channel.number <= side.channels)
        };
        let points = self.blocks.values().flat_map(|state| &state.linked);
        points.filter(move |point| exists(&point.input) && exists(&point.output))
    }

    /// 這個插槽的接法已經整個讀過，而且讀的期間沒有改變。
    pub fn is_settled(&self, side: &Side) -> bool {
        let touches = |point: &Point| point.input.side == *side || point.output.side == *side;
        let queues = [&self.urgent, &self.fresh];
        let mut waiting = queues.into_iter().flatten().chain(&self.asked);
        self.available.contains_key(side)
            && !self.review.contains_key(side)
            && !waiting.any(|entry| touches(&entry.diagonal.first))
            && !self
                .blocks
                .iter()
                .any(|(block, state)| state.doubt.is_some() && touches(&block.0))
    }

    /// 斷線：重新連上後從頭查一輪，之前接通的先留著。
    pub fn disconnect(&mut self) {
        let mut blocks = std::mem::take(&mut self.blocks);
        blocks.retain(|_, state| {
            state.seen.clone_from(&state.linked);
            state.doubt = None;
            !state.linked.is_empty()
        });
        *self = Self {
            blocks,
            ..Self::default()
        };
    }

    /// 一次裝置掃描完成，`started` 是它開始的時間。
    pub fn scanned(&mut self, started: Duration, devices: &Devices) {
        self.blocks.retain(|block, state| {
            if block.points(devices).is_empty() {
                state.seen.clone_from(&state.linked);
                state.doubt = None;
            } else if matches!(state.doubt, Some(Doubt::Since(at)) if at <= started) {
                let points = state.seen.symmetric_difference(&state.linked);
                state.doubt = Some(Doubt::Checked(points.cloned().collect()));
                self.urgent.extend(block.diagonals().map(Entry::new));
            }
            !state.linked.is_empty() || state.doubt.is_some()
        });
        let available: BTreeMap<Side, u16> = devices
            .sides
            .iter()
            .filter(|side| side.running)
            .map(|side| (side.side.clone(), side.channels))
            .collect();
        if available != self.available {
            let was_available = |last: &Channel| {
                let before = self.available.get(&last.side);
                before.is_some_and(|channels| last.number <= *channels)
            };
            let is_added = |diagonal: &Diagonal| {
                let last = diagonal.last();
                !was_available(&last.input) || !was_available(&last.output)
            };
            for is_common in [true, false] {
                let added = diagonals(&available, is_common).filter(is_added);
                self.fresh.extend(added.map(Entry::new));
            }
            self.is_searching |= !self.fresh.is_empty();
            self.review.retain(|side, _| available.contains_key(side));
            self.available = available;
        }
        self.settle();
    }

    /// 沒有其他查詢時，最早什麼時候可以再查。
    pub fn next_deadline(&self, is_visible: bool) -> Duration {
        self.due(is_visible, false)
    }

    fn due(&self, is_visible: bool, is_busy: bool) -> Duration {
        let interval = if self.is_first {
            Duration::ZERO
        } else if is_visible {
            VISIBLE_INTERVAL
        } else {
            HIDDEN_INTERVAL
        };
        let interval = if is_busy {
            interval.max(BUSY_INTERVAL)
        } else {
            interval
        };
        self.sent_at.map_or(Duration::ZERO, |at| at + interval)
    }

    /// 現在要查哪些對角線。`cost` 是查一條要用掉多少 [`Situation::budget`]；
    /// `is_read` 是已經有推桿而且正在定時讀取的點，不必再查。
    pub fn next(
        &mut self,
        situation: Situation,
        devices: &Devices,
        cost: impl Fn(&Diagonal) -> usize,
        is_read: impl Fn(&Point) -> bool,
    ) -> Option<Vec<Diagonal>> {
        let Situation {
            now,
            is_visible,
            is_busy,
            budget,
        } = situation;
        if now < self.due(is_visible, is_busy) {
            return None;
        }
        self.turn = (self.turn + 1) % COMMON_TURNS;
        for (queue, is_common) in [(&mut self.common, true), (&mut self.others, false)] {
            // 常用的只在輪到時重新開始，才不會一直查
            if queue.is_empty() && (!is_common || self.turn == 0) {
                queue.extend(diagonals(&self.available, is_common).map(Entry::new));
            }
        }
        let (first, second) = if self.turn == 0 {
            (&mut self.common, &mut self.others)
        } else {
            (&mut self.others, &mut self.common)
        };
        let mut used = 0;
        let queues = [&mut self.urgent, &mut self.fresh].into_iter();
        let queues = queues.chain(self.review.values_mut());
        'queues: for queue in queues.chain([first, second]) {
            while let Some(entry) = queue.pop_front() {
                let wanted = |point: &Point| devices.has_point(point) && !is_read(point);
                let Some(diagonal) = entry.diagonal.trim(wanted) else {
                    continue;
                };
                let added = cost(&diagonal);
                if used > 0 && used + added > budget {
                    queue.push_front(entry);
                    break 'queues;
                }
                used += added;
                self.asked.push(Entry { diagonal, ..entry });
            }
        }
        // 沒有東西可以查時也要等，呼叫端才不會一直重試
        self.sent_at = Some(now);
        self.settle();
        let asked = self.asked.iter().map(|entry| entry.diagonal.clone());
        (!self.asked.is_empty()).then(|| asked.collect())
    }

    /// 上一次 [`Finder::next`] 的結果，沒有收到的點不列。`None` 是 Matrix 說沒有這個點。
    pub fn finish(
        &mut self,
        now: Duration,
        devices: &Devices,
        answers: &BTreeMap<Point, Option<bool>>,
    ) {
        let mut links: BTreeMap<Block, Vec<(Point, bool)>> = BTreeMap::new();
        for entry in std::mem::take(&mut self.asked) {
            if !entry
                .diagonal
                .points()
                .all(|point| answers.contains_key(&point))
            {
                let attempt = entry.attempt + 1;
                if attempt < ATTEMPTS {
                    self.urgent.push_back(Entry { attempt, ..entry });
                }
                continue;
            }
            for point in entry.diagonal.points() {
                if let Some(linked) = answers[&point] {
                    links
                        .entry(Block::of(&point))
                        .or_default()
                        .push((point, linked));
                }
            }
        }
        for (block, links) in links {
            if self.blocks.contains_key(&block) || links.iter().any(|(_, linked)| *linked) {
                self.judge(now, devices, block, links);
            }
        }
        self.settle();
    }

    /// 其他查詢讀到的結果，例如定時讀取的推桿。
    pub fn observe(&mut self, now: Duration, devices: &Devices, point: &Point, linked: bool) {
        let block = Block::of(point);
        let is_same = match self.blocks.get(&block) {
            Some(state) => state.doubt.is_none() && state.seen.contains(point) == linked,
            None => !linked,
        };
        if !is_same {
            self.judge(now, devices, block, vec![(point.clone(), linked)]);
            self.settle();
        }
    }

    fn judge(&mut self, now: Duration, devices: &Devices, block: Block, links: Vec<(Point, bool)>) {
        // 送出後才知道裝置停止
        if !links.iter().all(|(point, _)| devices.has_point(point)) {
            return;
        }
        let mut is_changed = false;
        let state = self.blocks.entry(block.clone()).or_default();
        let mut is_same = true;
        for (point, linked) in &links {
            is_same &= if *linked {
                !state.seen.insert(point.clone())
            } else {
                !state.seen.remove(point)
            };
        }
        let mut is_read = match &mut state.doubt {
            Some(Doubt::Reading(points) | Doubt::Checked(points)) if is_same => {
                points.retain(|point| !links.iter().any(|(read, _)| read == point));
                points.is_empty()
            }
            _ => false,
        };
        if state.seen == state.linked {
            state.doubt = None;
        } else if !is_same || state.doubt.is_none() {
            let mut points: BTreeSet<Point> = block.points(devices).into_iter().collect();
            points.retain(|point| !links.iter().any(|(read, _)| read == point));
            is_read = points.is_empty();
            if !is_read {
                self.urgent.extend(block.diagonals().map(Entry::new));
            }
            state.doubt = Some(Doubt::Reading(points));
        }
        if is_read && let Some(doubt) = &state.doubt {
            let is_added =
                state.linked.is_subset(&state.seen) && block.is_covered(devices, &state.seen);
            if is_added || matches!(doubt, Doubt::Checked(_)) {
                state.linked.clone_from(&state.seen);
                state.doubt = None;
                self.has_changed = true;
                is_changed = true;
            } else {
                state.doubt = Some(Doubt::Since(now));
            }
        }
        if state.linked.is_empty() && state.doubt.is_none() {
            self.blocks.remove(&block);
        }
        // 還沒讀完第一次的，讀完就是整個插槽
        if is_changed && self.fresh.is_empty() {
            self.review_side(&block.0.input.side);
            self.review_side(&block.0.output.side);
        }
    }

    fn review_side(&mut self, side: &Side) {
        if side.is_asio() {
            let of_side = |diagonal: &Diagonal| {
                diagonal.first.input.side == *side || diagonal.first.output.side == *side
            };
            let all = [true, false]
                .into_iter()
                .flat_map(|is_common| diagonals(&self.available, is_common))
                .filter(of_side);
            self.review
                .insert(side.clone(), all.map(Entry::new).collect());
        }
    }

    /// 沒查過的都查完時，結束第一輪與尋找中的狀態。
    fn settle(&mut self) {
        // 還沒掃描過裝置
        if self.available.is_empty() {
            return;
        }
        if self.asked.is_empty() && self.urgent.is_empty() && !self.review.is_empty() {
            let count = self.review.len();
            self.review.retain(|_, entries| !entries.is_empty());
            // 讀完後才能切分
            self.has_changed |= self.review.len() < count;
        }
        if self.urgent.is_empty()
            && self.fresh.is_empty()
            && self.asked.is_empty()
            && self.review.is_empty()
        {
            self.is_first = false;
            if self.is_searching && self.blocks.values().all(|state| state.doubt.is_none()) {
                self.is_searching = false;
                self.has_changed = true;
            }
        }
    }
}

/// 每一對插槽之間的對角線：前兩個輸入 × 前兩個輸出聲道的四格，或其餘的全部。
fn diagonals(available: &BTreeMap<Side, u16>, is_common: bool) -> impl Iterator<Item = Diagonal> {
    let sides = |is_input| {
        available
            .iter()
            .filter(move |(side, _)| side.is_input == is_input)
    };
    sides(true).flat_map(move |(input, inputs)| {
        sides(false).flat_map(move |(output, outputs)| {
            // 從第一個輸入聲道開始的，與從其他輸入聲道接到第一個輸出聲道的
            let from_first = (1..=*outputs).map(|to| (1, to));
            let to_first = (2..=*inputs).map(|from| (from, 1));
            from_first.chain(to_first).filter_map(move |(from, to)| {
                let length = (*inputs - from).min(*outputs - to) + 1;
                let common = length.min((PAIR + 1).saturating_sub(from.max(to)));
                let (skipped, length) = if is_common {
                    (0, common)
                } else {
                    (common, length - common)
                };
                (length > 0).then(|| Diagonal {
                    first: Point {
                        input: input.channel(from + skipped),
                        output: output.channel(to + skipped),
                    },
                    length,
                })
            })
        })
    })
}
