//! 核心、Matrix 插件與假的 Matrix 接在一起：在 Matrix 改變後，SoundFader 顯示的要和它相同。
//!
//! 螢幕上有五支推桿，共 9 個接點。輸出在總覽收合，所以沒有人訂閱電平。
#![allow(non_snake_case)]

use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value as Json;
use sf_core::{By, Core, Effect, Id, Layout, PluginEvent, Session};
use sf_matrix_sim::Matrix;
use sf_plugin_matrix::Target;
use sf_plugin_matrix::engine::Engine;
use sf_plugin_matrix::system::System;
use sf_protocol::Db;
use sf_protocol::plugin::Notifier;

const PLUGIN: &str = "soundfader.matrix";
const SCREEN: &str = "WIN1.OUT";
/// 總輸出沒有來源。
const TOTAL: &str = "";
const MIC: &str = "ASIO64A.IN";
/// 錄音介面的第二個接孔，沒有接東西。
const SPARE: &str = "ASIO64A.IN/2";
const MUSIC: &str = "VAIO1.IN";
const WEB: &str = "VAIO2.IN";
const CHAT: &str = "VAIO3.IN";
const FADERS: [&str; 5] = [MIC, MUSIC, WEB, CHAT, SPARE];
const ME: By = By {
    actor: 1,
    local: true,
    can_hold: true,
};
const NO_ROUTE: f64 = f64::NEG_INFINITY;

/// 推桿在 Matrix 的接點：來源、來源聲道、輸出聲道。
const POINTS: [(&str, &str, u8, u8); 9] = [
    (MIC, "ASIO64A.IN", 1, 1),
    (MIC, "ASIO64A.IN", 1, 2),
    (SPARE, "ASIO64A.IN", 2, 2),
    (MUSIC, "VAIO1.IN", 1, 1),
    (MUSIC, "VAIO1.IN", 2, 2),
    (WEB, "VAIO2.IN", 1, 1),
    (WEB, "VAIO2.IN", 2, 2),
    (CHAT, "VAIO3.IN", 1, 1),
    (CHAT, "VAIO3.IN", 2, 2),
];

/// 螢幕上這個來源的推桿。
fn find(layout: &Layout, source: &str) -> Id {
    let mut faders = layout.faders.iter();
    let found = faders.find(|(_, fader)| {
        layout.groups[&fader.group].last.id == SCREEN
            && fader.source.as_deref().unwrap_or(TOTAL) == source
    });
    found.unwrap().0.clone()
}

struct Windows;

impl System for Windows {
    fn is_matrix_running(&self) -> bool {
        true
    }

    fn active_devices(&self, _: bool) -> Option<Vec<String>> {
        None
    }
}

#[derive(Default, Clone)]
struct Output(Arc<Mutex<Vec<u8>>>);

impl Write for Output {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct World {
    core: Core,
    engine: Engine<Windows>,
    matrix: Matrix,
    output: Output,
    replies: Arc<Mutex<Vec<PluginEvent>>>,
    now: Duration,
}

impl World {
    /// Matrix 裡的推桿都接通、0 dB、沒有靜音，SoundFader 開過一次。`edit` 在這次開啟之前先改。
    fn open_with(edit: impl FnOnce(&mut Layout, &mut Matrix)) -> Self {
        let mut matrix = Matrix {
            delay: Duration::from_millis(5),
            ..Matrix::default()
        };
        for (_, source, from, to) in POINTS {
            matrix.set_point(
                &format!("{source}[{from}]"),
                &format!("{SCREEN}[{to}]"),
                0.0,
                false,
            );
        }
        let first = Self::start(Layout::default(), matrix);
        let (mut layout, mut matrix) = (first.core.layout().clone(), first.matrix);
        for group in layout.groups.values_mut() {
            group.seen.main.folded = true;
        }
        edit(&mut layout, &mut matrix);
        Self::start(layout, matrix)
    }

    fn start(layout: Layout, matrix: Matrix) -> Self {
        let output = Output::default();
        let mut core = Core::new(layout, Session::default());
        core.add_plugin(PLUGIN);
        core.plugin_event(PLUGIN, PluginEvent::Starting, 0);
        let target = Target {
            port: 50123,
            is_real: false,
        };
        let mut world = Self {
            core,
            engine: Engine::new(Windows, Notifier::new(output.clone()), target),
            matrix,
            output,
            replies: Arc::default(),
            now: Duration::ZERO,
        };
        // 錄音介面要等整個插槽讀完才知道怎麼切
        world.run(4000);
        world
    }

    fn open() -> Self {
        let mut world = Self::open_with(|_, _| {});
        world.assert_synced();
        assert_eq!(world.matrix.take_commands(), [""; 0]);
        world
    }

    /// 已經在 SoundFader 按下總靜音，而且 Matrix 已經全部靜音。
    fn total_muted() -> Self {
        let mut world = Self::open();
        world.mute_total();
        world.run(1000);
        assert!(world.muted(TOTAL));
        world.assert_synced();
        world.matrix.take_commands();
        world
    }

    fn mute_total(&mut self) {
        self.set_mute(TOTAL, true);
        self.exchange();
    }

    /// 螢幕上這個來源的推桿。
    fn id(&self, source: &str) -> Id {
        find(self.core.layout(), source)
    }

    fn set_mute(&mut self, source: &str, on: bool) {
        let id = self.id(source);
        self.core.set_mute(ME, &id, on).unwrap();
    }

    fn set_volume(&mut self, source: &str, db: Db) {
        let id = self.id(source);
        self.core.set_volume(ME, &id, db).unwrap();
    }

    fn ready(&self) -> [bool; 5] {
        FADERS.map(|source| self.core.ready(&self.id(source)))
    }

    fn milliseconds(&self) -> u64 {
        self.now.as_millis() as u64
    }

    fn run(&mut self, milliseconds: u64) {
        for _ in 0..milliseconds {
            self.exchange();
            self.now += Duration::from_millis(1);
            self.core.tick(self.milliseconds());
        }
        self.exchange();
    }

    fn exchange(&mut self) {
        self.perform();
        self.engine.advance(self.now);
        for packet in self.engine.take_packets() {
            self.matrix.receive(self.now, &packet);
        }
        while let Some(reply) = self.matrix.reply(self.now) {
            self.engine.receive(self.now, &reply);
        }
        self.deliver();
        self.perform();
    }

    /// 把插件的訊息與回覆交給核心。
    fn deliver(&mut self) {
        let bytes = std::mem::take(&mut *self.output.0.lock().unwrap());
        for line in bytes
            .split(|byte| *byte == b'\n')
            .filter(|it| !it.is_empty())
        {
            let message: Json = serde_json::from_slice(line).unwrap();
            let params = message["params"].clone();
            let event = match message["method"].as_str().unwrap() {
                "state" => PluginEvent::State(serde_json::from_value(params).unwrap()),
                "status" => PluginEvent::Status(serde_json::from_value(params).unwrap()),
                "changed" => PluginEvent::Changed,
                _ => continue,
            };
            self.core.plugin_event(PLUGIN, event, self.milliseconds());
        }
        let replies = std::mem::take(&mut *self.replies.lock().unwrap());
        for event in replies {
            self.core.plugin_event(PLUGIN, event, self.milliseconds());
        }
    }

    /// 執行核心要做的事。
    fn perform(&mut self) {
        for effect in self.core.take_effects() {
            let replies = self.replies.clone();
            let reply = move |event| replies.lock().unwrap().push(event);
            match effect {
                Effect::Save { number, .. } => self.core.saved(number),
                Effect::List { tag, known, .. } => self.engine.list(
                    known,
                    Box::new(move |catalog| reply(PluginEvent::Listed { tag, catalog })),
                ),
                Effect::Watch { request, .. } => {
                    self.engine.watch(self.now, &request);
                }
                Effect::Set { request, .. } => {
                    let batch = request.batch;
                    self.engine.set(self.now, request);
                    let result = Ok(());
                    reply(PluginEvent::SetDone { batch, result });
                }
                Effect::Run { .. } | Effect::LayoutChanged | Effect::Event(_) => {}
            }
        }
    }

    // ---- 在 Matrix 操作 ----

    /// 改這些推桿的全部接點；沒給的維持原樣。
    fn change(&mut self, faders: &[&str], gain: Option<f64>, muted: Option<bool>) {
        for (index, (fader, ..)) in POINTS.iter().enumerate() {
            if faders.contains(fader) {
                self.change_point(index, gain, muted);
            }
        }
    }

    fn change_point(&mut self, index: usize, gain: Option<f64>, muted: Option<bool>) {
        let (_, source, from, to) = POINTS[index];
        let (input, output) = (format!("{source}[{from}]"), format!("{SCREEN}[{to}]"));
        let old = self.matrix.point(&input, &output);
        self.matrix.set_point(
            &input,
            &output,
            gain.unwrap_or(old.0),
            muted.unwrap_or(old.1),
        );
    }

    fn points(&self, fader: &str) -> Vec<(f64, bool)> {
        POINTS
            .iter()
            .filter(|(owner, ..)| *owner == fader)
            .map(|(_, source, from, to)| {
                self.matrix
                    .point(&format!("{source}[{from}]"), &format!("{SCREEN}[{to}]"))
            })
            .collect()
    }

    // ---- SoundFader 顯示的 ----

    fn muted(&self, id: &str) -> bool {
        self.core.strip(&self.id(id)).mute.unwrap()
    }

    fn shown(&self, id: &str) -> f64 {
        self.core.strip(&self.id(id)).db.unwrap().0
    }

    /// 每支推桿自己的靜音。
    fn mutes(&self) -> [bool; 5] {
        FADERS.map(|id| self.muted(id))
    }

    fn assert_ready(&self) {
        assert_eq!(self.ready(), [true; 5], "每支推桿都可以操作");
    }

    /// 每支推桿都能操作，而且顯示的音量與靜音 (含總輸出) 和 Matrix 相同。
    fn assert_synced(&self) {
        self.assert_ready();
        for id in FADERS {
            let points = self.points(id);
            let is_silent = points.iter().all(|(_, muted)| *muted);
            let gain = points
                .iter()
                .map(|(gain, _)| *gain)
                .fold(NO_ROUTE, f64::max);
            assert_eq!(
                self.muted(TOTAL) || self.muted(id),
                is_silent,
                "{id} 的靜音要和 Matrix 相同"
            );
            let shown = self.shown(TOTAL) + self.shown(id);
            assert!(
                (shown - gain).abs() < 0.05,
                "{id}：顯示 {shown}，Matrix {gain}"
            );
        }
    }

    /// 外部的改變以軟體為準，不能寫回去。
    fn assert_nothing_sent(&mut self) {
        assert_eq!(self.matrix.take_commands(), [""; 0]);
    }
}

// ---- 總靜音後在 Matrix 操作 ----

#[test]
fn 總靜音後在Matrix解除整組_總輸出與推桿都解除() {
    let mut world = World::total_muted();
    world.change(&FADERS, None, Some(false));
    world.run(1000);
    world.assert_synced();
    assert!(!world.muted(TOTAL));
    assert_eq!(world.mutes(), [false; 5]);
    world.assert_nothing_sent();
}

#[test]
fn 總靜音後在Matrix解除一支_總輸出解除且其他推桿維持靜音() {
    let mut world = World::total_muted();
    world.change(&[MUSIC], None, Some(false));
    world.run(1000);
    world.assert_synced();
    assert!(!world.muted(TOTAL));
    assert_eq!(world.mutes(), [true, false, true, true, true]);
    world.assert_nothing_sent();
}

#[test]
fn 總靜音後在Matrix只解除一個接點_總輸出解除且另一個接點維持靜音() {
    let mut world = World::total_muted();
    world.change_point(3, None, Some(false));
    world.run(1000);
    world.assert_synced();
    assert!(!world.muted(TOTAL));
    assert_eq!(world.mutes(), [true, false, true, true, true]);
    assert_eq!(world.points(MUSIC), [(0.0, false), (0.0, true)]);
    world.assert_nothing_sent();
}

#[test]
fn 總靜音後在Matrix解除一支_再從SoundFader解除另一支時只有它出聲() {
    let mut world = World::total_muted();
    world.change(&[MUSIC], None, Some(false));
    world.run(1000);
    world.set_mute(WEB, false);
    world.run(1000);
    world.assert_synced();
    assert_eq!(world.mutes(), [true, false, false, true, true]);
}

#[test]
fn 總靜音後在Matrix調整音量_推桿跟著變且維持總靜音() {
    let mut world = World::total_muted();
    world.change(&[MUSIC], Some(-5.0), None);
    world.run(1000);
    world.assert_synced();
    assert_eq!(world.shown(MUSIC), -5.0);
    assert!(world.muted(TOTAL));
    world.assert_nothing_sent();
}

#[test]
fn 剛按總靜音就在Matrix解除整組_總輸出解除() {
    let mut world = World::open();
    world.mute_total();
    world.run(50);
    world.change(&FADERS, None, Some(false));
    world.run(2000);
    world.assert_synced();
    assert!(!world.muted(TOTAL));
    assert_eq!(world.points(MUSIC), [(0.0, false); 2]);
}

#[test]
fn 開啟時Matrix已經解除整組_不停在上次的總靜音() {
    let mut world = World::open_with(|layout, _| {
        let total = find(layout, TOTAL);
        layout.faders.get_mut(&total).unwrap().level.mute = Some(true);
    });
    world.assert_synced();
    assert!(!world.muted(TOTAL));
    world.assert_nothing_sent();
}

#[test]
fn 重啟引擎期間在Matrix解除整組_恢復後總輸出解除() {
    let mut world = World::total_muted();
    world.matrix.running = false;
    world.run(3000);
    world.change(&FADERS, None, Some(false));
    world.matrix.running = true;
    world.run(3000);
    world.assert_synced();
    assert!(!world.muted(TOTAL));
    world.assert_nothing_sent();
}

// ---- 在 Matrix 靜音整組 ----

#[test]
fn 在Matrix靜音整組再解除_推桿都跟著變() {
    let mut world = World::open();
    world.change(&FADERS, None, Some(true));
    world.run(1000);
    world.assert_synced();
    world.change(&FADERS, None, Some(false));
    world.run(1000);
    world.assert_synced();
    assert_eq!(world.mutes(), [false; 5]);
    world.assert_nothing_sent();
}

#[test]
fn 在Matrix靜音整組_總輸出亮起且推桿自己的不亮() {
    let mut world = World::open();
    world.change(&FADERS, None, Some(true));
    world.run(1000);
    world.assert_synced();
    assert!(world.muted(TOTAL));
    assert_eq!(world.mutes(), [false; 5]);
    world.assert_nothing_sent();
}

// ---- 路由消失後回來 ----

#[test]
fn 在Matrix移除整組再套用_收合的推桿恢復操作() {
    let mut world = World::open();
    world.change(&FADERS, Some(NO_ROUTE), None);
    world.run(3000);
    assert_eq!(world.ready(), [false; 5]);
    world.change(&FADERS, Some(-2.0), None);
    world.run(3000);
    world.assert_synced();
    world.assert_nothing_sent();
}

#[test]
fn 總靜音後在Matrix移除整組再套用_顯示套用後的狀態() {
    let mut world = World::total_muted();
    world.change(&FADERS, Some(NO_ROUTE), Some(false));
    world.run(3000);
    world.change(&FADERS, Some(0.0), None);
    world.run(3000);
    world.assert_synced();
    assert!(!world.muted(TOTAL));
    world.assert_nothing_sent();
}

/// 每 2 秒才查一次裝置，中間停止又恢復時看不到裝置的改變，只看得到路由消失。
#[test]
fn 裝置停止不到一秒就恢復_收合的推桿恢復操作() {
    // 停止的時間點不固定，各種時間差都要能恢復
    for offset in [0, 300, 700, 1100, 1500, 1900] {
        let mut world = World::open();
        world.run(offset);
        world.matrix.stopped.insert(SCREEN.into());
        world.run(800);
        world.matrix.stopped.clear();
        world.run(5000);
        world.assert_synced();
        world.assert_nothing_sent();
    }
}

#[test]
fn 裝置停止期間解除總靜音_恢復後總輸出解除() {
    let mut world = World::total_muted();
    world.matrix.stopped.insert(SCREEN.into());
    world.run(6000);
    world.change(&FADERS, None, Some(false));
    world.matrix.stopped.clear();
    world.run(6000);
    world.assert_synced();
    assert!(!world.muted(TOTAL));
    world.assert_nothing_sent();
}

#[test]
fn 在Matrix移除一個接點_推桿仍可操作且跟著另一個接點() {
    let mut world = World::open();
    world.change_point(3, Some(NO_ROUTE), None);
    // 裝置停止時讀起來也像移除，要等下一次裝置掃描確認
    world.run(5000);
    world.change_point(4, Some(-7.0), None);
    world.run(1000);
    world.assert_synced();
    assert_eq!(world.shown(MUSIC), -7.0);
}

// ---- 音量 ----

#[test]
fn 在Matrix只改一個接點的音量_顯示最大聲的() {
    let mut world = World::open();
    world.change_point(3, Some(-6.0), None);
    world.run(500);
    world.assert_synced();
    world.change_point(4, Some(-9.0), None);
    world.run(500);
    world.assert_synced();
    assert_eq!(world.shown(MUSIC), -6.0);
    world.assert_nothing_sent();
}

#[test]
fn 總輸出不是0dB時在Matrix調整一支_只動那一支() {
    let mut world = World::open();
    world.set_volume(TOTAL, Db(-6.0));
    world.run(1000);
    world.matrix.take_commands();
    world.change(&[MUSIC], Some(-10.0), None);
    world.run(500);
    world.assert_synced();
    assert_eq!((world.shown(TOTAL), world.shown(MUSIC)), (-6.0, -4.0));
    world.assert_nothing_sent();
}

/// Matrix 的預設按 A (套用)：整組設成 0 dB 並解除靜音。
#[test]
fn 總輸出不是0dB時在Matrix套用整組0dB_總輸出回到0dB且拉動後不超過原本的音量() {
    for total in [-11.6, -13.0] {
        let mut world = World::open_with(|layout, _| {
            let hidden = find(layout, WEB);
            layout.faders.get_mut(&hidden).unwrap().seen.main.shown = Some(false);
        });
        // 左右有差距的推桿
        world.change_point(4, Some(-3.0), None);
        world.run(1000);
        world.set_mute(CHAT, true);
        world.set_volume(TOTAL, Db(total));
        world.run(1000);
        world.assert_synced();
        world.matrix.take_commands();

        world.change(&FADERS, Some(0.0), Some(false));
        world.run(1000);
        world.assert_synced();
        assert_eq!(world.shown(TOTAL), 0.0);
        assert_eq!(FADERS.map(|id| world.shown(id)), [0.0; 5]);
        assert_eq!(world.mutes(), [false; 5]);
        world.assert_nothing_sent();

        world.set_volume(TOTAL, Db(-5.0));
        world.run(1000);
        world.set_volume(TOTAL, Db(0.0));
        world.run(1000);
        world.assert_synced();
        for id in FADERS {
            assert!(
                world.points(id).iter().all(|(gain, _)| *gain == 0.0),
                "{id}"
            );
        }
    }
}

/// 拖曳的速度與 Matrix 的回覆時間都不固定；讀回的延遲不能被當成在 Matrix 改變。
#[test]
fn 快速拖曳總輸出與推桿_總輸出一直是拖曳的位置() {
    for seed in 1..=3_u64 {
        let mut state = seed;
        let mut below = |limit: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (state >> 33) % limit
        };
        let mut world = World::open();
        world.matrix.delay = Duration::from_millis(5 + below(60));
        let mut total = 0.0;
        for step in 0..60 {
            let db = below(400) as f64 / -10.0;
            let fader = FADERS[below(5) as usize];
            match below(10) {
                0..=5 => {
                    total = db;
                    world.set_volume(TOTAL, Db(db));
                }
                6 | 7 => world.set_volume(fader, Db(db)),
                8 => world.set_mute(fader, below(2) == 0),
                _ => {
                    let id = world.id(fader);
                    world.core.set_solo(&id, below(2) == 0).unwrap();
                }
            }
            for _ in 0..below(60) {
                world.run(1);
                assert_eq!(world.shown(TOTAL), total, "種子 {seed} 第 {step} 步");
            }
        }
        world.core.clear_solos();
        world.run(2000);
        assert_eq!(world.shown(TOTAL), total, "種子 {seed}");
        world.assert_synced();

        world.change(&FADERS, Some(-1.5), Some(false));
        world.run(1000);
        world.assert_synced();
        assert_eq!(FADERS.map(|id| world.shown(id)), [-1.5; 5], "種子 {seed}");
    }
}

#[test]
fn 總輸出在最底時在Matrix調高_不再顯示沒有聲音() {
    let mut world = World::open();
    world.set_volume(TOTAL, Db::SILENCE);
    world.run(1000);
    world.change(&[MUSIC], Some(-10.0), None);
    world.run(1000);
    assert!(world.shown(TOTAL) > -60.0);
}

#[test]
fn 剛調整音量就在Matrix改成別的_顯示Matrix的值() {
    for delay in [0, 20, 100, 300, 600] {
        let mut world = World::open();
        world.set_volume(MUSIC, Db(-12.0));
        world.run(delay);
        world.change(&[MUSIC], Some(-20.0), None);
        world.run(2000);
        world.assert_synced();
        assert_eq!(world.shown(MUSIC), -20.0);
    }
}

// ---- 沒有顯示的推桿 ----

#[test]
fn 輸出隱藏時在Matrix調整_仍跟著變() {
    let mut world = World::open_with(|layout, _| {
        for group in layout.groups.values_mut() {
            group.seen.main.shown = Some(false);
        }
    });
    world.change(&FADERS, Some(-3.0), Some(true));
    world.run(500);
    world.assert_synced();
    world.assert_nothing_sent();
}
