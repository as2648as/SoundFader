//! 隨機組合：獨奏、按鈕、拖曳、離線與軟體端的改動任意交錯。
//!
//! 失敗時會印出種子，用同一個種子就能重現。
#![allow(non_snake_case)]

mod support;

use std::collections::BTreeMap;

use sf_core::{Action, Id, Lamp, Mode, PluginEvent, Switching};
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
    let mut faders: Vec<Id> = [
        ("mic", "main"),
        ("music", "main"),
        ("web", "main"),
        ("mic", "phones"),
    ]
    .iter()
    .map(|(source, group)| desk.add(source, group))
    .collect();
    faders.extend(["browser", "game"].map(|id| desk.listed(id)));
    let mut strips = faders.clone();
    strips.extend([
        desk.group(MIXER, "main"),
        desk.group(MIXER, "phones"),
        desk.group(APPS, "speakers"),
    ]);
    let pads = [
        Mode::Toggle,
        Mode::Toggle,
        Mode::Toggle,
        Mode::Hold,
        Mode::Hold,
    ]
    .map(|mode| {
        loop {
            let actions = (0..=random.below(3))
                .map(|_| {
                    let target = faders_of(random, &strips);
                    match random.below(4) {
                        0 => Action::Mute {
                            target,
                            value: Switching::On,
                        },
                        1 => Action::Mute {
                            target,
                            value: Switching::Off,
                        },
                        2 => Action::Volume {
                            target,
                            db: Db(random.level()),
                        },
                        _ => Action::Adjust {
                            target,
                            by: random.level() / 2.0,
                        },
                    }
                })
                .collect();
            let pad = desk.pad(mode, actions);
            // 一開始就符合的按鈕，按下是反轉靜音而不是疊加，不屬於恢復原狀的範圍
            if desk.core.pad(&pad).unwrap().lamp != Lamp::On {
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

fn faders_of(random: &mut Random, strips: &[Id]) -> sf_core::Target {
    let first = random.pick(strips);
    let second = random.pick(strips);
    if first == second {
        faders(&[first])
    } else {
        faders(&[first, second])
    }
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

fn press(desk: &mut Desk, pad: &str) {
    // 對象全部離線時會拒絕，屬於正常情況
    let _ = desk.core.press_pad(ME, pad, desk.now);
    desk.run();
}

/// 關閉所有按鈕與獨奏。被其他按鈕蓋住的按鈕是暗的，要由後開啟的先關。
fn release_all(scene: &mut Scene) {
    let Scene {
        desk, faders, pads, ..
    } = scene;
    for fader in faders.iter() {
        desk.solo(fader, false);
    }
    desk.core.release_actor(ME.actor, desk.now);
    desk.run();
    while let Some(last) = desk
        .session
        .engaged
        .last()
        .map(|engaged| engaged.pad.clone())
    {
        let count = desk.session.engaged.len();
        press(desk, &last);
        if desk.session.engaged.len() >= count {
            // 效果和原本的值相反又被蓋掉時，按下會重新開啟；再按一次就會關閉
            press(desk, &last);
        }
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
        let original = values(&scene.desk);
        scene.desk.forget_sent();
        for _ in 0..40 {
            let desk = &mut scene.desk;
            match random.below(4) {
                0 | 1 => press(desk, random.pick(&scene.pads)),
                2 => desk.release(random.pick(&scene.pads)),
                _ => desk.solo(random.pick(&scene.faders), random.chance()),
            }
        }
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
        let original = values(&scene.desk);
        for step in 0..30 {
            let desk = &mut scene.desk;
            // 最後幾步的指令還沒送到軟體就結束
            if step == 27 {
                desk.pause(MIXER);
            }
            match random.below(4) {
                0 | 1 => press(desk, random.pick(&scene.pads)),
                2 => desk.release(random.pick(&scene.pads)),
                _ => desk.solo(random.pick(&scene.faders), random.chance()),
            }
        }
        scene.desk = scene.desk.reopen();
        scene.desk.software.get_mut(MIXER).unwrap().paused = false;
        scene.desk.connect(MIXER);
        scene.desk.connect(APPS);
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
            match random.below(12) {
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
                _ => desk.wait(random.below(1_000) as u64),
            }
            scene.desk.run();
        }
        let desk = &mut scene.desk;
        assert_limit(desk, seed);
        desk.wait(10_000);
        desk.run();
        for fader in &scene.faders {
            let state = desk.core.strip(fader);
            let muted = desk.core.layout().faders[fader]
                .origin
                .parts()
                .flat_map(|part| &part.mutes)
                .all(|id| {
                    let plugin = &desk.core.layout().faders[fader].plugin;
                    desk.software[plugin].values[id] == on(true)
                });
            let master = desk.core.layout().faders[fader].plugin == APPS
                && *desk.value(APPS, "speakers.mute") == on(true);
            assert_eq!(state.silent, muted || master, "種子 {seed}：{fader}");
        }
        assert_eq!(desk.core.next_deadline(), None, "種子 {seed}");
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
