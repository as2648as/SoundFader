//! 用虛擬時間執行尋找的排程，檢查查詢的頻率與找到的路由。
#![allow(non_snake_case)]

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use sf_plugin_matrix::devices::{ActiveSide, Devices};
use sf_plugin_matrix::find::{Finder, Situation};
use sf_plugin_matrix::split::{Splits, auto, learn};
use sf_plugin_matrix::vban::{Diagonal, MAX_LINK_REPLY_BYTES, Point, Side};

const REPLY: Duration = Duration::from_millis(14);
const TIMEOUT: Duration = Duration::from_millis(200);
const SCAN: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(200);

const LEFT: &str = "VAIO1.IN/1>ASIO32.OUT/1";
const RIGHT: &str = "VAIO1.IN/2>ASIO32.OUT/2";
/// 排在每一輪的最後
const LAST_LEFT: &str = "VBAN1.IN/7>WIN2.OUT/1";
const LAST_RIGHT: &str = "VBAN1.IN/8>WIN2.OUT/2";
/// 常用的四格之內
const COMMON_LEFT: &str = "VBAN1.IN/1>WIN2.OUT/1";
const COMMON_RIGHT: &str = "VBAN1.IN/2>WIN2.OUT/2";

/// 和常見的大型配置相同：34 個輸入聲道、46 個輸出聲道，共 1,564 個點。
const LARGE: [(&str, u16); 13] = [
    ("ASIO64A.IN", 2),
    ("VAIO1.IN", 8),
    ("VAIO2.IN", 8),
    ("VAIO3.IN", 8),
    ("VBAN1.IN", 8),
    ("ASIO32.OUT", 2),
    ("ASIO64A.OUT", 2),
    ("VAIO1.OUT", 8),
    ("VAIO2.OUT", 8),
    ("VAIO3.OUT", 8),
    ("VBAN1.OUT", 8),
    ("WIN1.OUT", 8),
    ("WIN2.OUT", 2),
];
const SMALL: [(&str, u16); 2] = [("VAIO1.IN", 2), ("ASIO32.OUT", 2)];

fn point(id: &str) -> Point {
    Point::parse(id).unwrap()
}

/// Matrix 的狀態、尋找的排程與虛擬時間。
struct World {
    finder: Finder,
    now: Duration,
    next_scan: Duration,
    next_poll: Duration,
    /// 上一次掃描看到的裝置
    devices: Devices,
    slots: Vec<(Side, u16)>,
    stopped: BTreeSet<Side>,
    links: BTreeSet<Point>,
    /// 已經有推桿而且正在定時讀取的點
    read: BTreeSet<Point>,
    is_visible: bool,
    is_busy: bool,
    /// 一次最多查多少；1 是一次只查一條對角線
    budget: usize,
    /// 接下來幾個回覆遺失
    lost: usize,
    asked: Vec<(Duration, Vec<Point>)>,
    splits: Splits,
    /// 通知改變時接通的點，和上一次相同的不記
    lists: Vec<Vec<String>>,
}

impl World {
    fn new(slots: &[(&str, u16)]) -> Self {
        Self {
            finder: Finder::default(),
            now: Duration::ZERO,
            next_scan: Duration::ZERO,
            next_poll: Duration::ZERO,
            devices: Devices::default(),
            slots: slots
                .iter()
                .map(|(side, channels)| (Side::parse(side).unwrap(), *channels))
                .collect(),
            stopped: BTreeSet::new(),
            links: BTreeSet::new(),
            read: BTreeSet::new(),
            is_visible: true,
            is_busy: false,
            budget: MAX_LINK_REPLY_BYTES,
            lost: 0,
            asked: Vec::new(),
            splits: Splits::new(),
            lists: Vec::new(),
        }
    }

    fn link(&mut self, ids: &[&str]) {
        self.links.extend(ids.iter().map(|id| point(id)));
    }

    fn unlink(&mut self, id: &str) {
        self.links.remove(&point(id));
    }

    fn stop(&mut self, side: &str) {
        self.stopped.insert(Side::parse(side).unwrap());
    }

    fn start(&mut self, side: &str) {
        self.stopped.remove(&Side::parse(side).unwrap());
    }

    fn run(&mut self, seconds: f64) {
        let end = self.now + Duration::from_secs_f64(seconds);
        while self.now < end {
            self.step();
        }
    }

    /// 執行到第一輪查完。
    fn finish_first_round(&mut self) {
        while self.finder.is_searching() {
            self.step();
            assert!(self.now < Duration::from_secs(60), "一直沒有查完");
        }
    }

    fn step(&mut self) {
        if self.now >= self.next_scan {
            self.next_scan = self.now + SCAN;
            let sides = self.slots.iter().map(|(side, channels)| ActiveSide {
                side: side.clone(),
                channels: *channels,
                running: !self.stopped.contains(side),
                device: None,
            });
            self.devices.sides = sides.collect();
            self.finder.scanned(self.now, &self.devices);
        }
        if self.now >= self.next_poll {
            self.next_poll = self.now + POLL;
            for point in &self.read {
                let linked = self.reads_linked(point);
                self.finder.observe(self.now, &self.devices, point, linked);
            }
        }
        let situation = Situation {
            now: self.now,
            is_visible: self.is_visible,
            is_busy: self.is_busy,
            budget: self.budget,
        };
        let read = &self.read;
        let is_read = |point: &Point| read.contains(point);
        let cost = Diagonal::reply_bytes;
        if let Some(asked) = self.finder.next(situation, &self.devices, cost, is_read) {
            let points: Vec<Point> = asked.iter().flat_map(Diagonal::points).collect();
            self.asked.push((self.now, points.clone()));
            let mut answers = BTreeMap::new();
            if self.lost > 0 {
                self.lost -= 1;
                self.now += TIMEOUT;
            } else {
                self.now += REPLY;
                answers.extend(points.into_iter().map(|point| {
                    let linked = self.reads_linked(&point);
                    (point, Some(linked))
                }));
            }
            self.finder.finish(self.now, &self.devices, &answers);
        } else {
            self.now += Duration::from_millis(1);
        }
        if self.finder.take_changed() {
            learn(
                &mut self.splits,
                &self.devices.sides,
                self.finder.linked(&self.devices),
                |side| self.finder.is_settled(side),
            );
            let list = self.list();
            if self.lists.last() != Some(&list) {
                self.lists.push(list);
            }
        }
    }

    /// 停止的裝置和沒有接通的回覆相同。
    fn reads_linked(&self, point: &Point) -> bool {
        let is_running = |side| !self.stopped.contains(side);
        is_running(&point.input.side)
            && is_running(&point.output.side)
            && self.links.contains(point)
    }

    fn list(&self) -> Vec<String> {
        let points = self.finder.linked(&self.devices);
        points.map(Point::to_string).collect()
    }

    /// 自動判斷的切分；還沒判斷時是 `None`。
    fn auto(&self, id: &str) -> Option<String> {
        let active = self.devices.find(&Side::parse(id).unwrap())?;
        auto(active, &self.splits).map(|spans| spans.to_string())
    }

    /// 任何一秒內最多送出幾個。
    fn most_per_second(&self) -> usize {
        let times = || self.asked.iter().map(|(at, _)| *at);
        times()
            .map(|start| {
                let end = start + Duration::from_secs(1);
                times().filter(|at| (start..end).contains(at)).count()
            })
            .max()
            .unwrap_or(0)
    }

    /// 剛查過之後才接通，要等最久的情況。
    fn longest_wait(&mut self, left: &str, right: &str) -> f64 {
        let count = self.asked.len();
        let wanted = point(right);
        while !self.asked[count..]
            .iter()
            .any(|(_, points)| points.contains(&wanted))
        {
            self.step();
        }
        self.link(&[left, right]);
        self.seconds_until_listed(&[left, right])
    }

    /// 花了幾秒才列出 `points`；不可以先出現其中一部分。
    fn seconds_until_listed(&mut self, points: &[&str]) -> f64 {
        let started = self.now;
        loop {
            let list = self.list();
            let count = points
                .iter()
                .filter(|id| list.iter().any(|listed| listed == *id));
            match count.count() {
                0 => self.step(),
                count => {
                    assert_eq!(count, points.len());
                    break;
                }
            }
            assert!(
                self.now - started < Duration::from_secs(600),
                "一直沒有找到"
            );
        }
        (self.now - started).as_secs_f64()
    }
}

/// 每個點都會查到，一對聲道同時接通時，一起出現。
#[test]
fn 剛連上_一秒內查完1564個點() {
    let mut world = World::new(&LARGE);
    world.link(&[LEFT, RIGHT, LAST_LEFT, LAST_RIGHT]);
    world.finish_first_round();
    assert!(world.now < Duration::from_secs(1), "{:?}", world.now);
    let asked: BTreeSet<&Point> = world.asked.iter().flat_map(|(_, points)| points).collect();
    assert_eq!(asked.len(), 1564);
    assert_eq!(world.list(), [LEFT, RIGHT, LAST_LEFT, LAST_RIGHT]);
}

#[test]
fn 視窗顯示時接通新路由_每秒最多查5次_常用的4秒內_其他的10秒內列出() {
    let mut world = World::new(&LARGE);
    world.finish_first_round();
    world.asked.clear();
    let common = world.longest_wait(COMMON_LEFT, COMMON_RIGHT);
    let other = world.longest_wait(LAST_LEFT, LAST_RIGHT);
    assert!((1.0..4.0).contains(&common), "{common}");
    assert!((5.0..10.0).contains(&other), "{other}");
    assert_eq!(world.most_per_second(), 5);
}

#[test]
fn 視窗隱藏_每秒最多查1次_50秒內列出_重新顯示後恢復() {
    let mut world = World::new(&LARGE);
    world.finish_first_round();
    world.is_visible = false;
    world.run(1.0);
    world.asked.clear();
    let other = world.longest_wait(LAST_LEFT, LAST_RIGHT);
    assert!((25.0..50.0).contains(&other), "{other}");
    assert_eq!(world.most_per_second(), 1);

    world.asked.clear();
    world.is_visible = true;
    world.run(1.0);
    assert_eq!(world.asked.len(), 5);
}

#[test]
fn 其他查詢一直排滿_仍每3秒查4次_25秒內列出() {
    let mut world = World::new(&LARGE);
    world.finish_first_round();
    world.is_busy = true;
    world.run(1.0);
    world.asked.clear();
    world.run(30.0);
    assert_eq!(world.asked.len(), 40);
    let other = world.longest_wait(LAST_LEFT, LAST_RIGHT);
    assert!(other < 25.0, "{other}");
}

#[test]
fn 右聲道晚一點才接通_左右一起出現() {
    let mut world = World::new(&SMALL);
    world.finish_first_round();
    world.lists.clear();
    world.link(&[LEFT]);
    world.run(1.0);
    world.link(&[RIGHT]);
    world.run(10.0);
    assert_eq!(world.lists, [[LEFT, RIGHT]]);
}

#[test]
fn 只接通左聲道_確認後列出一個聲道() {
    let mut world = World::new(&SMALL);
    world.finish_first_round();
    world.link(&[LEFT]);
    assert!(world.seconds_until_listed(&[LEFT]) < 5.0);
}

/// 麥克風是第一個聲道接到左右兩邊，第二個聲道沒有接；有時第二個聲道也接到右邊。
#[test]
fn 單聲道接到左右兩邊_不論有沒有另接右聲道_全部的點一起出現() {
    let mono = ["ASIO64A.IN/1>ASIO32.OUT/1", "ASIO64A.IN/1>ASIO32.OUT/2"];
    let mixed = [mono[0], mono[1], "ASIO64A.IN/2>ASIO32.OUT/2"];
    for routes in [&mono[..], &mixed[..]] {
        for channels in [1, 2] {
            if channels == 1 && routes.len() == 3 {
                continue;
            }
            for budget in [1, MAX_LINK_REPLY_BYTES] {
                let mut world = World::new(&[("ASIO64A.IN", channels), ("ASIO32.OUT", 2)]);
                world.budget = budget;
                world.finish_first_round();
                world.lists.clear();
                world.link(routes);
                world.run(10.0);
                assert_eq!(world.lists, [routes]);
            }
        }
    }
}

/// 掃描發現停止之前，讀到的都是沒有接通。
#[test]
fn 裝置停止又恢復_原本的路由一直都在() {
    let mut world = World::new(&SMALL);
    world.link(&[LEFT, RIGHT]);
    world.finish_first_round();
    world.lists.clear();
    for stopped in [0.5, 1.5, 7.0] {
        world.stop("ASIO32.OUT");
        world.run(stopped);
        world.start("ASIO32.OUT");
        world.run(5.3);
    }
    assert_eq!(world.list(), [LEFT, RIGHT]);
    assert!(world.lists.iter().all(|list| *list == [LEFT, RIGHT]));
}

#[test]
fn 裝置停止時接通的路由_恢復後才查詢並列出() {
    let mut world = World::new(&LARGE);
    world.stop("WIN2.OUT");
    world.link(&[LAST_LEFT, LAST_RIGHT]);
    world.finish_first_round();
    world.run(30.0);
    let is_stopped = |point: &Point| point.output.side == Side::parse("WIN2.OUT").unwrap();
    assert!(
        !world
            .asked
            .iter()
            .flat_map(|(_, points)| points)
            .any(is_stopped)
    );
    assert_eq!(world.list(), Vec::<String>::new());

    world.start("WIN2.OUT");
    while !world.finder.is_searching() {
        world.step();
    }
    // 剛恢復的裝置先查，不必等一輪
    let seconds = world.seconds_until_listed(&[LAST_LEFT, LAST_RIGHT]);
    assert!(seconds < 2.0, "{seconds}");
}

#[test]
fn 在Matrix中斷左聲道_確認後只剩右聲道() {
    let mut world = World::new(&SMALL);
    world.link(&[LEFT, RIGHT]);
    world.finish_first_round();
    world.lists.clear();
    world.unlink(LEFT);
    world.run(6.0);
    assert_eq!(world.lists, [[RIGHT]]);
}

#[test]
fn 回覆遺失_重查後才算查完() {
    let mut world = World::new(&SMALL);
    world.link(&[LEFT, RIGHT]);
    world.lost = 2;
    world.finish_first_round();
    assert_eq!(world.list(), [LEFT, RIGHT]);
}

#[test]
fn 正在定時讀取的點_不再查詢_由讀取的結果更新() {
    let mut world = World::new(&SMALL);
    world.link(&[LEFT, RIGHT]);
    world.finish_first_round();
    world.read = [point(LEFT), point(RIGHT)].into();
    world.asked.clear();
    world.run(5.0);
    let asked: BTreeSet<String> = world
        .asked
        .iter()
        .flat_map(|(_, points)| points.iter().map(Point::to_string))
        .collect();
    let crossed = ["VAIO1.IN/1>ASIO32.OUT/2", "VAIO1.IN/2>ASIO32.OUT/1"];
    assert_eq!(asked, crossed.map(str::to_owned).into());

    world.unlink(LEFT);
    world.unlink(RIGHT);
    world.run(5.0);
    assert_eq!(world.list(), Vec::<String>::new());
}

#[test]
fn 斷線後重新連上_先留著原本的路由_查完後更新() {
    let mut world = World::new(&SMALL);
    world.link(&[LEFT, RIGHT]);
    world.finish_first_round();
    world.finder.disconnect();
    assert_eq!(world.list(), [LEFT, RIGHT]);
    world.links.clear();
    world.next_scan = world.now;
    world.finish_first_round();
    assert_eq!(world.list(), Vec::<String>::new());
}

/// 同一台虛擬 ASIO，四個來源各接到三個輸出，麥克風是單聲道。
fn studio() -> Vec<String> {
    let mut routes = Vec::new();
    for to in [1, 3, 5] {
        for jack in [0, 1] {
            routes.push(format!("VASIO8.IN/1>VASIO8.OUT/{}", to + jack));
            for from in [3, 5, 7] {
                let (from, to) = (from + jack, to + jack);
                routes.push(format!("VASIO8.IN/{from}>VASIO8.OUT/{to}"));
            }
        }
    }
    routes
}

const STUDIO_SOURCES: &str = "1,3-4,5-6,7-8";
const STUDIO_OUTPUTS: &str = "1-2,3-4,5-6";

/// 整組預設花 4 秒套用，尋找會讀到只套用了一部分的接法；其他查詢排滿時要讀更久。
#[test]
fn 套用整組預設的過程中_接法全部讀完才判斷切分() {
    for is_busy in [false, true] {
        let mut world = World::new(&LARGE);
        world.slots.extend(
            [("VASIO8.IN", 8), ("VASIO8.OUT", 8)]
                .map(|(id, channels)| (Side::parse(id).unwrap(), channels)),
        );
        world.finish_first_round();
        world.is_busy = is_busy;
        assert_eq!(world.auto("VASIO8.IN").unwrap(), "");
        for route in studio() {
            world.link(&[&route]);
            world.run(4.0 / 24.0);
        }
        let applied = world.now;
        while world.auto("VASIO8.OUT").unwrap() == "" || world.auto("VASIO8.IN").unwrap() == "" {
            world.step();
        }
        let seconds = (world.now - applied).as_secs_f64();
        // 這裡有 2,268 個點，比 1,564 個時久
        assert!(seconds < 30.0, "{seconds}");
        assert_eq!(world.auto("VASIO8.IN").unwrap(), STUDIO_SOURCES);
        assert_eq!(world.auto("VASIO8.OUT").unwrap(), STUDIO_OUTPUTS);
    }
}

#[test]
fn 移除整組預設的過程中與之後_切分不變() {
    let mut world = World::new(&[("VASIO8.IN", 8), ("VASIO8.OUT", 8)]);
    let studio = studio();
    world.link(&studio.iter().map(String::as_str).collect::<Vec<_>>());
    world.finish_first_round();
    for route in &studio {
        world.unlink(route);
        world.run(0.2);
        assert_eq!(world.auto("VASIO8.IN").unwrap(), STUDIO_SOURCES);
        assert_eq!(world.auto("VASIO8.OUT").unwrap(), STUDIO_OUTPUTS);
    }
    world.run(20.0);
    assert_eq!(world.list(), Vec::<String>::new());
    assert_eq!(world.auto("VASIO8.IN").unwrap(), STUDIO_SOURCES);
}

#[test]
fn 第一輪還沒查完_不判斷切分() {
    let mut world = World::new(&LARGE);
    world.link(&["ASIO64A.IN/1>ASIO32.OUT/1", "ASIO64A.IN/1>ASIO32.OUT/2"]);
    world.lost = 1;
    while world.finder.is_searching() {
        assert_eq!(world.auto("ASIO64A.IN"), None);
        world.step();
    }
    assert_eq!(world.auto("ASIO64A.IN").unwrap(), "1");
    assert_eq!(world.auto("ASIO32.OUT").unwrap(), "1-2");
}

#[test]
fn 其他查詢排滿時接通單聲道麥克風_25秒內判斷完() {
    let mut world = World::new(&LARGE);
    world.finish_first_round();
    world.is_busy = true;
    world.link(&["ASIO64A.IN/1>ASIO32.OUT/1", "ASIO64A.IN/1>ASIO32.OUT/2"]);
    let linked = world.now;
    while world.auto("ASIO64A.IN").unwrap() == "" || world.auto("ASIO32.OUT").unwrap() == "" {
        world.step();
    }
    let seconds = (world.now - linked).as_secs_f64();
    assert!(seconds < 25.0, "{seconds}");
    assert_eq!(world.auto("ASIO64A.IN").unwrap(), "1");
    assert_eq!(world.auto("ASIO32.OUT").unwrap(), "1-2");
}

/// 輸出收合或視窗隱藏時沒有人要電平，未接通的點也不會再定時讀取。
#[test]
fn 移除整組預設後再套用_沒有人在看時也會找回來_切分不變() {
    let mut world = World::new(&LARGE);
    let mono = ["ASIO64A.IN/1>ASIO32.OUT/1", "ASIO64A.IN/1>ASIO32.OUT/2"];
    let routes = [mono[0], mono[1], LEFT, RIGHT, LAST_LEFT, LAST_RIGHT];
    world.link(&routes);
    world.finish_first_round();
    let before = world.list();
    world.read = routes.map(point).into();
    world.is_visible = false;
    for id in routes {
        world.unlink(id);
    }
    world.run(10.0);
    assert_eq!(world.list(), Vec::<String>::new());

    world.read.clear();
    world.run(60.0);
    world.link(&routes);
    let seconds = world.seconds_until_listed(&[LAST_LEFT, LAST_RIGHT]);
    assert!(seconds < 110.0, "{seconds}");
    world.run(110.0 - seconds);
    assert_eq!(world.list(), before);
    assert_eq!(world.auto("ASIO64A.IN").unwrap(), "1");
    assert_eq!(world.auto("ASIO32.OUT").unwrap(), "1-2");
}

/// 裝置狀態每 2 秒才查一次，停止不到 1 秒時完全不會發現，但會讀到沒有接通。
#[test]
fn 裝置停止不到一秒_正在讀取的與沒有讀取的路由都不會不見() {
    for is_read in [true, false] {
        let mut world = World::new(&SMALL);
        world.link(&[LEFT, RIGHT]);
        world.finish_first_round();
        world.lists.clear();
        if is_read {
            world.read = [point(LEFT), point(RIGHT)].into();
        }
        for _ in 0..20 {
            world.stop("ASIO32.OUT");
            world.run(0.7);
            world.start("ASIO32.OUT");
            world.run(3.0);
            assert_eq!(world.list(), [LEFT, RIGHT]);
        }
        assert!(world.lists.iter().all(|list| *list == [LEFT, RIGHT]));
    }
}
