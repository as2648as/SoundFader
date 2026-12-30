//! 用虛擬時間把引擎接上假的 Matrix，檢查送給 Matrix 的指令與送給 SoundFader 的訊息。
#![allow(non_snake_case)]

use std::cell::{Cell, RefCell};
use std::io::Write;
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value as Json, json};
use sf_matrix_sim::{Device, Matrix, Slot};
use sf_plugin_matrix::engine::Engine;
use sf_plugin_matrix::page::Settings;
use sf_plugin_matrix::system::System;
use sf_plugin_matrix::{Target, page, target};
use sf_protocol::plugin::Notifier;
use sf_protocol::{
    Availability, Catalog, ChannelPair, Db, Label, Resolve, Resolved, RpcError, Set, SetItem,
    SettingValue, SettingValues, Text, Value, Watch,
};

const GAIN: &str = "g:VAIO1.IN/1>ASIO32.OUT/1";
const MUTE: &str = "m:VAIO1.IN/1>ASIO32.OUT/1";
const NEW_GAIN: &str = "g:VAIO3.IN/1>ASIO32.OUT/1";

/// 假的 Matrix 裡 `WIN1.OUT` 的裝置。
const SCREEN: &str = "Monitor (Display Audio)";
const RESTART: &str = "Command.Restart = 1;";

#[derive(Default, Clone)]
struct FakeWindows {
    matrix_running: Rc<Cell<bool>>,
    /// 啟用中的裝置，內容是「是不是輸入」與名稱
    devices: Rc<RefCell<Vec<(bool, String)>>>,
    device_queries: Rc<Cell<usize>>,
    fails_queries: Rc<Cell<bool>>,
}

impl System for FakeWindows {
    fn is_matrix_running(&self) -> bool {
        self.matrix_running.get()
    }

    fn active_devices(&self, is_input: bool) -> Option<Vec<String>> {
        self.device_queries.set(self.device_queries.get() + 1);
        let devices = self.devices.borrow();
        let devices = devices.iter().filter(|(input, _)| *input == is_input);
        (!self.fails_queries.get()).then(|| devices.map(|(_, name)| name.clone()).collect())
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

/// 引擎、假的 Matrix 與虛擬時間。
struct World {
    engine: Engine<FakeWindows>,
    matrix: Matrix,
    windows: FakeWindows,
    output: Output,
    now: Duration,
    has_meters: bool,
    /// 最後一次設定的編號
    batch: u64,
    /// 送給 Matrix 的每個封包
    sent: Vec<String>,
    /// 新路由的靜音沒有生效
    ignores_new_mute: bool,
    /// 不論設定成什麼，[`GAIN`] 的路由都是這個音量，而且沒有靜音
    forced: Option<f64>,
    /// 重啟音訊後，停止的裝置仍無法使用
    restart_is_useless: bool,
}

impl World {
    fn new(matrix: Matrix) -> Self {
        let windows = FakeWindows::default();
        let output = Output::default();
        Self {
            engine: Engine::new(windows.clone(), Notifier::new(output.clone())),
            matrix: Matrix {
                delay: Duration::from_millis(5),
                ..matrix
            },
            windows,
            output,
            now: Duration::ZERO,
            has_meters: false,
            batch: 0,
            sent: Vec::new(),
            ignores_new_mute: false,
            forced: None,
            restart_is_useless: false,
        }
    }

    /// 已經連上假的 Matrix，並清掉連線過程的訊息。
    fn connected(matrix: Matrix) -> Self {
        let mut world = Self::new(matrix);
        world.run(300);
        assert_eq!(world.connections(), ["connected"]);
        world
    }

    /// 前進指定的毫秒數。
    fn run(&mut self, milliseconds: u64) {
        for _ in 0..milliseconds {
            self.exchange();
            self.now += Duration::from_millis(1);
            if self.has_meters && self.now.as_millis().is_multiple_of(33) {
                self.engine.tick_meters(self.now);
            }
        }
        self.exchange();
    }

    fn exchange(&mut self) {
        self.engine.advance(self.now);
        for packet in self.engine.take_packets() {
            self.sent
                .push(String::from_utf8_lossy(&packet[28..]).into_owned());
            self.matrix.receive(self.now, &packet);
            if !self.restart_is_useless && self.sent.last().is_some_and(|text| text == RESTART) {
                self.reopen_devices();
            }
            if let Some(gain) = self.forced {
                self.matrix
                    .set_point("VAIO1.IN[1]", "ASIO32.OUT[1]", gain, false);
            }
            if self.ignores_new_mute {
                let (gain, _) = self.matrix.point("VAIO3.IN[1]", "ASIO32.OUT[1]");
                self.matrix
                    .set_point("VAIO3.IN[1]", "ASIO32.OUT[1]", gain, false);
            }
        }
        while let Some(reply) = self.matrix.reply(self.now) {
            self.engine.receive(self.now, &reply);
        }
    }

    /// 取出到目前為止送給 SoundFader 的訊息。
    fn messages(&mut self) -> Vec<Json> {
        std::mem::take(&mut *self.output.0.lock().unwrap())
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_slice(line).unwrap())
            .collect()
    }

    fn notifications(&mut self, method: &str) -> Vec<Json> {
        self.messages()
            .into_iter()
            .filter(|message| message["method"] == method)
            .map(|message| message["params"].clone())
            .collect()
    }

    fn connections(&mut self) -> Vec<String> {
        self.notifications("status")
            .iter()
            .map(|status| status["connection"].as_str().unwrap().to_owned())
            .collect()
    }

    /// 回報過的值，依順序。
    fn reported(&mut self, id: &str) -> Vec<Json> {
        self.notifications("state")
            .iter()
            .filter_map(|state| state["items"].as_array())
            .flatten()
            .filter(|item| item["id"] == id)
            .map(|item| item["value"].clone())
            .collect()
    }

    fn watch(&mut self, items: &[&str], meters: &[&str]) {
        let owned = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect();
        let watch = Watch {
            items: owned(items),
            meters: owned(meters),
        };
        self.has_meters = self.engine.watch(self.now, &watch);
    }

    /// 送出設定，前進到指令送給 Matrix 或全部有回答為止。回傳已經知道做不到的原因。
    fn set(&mut self, items: &[(&str, Value, bool)]) -> Vec<String> {
        self.batch += 1;
        let batch = self.batch;
        let request = items
            .iter()
            .map(|(id, value, create)| SetItem {
                id: (*id).to_owned(),
                value: value.clone(),
                create: *create,
            })
            .collect();
        let sent = self.sent.len();
        self.engine.set(
            self.now,
            Set {
                batch,
                items: request,
            },
        );
        for _ in 0..1000 {
            self.exchange();
            let answers = self.answers(batch);
            let is_written = self.sent[sent..]
                .iter()
                .any(|text| text.contains('=') && !text.contains('?'));
            if is_written || answers.len() == items.len() {
                return answers.into_iter().flatten().collect();
            }
            self.now += Duration::from_millis(1);
        }
        panic!("一直沒有處理設定");
    }

    /// 這次設定到目前為止的回答，內容是做不到的原因。不會取出訊息。
    fn answers(&self, batch: u64) -> Vec<Option<String>> {
        let output = self.output.0.lock().unwrap();
        let lines = output.split(|byte| *byte == b'\n');
        let messages = lines.filter_map(|line| serde_json::from_slice::<Json>(line).ok());
        let items = messages.filter_map(|it| it["params"]["items"].as_array().cloned());
        let answers = items.flatten().filter(|item| item["batch"] == batch);
        answers
            .map(|item| item["reason"]["key"].as_str().map(str::to_owned))
            .collect()
    }

    fn resolve(&mut self, source: &str, group: &str, channels: &[(&str, &str)]) -> Resolved {
        self.try_resolve(source, group, channels).unwrap()
    }

    fn try_resolve(
        &mut self,
        source: &str,
        group: &str,
        channels: &[(&str, &str)],
    ) -> Result<Resolved, RpcError> {
        let route = Resolve {
            source: source.to_owned(),
            group: group.to_owned(),
            channels: channels
                .iter()
                .map(|(from, to)| ChannelPair {
                    from: (*from).to_owned(),
                    to: (*to).to_owned(),
                })
                .collect(),
        };
        let (reply, result) = mpsc::channel();
        self.engine.resolve(
            self.now,
            &route,
            Box::new(move |route| reply.send(route).unwrap()),
        );
        self.wait_for(&result)
    }

    /// 前進到得到回覆為止。
    fn wait_for<T>(&mut self, result: &mpsc::Receiver<T>) -> T {
        for _ in 0..1000 {
            self.exchange();
            if let Ok(value) = result.try_recv() {
                return value;
            }
            self.now += Duration::from_millis(1);
        }
        panic!("一直沒有得到回覆");
    }

    fn list(&self) -> Catalog {
        self.engine.list()
    }

    fn group_name(&self, id: &str) -> Label {
        let groups = self.list().groups;
        groups
            .into_iter()
            .find(|group| group.id == id)
            .unwrap()
            .name
    }

    /// 裝置從 Windows 消失，Matrix 也停止使用。
    fn remove_device(&mut self, slot: &str, name: &str) {
        self.windows
            .devices
            .borrow_mut()
            .retain(|(_, device)| device != name);
        self.matrix.stopped.insert(slot.to_owned());
    }

    /// 裝置回到 Windows；Matrix 要重啟音訊才會使用它。
    fn return_device(&mut self, slot: &str, name: &str) {
        let device = (slot.ends_with(".IN"), name.to_owned());
        self.windows.devices.borrow_mut().push(device);
    }

    /// 重啟音訊時，Matrix 重新使用 Windows 裡有的裝置。
    fn reopen_devices(&mut self) {
        let windows = self.windows.devices.borrow();
        let slots = &self.matrix.slots;
        self.matrix.stopped.retain(|slot| {
            !windows.iter().any(|(_, name)| {
                matches!(&slots[slot].device, Device::Selected { name: selected, .. } if name.starts_with(selected))
            })
        });
    }

    /// 前進到送出重啟為止。
    fn run_until_restart(&mut self) {
        for _ in 0..10_000 {
            self.run(1);
            if self.matrix.take_commands() == [RESTART] {
                return;
            }
        }
        panic!("一直沒有重啟");
    }
}

fn level(gain: f64) -> Value {
    Value::Level(Db(gain))
}

// ---- 連線與清單 ----

#[test]
fn 連上Matrix_回報取樣率與裝置且不送出任何指令() {
    let mut world = World::new(Matrix::default());
    world.run(300);
    assert_eq!(
        world.notifications("status"),
        [json!({"connection":"connected"})]
    );
    let catalog = world.list();
    let ids: Vec<&str> = catalog
        .groups
        .iter()
        .map(|group| group.id.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "ASIO64A.OUT",
            "ASIO32.OUT",
            "WIN1.OUT",
            "VAIO1.OUT",
            "VAIO2.OUT",
            "VAIO3.OUT",
            "VBAN1.OUT"
        ]
    );
    let vaio = &catalog.sources[1];
    assert_eq!((vaio.id.as_str(), vaio.channels.len()), ("VAIO1.IN", 8));
    assert_eq!(vaio.meters[0], "i:VAIO1.IN/1");
    let vaio = &catalog.groups[3];
    assert_eq!(vaio.meters.len(), 8);
    assert_eq!(vaio.meters[7], "o:VAIO1.OUT/8");
    world.run(5000);
    assert_eq!(world.matrix.take_commands(), Vec::<String>::new());
}

#[test]
fn 名稱_依序採用Matrix的名稱_裝置名稱與插槽代號() {
    let mut matrix = Matrix::default();
    matrix.names.insert("ASIO32.OUT[1]".into(), "Desk".into());
    let world = World::connected(matrix);
    assert_eq!(world.group_name("ASIO32.OUT"), "Desk".into());
    assert_eq!(
        world.group_name("WIN1.OUT"),
        "Monitor (Display Audio)".into()
    );
    assert_eq!(world.group_name("VAIO1.OUT"), "VAIO1.OUT".into());
}

#[test]
fn 使用中在Matrix改名稱_清單跟著更新() {
    let mut world = World::connected(Matrix::default());
    let name = ("VAIO2.OUT[1]".to_owned(), "Stream".to_owned());
    world.matrix.names.extend([name]);
    world.run(10_000);
    assert!(!world.notifications("changed").is_empty());
    assert_eq!(world.group_name("VAIO2.OUT"), "Stream".into());
}

#[test]
fn 裝置移除後再出現_推桿跟著變成不存在與使用中() {
    let mut world = World::connected(Matrix::default());
    let fader = world.resolve("VAIO1.IN", "ASIO32.OUT", &[]).fader;
    let slot = world.matrix.slots["ASIO32"].clone();
    world
        .matrix
        .slots
        .insert("ASIO32".into(), Slot::virtual_device(0));
    world.run(2500);
    let states = world.notifications("state");
    assert_eq!(
        states[0]["faders"],
        json!([{"id": fader.id, "availability": "absent"}])
    );
    assert!(
        world
            .list()
            .groups
            .iter()
            .all(|group| group.id != "ASIO32.OUT")
    );
    assert_eq!(
        world
            .resolve("VAIO1.IN", "ASIO32.OUT", &[])
            .fader
            .availability,
        Availability::Absent
    );
    assert_eq!(world.set(&[(GAIN, level(-3.0), true)]), ["error.device"]);

    world.messages();
    world.matrix.slots.insert("ASIO32".into(), slot);
    world.run(2500);
    let states = world.notifications("state");
    assert_eq!(states[0]["faders"][0]["availability"], "active");
}

/// 真機的螢幕還沒醒來時，`Info` 與裝置名稱都和執行中相同。
#[test]
fn 裝置停止但仍在清單中_推桿與群組不存在且拒絕設定() {
    const SCREEN_GAIN: &str = "g:VAIO1.IN/1>WIN1.OUT/1";
    let mut matrix = Matrix::default();
    matrix.set_point("VAIO1.IN[1]", "WIN1.OUT[1]", -4.0, false);
    matrix.stopped.insert("WIN1.OUT".into());
    matrix.stopped.insert("ASIO64A".into());
    let mut world = World::connected(matrix);
    let availability = |world: &World, id: &str| {
        let groups = world.list().groups;
        groups
            .into_iter()
            .find(|group| group.id == id)
            .unwrap()
            .availability
    };
    let has_source = |world: &World| {
        world
            .list()
            .sources
            .iter()
            .any(|source| source.id == "ASIO64A.IN")
    };
    assert_eq!(availability(&world, "WIN1.OUT"), Availability::Absent);
    assert_eq!(availability(&world, "ASIO64A.OUT"), Availability::Absent);
    assert_eq!(availability(&world, "ASIO32.OUT"), Availability::Active);
    assert!(!has_source(&world));
    for (source, group) in [("VAIO1.IN", "WIN1.OUT"), ("ASIO64A.IN", "ASIO32.OUT")] {
        let route = world.resolve(source, group, &[("1", "1")]);
        assert_eq!(route.fader.availability, Availability::Absent);
    }
    assert_eq!(
        world.set(&[(SCREEN_GAIN, level(-3.0), true)]),
        ["error.device"]
    );
    world.messages();

    world.matrix.stopped.clear();
    world.run(2500);
    let messages = world.messages();
    let states: Vec<&Json> = messages
        .iter()
        .filter(|message| message["method"] == "state")
        .collect();
    assert_eq!(states[0]["params"]["faders"].as_array().unwrap().len(), 2);
    assert!(
        messages
            .iter()
            .any(|message| message["method"] == "changed")
    );
    assert_eq!(availability(&world, "WIN1.OUT"), Availability::Active);
    assert!(has_source(&world));
    assert_eq!(
        world
            .resolve("VAIO1.IN", "WIN1.OUT", &[("1", "1")])
            .missing
            .len(),
        0
    );
    assert_eq!(world.matrix.take_commands(), Vec::<String>::new());
}

// ---- 雙向同步 ----

#[test]
fn 在Matrix改音量與靜音_半秒內回報() {
    let mut world = World::connected(Matrix::default());
    world.watch(&[GAIN, MUTE], &[]);
    world.run(100);
    assert_eq!(world.reported(GAIN), [json!(0.0)]);
    world
        .matrix
        .set_point("VAIO1.IN[1]", "ASIO32.OUT[1]", -12.5, true);
    world.run(500);
    let messages = world.notifications("state");
    assert_eq!(
        messages,
        [json!({"items":[{"id":GAIN,"value":-12.5},{"id":MUTE,"value":true}]})]
    );
}

#[test]
fn 設定音量與靜音_送給Matrix並回報讀回的值() {
    let mut world = World::connected(Matrix::default());
    let failed = world.set(&[
        (GAIN, level(-6.34), false),
        (MUTE, Value::Switch(true), false),
    ]);
    assert_eq!(failed, [""; 0]);
    world.run(50);
    assert_eq!(
        world.matrix.take_commands(),
        [
            "Point(VAIO1.IN[1],ASIO32.OUT[1]).dBGain = -6.3;",
            "Point(VAIO1.IN[1],ASIO32.OUT[1]).Mute = 1;"
        ]
    );
    assert_eq!(
        world.notifications("state"),
        [json!({"items":[
            {"batch":1,"id":GAIN,"value":-6.3},
            {"batch":1,"id":MUTE,"value":true},
        ]})]
    );
}

/// 設定後的 1 秒內送給 SoundFader 的回答。
fn answers_after(world: &mut World) -> Vec<Json> {
    world.run(1000);
    let states = world.notifications("state");
    let items = states
        .iter()
        .filter_map(|it| it["items"].as_array().cloned());
    items.flatten().filter(|it| it["batch"] == 1).collect()
}

#[test]
fn Matrix沒有套用設定_回答目前的值與原因() {
    let mut world = World::connected(Matrix::default());
    world.run(300);
    world.forced = Some(-20.0);
    world.set(&[
        (GAIN, level(-6.0), false),
        (MUTE, Value::Switch(true), false),
    ]);
    assert_eq!(
        answers_after(&mut world),
        [
            json!({"batch":1,"id":GAIN,"value":-20.0,"reason":{"key":"error.notApplied"}}),
            json!({"batch":1,"id":MUTE,"value":false,"reason":{"key":"error.notApplied"}}),
        ]
    );
}

#[test]
fn 設定後路由馬上被移除_回答原因而不是等到逾時() {
    let mut world = World::connected(Matrix::default());
    world.watch(&[GAIN], &[]);
    world.run(300);
    world.forced = Some(f64::NEG_INFINITY);
    world.set(&[
        (GAIN, level(-6.0), false),
        (MUTE, Value::Switch(true), false),
    ]);
    assert_eq!(
        answers_after(&mut world),
        [
            json!({"batch":1,"id":GAIN,"reason":{"key":"error.missing"}}),
            json!({"batch":1,"id":MUTE,"reason":{"key":"error.missing"}}),
        ]
    );
}

#[test]
fn 設定的值沒有改變_仍然回報() {
    let mut world = World::connected(Matrix::default());
    world.watch(&[GAIN], &[]);
    world.run(300);
    world.messages();
    world.set(&[(GAIN, level(0.0), false)]);
    world.run(50);
    assert_eq!(world.reported(GAIN), [json!(0.0)]);
}

#[test]
fn 設定超出範圍的音量_套用上下限() {
    let mut world = World::connected(Matrix::default());
    world.set(&[(GAIN, level(30.0), false)]);
    world.set(&[(GAIN, level(f64::NEG_INFINITY), false)]);
    assert_eq!(
        world.matrix.take_commands(),
        [
            "Point(VAIO1.IN[1],ASIO32.OUT[1]).dBGain = 12.0;",
            "Point(VAIO1.IN[1],ASIO32.OUT[1]).dBGain = -100.0;"
        ]
    );
}

#[test]
fn 查詢還沒回覆時設定音量_立即送出且不回報舊的值() {
    let mut world = World::connected(Matrix::default());
    world.watch(&[GAIN], &[]);
    world.run(300);
    world.messages();
    world.matrix.delay = Duration::from_millis(180);
    // 等到定時查詢已經送出、還沒回覆
    world.sent.clear();
    while !world.sent.iter().any(|text| text.contains("dBGain = ?")) {
        world.run(1);
    }
    world.set(&[(GAIN, level(-20.0), false)]);
    assert_eq!(
        world.matrix.take_commands(),
        ["Point(VAIO1.IN[1],ASIO32.OUT[1]).dBGain = -20.0;"]
    );
    world.run(1000);
    assert_eq!(world.reported(GAIN), [json!(-20.0)]);
}

#[test]
fn 設定音量後_先讀回這一項才查電平與其他推桿() {
    let mut world = World::connected(Matrix::default());
    world.watch(
        &["g:VAIO2.IN/1>ASIO32.OUT/1", GAIN],
        &["o:ASIO32.OUT/1", "i:VAIO1.IN/1"],
    );
    world.run(300);
    // 定時查詢還沒回覆時，電平已經在排隊，然後才有操作
    world.sent.clear();
    while world.sent.is_empty() {
        world.run(1);
    }
    world.engine.tick_meters(world.now);
    world.set(&[(GAIN, level(-3.0), false)]);
    world.run(30);
    let after: Vec<&String> = world
        .sent
        .iter()
        .skip_while(|text| !text.contains("dBGain = -3.0"))
        .collect();
    assert_eq!(
        after[1],
        "Point(VAIO1.IN[1],ASIO32.OUT[1]).dBGain = ?;Point(VAIO1.IN[1],ASIO32.OUT[1]).Mute = ?;"
    );
}

#[test]
fn 同時顯示20條路由_每次最多查8條且全部回報() {
    let mut matrix = Matrix::default();
    let mut ids = Vec::new();
    for output in 1..=4 {
        for input in 1..=5 {
            matrix.set_point(
                &format!("VAIO3.IN[{input}]"),
                &format!("VAIO1.OUT[{output}]"),
                -1.0,
                false,
            );
            ids.push(format!("g:VAIO3.IN/{input}>VAIO1.OUT/{output}"));
        }
    }
    let mut world = World::connected(matrix);
    world.sent.clear();
    world.watch(&ids.iter().map(String::as_str).collect::<Vec<_>>(), &[]);
    world.run(500);
    let most = world
        .sent
        .iter()
        .map(|text| text.matches("dBGain").count())
        .max();
    assert_eq!(most, Some(8));
    let states = world.notifications("state");
    let count: usize = states
        .iter()
        .map(|state| state["items"].as_array().unwrap().len())
        .sum();
    assert_eq!(count, 20);
}

#[test]
fn 回覆拆成很多封包又遺失一個_仍讀到正確的值() {
    let mut world = World::connected(Matrix {
        max_reply_bytes: 30,
        ..Matrix::default()
    });
    world.watch(&[GAIN, "g:VAIO2.IN/2>ASIO32.OUT/2"], &[]);
    world.matrix.lose_replies = 1;
    world.run(500);
    let mut items: Vec<Json> = world
        .notifications("state")
        .iter()
        .flat_map(|state| state["items"].as_array().unwrap().clone())
        .collect();
    items.sort_by_key(|item| item["id"].to_string());
    assert_eq!(
        items,
        [
            json!({"id":GAIN,"value":0.0}),
            json!({"id":"g:VAIO2.IN/2>ASIO32.OUT/2","value":-8.0})
        ]
    );
}

// ---- 離線與重連 ----

#[test]
fn 只有兩次沒有回應_不算離線() {
    let mut world = World::connected(Matrix::default());
    world.watch(&[GAIN], &[]);
    world.run(250);
    world.matrix.lose_replies = 2;
    world.run(3000);
    assert_eq!(world.connections(), Vec::<String>::new());
}

#[test]
fn Matrix沒有回應_依程式是否執行顯示不同原因() {
    let mut world = World::connected(Matrix::default());
    world.watch(&[GAIN], &[]);
    world.matrix.offline = true;
    world.run(1000);
    world.windows.matrix_running.set(true);
    world.run(1000);
    assert_eq!(
        world.notifications("status"),
        [
            json!({"connection":"offline","reason":{"key":"offline.notRunning"}}),
            json!({"connection":"offline","reason":{"key":"offline.noReply"}}),
        ]
    );
}

#[test]
fn 離線期間的操作_拒絕且恢復後不補送() {
    let mut world = World::connected(Matrix::default());
    world.watch(&[GAIN], &[]);
    world.matrix.offline = true;
    world.run(1000);
    let failed = world.set(&[(GAIN, level(-30.0), false)]);
    assert_eq!(failed, ["error.offline"]);
    assert!(world.engine.run(world.now, "restart").is_err());
    assert!(world.try_resolve("VAIO1.IN", "ASIO32.OUT", &[]).is_err());
    world.matrix.offline = false;
    world.run(2000);
    assert_eq!(world.connections(), ["offline", "connected"]);
    assert_eq!(world.matrix.take_commands(), Vec::<String>::new());
}

#[test]
fn 剛送出操作就離線_恢復後不補送() {
    let mut world = World::connected(Matrix::default());
    world.resolve("VAIO3.IN", "ASIO32.OUT", &[("1", "1")]);
    // 建立路由要先確認靜音，這時失去連線
    world.matrix.lose_replies = usize::MAX;
    world.set(&[(NEW_GAIN, level(-6.0), true)]);
    world.run(1500);
    world.matrix.take_commands();
    world.matrix.lose_replies = 0;
    world.run(2000);
    assert_eq!(world.connections(), ["offline", "connected"]);
    assert_eq!(world.matrix.take_commands(), Vec::<String>::new());
}

#[test]
fn 重新連線_以Matrix目前的值重新回報() {
    let mut world = World::connected(Matrix::default());
    world.watch(&[GAIN, MUTE], &[]);
    world.matrix.offline = true;
    world.run(1000);
    world
        .matrix
        .set_point("VAIO1.IN[1]", "ASIO32.OUT[1]", -40.0, false);
    world.messages();
    world.matrix.offline = false;
    world.run(1000);
    let messages = world.messages();
    let methods: Vec<&str> = messages
        .iter()
        .map(|message| message["method"].as_str().unwrap())
        .collect();
    assert_eq!(methods, ["status", "info", "changed", "state"]);
    assert_eq!(
        messages[3]["params"]["items"],
        json!([{"id":GAIN,"value":-40.0},{"id":MUTE,"value":false}])
    );
}

// ---- 建立路由 ----

#[test]
fn 詢問還沒接通的路由_列出不存在的項目且不改變Matrix() {
    let mut world = World::connected(Matrix::default());
    let route = world.resolve("VAIO3.IN", "ASIO32.OUT", &[("1", "1"), ("2", "2")]);
    assert_eq!(
        route.missing,
        [
            "g:VAIO3.IN/1>ASIO32.OUT/1",
            "m:VAIO3.IN/1>ASIO32.OUT/1",
            "g:VAIO3.IN/2>ASIO32.OUT/2",
            "m:VAIO3.IN/2>ASIO32.OUT/2",
        ]
    );
    let same = world.resolve("VAIO3.IN", "ASIO32.OUT", &[]);
    assert_eq!(same.fader.id, route.fader.id);
    assert_eq!(
        world.resolve("VAIO1.IN", "ASIO32.OUT", &[]).missing.len(),
        0
    );
    assert_eq!(world.matrix.take_commands(), Vec::<String>::new());
}

/// 裝置換成聲道較少的，但插件還沒發現；真的 Matrix 對沒有的聲道回覆空白。
#[test]
fn 音量與靜音都回覆空白的聲道_不算接通() {
    let mut world = World::connected(Matrix {
        slots: [
            ("VAIO1".into(), Slot::virtual_device(8)),
            ("WIN1.OUT".into(), Slot::windows_output(8, "Monitor")),
        ]
        .into(),
        ..Matrix::default()
    });
    for channel in 1..=8 {
        let output = format!("WIN1.OUT[{channel}]");
        world.matrix.set_point("VAIO1.IN[1]", &output, 0.0, false);
    }
    world.matrix.slots.get_mut("WIN1.OUT").unwrap().outputs = 2;
    let route = world.resolve(
        "VAIO1.IN",
        "WIN1.OUT",
        &[("1", "2"), ("1", "3"), ("1", "8")],
    );
    assert_eq!(route.fader.availability, Availability::Active);
    assert_eq!(
        route.missing,
        [
            "g:VAIO1.IN/1>WIN1.OUT/3",
            "m:VAIO1.IN/1>WIN1.OUT/3",
            "g:VAIO1.IN/1>WIN1.OUT/8",
            "m:VAIO1.IN/1>WIN1.OUT/8",
        ]
    );
}

#[test]
fn 沒有要求建立_不存在的路由列為失敗() {
    let mut world = World::connected(Matrix::default());
    let failed = world.set(&[(NEW_GAIN, level(-6.0), false)]);
    assert_eq!(failed, ["error.missing"]);
    assert_eq!(world.matrix.take_commands(), Vec::<String>::new());
}

#[test]
fn 要求建立路由_確認靜音後才設定音量() {
    let mut world = World::connected(Matrix::default());
    assert_eq!(world.set(&[(NEW_GAIN, level(-6.0), true)]), [""; 0]);
    assert_eq!(
        world.matrix.take_commands(),
        [
            "Point(VAIO3.IN[1],ASIO32.OUT[1]).dBGain = -100.0;",
            "Point(VAIO3.IN[1],ASIO32.OUT[1]).Mute = 1;"
        ]
    );
    world.run(100);
    assert_eq!(
        world.matrix.point("VAIO3.IN[1]", "ASIO32.OUT[1]"),
        (-6.0, true)
    );
    assert_eq!(world.reported(NEW_GAIN), [json!(-6.0)]);
}

#[test]
fn 建立路由時沒有確認到靜音_不設定音量並說明原因() {
    let mut world = World::connected(Matrix::default());
    world.ignores_new_mute = true;
    world.set(&[(NEW_GAIN, level(-6.0), true)]);
    world.run(1500);
    assert_eq!(
        world.matrix.point("VAIO3.IN[1]", "ASIO32.OUT[1]"),
        (-100.0, false)
    );
    assert_eq!(
        world.notifications("state"),
        [
            json!({"items":[{"batch":1,"id":NEW_GAIN,"value":-100.0,"reason":{"key":"error.create"}}]})
        ]
    );
}

#[test]
fn 代號夾帶其他指令_拒絕且不送出() {
    let mut world = World::connected(Matrix::default());
    let id = "g:VAIO1.IN/1>ASIO32.OUT/1]).Remove;Point(VAIO1.IN[1],ASIO32.OUT[1";
    assert_eq!(world.set(&[(id, level(0.0), true)]), ["error.unknown"]);
    assert!(world.try_resolve("VAIO1;X.IN", "ASIO32.OUT", &[]).is_err());
    assert_eq!(world.matrix.take_commands(), Vec::<String>::new());
}

// ---- 限制增益、重啟與舊版本 ----

#[test]
fn Matrix限制增益_提醒並把上限降到0_重新檢查後恢復() {
    let mut world = World::connected(Matrix {
        limited: true,
        ..Matrix::default()
    });
    world.set(&[(GAIN, level(6.0), false)]);
    world.run(300);
    let messages = world.messages();
    let find = |method: &str| {
        messages
            .iter()
            .find(|message| message["method"] == method)
            .map(|message| message["params"].clone())
    };
    assert_eq!(find("notice").unwrap()["level"], "warning");
    assert_eq!(
        find("state").unwrap()["items"],
        json!([{"batch":1,"id":GAIN,"value":0.0,"reason":{"key":"notice.limited.title"}}])
    );
    assert!(find("changed").is_some());
    let max = |world: &mut World| world.resolve("VAIO1.IN", "ASIO32.OUT", &[]).fader.range.max;
    assert_eq!(max(&mut world), Db(0.0));

    world.matrix.limited = false;
    world.engine.run(world.now, "recheckLimit").unwrap();
    assert_eq!(world.notifications("withdraw"), [json!({"id":"limited"})]);
    assert_eq!(max(&mut world), Db(12.0));
}

#[test]
fn 重啟音訊引擎_期間拒絕操作_完成後恢復連線() {
    let mut world = World::connected(Matrix::default());
    world.engine.run(world.now, "restart").unwrap();
    world.exchange();
    assert_eq!(world.matrix.take_commands(), ["Command.Restart = 1;"]);
    let failed = world.set(&[(GAIN, level(-3.0), false)]);
    assert_eq!(failed, ["error.restarting"]);
    assert_eq!(world.connections(), ["restarting"]);
    world.run(2000);
    // 引擎停止時所有裝置都回報沒有執行，不能因此當成裝置不在
    let methods: Vec<Json> = world
        .messages()
        .into_iter()
        .map(|message| message["method"].clone())
        .collect();
    assert_eq!(methods, ["status", "info"]);
    assert_eq!(world.set(&[(GAIN, level(-3.0), false)]), [""; 0]);
}

#[test]
fn 沒有電平查詢的舊版本_停用音量表並說明原因() {
    let mut world = World::new(Matrix {
        version: [2, 0, 2, 6],
        ..Matrix::default()
    });
    world.run(300);
    let notices = world.notifications("notice");
    assert_eq!(notices[0]["body"]["args"]["version"], "2.0.2.6");
    let catalog = world.list();
    assert!(catalog.groups.iter().all(|group| group.meters.is_empty()));
    assert!(
        catalog
            .sources
            .iter()
            .all(|source| source.meters.is_empty())
    );
    let route = world.resolve("VAIO1.IN", "ASIO32.OUT", &[]);
    assert_eq!(route.fader.meters, Vec::<String>::new());
}

// ---- 電平 ----

#[test]
fn 音量表_推桿用輸入加路由音量估算_輸出與來源直接讀取() {
    let mut matrix = Matrix::default();
    matrix.levels.insert("VAIO2.IN[1]".into(), -20.0);
    matrix.levels.insert("ASIO32.OUT[1]".into(), -3.5);
    matrix.set_point("VAIO2.IN[1]", "WIN1.OUT[1]", 0.0, true);
    let mut world = World::connected(matrix);
    let meters = [
        "e:VAIO2.IN/1>ASIO32.OUT/1",
        "e:VAIO2.IN/1>WIN1.OUT/1",
        "o:ASIO32.OUT/1",
        "i:VAIO2.IN/1",
        "i:VAIO2.IN/2",
    ];
    world.watch(&[], &meters);
    world.run(100);
    let sent = world.notifications("meter");
    assert_eq!(
        sent.last().unwrap()["items"],
        json!([
            {"id":meters[0],"value":-26.0},
            {"id":meters[1],"value":"-inf"},
            {"id":meters[2],"value":-3.5},
            {"id":meters[3],"value":-20.0},
            {"id":meters[4],"value":"-inf"},
        ])
    );
}

#[test]
fn 音量表_每秒更新約30次_取消後不再查詢() {
    let mut world = World::connected(Matrix::default());
    world.watch(&[GAIN], &["o:ASIO32.OUT/1"]);
    world.run(100);
    world.messages();
    world.run(1000);
    let count = world.notifications("meter").len();
    assert!((29..=31).contains(&count), "{count}");

    world.watch(&[GAIN], &[]);
    world.sent.clear();
    world.run(1000);
    assert_eq!(world.notifications("meter").len(), 0);
    assert!(!world.sent.iter().any(|text| text.contains("Level")));
}

/// 音量表每 33 毫秒查一次；回覆比這更慢時，其他查詢也要輪得到。
#[test]
fn 回覆比音量表更新的間隔慢_仍讀到Matrix改的音量與裝置變化() {
    for delay in [34, 60, 150] {
        let mut world = World::connected(Matrix::default());
        world.watch(&[GAIN], &["o:ASIO32.OUT/1", "i:VAIO1.IN/1"]);
        world.run(100);
        world.matrix.delay = Duration::from_millis(delay);
        world.run(1000);
        world.messages();

        world
            .matrix
            .set_point("VAIO1.IN[1]", "ASIO32.OUT[1]", -12.5, false);
        world.run(1000);
        assert_eq!(world.reported(GAIN), [json!(-12.5)], "{delay}");

        world.matrix.levels.insert("ASIO32.OUT[1]".into(), -3.5);
        world.run(1000);
        assert_ne!(world.notifications("meter"), [Json::Null; 0], "{delay}");

        let removed = Slot::virtual_device(0);
        world.matrix.slots.insert("ASIO32".into(), removed);
        world.run(8000);
        assert_ne!(world.notifications("changed"), [Json::Null; 0], "{delay}");
    }
}

// ---- 啟動參數 ----

#[test]
fn 啟動參數_沒有明確要求就不連真的Matrix() {
    let parse = |arguments: &[&str]| target(arguments.iter().map(|part| (*part).to_owned()));
    let fake = Target {
        port: 50123,
        is_real: false,
    };
    let real = Target {
        port: 6980,
        is_real: true,
    };
    assert_eq!(parse(&["--port", "50123"]), Ok(fake));
    assert_eq!(parse(&["--real"]), Ok(real));
    assert!(parse(&[]).is_err());
    assert!(parse(&["--port", "6980"]).is_err());

    // 從設定頁也不能把測試用的插件改連到真的 Matrix
    let port = |target, port: f64| {
        let values = [("port".to_owned(), SettingValue::Number(port))];
        page::port(target, &values.into()).ok()
    };
    assert_eq!(port(fake, 6980.0), None);
    assert_eq!(port(fake, 50124.0), Some(50124));
    assert_eq!(port(real, 7000.0), Some(7000));
    assert_eq!(page::port(real, &SettingValues::new()), Ok(6980));
}

// ---- 設定頁 ----

/// 設定頁上某一列的值與下方的小字。
fn row<'a>(info: &'a Json, section: usize, name: &str) -> (&'a Json, &'a Json) {
    let rows = info["sections"][section]["rows"].as_array().unwrap();
    let row = rows
        .iter()
        .find(|row| row["name"] == name || row["name"]["key"] == name)
        .unwrap();
    (&row["value"], &row["detail"])
}

/// Windows 插槽和其他插槽查詢與回覆的名稱不同。
#[test]
fn 設定頁_每種輸出都顯示附加的延遲() {
    let mut matrix = Matrix::default();
    matrix.delays.insert("ASIO32.OUT".into(), 12.5);
    matrix.delays.insert("WIN1.OUT".into(), 3.25);
    let mut world = World::new(matrix);
    world.run(4000);
    let info = world.notifications("info").pop().unwrap();
    for (name, delay) in [
        ("Studio DAC ASIO", 12.5),
        ("Monitor (Display Audio)", 3.25),
        ("VAIO1.OUT", 0.0),
    ] {
        assert_eq!(row(&info, 1, name).1["args"]["ms"], delay, "{name}");
    }
}

/// 這時延遲的查詢會得到錯誤，而且回覆的名稱沒有方向；認不得的話會被當成沒有回應。
#[test]
fn 插槽移除_不會被當成離線() {
    let mut world = World::connected(Matrix::default());
    world.run(4000);
    world.messages();
    world.matrix.slots.remove("ASIO32");
    world.run(4000);
    assert_eq!(world.connections(), [""; 0]);
}

#[test]
fn 設定頁_列出引擎與各輸出的狀態_離線後不留舊的數字() {
    let mut matrix = Matrix::default();
    matrix.delays.insert("ASIO32.OUT".into(), 12.5);
    matrix.stopped.insert("WIN1.OUT".into());
    let mut world = World::new(matrix);
    world.run(4000);
    let info = world.notifications("info").pop().unwrap();
    assert_eq!(info["software"], "VB-Audio Matrix 2.0.3.0");
    assert_eq!(info["summary"]["value"], "48 kHz · 1.3 ms");
    assert_eq!(row(&info, 0, "info.sampleRate").0, "48 kHz");
    assert_eq!(row(&info, 0, "info.buffer").0, "64 samples");
    assert_eq!(row(&info, 0, "info.latency").0["args"]["ms"], 1.3);
    assert_eq!(row(&info, 0, "info.masterClock").0, "Studio DAC ASIO");
    let (state, delay) = row(&info, 1, "Studio DAC ASIO");
    assert_eq!(state["key"], "info.running");
    assert_eq!(delay["args"]["ms"], 12.5);
    let (state, delay) = row(&info, 1, "Monitor (Display Audio)");
    assert_eq!(
        (&state["key"], delay),
        (&json!("info.stopped"), &Json::Null)
    );

    world.matrix.offline = true;
    world.run(1000);
    let info = world.notifications("info").pop().unwrap();
    assert_eq!(info["summary"]["value"], "—");
    assert_eq!(row(&info, 0, "info.sampleRate").0, "—");
    assert_eq!(row(&info, 1, "Studio DAC ASIO").0["key"], "info.stopped");
}

#[test]
fn 改連到另一個連接埠_先離線再重新連線且不送出指令() {
    let mut world = World::connected(Matrix::default());
    world.watch(&[GAIN], &[]);
    world.run(100);
    world.messages();
    world.engine.reconnect(world.now);
    world
        .matrix
        .set_point("VAIO1.IN[1]", "ASIO32.OUT[1]", -20.0, false);
    world.run(1000);
    let messages = world.messages();
    let connections: Vec<_> = messages
        .iter()
        .filter(|message| message["method"] == "status")
        .map(|message| message["params"]["connection"].clone())
        .collect();
    assert_eq!(connections, ["offline", "connected"]);
    let state = messages.iter().find(|message| message["method"] == "state");
    assert_eq!(state.unwrap()["params"]["items"][0]["value"], -20.0);
    assert_eq!(world.matrix.take_commands(), Vec::<String>::new());
}

#[test]
fn 聲道名稱_沒有取名時顯示左右或編號() {
    let world = World::connected(Matrix::default());
    let channels = &world.list().sources[1].channels;
    assert_eq!(channels[0].name, Text::new("channel.left").into());
    assert_eq!(
        channels[2].name,
        Text::new("channel.number").arg("number", 3.0).into()
    );
}

// ---- 裝置恢復時自動重啟 ----

#[test]
fn 螢幕關閉後重新亮起_穩定後重啟一次並恢復使用() {
    let mut world = World::connected(Matrix::default());
    world.engine.set_recovery(true);
    world.remove_device("WIN1.OUT", SCREEN);
    world.run(60_000);
    assert_eq!(world.matrix.take_commands(), [""; 0]);
    assert_eq!(world.list().groups[2].availability, Availability::Absent);

    world.return_device("WIN1.OUT", SCREEN);
    world.run(2900);
    assert_eq!(world.matrix.take_commands(), [""; 0]);
    world.run(4000);
    assert_eq!(world.matrix.take_commands(), [RESTART]);
    world.run(60_000);
    assert_eq!(world.connections(), ["restarting", "connected"]);
    assert_eq!(world.list().groups[2].availability, Availability::Active);
    assert_eq!(world.matrix.take_commands(), [""; 0]);
}

#[test]
fn 自動重啟期間Matrix沒有回應_不顯示離線也不再次重啟() {
    let mut world = World::connected(Matrix::default());
    world.engine.set_recovery(true);
    world.remove_device("WIN1.OUT", SCREEN);
    world.run(5000);
    world.return_device("WIN1.OUT", SCREEN);
    world.run_until_restart();
    world.matrix.lose_replies = 2;
    world.run(60_000);
    assert_eq!(world.connections(), ["restarting", "connected"]);
    assert_eq!(world.matrix.take_commands(), [""; 0]);
}

#[test]
fn 裝置斷續出現_穩定後才重啟() {
    let mut world = World::connected(Matrix::default());
    world.engine.set_recovery(true);
    for _ in 0..5 {
        world.remove_device("WIN1.OUT", SCREEN);
        world.run(2500);
        world.return_device("WIN1.OUT", SCREEN);
        world.run(2500);
    }
    assert_eq!(world.matrix.take_commands(), [""; 0]);
    world.run(60_000);
    assert_eq!(world.matrix.take_commands(), [RESTART]);
}

#[test]
fn 輸出與輸入先後回來_只重啟一次() {
    const MICROPHONE: &str = "Microphone (Display Audio)";
    let mut matrix = Matrix::default();
    let slot = Slot {
        inputs: 1,
        ..Slot::windows_output(0, MICROPHONE)
    };
    matrix.slots.insert("WIN2.IN".into(), slot);
    let mut world = World::connected(matrix);
    world.engine.set_recovery(true);
    world.remove_device("WIN1.OUT", SCREEN);
    world.remove_device("WIN2.IN", MICROPHONE);
    world.run(5000);
    world.return_device("WIN1.OUT", SCREEN);
    world.run(2500);
    world.return_device("WIN2.IN", MICROPHONE);
    world.run(2900);
    assert_eq!(world.matrix.take_commands(), [""; 0]);
    world.run(60_000);
    assert_eq!(world.matrix.take_commands(), [RESTART]);
    assert_eq!(world.matrix.stopped.len(), 0);
}

#[test]
fn 重啟後仍沒有執行_說明一次_再次消失又回來才重試() {
    let mut world = World::connected(Matrix::default());
    world.engine.set_recovery(true);
    world.restart_is_useless = true;
    world.remove_device("WIN1.OUT", SCREEN);
    world.run(5000);
    world.return_device("WIN1.OUT", SCREEN);
    world.run(120_000);
    assert_eq!(world.matrix.take_commands(), [RESTART]);
    let notices = world.notifications("notice");
    assert_eq!(notices.len(), 1);
    assert_eq!(
        notices[0]["title"],
        json!({"key":"notice.notRecovered.title","args":{"device":SCREEN}})
    );

    world.remove_device("WIN1.OUT", SCREEN);
    world.run(5000);
    assert_eq!(
        world.notifications("withdraw"),
        [json!({"id": notices[0]["id"]})]
    );
    world.restart_is_useless = false;
    world.return_device("WIN1.OUT", SCREEN);
    world.run(60_000);
    assert_eq!(world.matrix.take_commands(), [RESTART]);
    assert_eq!(world.notifications("notice"), [Json::Null; 0]);
}

#[test]
fn 名稱對不到或對到兩個裝置_不重啟() {
    for returned in [&["Monitor (Other Audio)"][..], &[SCREEN, SCREEN]] {
        let mut world = World::connected(Matrix::default());
        world.engine.set_recovery(true);
        world.remove_device("WIN1.OUT", SCREEN);
        world.run(5000);
        for name in returned {
            world.return_device("WIN1.OUT", name);
        }
        world.run(60_000);
        assert_eq!(world.matrix.take_commands(), [""; 0], "{returned:?}");
    }
}

/// 用 MME 開啟的裝置，Matrix 只有名稱的開頭。
#[test]
fn 名稱被截斷_只對應一個裝置時才重啟() {
    const DEVICE: &str = "Speakers (High Definition Audio Device)";
    const OTHER: &str = "Speakers (High Definition Audio Controller)";
    for (returned, expected) in [(&[DEVICE][..], &[RESTART][..]), (&[DEVICE, OTHER], &[])] {
        let mut matrix = Matrix::default();
        let slot = Slot::windows_output(2, "Speakers (High Definition Audio");
        matrix.slots.insert("WIN1.OUT".into(), slot);
        let mut world = World::connected(matrix);
        world.engine.set_recovery(true);
        world.remove_device("WIN1.OUT", DEVICE);
        world.run(5000);
        for name in returned {
            world.return_device("WIN1.OUT", name);
        }
        world.run(60_000);
        assert_eq!(world.matrix.take_commands(), expected, "{returned:?}");
    }
}

#[test]
fn 沒有開啟自動重啟_不重啟也不查詢Windows裝置() {
    let mut world = World::connected(Matrix::default());
    world.remove_device("WIN1.OUT", SCREEN);
    world.run(5000);
    world.return_device("WIN1.OUT", SCREEN);
    world.run(60_000);
    assert_eq!(world.matrix.take_commands(), [""; 0]);
    assert_eq!(world.windows.device_queries.get(), 0);
}

#[test]
fn 等待穩定時關閉自動重啟_不重啟() {
    let mut world = World::connected(Matrix::default());
    world.engine.set_recovery(true);
    world.remove_device("WIN1.OUT", SCREEN);
    world.run(5000);
    world.return_device("WIN1.OUT", SCREEN);
    world.run(2100);
    world.engine.set_recovery(false);
    world.run(60_000);
    assert_eq!(world.matrix.take_commands(), [""; 0]);
}

#[test]
fn 裝置都在執行_不查詢Windows裝置() {
    let mut world = World::connected(Matrix::default());
    world.engine.set_recovery(true);
    world.run(60_000);
    assert_eq!(world.windows.device_queries.get(), 0);
}

#[test]
fn 裝置回來時使用者手動重啟_不再自動重啟() {
    let mut world = World::connected(Matrix::default());
    world.engine.set_recovery(true);
    world.restart_is_useless = true;
    world.remove_device("WIN1.OUT", SCREEN);
    world.run(5000);
    world.return_device("WIN1.OUT", SCREEN);
    world.run(2100);
    world.engine.run(world.now, "restart").unwrap();
    world.run(60_000);
    assert_eq!(world.matrix.take_commands(), [RESTART]);
}

#[test]
fn 裝置回來時Matrix離線_恢復連線並穩定後才重啟() {
    let mut world = World::connected(Matrix::default());
    world.engine.set_recovery(true);
    world.remove_device("WIN1.OUT", SCREEN);
    world.run(5000);
    world.return_device("WIN1.OUT", SCREEN);
    world.run(2100);
    world.matrix.offline = true;
    world.run(60_000);
    assert_eq!(world.matrix.take_commands(), [""; 0]);
    world.matrix.offline = false;
    world.run(3000);
    assert_eq!(world.matrix.take_commands(), [""; 0]);
    world.run(60_000);
    assert_eq!(world.matrix.take_commands(), [RESTART]);
}

#[test]
fn 使用者停止音訊引擎_不重啟() {
    let mut world = World::connected(Matrix::default());
    world.engine.set_recovery(true);
    world.remove_device("WIN1.OUT", SCREEN);
    world.run(5000);
    world.matrix.running = false;
    world.return_device("WIN1.OUT", SCREEN);
    world.run(60_000);
    assert_eq!(world.matrix.take_commands(), [""; 0]);
}

#[test]
fn 剛開啟時裝置在Windows但沒有執行_重啟一次() {
    let mut world = World::new(Matrix::default());
    world.engine.set_recovery(true);
    world.restart_is_useless = true;
    world.matrix.stopped.insert("WIN1.OUT".into());
    world.return_device("WIN1.OUT", SCREEN);
    world.run(60_000);
    assert_eq!(world.matrix.take_commands(), [RESTART]);
}

/// 沒有消失過，例如使用者在 Matrix 選了無法使用的裝置；查詢失敗也不能當成消失。
#[test]
fn 裝置一直在Windows但停止執行_不重啟() {
    let mut world = World::connected(Matrix::default());
    world.engine.set_recovery(true);
    world.run(5000);
    world.return_device("WIN1.OUT", SCREEN);
    world.matrix.stopped.insert("WIN1.OUT".into());
    world.run(10_000);
    world.windows.fails_queries.set(true);
    world.run(10_000);
    world.windows.fails_queries.set(false);
    world.run(60_000);
    assert_eq!(world.matrix.take_commands(), [""; 0]);
}

#[test]
fn 自動重啟的設定_預設關閉_類型不對時拒絕() {
    let real = Target {
        port: 6980,
        is_real: true,
    };
    let read = |value: Option<SettingValue>| {
        let values = value.map(|value| ("restartOnReturn".to_owned(), value));
        page::settings(real, &values.into_iter().collect()).ok()
    };
    let settings = |recovers| {
        let port = 6980;
        Some(Settings { port, recovers })
    };
    assert_eq!(read(None), settings(false));
    assert_eq!(read(Some(SettingValue::Switch(true))), settings(true));
    assert_eq!(read(Some(SettingValue::Number(1.0))), None);
}
