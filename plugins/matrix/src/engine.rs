//! 排程、讀回與離線判斷。
//!
//! 時間與封包都由呼叫端傳入，所以測試可以用虛擬時間，不必等待。呼叫端要重複：
//! 收到的封包交給 [`Engine::receive`]，時間到時呼叫 [`Engine::advance`]，再送出 [`Engine::take_packets`]。

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

use sf_protocol::plugin::{Notifier, Result};
use sf_protocol::{
    Catalog, Changed, Connection, Db, Form, Info, KnownRoute, Level, Meter, MeterItem, Notice,
    NoticeAction, NoticeButton, RpcError, Set, SetItem, State, StateItem, Status, Text, Value,
    Watch, Withdraw,
};

use crate::Target;
use crate::devices::{ActiveSide, Devices, Features, SILENT_GAIN, slot_names};
use crate::find::{Finder, Situation};
use crate::page::{self, Settings};
use crate::recover::Recovery;
use crate::split::{self, Sounds, Splits};
use crate::system::System;
use crate::vban::{
    self, Channel, Command, Diagonal, EngineInfo, MAX_POINTS, Packets, Point, Query, Side, batches,
};

const REPLY_TIMEOUT: Duration = Duration::from_millis(200);
/// 連續幾次沒有回應就判定離線。
const MAX_MISSES: u32 = 3;
const RECONNECT_INTERVAL: Duration = Duration::from_millis(500);
const POLL_INTERVAL: Duration = Duration::from_millis(200);
const SCAN_INTERVAL: Duration = Duration::from_secs(2);
/// 讀回值和設定不同時，先當成 Matrix 還沒套用，超過這段時間才算數。
const SETTLE_TIME: Duration = Duration::from_millis(150);
const RETRY_INTERVAL: Duration = Duration::from_millis(10);
/// 建立路由時，多久內要確認已經靜音。
const CREATE_TIMEOUT: Duration = Duration::from_secs(1);
/// 讀到的值多久內可以用來判斷路由是否存在。
const FRESH_TIME: Duration = Duration::from_secs(1);
/// 剛要求重啟時，引擎可能還沒停下來，太早讀到「執行中」不算完成。
const RESTART_MIN: Duration = Duration::from_secs(1);
const RESTART_MAX: Duration = Duration::from_secs(10);
/// 裝置查詢沒有完整回覆時，最多重試幾次。
const SCAN_ATTEMPTS: u32 = 3;

const LIMITED: &str = "limited";
/// 沒有電平
const OLD_VERSION: &str = "oldVersion";
/// 不能找出接通的路由
const TOO_OLD: &str = "tooOld";

type Reply<T> = Box<dyn FnOnce(T) + Send>;

pub struct Engine<S> {
    system: S,
    notifier: Notifier,
    target: Target,
    packets: Packets,
    outbox: Vec<Vec<u8>>,
    /// 每次寫入與查詢都加一，用來分辨讀回值是不是寫入之前的
    sequence: u64,

    link: Link,
    flight: Option<Flight>,
    misses: u32,
    next_probe: Duration,
    restart: Option<Restart>,
    recovery: Recovery,
    engine: EngineInfo,
    status: Option<Status>,
    /// 軟體名稱與版本
    software: Option<String>,
    /// 各輸出另外設定的延遲；不支援的沒有
    delays: BTreeMap<Side, f64>,
    /// 沒有回覆時不再查，否則每次都要等逾時，推桿的同步會變慢
    asks_delays: bool,
    info: Option<Info>,
    form: Option<Form>,

    scan: VecDeque<ScanBatch>,
    scanned: Scanned,
    /// 這一輪裝置查詢什麼時候開始
    scan_started: Duration,
    next_scan: Duration,
    name_cursor: usize,
    devices: Devices,
    features: Features,
    supports_ranges: bool,
    /// 目前顯示的版本提醒
    version_notice: Option<&'static str>,

    points: BTreeMap<Point, PointState>,
    /// `watch` 指定的項目
    watched: BTreeSet<Item>,
    /// `watch` 指定的電平，保留原本的順序
    meters: Vec<(String, MeterSource)>,
    poll: VecDeque<Point>,
    next_poll: Duration,
    levels: BTreeMap<Channel, Option<f64>>,
    level_queue: VecDeque<Vec<Query>>,
    /// 電平、推桿與裝置輪流查詢，上一次輪到哪一種
    turn: usize,
    finder: Finder,
    splits: Splits,

    pending_lists: Vec<PendingList>,
    pending_sets: Vec<PendingSet>,
    /// 正在整個重讀的輸出，讀完才一起回報
    gathering: BTreeMap<Side, Gathering>,
    state: State,
}

/// 和 Matrix 的連線。
#[derive(Clone, Copy, PartialEq)]
enum Link {
    /// 沒有回應，定時再試
    Down,
    /// 有回應了，正在讀取裝置
    Reading,
    Up,
}

struct Restart {
    since: Duration,
    seen_stopped: bool,
}

/// 等待中的查詢，同一時間只有一個。
struct Flight {
    sequence: u64,
    deadline: Duration,
    waiting: BTreeMap<String, Query>,
    buffer: Vec<u8>,
    answered: bool,
    purpose: Purpose,
    gains: BTreeMap<Point, String>,
    mutes: BTreeMap<Point, String>,
    /// 對角線上的點有沒有接通；`None` 是沒有這個點
    links: BTreeMap<Point, Option<bool>>,
}

/// 為什麼查詢，決定收到回覆或逾時後怎麼處理。
#[derive(Clone, Copy, PartialEq)]
enum Purpose {
    /// 連線、電平與推桿，不重試，因為會定時再查
    Poll,
    /// 裝置，以及是第幾次嘗試
    Scan(u32),
    /// 尋找新的路由
    Find,
    /// 等著回覆的清單
    List,
}

type Batch = (Vec<Query>, Purpose);

struct ScanBatch {
    queries: Vec<Query>,
    attempt: u32,
}

/// 這一輪裝置查詢的結果。
#[derive(Default)]
struct Scanned {
    info: BTreeMap<String, Option<(u16, u16)>>,
    running: BTreeMap<String, bool>,
    devices: BTreeMap<String, Option<String>>,
    names: BTreeMap<Channel, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Item {
    Gain(Point),
    Mute(Point),
}

impl Item {
    fn parse(id: &str) -> Option<Self> {
        match id.split_once(':')? {
            ("g", point) => Point::parse(point).map(Self::Gain),
            ("m", point) => Point::parse(point).map(Self::Mute),
            _ => None,
        }
    }

    fn point(&self) -> &Point {
        match self {
            Self::Gain(point) | Self::Mute(point) => point,
        }
    }
}

#[derive(Clone)]
enum MeterSource {
    /// 推桿的估算值：輸入電平加上路由音量
    Route(Point),
    Channel(Channel),
}

impl MeterSource {
    fn parse(id: &str) -> Option<Self> {
        match id.split_once(':')? {
            ("e", point) => Point::parse(point).map(Self::Route),
            (kind @ ("i" | "o"), channel) => {
                let (side, number) = channel.split_once('/')?;
                let side = Side::parse(side).filter(|side| side.is_input == (kind == "i"))?;
                Some(Self::Channel(
                    side.channel(vban::parse_channel_number(number)?),
                ))
            }
            _ => None,
        }
    }

    fn channel(&self) -> &Channel {
        match self {
            Self::Route(point) => &point.input,
            Self::Channel(channel) => channel,
        }
    }
}

/// 從 Matrix 讀到的路由。
#[derive(Clone, Copy, Debug, PartialEq)]
struct Reading {
    /// 負無限大代表還沒接通
    gain: f64,
    muted: bool,
}

impl Reading {
    fn exists(self) -> bool {
        self.gain != f64::NEG_INFINITY
    }
}

#[derive(Default)]
struct PointState {
    /// 裝置不存在時是 `None`
    reading: Option<Reading>,
    read_at: Option<Duration>,
    /// 最後一次寫入的編號
    written: u64,
    /// 什麼時候要馬上讀取
    read_after: Option<Duration>,
    gain_target: Option<(f64, Duration)>,
    mute_target: Option<(bool, Duration)>,
    /// 不論有沒有改變都要回報
    report_gain: bool,
    report_mute: bool,
    /// 等著回答的設定編號；又收到新的設定時只回答最新的
    gain_batch: Option<u64>,
    mute_batch: Option<u64>,
    creating: Option<Creating>,
}

/// 正在建立的路由：已經送出靜音，確認後才設定音量。
struct Creating {
    gain: Option<f64>,
    mute: Option<bool>,
    deadline: Duration,
}

impl PointState {
    fn is_fresh(&self, now: Duration) -> bool {
        self.read_at.is_some_and(|at| now - at <= FRESH_TIME)
    }

    fn exists(&self) -> bool {
        self.reading.is_some_and(Reading::exists)
    }

    /// 要馬上讀取。
    fn is_due(&self, now: Duration) -> bool {
        self.read_after.is_some_and(|at| at <= now)
    }

    fn read_now(&mut self, now: Duration) {
        self.read_after = Some(now);
    }
}

/// 要先確認 `known` 的路由有沒有接通，才能回覆的清單。
struct PendingList {
    known: Vec<KnownRoute>,
    /// 還沒讀到的
    unread: Vec<Diagonal>,
    /// 讀到有接通的
    linked: BTreeSet<Point>,
    reply: Reply<Catalog>,
}

/// 使用者在 Matrix 一次改變整個輸出時，分開回報會被當成一支一支改變。
#[derive(Default)]
struct Gathering {
    /// 最後一次發現改變之後，還沒讀過的
    unread: BTreeSet<Point>,
    /// 已經讀到改變的，不必再等；音量一直在變時才不會等不完
    changed: BTreeSet<Point>,
    /// 最後一次在第幾個查詢發現改變，之後讀到的才算
    changed_in: u64,
    items: Vec<StateItem>,
}

/// 要先確認路由是否存在，才能決定能不能設定。
struct PendingSet {
    batch: u64,
    items: Vec<(String, Item, Value, bool)>,
}

impl<S: System> Engine<S> {
    pub fn new(system: S, notifier: Notifier, target: Target) -> Self {
        Self {
            system,
            notifier,
            target,
            packets: Packets::default(),
            outbox: Vec::new(),
            sequence: 0,
            link: Link::Down,
            flight: None,
            misses: 0,
            next_probe: Duration::ZERO,
            restart: None,
            recovery: Recovery::default(),
            engine: EngineInfo::default(),
            status: None,
            software: None,
            delays: BTreeMap::new(),
            asks_delays: true,
            info: None,
            form: None,
            scan: VecDeque::new(),
            scanned: Scanned::default(),
            scan_started: Duration::ZERO,
            next_scan: Duration::ZERO,
            name_cursor: 0,
            devices: Devices::default(),
            features: Features {
                meters: true,
                limited: false,
            },
            supports_ranges: true,
            version_notice: None,
            points: BTreeMap::new(),
            watched: BTreeSet::new(),
            meters: Vec::new(),
            poll: VecDeque::new(),
            next_poll: Duration::ZERO,
            levels: BTreeMap::new(),
            level_queue: VecDeque::new(),
            turn: 0,
            finder: Finder::default(),
            splits: Splits::new(),
            pending_lists: Vec::new(),
            pending_sets: Vec::new(),
            gathering: BTreeMap::new(),
            state: State::default(),
        }
    }

    // ---- SoundFader 的要求 ----

    /// `known` 裡還不知道有沒有接通的，向 Matrix 查過才回覆。
    pub fn list(&mut self, known: Vec<KnownRoute>, reply: Reply<Catalog>) {
        let sounds = self.sounds(&BTreeSet::new());
        let missing = known.iter().filter(|route| sounds.find(route).is_none());
        let ends = missing.filter_map(|route| sounds.ends(route));
        let ends = ends.filter(|(source, output)| source.is_active && output.is_active);
        let unread = ends.flat_map(|(source, output)| source.diagonals(output));
        let unread = unread.collect();
        self.pending_lists.push(PendingList {
            known,
            unread,
            linked: BTreeSet::new(),
            reply,
        });
        self.finish_lists();
    }

    /// 查完的，以及現在無法查的，都馬上回覆。
    fn finish_lists(&mut self) {
        let is_read = self.can_find();
        let ready = |list: &mut PendingList| !is_read || list.unread.is_empty();
        let lists: Vec<_> = self.pending_lists.extract_if(.., ready).collect();
        for list in lists {
            let sounds = self.sounds(&list.linked);
            let mut catalog = self
                .devices
                .catalog(&sounds, &list.known, is_read, self.features);
            catalog.searching = self.supports_ranges && self.finder.is_searching();
            (list.reply)(catalog);
        }
    }

    /// 目前的來源、輸出與接通的路由。`linked` 是剛讀到、還沒經過 [`Finder`] 確認的。
    fn sounds(&self, linked: &BTreeSet<Point>) -> Sounds {
        let confirmed = self.finder.linked(&self.devices);
        let points: BTreeSet<&Point> = confirmed.chain(linked).collect();
        Sounds::new(&self.devices.sides, &self.splits, points)
    }

    /// 連接埠以外的設定；連線前就要套用切分，已經有的推桿才對得上。
    pub fn configure(&mut self, settings: Settings) {
        self.recovery.set_enabled(settings.recovers, &self.notifier);
        if self.splits != settings.splits {
            self.splits = settings.splits;
            if self.link == Link::Up {
                self.learn();
                self.report_form();
                self.notifier.send(&Changed {});
            }
        }
    }

    /// 接法讀完的 ASIO 插槽決定怎麼切。
    fn learn(&mut self) {
        let linked = self.finder.linked(&self.devices);
        let is_settled = |side: &Side| self.finder.is_settled(side);
        split::learn(&mut self.splits, &self.devices.sides, linked, is_settled);
    }

    fn report_form(&mut self) {
        let form = page::form(self.target, &self.devices, &self.splits);
        if self.form.as_ref() != Some(&form) {
            self.notifier.send(&form);
            self.form = Some(form);
        }
    }

    /// 找到或失去路由，或是找完了。
    fn report_found(&mut self) {
        if self.finder.take_changed() {
            self.learn();
            self.report_form();
            self.notifier.send(&Changed {});
        }
    }

    /// 回傳是否需要送出電平。
    pub fn watch(&mut self, now: Duration, watch: &Watch) -> bool {
        self.watched = watch
            .items
            .iter()
            .filter_map(|id| Item::parse(id))
            .collect();
        self.report_watched(now);
        self.meters = if self.features.meters {
            watch
                .meters
                .iter()
                .filter_map(|id| Some((id.clone(), MeterSource::parse(id)?)))
                .collect()
        } else {
            Vec::new()
        };
        // 估算推桿的電平要知道路由音量
        for (_, meter) in &self.meters {
            if let MeterSource::Route(point) = meter {
                self.points.entry(point.clone()).or_default().read_now(now);
            }
        }
        self.poll.clear();
        !self.meters.is_empty()
    }

    /// 重新讀取並回報所有 `watch` 指定的項目，不論有沒有改變。
    fn report_watched(&mut self, now: Duration) {
        self.gathering.clear();
        for item in &self.watched {
            let point = item.point();
            let state = self.points.entry(point.clone()).or_default();
            match item {
                Item::Gain(_) => state.report_gain = true,
                Item::Mute(_) => state.report_mute = true,
            }
            state.read_now(now);
            let gathering = self.gathering.entry(point.output.side.clone());
            gathering.or_default().unread.insert(point.clone());
        }
    }

    /// 使用者在 Matrix 改了音量或靜音：這個輸出其他的接點可能也一起改了，讀過才知道。
    ///
    /// 可能分幾次改，所以每發現一個，其他還沒改變的都要再讀一次。
    fn gather(&mut self, now: Duration, sequence: u64, changed: &Point) {
        let side = &changed.output.side;
        let gathering = self.gathering.entry(side.clone()).or_default();
        gathering.unread.remove(changed);
        if !gathering.changed.insert(changed.clone()) {
            return;
        }
        gathering.changed_in = sequence;
        for point in self.watched.iter().map(Item::point) {
            if point.output.side == *side
                && !gathering.changed.contains(point)
                && let Some(state) = self.points.get_mut(point)
            {
                state.read_now(now);
                gathering.unread.insert(point.clone());
            }
        }
    }

    /// 這個輸出還有接點沒讀完時先留著；同一項只留最新的。設定的回答不必等。
    fn report(&mut self, side: &Side, item: StateItem) {
        if let Some(gathering) = self.gathering.get_mut(side) {
            gathering.items.retain(|other| other.id != item.id);
            if item.batch.is_none() {
                gathering.items.push(item);
                return;
            }
        }
        self.state.items.push(item);
    }

    fn finish_gathering(&mut self, now: Duration, sequence: u64, point: &Point) {
        let side = &point.output.side;
        let Some(gathering) = self.gathering.get_mut(side) else {
            return;
        };
        if sequence > gathering.changed_in {
            gathering.unread.remove(point);
        } else if gathering.unread.contains(point)
            && let Some(state) = self.points.get_mut(point)
        {
            // 和改變在同一個查詢裡讀到的，可能還沒改到
            state.read_now(now);
        }
        if gathering.unread.is_empty()
            && let Some(gathering) = self.gathering.remove(side)
        {
            self.state.items.extend(gathering.items);
        }
    }

    pub fn set(&mut self, now: Duration, Set { batch, items }: Set) {
        let mut accepted = Vec::new();
        let blocked = self.blocked_reason();
        for SetItem { id, value, create } in items {
            let reason = match (Item::parse(&id), &value) {
                (None, _) => Text::new("error.unknown"),
                _ if blocked.is_some() => blocked.clone().expect("上面確認過"),
                (Some(item), _) if !self.devices.has_point(item.point()) => {
                    Text::new("error.device")
                }
                (Some(item @ Item::Gain(_)), Value::Level(_))
                | (Some(item @ Item::Mute(_)), Value::Switch(_)) => {
                    accepted.push((id, item, value, create));
                    continue;
                }
                _ => Text::new("error.value"),
            };
            self.refuse(batch, id, reason);
        }
        for (_, item, ..) in &accepted {
            let state = self.points.entry(item.point().clone()).or_default();
            if !state.is_fresh(now) {
                state.read_now(now);
            }
        }
        if !accepted.is_empty() {
            self.pending_sets.push(PendingSet {
                batch,
                items: accepted,
            });
            self.finish_sets(now);
        }
    }

    /// 回答設定做不到，而且沒有目前的值。
    fn refuse(&mut self, batch: u64, id: String, reason: Text) {
        self.state.items.push(StateItem {
            id,
            reason: Some(reason),
            batch: Some(batch),
            ..StateItem::default()
        });
    }

    pub fn run(&mut self, now: Duration, command: &str) -> Result<()> {
        match command {
            "restart" => {
                if self.link != Link::Up {
                    return Err(self.offline_error());
                }
                self.restart_engine(now, false);
                Ok(())
            }
            "recheckLimit" => {
                // Matrix 無法查詢這個設定，只能恢復上限，下次超過 0 dB 時再判斷
                self.set_limited(false);
                Ok(())
            }
            _ => Err(RpcError::invalid_params(format!(
                "unknown command {command}"
            ))),
        }
    }

    fn restart_engine(&mut self, now: Duration, is_automatic: bool) {
        self.recovery.restarted(is_automatic);
        self.send(&[Command::RestartEngine]);
        self.restart = Some(Restart {
            since: now,
            seen_stopped: false,
        });
        self.next_scan = now;
        self.report_status(now);
    }

    // ---- 時間與封包 ----

    /// 取出要送給 Matrix 的封包。
    pub fn take_packets(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.outbox)
    }

    /// 下一次要呼叫 [`Engine::advance`] 的時間。
    pub fn next_deadline(&self) -> Duration {
        if let Some(flight) = &self.flight {
            return flight.deadline;
        }
        if self.link == Link::Down {
            return self.next_probe;
        }
        let read = self.points.values().filter_map(|state| state.read_after);
        let is_visible = !self.meters.is_empty();
        let find = self.can_find();
        let find = find.then(|| self.finder.next_deadline(is_visible));
        read.chain([self.next_scan, self.next_poll])
            .chain(find)
            .min()
            .unwrap_or(self.next_scan)
    }

    /// 開始查一次電平；上一次還沒查完時略過。
    pub fn tick_meters(&mut self, now: Duration) {
        let is_level = |query: &Query| matches!(query, Query::Levels(..));
        let is_reading = !self.level_queue.is_empty()
            || self
                .flight
                .as_ref()
                .is_some_and(|flight| flight.waiting.values().any(is_level));
        if self.link == Link::Up && !is_reading {
            self.level_queue = self.level_queries().into();
        }
        self.advance(now);
    }

    /// 處理逾時，並送出下一個查詢。
    pub fn advance(&mut self, now: Duration) {
        if self
            .flight
            .as_ref()
            .is_some_and(|flight| now >= flight.deadline)
        {
            self.time_out(now);
        }
        if self.flight.is_none()
            && let Some((queries, purpose)) = self.next_batch(now)
        {
            self.outbox.push(self.packets.queries(&queries));
            self.sequence += 1;
            self.flight = Some(Flight {
                sequence: self.sequence,
                deadline: now + REPLY_TIMEOUT,
                waiting: queries
                    .into_iter()
                    .map(|query| (query.target(), query))
                    .collect(),
                buffer: Vec::new(),
                answered: false,
                purpose,
                gains: BTreeMap::new(),
                mutes: BTreeMap::new(),
                links: BTreeMap::new(),
            });
        }
        self.flush_state();
    }

    /// 選出下一個查詢。操作在收到時就已經送出，不在這裡排隊。
    fn next_batch(&mut self, now: Duration) -> Option<Batch> {
        self.finish_lists();
        match self.link {
            Link::Down => {
                return (now >= self.next_probe).then(|| (vec![Query::Version], Purpose::Poll));
            }
            // 還不能操作，先讀完裝置
            Link::Reading => return self.next_scan_batch(now),
            Link::Up => {}
        }
        // 剛改過的項目，以及等著回覆的要求
        let urgent: Vec<Point> = self
            .points
            .iter()
            .filter(|(_, state)| state.is_due(now))
            .map(|(point, _)| point.clone())
            .take(MAX_POINTS)
            .collect();
        if !urgent.is_empty() {
            return Some((point_queries(urgent), Purpose::Poll));
        }
        if let Some(batch) = self.next_list_batch() {
            return Some(batch);
        }
        if let Some(batch) = self.next_find_batch(now) {
            return Some(batch);
        }
        // 其餘的輪流：回覆較慢時，任何一種都可能多到查不完，不能讓其他的一直輪不到
        (0..3).find_map(|_| {
            self.turn = (self.turn + 1) % 3;
            match self.turn {
                0 => {
                    let levels = self.level_queue.pop_front();
                    levels.map(|levels| (levels, Purpose::Poll))
                }
                1 => self.next_poll_batch(now),
                _ => self.next_scan_batch(now),
            }
        })
    }

    fn next_list_batch(&self) -> Option<Batch> {
        let mut bytes = 0;
        let unread = self.pending_lists.first()?.unread.iter();
        let batch = unread.take_while(|diagonal| {
            let is_first = bytes == 0;
            bytes += diagonal.reply_bytes();
            is_first || bytes <= vban::MAX_LINK_REPLY_BYTES
        });
        let queries = batch.cloned().map(Query::Links).collect();
        Some((queries, Purpose::List))
    }

    /// 引擎停止時，路由讀起來都像沒有接通。
    fn can_find(&self) -> bool {
        self.supports_ranges
            && self.link == Link::Up
            && self.engine.running
            && self.restart.is_none()
    }

    /// 尋找新的路由；其他查詢有要送的時候，只有太久沒輪到才會送。
    fn next_find_batch(&mut self, now: Duration) -> Option<Batch> {
        if !self.can_find() {
            return None;
        }
        let polled = self.polled_points();
        let is_busy = !self.level_queue.is_empty()
            || !self.poll.is_empty()
            || !self.scan.is_empty()
            || now >= self.next_scan
            || !polled.is_empty() && now >= self.next_poll;
        let situation = Situation {
            now,
            is_visible: !self.meters.is_empty(),
            is_busy,
            budget: vban::MAX_LINK_REPLY_BYTES,
        };
        let is_read = |point: &Point| polled.contains(point);
        let diagonals = self
            .finder
            .next(situation, &self.devices, Diagonal::reply_bytes, is_read);
        self.report_found();
        let queries = diagonals?.into_iter().map(Query::Links).collect();
        Some((queries, Purpose::Find))
    }

    fn next_poll_batch(&mut self, now: Duration) -> Option<Batch> {
        if self.poll.is_empty() && now >= self.next_poll {
            self.next_poll = now + POLL_INTERVAL;
            self.poll = self.polled_points().into_iter().collect();
        }
        let count = self.poll.len().min(MAX_POINTS);
        (count > 0).then(|| (point_queries(self.poll.drain(..count)), Purpose::Poll))
    }

    fn next_scan_batch(&mut self, now: Duration) -> Option<Batch> {
        if self.scan.is_empty() && now >= self.next_scan {
            self.start_scan(now);
        }
        let batch = self.scan.pop_front()?;
        Some((batch.queries, Purpose::Scan(batch.attempt)))
    }

    /// 要定時查詢的路由；沒有顯示的不查。
    fn polled_points(&self) -> BTreeSet<Point> {
        let routes = self.meters.iter().filter_map(|(_, meter)| match meter {
            MeterSource::Route(point) => Some(point),
            MeterSource::Channel(_) => None,
        });
        self.watched
            .iter()
            .map(Item::point)
            .chain(routes)
            .cloned()
            .collect()
    }

    fn level_queries(&self) -> Vec<Vec<Query>> {
        let channels: BTreeSet<&Channel> = self
            .meters
            .iter()
            .map(|(_, meter)| meter.channel())
            .filter(|channel| self.devices.has(channel))
            .collect();
        let mut queries: Vec<Query> = Vec::new();
        for channel in channels {
            match queries.last_mut() {
                Some(Query::Levels(side, _, last))
                    if *side == channel.side && *last + 1 == channel.number =>
                {
                    *last = channel.number;
                }
                _ => queries.push(Query::Levels(
                    channel.side.clone(),
                    channel.number,
                    channel.number,
                )),
            }
        }
        batches(queries)
    }

    pub fn receive(&mut self, now: Duration, packet: &[u8]) {
        let (Some(text), Some(mut flight)) = (vban::reply_text(packet), self.flight.take()) else {
            return;
        };
        flight.buffer.extend_from_slice(text);
        while let Some((target, value)) = vban::take_statement(&mut flight.buffer) {
            // 不認得的是上一次逾時後才到的回覆
            if let Some(query) = flight.waiting.remove(&target) {
                flight.answered = true;
                self.answer(now, &mut flight, query, value);
            }
        }
        if flight.waiting.is_empty() {
            self.misses = 0;
            self.finish_links(now, &flight);
            self.complete(now, matches!(flight.purpose, Purpose::Scan(_)));
        } else {
            self.flight = Some(flight);
        }
        self.advance(now);
    }

    fn answer(&mut self, now: Duration, flight: &mut Flight, query: Query, value: String) {
        match query {
            Query::Version => self.connect(now, &value),
            Query::Engine => {
                self.engine = vban::parse_engine(&value);
                if !self.engine.running
                    && let Some(restart) = &mut self.restart
                {
                    restart.seen_stopped = true;
                }
            }
            Query::Info(slot) => {
                self.scanned.info.insert(slot, vban::parse_info(&value));
            }
            Query::Running(slot) => {
                self.scanned.running.insert(slot, value != "0");
            }
            Query::Device(slot) => {
                let name = vban::unquote(&value);
                let name = (!vban::is_error(name)).then(|| name.to_owned());
                self.scanned.devices.insert(slot, name);
            }
            Query::Delay(side) => {
                match vban::parse_delay(&value) {
                    Some(delay) => self.delays.insert(side, delay),
                    None => self.delays.remove(&side),
                };
            }
            Query::Name(channel) => {
                let name = vban::unquote(&value);
                let name = if vban::is_error(name) { "" } else { name };
                self.scanned.names.insert(channel, name.to_owned());
            }
            Query::Levels(side, first, _) => {
                for (number, level) in (first..).zip(vban::parse_levels(&value)) {
                    self.levels.insert(side.channel(number), level);
                }
            }
            Query::Gain(point) => {
                if let Some(muted) = flight.mutes.remove(&point) {
                    self.read(now, flight.sequence, point, &value, &muted);
                } else {
                    flight.gains.insert(point, value);
                }
            }
            Query::Links(diagonal) => {
                let links = diagonal.parse_links(&value);
                flight.links.extend(links.into_iter().flatten());
            }
            Query::Mute(point) => {
                if let Some(gain) = flight.gains.remove(&point) {
                    self.read(now, flight.sequence, point, &gain, &value);
                } else {
                    flight.mutes.insert(point, value);
                }
            }
        }
    }

    /// 處理讀到的對角線；沒有收到的之後再查。
    fn finish_links(&mut self, now: Duration, flight: &Flight) {
        match flight.purpose {
            Purpose::Poll | Purpose::Scan(_) => return,
            // 查詢送出後引擎才停止時，當成沒有收到
            Purpose::Find if !self.can_find() => {
                self.finder.finish(now, &self.devices, &BTreeMap::new());
            }
            Purpose::Find => self.finder.finish(now, &self.devices, &flight.links),
            Purpose::List => {
                for list in &mut self.pending_lists {
                    let is_read = |point| flight.links.contains_key(&point);
                    list.unread
                        .retain(|diagonal| !diagonal.points().all(is_read));
                }
                for (point, linked) in &flight.links {
                    let Some(linked) = *linked else { continue };
                    if linked {
                        for list in &mut self.pending_lists {
                            list.linked.insert(point.clone());
                        }
                    }
                    if self.can_find() {
                        self.finder.observe(now, &self.devices, point, linked);
                    }
                }
            }
        }
        self.report_found();
    }

    /// 一個查詢完整收到，或已經放棄沒收到的部分。
    fn complete(&mut self, now: Duration, was_scan: bool) {
        if was_scan && self.scan.is_empty() {
            self.finish_scan(now);
        }
        if self.link == Link::Up && self.level_queue.is_empty() {
            self.send_meters();
        }
    }

    fn time_out(&mut self, now: Duration) {
        let Some(flight) = self.flight.take() else {
            return;
        };
        if flight.answered {
            // 只遺失一部分，代表 Matrix 還在
            self.misses = 0;
        } else {
            self.misses += 1;
            if self.misses >= MAX_MISSES {
                self.go_down(now);
                self.next_probe = now + RECONNECT_INTERVAL;
                return;
            }
        }
        self.finish_links(now, &flight);
        if let Purpose::Scan(attempt) = flight.purpose {
            // 沒有任何回應時由離線判斷處理，不算這個查詢的次數
            let attempt = attempt + u32::from(flight.answered);
            if attempt < SCAN_ATTEMPTS {
                self.scan.push_front(ScanBatch {
                    queries: flight.waiting.into_values().collect(),
                    attempt,
                });
                return;
            }
            let is_delay = |query: &Query| matches!(query, Query::Delay(_));
            if flight.waiting.values().any(is_delay) {
                self.asks_delays = false;
            }
            self.complete(now, true);
        }
    }

    // ---- 連線 ----

    fn connect(&mut self, now: Duration, version: &str) {
        self.link = Link::Reading;
        self.misses = 0;
        self.software = vban::software_name(version);
        self.asks_delays = true;
        let version = vban::parse_version(version);
        // 看不懂版本時當成新版本；真的不支援時電平會是空的
        self.features.meters = version.is_none_or(vban::supports_levels);
        self.set_limited(false);
        self.supports_ranges = version.is_none_or(vban::supports_ranges);
        self.report_version(version);
        self.scan.clear();
        self.scanned = Scanned::default();
        self.start_scan(now);
    }

    fn report_version(&mut self, version: Option<&str>) {
        let notice = if !self.supports_ranges {
            Some((TOO_OLD, Level::Warning))
        } else if !self.features.meters {
            Some((OLD_VERSION, Level::Info))
        } else {
            None
        };
        let id = notice.map(|(id, _)| id);
        if let Some(shown) = self.version_notice.filter(|shown| Some(*shown) != id) {
            self.notifier.send(&Withdraw { id: shown.into() });
        }
        self.version_notice = id;
        if let Some((id, level)) = notice {
            let text = |part| Text::new(format!("notice.{id}.{part}"));
            self.notifier.send(&Notice {
                id: id.into(),
                level,
                title: text("title"),
                body: Some(text("body").arg("version", version.unwrap_or_default())),
                ..Notice::default()
            });
        }
    }

    /// 改連到另一個連接埠：先當成離線，再馬上重新連線。
    pub fn reconnect(&mut self, now: Duration) {
        self.flight = None;
        self.misses = 0;
        self.restart = None;
        self.go_down(now);
        // 可能是另一個 Matrix，原本找到的路由不能留著
        self.finder = Finder::default();
        self.next_probe = now;
    }

    fn go_down(&mut self, now: Duration) {
        self.link = Link::Down;
        self.scan.clear();
        self.poll.clear();
        self.level_queue.clear();
        self.recovery.pause();
        // 還沒確認的操作全部放棄，恢復後不補送
        for state in self.points.values_mut() {
            *state = PointState::default();
        }
        self.pending_sets.clear();
        self.gathering.clear();
        self.finder.disconnect();
        self.finish_lists();
        self.report_status(now);
    }

    fn offline_reason(&self) -> Text {
        Text::new(if self.system.is_matrix_running() {
            "offline.noReply"
        } else {
            "offline.notRunning"
        })
    }

    fn offline_error(&self) -> RpcError {
        RpcError::failed("offline", Text::new("error.offline"))
    }

    /// 現在不能寫入的原因。
    fn blocked_reason(&self) -> Option<Text> {
        if self.link != Link::Up {
            Some(Text::new("error.offline"))
        } else if self.restart.is_some() {
            Some(Text::new("error.restarting"))
        } else {
            None
        }
    }

    fn report_status(&mut self, now: Duration) {
        if let Some(restart) = &self.restart {
            let elapsed = now - restart.since;
            let finished = self.link == Link::Up
                && self.engine.running
                && (restart.seen_stopped || elapsed >= RESTART_MIN);
            if finished || elapsed >= RESTART_MAX {
                self.restart = None;
            }
        }
        let status = if self.restart.is_some() {
            Status {
                connection: Connection::Restarting,
                ..Status::default()
            }
        } else if self.link != Link::Up {
            Status {
                connection: Connection::Offline,
                reason: Some(self.offline_reason()),
            }
        } else {
            Status {
                connection: if self.engine.running {
                    Connection::Connected
                } else {
                    Connection::Restarting
                },
                reason: (!self.engine.running).then(|| Text::new("offline.engineStopped")),
            }
        };
        if self.status.as_ref() != Some(&status) {
            self.notifier.send(&status);
            self.status = Some(status);
        }
        let is_live = self
            .status
            .as_ref()
            .is_some_and(|status| status.connection == Connection::Connected);
        let info = page::info(
            self.software.as_deref(),
            is_live.then_some(&self.engine),
            &self.devices,
            &self.delays,
        );
        if self.info.as_ref() != Some(&info) {
            self.notifier.send(&info);
            self.info = Some(info);
        }
    }

    // ---- 裝置 ----

    fn start_scan(&mut self, now: Duration) {
        self.scan_started = now;
        self.next_scan = now
            + if self.restart.is_some() {
                RECONNECT_INTERVAL
            } else {
                SCAN_INTERVAL
            };
        let slots: Vec<String> = slot_names().collect();
        let queries = [Query::Engine]
            .into_iter()
            .chain(slots.clone().into_iter().map(Query::Info))
            .chain(
                slots
                    .into_iter()
                    .filter(|slot| slot.contains("ASIO") || slot.contains("WIN"))
                    .flat_map(|slot| [Query::Running(slot.clone()), Query::Device(slot)]),
            );
        self.queue_scan(batches(queries));
        // 名稱很多而且很少改變，平常每次只更新一批
        let names = batches(self.devices.channels().map(Query::Name));
        if self.link == Link::Up && !names.is_empty() {
            let cursor = self.name_cursor % names.len();
            self.name_cursor = cursor + 1;
            self.queue_scan([names[cursor].clone()]);
        }
        if self.link == Link::Up && self.asks_delays {
            // 和其他查詢分開，沒有回覆時才不會影響它們
            let outputs = self.devices.sides.iter().map(|active| &active.side);
            let outputs = outputs.filter(|side| !side.is_input).cloned();
            self.queue_scan(batches(outputs.map(Query::Delay)));
        }
    }

    fn queue_scan(&mut self, batches: impl IntoIterator<Item = Vec<Query>>) {
        self.scan
            .extend(batches.into_iter().map(|queries| ScanBatch {
                queries,
                attempt: 0,
            }));
    }

    fn finish_scan(&mut self, now: Duration) {
        let mut changed = false;
        let mut running = BTreeMap::new();
        if !self.scanned.info.is_empty() {
            let sides = self.scanned_sides();
            if sides != self.devices.sides {
                self.devices.sides = sides;
                changed = true;
                // 剛連上，或裝置變了：先讀完所有名稱，清單才會一次到位
                let names = batches(self.devices.channels().map(Query::Name));
                if !names.is_empty() {
                    self.queue_scan(names);
                }
            }
            self.scanned.info.clear();
            running = std::mem::take(&mut self.scanned.running);
            self.scanned.devices.clear();
            if self.engine.running && self.restart.is_none() {
                self.finder.scanned(self.scan_started, &self.devices);
            }
        }
        for (channel, name) in std::mem::take(&mut self.scanned.names) {
            changed |= if name.is_empty() {
                self.devices.names.remove(&channel).is_some()
            } else {
                self.devices.names.insert(channel, name.clone()).as_ref() != Some(&name)
            };
        }
        if self.link == Link::Reading {
            if !self.scan.is_empty() {
                return;
            }
            self.link = Link::Up;
            changed = true;
            // 以 Matrix 目前的值為新起點，全部重新讀取並回報
            self.report_watched(now);
        }
        self.report_status(now);
        self.report_form();
        if changed {
            self.notifier.send(&Changed {});
        }
        self.report_found();
        if !running.is_empty() {
            self.recover(now, &running);
        }
    }

    /// `running` 是這一次收到的裝置執行狀態。
    fn recover(&mut self, now: Duration, running: &BTreeMap<String, bool>) {
        // 引擎停止或正在重啟時，所有裝置都沒有執行
        if self.restart.is_some() || !self.engine.running {
            self.recovery.pause();
            return;
        }
        let is_due = self
            .recovery
            .check(now, &self.devices, running, &self.system, &self.notifier);
        if is_due {
            self.restart_engine(now, true);
        }
    }

    fn scanned_sides(&self) -> Vec<ActiveSide> {
        slot_names()
            .flat_map(|slot| {
                // 沒收到回覆時沿用原本的狀態
                let (name, only) = match slot.split_once('.') {
                    Some((name, direction)) => (name.to_owned(), Some(direction == "IN")),
                    None => (slot.clone(), None),
                };
                let info = self.scanned.info.get(&slot).copied();
                [true, false]
                    .into_iter()
                    .filter(move |is_input| only.is_none_or(|only| only == *is_input))
                    .filter_map(|is_input| {
                        let side = Side::new(&name, is_input);
                        let current = self.devices.find(&side);
                        let channels = match info {
                            Some(Some((_, outputs))) if !is_input => outputs,
                            Some(Some((inputs, _))) => inputs,
                            Some(None) => 0,
                            None => current?.channels,
                        };
                        let device = match self.scanned.devices.get(&slot) {
                            Some(device) => device.clone(),
                            None => current.and_then(|current| current.device.clone()),
                        };
                        // 引擎停止時所有裝置都沒有執行，不代表裝置不在
                        let running = match self.scanned.running.get(&slot) {
                            Some(running) if self.engine.running => *running,
                            _ => current.is_none_or(|current| current.running),
                        };
                        (channels > 0).then_some(ActiveSide {
                            side,
                            channels,
                            running,
                            device,
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    // ---- 讀回與寫入 ----

    fn read(&mut self, now: Duration, sequence: u64, point: Point, gain: &str, muted: &str) {
        let reading = if vban::is_error(gain) || vban::is_error(muted) {
            None
        } else {
            vban::parse_gain(gain).map(|gain| Reading {
                gain,
                muted: muted != "0",
            })
        };
        let state = self.points.entry(point.clone()).or_default();
        // 查詢送出後又寫入過，這是舊的值
        if state.written > sequence {
            return;
        }
        let previous = state.reading;
        state.reading = reading;
        state.read_at = Some(now);
        state.read_after = None;

        let is_gone = reading.is_none();
        let mut commands = Vec::new();
        let mut gain_reason = None;
        let mut mute_reason = None;
        let mut limited = false;
        if let Some(creating) = &state.creating {
            let confirmed = reading.is_some_and(|reading| reading.exists() && reading.muted);
            if confirmed {
                let creating = state.creating.take().expect("上面確認過");
                let deadline = now + SETTLE_TIME;
                if let Some(gain) = creating.gain {
                    commands.push(Command::Gain(point.clone(), gain));
                    state.gain_target = Some((gain, deadline));
                }
                if let Some(muted) = creating.mute {
                    commands.push(Command::Mute(point.clone(), muted));
                    state.mute_target = Some((muted, deadline));
                }
                state.read_now(now);
            } else if now < creating.deadline {
                state.read_after = Some(now + RETRY_INTERVAL);
            } else {
                // 沒有確認靜音就不能設定音量，否則可能突然出聲
                state.creating = None;
                gain_reason = Some(Text::new("error.create"));
                mute_reason.clone_from(&gain_reason);
            }
        } else {
            let mut retry = false;
            if let Some((target, deadline)) = state.gain_target {
                let gain = reading.map(|reading| reading.gain);
                let matches = gain.is_some_and(|gain| (gain - target).abs() < 0.05);
                if !matches && now < deadline {
                    retry = true;
                } else {
                    state.gain_target = None;
                    if !matches {
                        limited = target > 0.0 && gain.is_some_and(|gain| gain.abs() < 0.05);
                        gain_reason = Some(Text::new(if limited {
                            "notice.limited.title"
                        } else {
                            "error.notApplied"
                        }));
                    }
                }
            }
            if let Some((target, deadline)) = state.mute_target {
                let matches = reading.is_some_and(|reading| reading.muted == target);
                if !matches && now < deadline {
                    retry = true;
                } else {
                    state.mute_target = None;
                    mute_reason = (!matches).then(|| Text::new("error.notApplied"));
                }
            }
            if retry {
                state.read_after = Some(now + RETRY_INTERVAL);
            }
        }

        // 還沒確認前不回報，SoundFader 的推桿才不會來回跳。
        // 裝置離線時也會讀到沒有接通與沒有靜音，那不是使用者改的值
        let mut reports = Vec::new();
        let mut lost = Vec::new();
        let mut is_changed_outside = false;
        if state.creating.is_none()
            && let Some(reading) = reading.filter(|reading| reading.exists())
        {
            let gain = Item::Gain(point.clone());
            if state.gain_target.is_none()
                && (state.report_gain
                    || state.gain_batch.is_some()
                    || self.watched.contains(&gain)
                        && previous.map(|previous| previous.gain) != Some(reading.gain))
            {
                is_changed_outside = state.gain_batch.is_none()
                    && previous.is_some_and(|previous| previous.gain != reading.gain);
                state.report_gain = false;
                reports.push(StateItem {
                    id: format!("g:{point}"),
                    value: Some(Value::Level(Db(reading.gain))),
                    reason: gain_reason,
                    batch: state.gain_batch.take(),
                    ..StateItem::default()
                });
            }
            let mute = Item::Mute(point.clone());
            if state.mute_target.is_none()
                && (state.report_mute
                    || state.mute_batch.is_some()
                    || self.watched.contains(&mute)
                        && previous.map(|previous| previous.muted) != Some(reading.muted))
            {
                is_changed_outside |= state.mute_batch.is_none()
                    && previous.is_some_and(|previous| previous.muted != reading.muted);
                state.report_mute = false;
                reports.push(StateItem {
                    id: format!("m:{point}"),
                    value: Some(Value::Switch(reading.muted)),
                    reason: mute_reason,
                    batch: state.mute_batch.take(),
                    ..StateItem::default()
                });
            }
        } else if state.creating.is_none() {
            // 裝置或路由不見了，或沒有建立成功：仍要回答，SoundFader 才不必等到逾時
            let missing = Text::new(if is_gone {
                "error.device"
            } else {
                "error.missing"
            });
            let is_create = |reason: &Text| reason.key == "error.create";
            let reason = gain_reason.filter(is_create).unwrap_or(missing);
            if state.gain_target.is_none()
                && let Some(batch) = state.gain_batch.take()
            {
                lost.push((batch, format!("g:{point}"), reason.clone()));
            }
            if state.mute_target.is_none()
                && let Some(batch) = state.mute_batch.take()
            {
                lost.push((batch, format!("m:{point}"), reason));
            }
        }
        if is_changed_outside {
            self.gather(now, sequence, &point);
        }
        for item in reports {
            self.report(&point.output.side, item);
        }
        self.finish_gathering(now, sequence, &point);
        for (batch, id, reason) in lost {
            self.refuse(batch, id, reason);
        }
        if !commands.is_empty() {
            self.write(&point, &commands);
        }
        if limited {
            self.set_limited(true);
        }
        // 使用者在 Matrix 建立或移除了路由
        if let Some(reading) = reading.filter(|_| self.can_find()) {
            self.finder
                .observe(now, &self.devices, &point, reading.exists());
            self.report_found();
        }
        self.finish_sets(now);
    }

    /// 已經知道路由是否存在的設定，馬上送出。
    fn finish_sets(&mut self, now: Duration) {
        while let Some(set) = self.pending_sets.first() {
            let ready = set.items.iter().all(|(_, item, ..)| {
                self.points
                    .get(item.point())
                    .is_some_and(|state| state.is_fresh(now))
            });
            if !ready {
                return;
            }
            let PendingSet { batch, items } = self.pending_sets.remove(0);
            let mut commands: Vec<Command> = Vec::new();
            let mut touched = BTreeSet::new();
            for (id, item, value, create) in items {
                let point = item.point().clone();
                let state = self.points.entry(point.clone()).or_default();
                if !state.exists() && state.creating.is_none() {
                    if !create {
                        self.refuse(batch, id, Text::new("error.missing"));
                        continue;
                    }
                    // 先以最小音量建立並靜音，讀回確認後才設定音量
                    commands.push(Command::Gain(point.clone(), SILENT_GAIN));
                    commands.push(Command::Mute(point.clone(), true));
                    state.creating = Some(Creating {
                        gain: None,
                        mute: None,
                        deadline: now + CREATE_TIMEOUT,
                    });
                }
                let deadline = now + SETTLE_TIME;
                match (&item, value) {
                    (Item::Gain(_), Value::Level(Db(gain))) => {
                        let gain = self.features.clamp(gain);
                        state.gain_batch = Some(batch);
                        if let Some(creating) = &mut state.creating {
                            creating.gain = Some(gain);
                        } else {
                            state.gain_target = Some((gain, deadline));
                            commands.push(Command::Gain(point.clone(), gain));
                        }
                    }
                    (Item::Mute(_), Value::Switch(muted)) => {
                        state.mute_batch = Some(batch);
                        if let Some(creating) = &mut state.creating {
                            creating.mute = Some(muted);
                        } else {
                            state.mute_target = Some((muted, deadline));
                            commands.push(Command::Mute(point.clone(), muted));
                        }
                    }
                    _ => unreachable!("set 已經確認過類型"),
                }
                state.read_now(now);
                touched.insert(point);
            }
            self.sequence += 1;
            for point in &touched {
                if let Some(state) = self.points.get_mut(point) {
                    state.written = self.sequence;
                }
            }
            self.send(&commands);
        }
    }

    fn write(&mut self, point: &Point, commands: &[Command]) {
        self.sequence += 1;
        if let Some(state) = self.points.get_mut(point) {
            state.written = self.sequence;
        }
        self.send(commands);
    }

    fn send(&mut self, commands: &[Command]) {
        self.outbox.extend(self.packets.commands(commands));
    }

    fn set_limited(&mut self, limited: bool) {
        if self.features.limited == limited {
            return;
        }
        self.features.limited = limited;
        if limited {
            self.notifier.send(&Notice {
                id: LIMITED.into(),
                level: Level::Warning,
                title: Text::new("notice.limited.title"),
                body: Some(Text::new("notice.limited.body")),
                buttons: vec![NoticeButton {
                    label: Text::new("command.recheckLimit"),
                    action: NoticeAction::Command {
                        id: "recheckLimit".into(),
                    },
                    primary: true,
                }],
                ..Notice::default()
            });
        } else {
            self.notifier.send(&Withdraw { id: LIMITED.into() });
        }
        // 上限寫在推桿裡
        self.notifier.send(&Changed {});
    }

    // ---- 電平 ----

    fn send_meters(&mut self) {
        if self.levels.is_empty() || self.meters.is_empty() {
            return;
        }
        let items = self
            .meters
            .iter()
            .map(|(id, meter)| {
                // Matrix 以 −100 dBFS 表示沒有聲音；超過 0 的照實送出，才看得出過載
                let level = self
                    .levels
                    .get(meter.channel())
                    .copied()
                    .flatten()
                    .filter(|level| *level > -100.0);
                let gain = match meter {
                    MeterSource::Channel(_) => Some(0.0),
                    MeterSource::Route(point) => self
                        .points
                        .get(point)
                        .and_then(|state| state.reading)
                        .filter(|reading| !reading.muted)
                        .map(|reading| reading.gain),
                };
                let value = match (level, gain) {
                    (Some(level), Some(gain)) => Db(level + gain),
                    _ => Db::SILENCE,
                };
                MeterItem {
                    id: id.clone(),
                    value,
                }
            })
            .collect();
        self.levels.clear();
        self.notifier.send(&Meter { items });
    }

    fn flush_state(&mut self) {
        if self.state != State::default() {
            self.notifier.send(&std::mem::take(&mut self.state));
        }
    }
}

fn point_queries(points: impl IntoIterator<Item = Point>) -> Vec<Query> {
    points
        .into_iter()
        .flat_map(|point| [Query::Gain(point.clone()), Query::Mute(point)])
        .collect()
}
