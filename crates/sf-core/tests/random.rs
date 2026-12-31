//! 隨機組合：獨奏、按鈕、拖曳、離線與軟體端的改動任意交錯。
//!
//! 失敗時會印出種子，用同一個種子就能重現。
#![allow(non_snake_case)]

mod support;

use std::collections::BTreeMap;

use sf_core::{FaderPatch, Function, Id, Lamp, Owner, PluginEvent, Target, Until};
use sf_protocol::{Connection, Db, Value};
use support::*;

/// 平常只跑一部分，才不會拖慢檢查；修改規則後可以暫時調大
const SEEDS: u64 = 60;

/// 固定的亂數，不需要額外套件，每次結果都相同 (xorshift64*)。
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % limit
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }

    fn chance(&mut self) -> bool {
        self.below(2) == 0
    }

    /// −70 到 +30，刻意超出範圍。
    fn level(&mut self) -> f64 {
        self.below(1_001) as f64 / 10.0 - 70.0
    }
}

struct Scene {
    desk: Desk,
    strips: Vec<Id>,
    faders: Vec<Id>,
    pads: Vec<Id>,
}

fn scene(random: &mut Random) -> Scene {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    desk.connect(APPS);
    desk.leave("game");
    desk.play_on("game", "speakers");
    let mut faders: Vec<Id> = [
        ("mic", "main"),
        ("music", "main"),
        ("web", "main"),
        ("mic", "phones"),
    ]
    .iter()
    .map(|(source, group)| desk.add(source, group))
    .collect();
    faders.extend(["browser", "game@speakers"].map(|id| desk.listed(id)));
    let mut strips = faders.clone();
    strips.extend([
        desk.master(MIXER, "main"),
        desk.master(MIXER, "phones"),
        desk.master(APPS, "speakers"),
    ]);
    let kinds: [&[Until]; 5] = [
        &[Until::Press],
        &[Until::Press],
        &[Until::Press, Until::Press],
        &[Until::Release],
        &[Until::Release, Until::Press],
    ];
    let pads = kinds
        .map(|kinds| {
            loop {
                let mut steps: Vec<Function> = kinds
                    .iter()
                    .map(|until| {
                        let items = (0..=random.below(3))
                            .map(|_| {
                                let target = faders_of(random, &strips);
                                match random.below(4) {
                                    0 => mute_item(target, true),
                                    1 => mute_item(target, false),
                                    2 => level_item(target, random.level()),
                                    _ => adjust_item(target, random.level() / 2.0),
                                }
                            })
                            .collect();
                        Function::set(*until, items)
                    })
                    .collect();
                let pad = desk.function(if steps.len() == 1 {
                    steps.remove(0)
                } else {
                    Function::sequence(steps)
                });
                // 沒有開啟就符合的按鈕，按下是反轉靜音而不是疊加，不屬於恢復原狀的範圍。
                // 遊戲不在或換到別的裝置時，有些對象不算，也可能符合
                let mut is_on = desk.core.pad(&pad).unwrap().lamp == Lamp::On;
                desk.leave("game@speakers");
                is_on |= desk.core.pad(&pad).unwrap().lamp == Lamp::On;
                desk.play_on("game", "headset");
                is_on |= desk.core.pad(&pad).unwrap().lamp == Lamp::On;
                desk.leave("game@headset");
                desk.play_on("game", "speakers");
                if !is_on {
                    break pad;
                }
                desk.core.remove_pad(&pad).unwrap();
            }
        })
        .to_vec();
    Scene {
        desk,
        strips,
        faders,
        pads,
    }
}

fn faders_of(random: &mut Random, strips: &[Id]) -> Target {
    match random.below(8) {
        0 => return kind(APPS, "game"),
        1 => return kind(MIXER, "mic"),
        2 => return Target::masters(),
        _ => {}
    }
    let first = random.pick(strips);
    let second = random.pick(strips);
    if first == second {
        faders(&[first])
    } else {
        faders(&[first, second])
    }
}

/// 遊戲在喇叭或耳機開始或停止播放。
fn move_game(desk: &mut Desk, random: &mut Random) {
    let device = *random.pick(&["speakers", "headset"]);
    let id = format!("game@{device}");
    let faders = &desk.software[APPS].catalog.faders;
    if faders.iter().any(|fader| fader.id == id) {
        desk.leave(&id);
    } else {
        desk.play_on("game", device);
    }
}

/// 遊戲在兩個裝置都播放，才能比對兩邊的值。
fn play_everywhere(desk: &mut Desk) {
    for device in ["speakers", "headset"] {
        let id = format!("game@{device}");
        let faders = &desk.software[APPS].catalog.faders;
        if !faders.iter().any(|fader| fader.id == id) {
            desk.play_on("game", device);
        }
    }
}

/// 使用者在外部軟體裡接了新的路由，之後列出來。
fn connect_route(scene: &mut Scene) {
    let software = scene.desk.software.get_mut(MIXER).unwrap();
    if software.values.contains_key("chat>main.mute") {
        return;
    }
    for (kind, value) in [("left", db(-7.0)), ("right", db(-7.0)), ("mute", on(false))] {
        software.values.insert(format!("chat>main.{kind}"), value);
    }
    let chat = scene.desk.find("chat", "main");
    scene.strips.push(chat.clone());
    scene.faders.push(chat);
}

/// 已經有的路由多接通一個接孔，獨奏與按鈕開啟期間也會發生。
fn connect_jack(desk: &mut Desk) {
    let software = desk.software.get_mut(MIXER).unwrap();
    for (id, value) in [
        ("music>main.third", db(-2.0)),
        ("music>main.third.mute", on(false)),
    ] {
        software.values.entry(id.to_owned()).or_insert(value);
    }
    desk.relist(MIXER);
}

/// 之後才出現的項目原本的值。
fn with_later(mut original: BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    for kind in ["left", "right"] {
        original.insert(format!("{MIXER}/chat>main.{kind}"), db(-7.0));
    }
    original.insert(format!("{MIXER}/chat>main.mute"), on(false));
    original.insert(format!("{MIXER}/music>main.third"), db(-2.0));
    original.insert(format!("{MIXER}/music>main.third.mute"), on(false));
    original.insert(format!("{APPS}/game@headset.volume"), db(-5.0));
    original.insert(format!("{APPS}/game@headset.mute"), on(false));
    original
}

fn values(desk: &Desk) -> BTreeMap<String, Value> {
    desk.software
        .iter()
        .flat_map(|(plugin, software)| {
            software
                .values
                .iter()
                .map(move |(id, value)| (format!("{plugin}/{id}"), value.clone()))
        })
        .collect()
}

fn assert_same(desk: &Desk, expected: &BTreeMap<String, Value>, seed: u64) {
    for (id, value) in values(desk) {
        let same = match (&value, &expected[&id]) {
            (Value::Level(a), Value::Level(b)) => a == b || (a.0 - b.0).abs() < 0.051,
            (a, b) => a == b,
        };
        assert!(
            same,
            "種子 {seed}：{id} 是 {value:?}，應該是 {:?}",
            expected[&id]
        );
    }
}

fn assert_limit(desk: &Desk, seed: u64) {
    for software in desk.software.values() {
        for item in &software.sent {
            if let Value::Level(db) = item.value {
                assert!(db.0 <= 12.0, "種子 {seed}：{} 送出 {db}", item.id);
            }
        }
    }
}

fn solo(desk: &mut Desk, fader: &str, value: bool) {
    // 程式不在那個裝置時會拒絕，屬於正常情況
    let _ = desk.core.set_solo(fader, value);
    desk.run();
}

fn press(desk: &mut Desk, pad: &str) {
    // 對象全部離線時會拒絕，屬於正常情況
    let _ = desk.core.press_pad(ME, pad, &[], desk.now);
    desk.run();
}

/// 關閉所有按鈕與獨奏。被其他按鈕蓋住的按鈕是暗的，要由後開啟的先關。
fn release_all(scene: &mut Scene) {
    let Scene {
        desk, faders, pads, ..
    } = scene;
    for fader in faders.iter() {
        solo(desk, fader, false);
    }
    desk.core.release_actor(ME.actor, desk.now);
    desk.run();
    while let Some(last) = desk
        .session
        .engaged
        .last()
        .map(|engaged| match &engaged.owner {
            Owner::Pad(id) => id.clone(),
            other => panic!("{other:?}"),
        })
    {
        let count = desk.session.engaged.len();
        press(desk, &last);
        if desk.session.engaged.len() >= count {
            // 效果和原本的值相反又被蓋掉時，按下會重新開啟；再按一次就會關閉
            press(desk, &last);
        }
        desk.release(&last);
        assert!(desk.session.engaged.len() < count, "按鈕 {last} 關不掉");
    }
    assert!(
        pads.iter()
            .all(|pad| desk.core.layout().pads.contains_key(pad))
    );
}

#[test]
fn 獨奏與按鈕任意交錯_全部解除後恢復原狀() {
    for seed in 1..=SEEDS {
        let mut random = Random(seed);
        let mut scene = scene(&mut random);
        let original = with_later(values(&scene.desk));
        scene.desk.forget_sent();
        for _ in 0..40 {
            let desk = &mut scene.desk;
            match random.below(7) {
                0 | 1 => press(desk, random.pick(&scene.pads)),
                2 => desk.release(random.pick(&scene.pads)),
                3 => solo(desk, random.pick(&scene.faders), random.chance()),
                4 => move_game(desk, &mut random),
                5 => connect_jack(desk),
                _ => connect_route(&mut scene),
            }
        }
        play_everywhere(&mut scene.desk);
        assert_limit(&scene.desk, seed);
        release_all(&mut scene);
        assert_same(&scene.desk, &original, seed);
        assert_eq!(scene.desk.session.restore, [], "種子 {seed}");
    }
}

#[test]
fn 獨奏與按鈕交錯時異常結束_重新開啟並關閉按鈕後恢復原狀() {
    for seed in 1..=SEEDS {
        let mut random = Random(seed);
        let mut scene = scene(&mut random);
        let original = with_later(values(&scene.desk));
        for step in 0..30 {
            let desk = &mut scene.desk;
            // 最後幾步的指令還沒送到軟體就結束
            if step == 27 {
                desk.pause(MIXER);
            }
            match random.below(5) {
                0 | 1 => press(desk, random.pick(&scene.pads)),
                2 => desk.release(random.pick(&scene.pads)),
                3 => solo(desk, random.pick(&scene.faders), random.chance()),
                _ => move_game(desk, &mut random),
            }
        }
        scene.desk = scene.desk.reopen();
        scene.desk.software.get_mut(MIXER).unwrap().paused = false;
        scene.desk.connect(MIXER);
        scene.desk.connect(APPS);
        play_everywhere(&mut scene.desk);
        release_all(&mut scene);
        assert_same(&scene.desk, &original, seed);
    }
}

#[test]
fn 存檔時快時慢又異常結束_重新開啟並關閉按鈕後恢復原狀() {
    for seed in 1..=SEEDS {
        let mut random = Random(seed);
        let mut scene = scene(&mut random);
        let original = values(&scene.desk);
        for _ in 0..random.below(40) {
            let desk = &mut scene.desk;
            match random.below(10) {
                0..=2 => press(desk, random.pick(&scene.pads)),
                3 => desk.release(random.pick(&scene.pads)),
                4 | 5 => desk.solo(random.pick(&scene.faders), random.chance()),
                6 => desk.is_disk_paused = true,
                7 if random.chance() => desk.resume_disk(),
                7 => desk.save_one(),
                // 軟體也可能回覆得很慢
                8 => desk.pause(MIXER),
                _ => desk.resume(MIXER),
            }
        }
        // 還沒寫好的紀錄不見了，只剩已經存好的
        scene.desk = scene.desk.reopen();
        scene.desk.software.get_mut(MIXER).unwrap().paused = false;
        scene.desk.connect(MIXER);
        scene.desk.connect(APPS);
        release_all(&mut scene);
        assert_same(&scene.desk, &original, seed);
    }
}

#[test]
fn 任何操作交錯_送出的音量不超過12dB且畫面和軟體一致() {
    for seed in 1..=SEEDS {
        let mut random = Random(seed);
        let mut scene = scene(&mut random);
        for _ in 0..60 {
            let desk = &mut scene.desk;
            let strip = random.pick(&scene.strips).clone();
            match random.below(18) {
                0..=2 => press(desk, random.pick(&scene.pads)),
                3 => desk.release(random.pick(&scene.pads)),
                4 => {
                    let _ = desk
                        .core
                        .set_solo(random.pick(&scene.faders), random.chance());
                }
                5 | 6 => {
                    let _ = desk.core.set_volume(ME, &strip, Db(random.level()));
                }
                7 => {
                    let _ = desk.core.set_mute(ME, &strip, random.chance());
                }
                8 => {
                    let id =
                        *random.pick(&["mic>main.left", "music>main.right", "mic>phones.left"]);
                    let level = random.level().min(12.0);
                    desk.change(MIXER, id, db(level));
                }
                9 => {
                    let id = *random.pick(&["mic>main.mute", "web>main.mute"]);
                    desk.change(MIXER, id, on(random.chance()));
                }
                10 => {
                    let plugin = *random.pick(&[MIXER, APPS]);
                    desk.status(plugin, Connection::Offline);
                    desk.status(plugin, Connection::Connected);
                }
                11 => move_game(desk, &mut random),
                12 => connect_route(&mut scene),
                13 => connect_jack(desk),
                14 => {
                    let ids = ["mic>main.mute", "music>main.mute", "web>main.mute"];
                    desk.change_all(MIXER, &ids, on(random.chance()));
                }
                15 => {
                    let ids = ["music>main.left", "music>main.right"];
                    desk.change_all(MIXER, &ids, db(random.level().min(12.0)));
                }
                16 => {
                    let ids = ["music>main.left", "music>main.right", "web>main.left"];
                    desk.change_all(MIXER, &ids, db(random.level().min(12.0)));
                }
                _ => desk.wait(random.below(1_000) as u64),
            }
            scene.desk.run();
        }
        play_everywhere(&mut scene.desk);
        let desk = &mut scene.desk;
        assert_limit(desk, seed);
        desk.wait(10_000);
        desk.run();
        for fader in &scene.faders {
            let state = desk.core.strip(fader);
            let layout = &desk.core.layout().faders[fader];
            let values = &desk.software[&layout.plugin].values;
            let muted = layout.last.mutes.iter().all(|id| values[id] == on(true));
            let master = layout.plugin == APPS && *desk.value(APPS, "speakers.mute") == on(true);
            assert_eq!(state.silent, muted || master, "種子 {seed}：{fader}");
            if layout.plugin == MIXER {
                // 總靜音或總推桿在最底時，不能還有聲音
                let total = desk
                    .core
                    .strip(&desk.core.layout().master_of(&layout.group).unwrap().clone());
                let silence = |id: &String| values[id] == db(f64::NEG_INFINITY);
                assert!(total.mute == Some(false) || muted, "種子 {seed}：{fader}");
                let lowest = total.db == Some(Db::SILENCE);
                let levels = layout.last.volumes.iter().map(|id| match values[id] {
                    Value::Level(db) => db.0,
                    _ => panic!("{id} 不是音量"),
                });
                let actual = levels.fold(f64::NEG_INFINITY, f64::max);
                let sum = (total.db.unwrap().0 + state.db.unwrap().0).min(12.0);
                assert!(
                    lowest || sum == actual || (sum - actual).abs() < 0.11,
                    "種子 {seed}：{fader} 顯示 {sum}，軟體 {actual}"
                );
                assert!(
                    !lowest || layout.last.volumes.iter().all(silence),
                    "種子 {seed}：{fader}"
                );
            }
        }
        assert_eq!(desk.core.next_deadline(), None, "種子 {seed}");
    }
}

/// 每個音量項目的最大音量。
fn limits_of(desk: &Desk) -> BTreeMap<String, f64> {
    let faders = desk.core.layout().faders.values();
    let items = faders.flat_map(|fader| {
        let ids = fader.last.volumes.iter();
        ids.map(|id| (id.clone(), fader.limit().0))
    });
    items.collect()
}

/// 隨機做一件事；傳回是不是改變最大音量。`outside` 是在軟體裡設過，或調低上限時已經有的音量。
fn act_with_limits(
    random: &mut Random,
    scene: &mut Scene,
    outside: &mut BTreeMap<String, Vec<f64>>,
) -> bool {
    let desk = &mut scene.desk;
    let strip = random.pick(&scene.strips).clone();
    match random.below(12) {
        0..=2 => press(desk, random.pick(&scene.pads)),
        3 => desk.release(random.pick(&scene.pads)),
        4 => solo(desk, random.pick(&scene.faders), random.chance()),
        5 | 6 => {
            let _ = desk.core.set_volume(ME, &strip, Db(random.level()));
        }
        7 | 8 => {
            let ids: &[&str] = match random.below(3) {
                0 => &["mic>main.left"],
                1 => &["music>main.left", "music>main.right"],
                _ => &["music>main.left", "music>main.right", "web>main.left"],
            };
            let level = random.level().min(24.0);
            for id in ids {
                outside.entry((*id).to_owned()).or_default().push(level);
            }
            desk.change_all(MIXER, ids, db(level));
        }
        9 => {
            desk.status(MIXER, Connection::Offline);
            desk.status(MIXER, Connection::Connected);
        }
        _ => {
            // 調低後目前的音量不變，之後也可以恢復成它
            for software in desk.software.values() {
                for (id, value) in &software.values {
                    if let Value::Level(db) = value {
                        outside.entry(id.clone()).or_default().push(db.0);
                    }
                }
            }
            // 按鈕開啟期間調低時，結束後恢復的是按下前的音量
            for fader in desk.core.layout().faders.values() {
                for id in &fader.last.volumes {
                    let offset = fader.level.offsets.get(id).map_or(0.0, |db| db.0);
                    let own = fader.level.db.map(|db| db.0 + offset);
                    outside.entry(id.clone()).or_default().extend(own);
                }
            }
            let max = random.chance().then(|| random.level().max(-60.0));
            let patch = FaderPatch {
                max_db: Some(max),
                ..FaderPatch::default()
            };
            desk.core.update_fader(ME, &strip, patch).unwrap();
            return true;
        }
    }
    false
}

#[test]
fn 任意改變最大音量_送出的不超過當時的上限_除非是恢復原本的音量() {
    for seed in 1..=SEEDS {
        let mut random = Random(seed);
        let mut scene = scene(&mut random);
        let mut outside = BTreeMap::new();
        for _ in 0..60 {
            scene.desk.forget_sent();
            let is_limiting = act_with_limits(&mut random, &mut scene, &mut outside);
            let desk = &mut scene.desk;
            desk.run();
            let limits = limits_of(desk);
            for item in desk.software.values().flat_map(|software| &software.sent) {
                assert!(!is_limiting, "種子 {seed}：改變最大音量時送出 {item:?}");
                let Value::Level(db) = item.value else {
                    continue;
                };
                let original = outside.get(&item.id).into_iter().flatten();
                let is_original = original.into_iter().any(|it| (it - db.0).abs() < 0.051);
                let limit = limits.get(&item.id).copied().unwrap_or(12.0);
                assert!(
                    db.0 <= limit + 1e-6 || is_original,
                    "種子 {seed}：{} 送出 {db}，最大音量是 {limit}",
                    item.id
                );
            }
        }
        // 使用者調整後一定在上限內
        for fader in &scene.faders {
            let desk = &mut scene.desk;
            if desk.core.set_volume(ME, fader, Db(100.0)).is_ok() {
                desk.run();
                let state = desk.core.strip(fader);
                let max = state.range.unwrap().max.0;
                assert!(state.db.unwrap().0 <= max, "種子 {seed}");
            }
        }
    }
}

/// 每支推桿顯示的音量與靜音。
fn shown(scene: &Scene) -> Vec<(Option<f64>, Option<bool>)> {
    let strips = scene.strips.iter().map(|id| scene.desk.core.strip(id));
    let round = |db: Db| (db.0 * 10.0).round() / 10.0;
    strips
        .map(|state| (state.db.map(round), state.mute))
        .collect()
}

/// 不低於 −30。總推桿在最底時，推桿怎麼調都不必送出，不算沒送到。
fn audible(random: &mut Random) -> Db {
    Db(random.below(300) as f64 / -10.0)
}

/// 每支推桿都有不同的音量，而且沒有靜音。
fn audible_scene(random: &mut Random) -> Scene {
    let mut scene = scene(random);
    for strip in &scene.strips {
        let desk = &mut scene.desk;
        desk.core.set_volume(ME, strip, audible(random)).unwrap();
        desk.core.set_mute(ME, strip, false).unwrap();
        desk.run();
    }
    scene
}

fn adjust_randomly(random: &mut Random, scene: &mut Scene) {
    let Scene {
        desk,
        strips,
        faders,
        pads,
    } = scene;
    for _ in 0..8 {
        let strip = random.pick(strips);
        match random.below(6) {
            0 | 1 => drop(desk.core.set_volume(ME, strip, audible(random)).unwrap()),
            2 => desk.core.set_mute(ME, strip, random.chance()).unwrap(),
            3 => press(desk, random.pick(pads)),
            4 => desk.release(random.pick(pads)),
            _ => desk.solo(random.pick(faders), random.chance()),
        }
        desk.run();
    }
}

#[test]
fn 沒有回覆期間任意調整後斷線_恢復後和調整前相同且不送出設定() {
    for seed in 1..=SEEDS {
        let mut random = Random(seed);
        let mut scene = audible_scene(&mut random);
        let before = shown(&scene);
        for plugin in [MIXER, APPS] {
            scene.desk.pause(plugin);
        }
        adjust_randomly(&mut random, &mut scene);
        scene.desk.forget_sent();
        for plugin in [MIXER, APPS] {
            scene.desk.event(plugin, PluginEvent::Restarting);
            scene.desk.software.get_mut(plugin).unwrap().paused = false;
            scene.desk.connect(plugin);
        }
        assert_eq!(shown(&scene), before, "種子 {seed}");
        for plugin in [MIXER, APPS] {
            assert_eq!(scene.desk.sent(plugin), [], "種子 {seed}");
        }
    }
}

#[test]
fn 軟體拒絕期間任意調整_顯示和調整前相同() {
    for seed in 1..=SEEDS {
        let mut random = Random(seed);
        let mut scene = audible_scene(&mut random);
        let before = shown(&scene);
        for software in scene.desk.software.values_mut() {
            software.refused = software.values.keys().cloned().collect();
        }
        adjust_randomly(&mut random, &mut scene);
        assert_eq!(shown(&scene), before, "種子 {seed}");
    }
}
