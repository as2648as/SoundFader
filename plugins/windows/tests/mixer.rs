//! 用假的 Windows 音效與虛擬時間，檢查送給 SoundFader 的內容與對系統的更改。
#![allow(non_snake_case)]

#[path = "support/fake.rs"]
mod fake;

use std::collections::VecDeque;
use std::io::Write;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::{Value as Json, json};
use sf_plugin_windows::audio::{
    Assigned, Event, FormatKind, Program, Provider, SpatialError, SpatialFormat,
};
use sf_plugin_windows::mixer::Mixer;
use sf_plugin_windows::worker::Signals;
use sf_protocol::plugin::Notifier;
use sf_protocol::{
    Availability, Catalog, Choice, Db, Fader, Scope, Set, SetItem, SettingValue, SettingValues,
    Value, Watch,
};

use fake::{FakeAudio, FakeSession, FakeWindows, HEADPHONES, SONIC, SPEAKERS};

const BROWSER: &str = "app:browser.exe@{0.0.0.00000000}.{speakers}";
const CHAT: &str = "app:chat.exe@{0.0.0.00000000}.{speakers}";
const BROWSER_VOLUME: &str = "app:browser.exe@{0.0.0.00000000}.{speakers}:volume";
const BROWSER_MUTE: &str = "app:browser.exe@{0.0.0.00000000}.{speakers}:mute";
const BROWSER_OUTPUT: &str = "app:browser.exe:output";
const CHAT_OUTPUT: &str = "app:chat.exe:output";

impl FakeWindows {
    pub fn set_channels(&mut self, id: &str, channels: usize) {
        let device = self.device(id);
        device.status.channels = channels;
        device.peaks = vec![0.0; channels];
    }

    pub fn remove_device(&mut self, id: &str) {
        self.devices.retain(|device| device.device.id != id);
        self.sessions
            .retain(|_, session| session.session.device != id);
    }

    /// Windows 重建裝置的音訊：所有連線結束，已經取得的介面失效。
    pub fn rebuild(&mut self, id: &str, reopens: usize) {
        self.sessions
            .retain(|_, session| session.session.device != id);
        self.stale.insert(id.to_owned(), reopens);
    }

    /// 某個程序在某個裝置上的連線。
    pub fn session(&mut self, process_id: u32, device: &str) -> &mut FakeSession {
        self.sessions
            .values_mut()
            .find(|session| {
                session.session.process_id == process_id && session.session.device == device
            })
            .expect("沒有這條假連線")
    }
}

fn percent(value: f64) -> Json {
    json!({"key":"volume.percent","args":{"percent":value}})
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
    mixer: Mixer<FakeAudio>,
    windows: Arc<Mutex<FakeWindows>>,
    signals: Arc<Mutex<VecDeque<Event>>>,
    output: Output,
    now: Duration,
    /// 最後一次設定的編號
    batch: u64,
}

impl World {
    fn new(windows: FakeWindows) -> Self {
        let windows = Arc::new(Mutex::new(windows));
        let signals = Arc::new(Mutex::new(VecDeque::new()));
        let output = Output::default();
        let audio = FakeAudio {
            windows: windows.clone(),
            signals: Signals::new({
                let signals = signals.clone();
                move |signal| signals.lock().unwrap().push_back(signal)
            }),
        };
        Self {
            mixer: Mixer::new(audio, Notifier::new(output.clone())),
            windows,
            signals,
            output,
            now: Duration::ZERO,
            batch: 0,
        }
    }

    fn windows(&self) -> MutexGuard<'_, FakeWindows> {
        self.windows.lock().unwrap()
    }

    /// 前進指定的毫秒數，並處理這段時間的通知。
    fn run(&mut self, milliseconds: u64) {
        let end = self.now + Duration::from_millis(milliseconds);
        self.deliver();
        let mut steps = 0;
        while let Some(deadline) = self.mixer.next_deadline().filter(|at| *at <= end) {
            steps += 1;
            assert!(steps < 1000, "同一件工作一直重複");
            self.now = self.now.max(deadline);
            self.mixer.advance(self.now);
            self.deliver();
        }
        self.now = end;
    }

    fn deliver(&mut self) {
        loop {
            let signal = self.signals.lock().unwrap().pop_front();
            let Some(signal) = signal else { return };
            self.mixer.signal(self.now, signal);
        }
    }

    fn signal(&mut self, event: Event) {
        self.signals.lock().unwrap().push_back(event);
        self.deliver();
    }

    /// 程式建立新的連線。
    fn start_program(&mut self, device: &str, process_id: u32, program: &str, playing: bool) {
        let session = self
            .windows()
            .add_session(device, process_id, program, playing);
        self.signal(Event::SessionAdded(session));
    }

    /// Windows 重建裝置的音訊，並通知每條連線都結束了。
    fn rebuild(&mut self, device: &str, reopens: usize, reason: Option<Event>) {
        let ended: Vec<_> = {
            let mut windows = self.windows();
            let ended = windows.sessions.values();
            let ended = ended.filter(|session| session.session.device == device);
            let ended = ended.map(|session| session.session.id).collect();
            windows.rebuild(device, reopens);
            ended
        };
        if let Some(reason) = reason {
            self.signal(reason);
        }
        for id in ended {
            self.signal(Event::SessionChanged(id));
        }
    }

    /// 程式重新建立連線。介面失效時不會有通知。
    fn reconnect(&mut self, device: &str, process_id: u32, program: &str, muted: bool) {
        let session = {
            let mut windows = self.windows();
            let session = windows.add_session(device, process_id, program, true);
            windows.session(process_id, device).status.muted = muted;
            if windows.stale.contains_key(device) {
                return;
            }
            session
        };
        self.signal(Event::SessionAdded(session));
    }

    /// 開始或停止播放。
    fn play(&mut self, process_id: u32, device: &str, playing: bool) {
        let id = {
            let mut windows = self.windows();
            let session = windows.session(process_id, device);
            session.status.playing = playing;
            session.session.id
        };
        self.signal(Event::SessionChanged(id));
    }

    fn set(&mut self, id: &str, value: Value) -> Vec<String> {
        let item = SetItem {
            id: id.to_owned(),
            value,
            create: false,
        };
        self.set_all(vec![item]);
        // 只看目前的回答，不取出訊息
        let output = self.output.0.lock().unwrap();
        let lines = output.split(|byte| *byte == b'\n');
        let messages = lines.filter_map(|line| serde_json::from_slice::<Json>(line).ok());
        let items = messages.filter_map(|it| it["params"]["items"].as_array().cloned());
        items
            .flatten()
            .filter(|item| item["batch"] == self.batch)
            .filter_map(|item| item["reason"]["key"].as_str().map(str::to_owned))
            .collect()
    }

    fn set_all(&mut self, items: Vec<SetItem>) {
        self.batch += 1;
        let batch = self.batch;
        self.mixer.set(self.now, Set { batch, items });
    }

    fn choose(&mut self, id: &str, item: &str) -> Vec<String> {
        self.set(id, Value::Choice(item.to_owned()))
    }

    fn watch(&mut self, items: &[&str], meters: &[&str]) {
        let owned = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect();
        self.mixer.watch(Watch {
            items: owned(items),
            meters: owned(meters),
        });
    }

    fn messages(&mut self) -> Vec<(String, Json)> {
        std::mem::take(&mut *self.output.0.lock().unwrap())
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| {
                let mut message: Json = serde_json::from_slice(line).unwrap();
                let method = message["method"].as_str().unwrap().to_owned();
                (method, message["params"].take())
            })
            .collect()
    }

    fn notifications(&mut self, method: &str) -> Vec<Json> {
        self.messages()
            .into_iter()
            .filter(|(name, _)| name == method)
            .map(|(_, params)| params)
            .collect()
    }

    /// 回報過的項目，依順序。
    fn reported(&mut self) -> Vec<Json> {
        self.notifications("state")
            .iter()
            .filter_map(|state| state["items"].as_array().cloned())
            .flatten()
            .collect()
    }

    fn list(&self) -> Catalog {
        self.mixer.list()
    }

    fn fader(&self, id: &str) -> Option<Fader> {
        self.list().faders.into_iter().find(|fader| fader.id == id)
    }

    /// 裝置的總輸出。
    fn total(&self, device: &str) -> Fader {
        let mut faders = self.list().faders.into_iter();
        let group = format!("device:{device}");
        let total = faders.find(|fader| fader.source.is_none() && fader.group == group);
        total.unwrap()
    }

    fn option(&self, id: &str) -> Option<Choice> {
        self.list()
            .options
            .into_iter()
            .find(|option| option.id == id)
    }

    /// 每支程式的推桿的代號與所在的裝置。
    fn places(&self) -> Vec<(String, String)> {
        self.list()
            .faders
            .into_iter()
            .filter(|fader| fader.source.is_some())
            .map(|fader| (fader.id, fader.group.replace("device:", "")))
            .collect()
    }
}

/// 程式在某個裝置上的推桿代號。
fn on(program: &str, device: &str) -> String {
    format!("app:{program}@{device}")
}

fn place(id: &str, device: &str) -> (String, String) {
    (id.to_owned(), device.to_owned())
}

fn spatial(device: &str) -> String {
    format!("spatial:{device}")
}

// ---- 清單與自動增減 ----

#[test]
fn 列出裝置與程式_沒在播放的程式閒置() {
    let mut world = World::new(FakeWindows::default());
    assert_eq!(
        world.notifications("status"),
        [json!({"connection":"connected"})]
    );
    let catalog = serde_json::to_value(world.list()).unwrap();
    let group = &catalog["groups"][0];
    assert_eq!(group["name"], "Speakers");
    let total = serde_json::to_value(world.total(SPEAKERS)).unwrap();
    assert_eq!(total["range"], json!({"min":-65.25,"max":0.0}));
    assert_eq!(
        serde_json::to_value(world.fader(BROWSER)).unwrap(),
        json!({
            "id": BROWSER,
            "group": format!("device:{SPEAKERS}"),
            "source": "browser.exe",
            "volumes": [BROWSER_VOLUME],
            "mutes": [BROWSER_MUTE],
            "meters": [format!("{BROWSER}:1"), format!("{BROWSER}:2")],
        })
    );
    assert_eq!(
        catalog["sources"][0],
        json!({ "id": "browser.exe", "name": "browser", "icon": "icon:browser.exe:7" })
    );
    let chat = world.fader(CHAT).unwrap();
    assert_eq!(chat.availability, Availability::Idle);
}

#[test]
fn 程式開始與結束音訊連線_推桿自動增減() {
    let mut world = World::new(FakeWindows::default());
    world.messages();
    world.start_program(HEADPHONES, 30, "game.exe", true);
    assert_eq!(world.notifications("changed").len(), 1);
    assert_eq!(
        world.fader(&on("game.exe", HEADPHONES)).unwrap().group,
        format!("device:{HEADPHONES}")
    );

    let id = world.windows().session(30, HEADPHONES).session.id;
    world.windows().sessions.remove(&id);
    world.signal(Event::SessionChanged(id));
    // 程式還在執行，可能只是裝置重建，先等一下
    assert_eq!(world.notifications("changed").len(), 0);
    world.run(300);
    assert_eq!(world.notifications("changed").len(), 1);
    assert_eq!(world.fader(&on("game.exe", HEADPHONES)), None);
}

#[test]
fn 程式停止播放_只回報閒置不更新清單() {
    let mut world = World::new(FakeWindows::default());
    world.messages();
    world.play(10, SPEAKERS, false);
    assert_eq!(
        world.messages(),
        [(
            "state".to_owned(),
            json!({"faders":[{"id":BROWSER,"availability":"idle"}]})
        )]
    );
}

#[test]
fn 裝置新增與移除_群組和預設輸出的項目跟著增減() {
    let mut world = World::new(FakeWindows::default());
    let devices = |world: &World| -> Vec<Option<String>> {
        let option = world.option("defaultDevice").unwrap();
        option.items.into_iter().map(|item| item.group).collect()
    };
    world.windows().add_device("usb", "USB");
    world.signal(Event::DevicesChanged);
    assert_eq!(world.list().groups.len(), 3);
    assert_eq!(devices(&world)[2].as_deref(), Some("device:usb"));

    world.windows().remove_device("usb");
    world.messages();
    world.signal(Event::DevicesChanged);
    assert_eq!(world.notifications("changed").len(), 1);
    assert_eq!(world.list().groups.len(), 2);
    assert_eq!(devices(&world).len(), 2);
}

#[test]
fn 同一程式在多個裝置_各有一支推桿且來源相同() {
    let mut world = World::new(FakeWindows::default());
    world.start_program(HEADPHONES, 10, "browser.exe", false);
    let headphones = on("browser.exe", HEADPHONES);
    assert_eq!(
        world.places(),
        [
            place(BROWSER, SPEAKERS),
            place(&headphones, HEADPHONES),
            place(CHAT, SPEAKERS),
        ]
    );
    let fader = world.fader(&headphones).unwrap();
    assert_eq!(fader.source.as_deref(), Some("browser.exe"));
    let sources = world.list().sources.into_iter().map(|source| source.id);
    assert_eq!(sources.collect::<Vec<_>>(), ["browser.exe", "chat.exe"]);
    let output = world.option(BROWSER_OUTPUT).unwrap();
    assert_eq!(
        output.scope,
        Scope::Source {
            id: "browser.exe".into()
        }
    );
}

#[test]
fn 系統音效_使用翻譯的名稱且不能移動() {
    let mut windows = FakeWindows::default();
    let session = windows.add_session(SPEAKERS, 0, "system-sounds", false);
    windows
        .sessions
        .get_mut(&session.id)
        .unwrap()
        .session
        .program = Program {
        id: "system-sounds".into(),
        name: None,
        icon: None,
    };
    let world = World::new(windows);
    let catalog = serde_json::to_value(world.list()).unwrap();
    let mut sources = catalog["sources"].as_array().unwrap().iter();
    let source = sources.find(|source| source["id"] == "system-sounds");
    assert_eq!(
        source.unwrap()["name"],
        json!({"key":"program.systemSounds"})
    );
    assert_eq!(world.option("app:system-sounds:output"), None);
}

#[test]
fn 取得程式圖示_不存在的代號回覆錯誤() {
    let world = World::new(FakeWindows::default());
    assert!(
        world
            .mixer
            .icon("icon:browser.exe:7")
            .unwrap()
            .decode()
            .is_ok()
    );
    assert!(world.mixer.icon("icon:browser.exe:6").is_err());
}

#[test]
fn 選項的圖示_列出的都取得到_只有預設輸出用強調的顏色() {
    let world = World::new(FakeWindows::default());
    let options = world.list().options;
    let shown: Vec<_> = options
        .iter()
        .filter_map(|option| Some((option.icon.as_ref()?, option.accent)))
        .collect();
    assert!(shown.len() >= 3);
    for (icon, accent) in shown {
        assert!(world.mixer.icon(icon).unwrap().decode().is_ok(), "{icon}");
        assert_eq!(accent, icon == "option:default", "{icon}");
    }
}

// ---- 音量、靜音與音量表 ----

#[test]
fn 設定程式音量_換算成振幅並回報讀回的值() {
    let mut world = World::new(FakeWindows::default());
    world.messages();
    assert_eq!(
        world.set(BROWSER_VOLUME, Value::Level(Db(-20.0))),
        Vec::<String>::new()
    );
    let volume = world.windows().session(10, SPEAKERS).status.volume;
    assert!((volume - 0.1).abs() < 1e-6, "{volume}");
    assert_eq!(
        world.reported(),
        [json!({"batch":1,"id":BROWSER_VOLUME,"value":-20.0,"display":percent(10.0)})]
    );

    world.set(BROWSER_VOLUME, Value::Level(Db(6.0)));
    world.set(BROWSER_MUTE, Value::Switch(true));
    world.set(BROWSER_VOLUME, Value::Level(Db::SILENCE));
    assert_eq!(
        world.reported(),
        [
            json!({"batch":2,"id":BROWSER_VOLUME,"value":0.0,"display":percent(100.0)}),
            json!({"batch":3,"id":BROWSER_MUTE,"value":true}),
            json!({"batch":4,"id":BROWSER_VOLUME,"value":"-inf","display":percent(0.0)}),
        ]
    );
}

#[test]
fn 同一程式有多個程序_一起設定並顯示最大聲的() {
    let mut windows = FakeWindows::default();
    windows.add_session(SPEAKERS, 11, "browser.exe", false);
    windows.session(10, SPEAKERS).status.volume = 0.1;
    windows.session(11, SPEAKERS).status.volume = 0.5;
    let mut world = World::new(windows);
    world.messages();
    world.watch(&[BROWSER_VOLUME], &[]);
    assert_eq!(world.reported()[0]["value"], -6.02);
    world.set(BROWSER_MUTE, Value::Switch(true));
    assert!(world.windows().session(10, SPEAKERS).status.muted);
    assert!(world.windows().session(11, SPEAKERS).status.muted);
}

#[test]
fn 設定裝置音量與靜音_套用裝置的範圍() {
    let mut world = World::new(FakeWindows::default());
    world.messages();
    let volume = format!("device:{SPEAKERS}:volume");
    let mute = format!("device:{SPEAKERS}:mute");
    world.set(&volume, Value::Level(Db(-200.0)));
    world.set(&mute, Value::Switch(true));
    assert_eq!(
        world.reported(),
        [
            json!({"batch":1,"id":volume,"value":-65.25,"display":percent(52.0)}),
            json!({"batch":2,"id":mute,"value":true}),
        ]
    );
}

#[test]
fn 在別處改音量_收到通知就回報有顯示的項目() {
    let mut world = World::new(FakeWindows::default());
    world.watch(&[BROWSER_VOLUME], &[]);
    world.messages();
    let id = {
        let mut windows = world.windows();
        windows.device(SPEAKERS).status.volume = -30.0;
        let session = windows.session(10, SPEAKERS);
        session.status.volume = 0.5;
        session.session.id
    };
    world.signal(Event::DeviceChanged(SPEAKERS.to_owned()));
    world.signal(Event::SessionChanged(id));
    assert_eq!(
        world.reported(),
        [json!({"id":BROWSER_VOLUME,"value":-6.02,"display":percent(50.0)})]
    );
}

#[test]
fn 靜音中的程式新增聲音_只把新的聲音靜音() {
    let mut world = World::new(FakeWindows::default());
    world.watch(&[BROWSER_MUTE], &[]);
    world.set(BROWSER_MUTE, Value::Switch(true));
    world.windows().writes.clear();
    world.messages();

    world.start_program(SPEAKERS, 11, "browser.exe", true);
    assert!(world.windows().session(11, SPEAKERS).status.muted);
    // 其他程式不受影響
    world.start_program(SPEAKERS, 30, "game.exe", true);
    assert_eq!(world.windows().writes, ["session-mute\t3\ttrue"]);
    // 推桿一直顯示靜音，沒有變成沒靜音再變回來
    assert_eq!(world.reported(), Vec::<Json>::new());
    // 同一支推桿，不算照抄別人的
    world.watch(&[BROWSER_MUTE], &[]);
    assert_eq!(world.reported(), [json!({"id":BROWSER_MUTE,"value":true})]);

    // 解除後，之後新增的就不再靜音
    world.set(BROWSER_MUTE, Value::Switch(false));
    world.windows().writes.clear();
    world.start_program(SPEAKERS, 12, "browser.exe", true);
    assert_eq!(world.windows().writes, [""; 0]);
}

#[test]
fn 新增的聲音原本就靜音_不寫入() {
    let mut world = World::new(FakeWindows::default());
    world.set(BROWSER_MUTE, Value::Switch(true));
    world.windows().writes.clear();
    let session = world
        .windows()
        .add_session(SPEAKERS, 11, "browser.exe", true);
    world.windows().session(11, SPEAKERS).status.muted = true;
    world.signal(Event::SessionAdded(session));
    assert_eq!(world.windows().writes, [""; 0]);
}

/// 解除靜音與新增聲音可能同時發生，這時解除的通知還沒處理到。
#[test]
fn 在Windows解除靜音後新增聲音_不再靜音() {
    for is_notified in [true, false] {
        let mut world = World::new(FakeWindows::default());
        world.set(BROWSER_MUTE, Value::Switch(true));
        world.deliver();
        world.windows().writes.clear();
        let id = {
            let mut windows = world.windows();
            let session = windows.session(10, SPEAKERS);
            session.status.muted = false;
            session.session.id
        };
        if is_notified {
            world.signal(Event::SessionChanged(id));
        }
        world.start_program(SPEAKERS, 11, "browser.exe", true);
        assert_eq!(world.windows().writes, [""; 0]);
    }
}

#[test]
fn 靜音中的程式全部關閉後重新開啟_以Windows的值為準() {
    for is_notified in [true, false] {
        let mut world = World::new(FakeWindows::default());
        world.set(BROWSER_MUTE, Value::Switch(true));
        world.deliver();
        world.windows().writes.clear();
        let id = world.windows().session(10, SPEAKERS).session.id;
        world.windows().sessions.remove(&id);
        world.windows().ended.insert(10);
        if is_notified {
            world.signal(Event::SessionChanged(id));
        }
        world.start_program(SPEAKERS, 11, "browser.exe", true);
        assert_eq!(world.windows().writes, [""; 0]);
        assert!(world.fader(BROWSER).is_some());
    }
}

/// 移動後的聲音是新建立的。SoundFader 要知道是照抄哪裡的，才能分辨是不是獨奏造成的。
#[test]
fn 移動靜音中的程式_在新裝置維持靜音並說明照抄的對象一次() {
    let mut world = World::new(FakeWindows::default());
    let moved = format!("{}:mute", on("browser.exe", HEADPHONES));
    world.watch(&[BROWSER_MUTE], &[]);
    world.set(BROWSER_MUTE, Value::Switch(true));
    world.messages();
    world.choose(BROWSER_OUTPUT, HEADPHONES);
    world.run(50);
    let headphones = on("browser.exe", HEADPHONES);
    assert_eq!(world.places()[0], place(&headphones, HEADPHONES));
    assert_eq!(world.fader(&headphones).unwrap().mutes, [&*moved]);
    assert!(world.windows().session(10, HEADPHONES).status.muted);
    let values = world.reported();
    assert!(
        values.iter().all(|item| item["id"] != BROWSER_MUTE),
        "{values:?}"
    );
    world.watch(&[&moved], &[]);
    assert_eq!(
        world.reported(),
        [json!({"id":moved,"value":true,"copiedFrom":BROWSER_MUTE})]
    );
    world.watch(&[&moved], &[]);
    assert_eq!(world.reported(), [json!({"id":moved,"value":true})]);
}

#[test]
fn 新裝置上的聲音本來就靜音_不說是照抄的() {
    let mut world = World::new(FakeWindows::default());
    world.set(BROWSER_MUTE, Value::Switch(true));
    let session = world
        .windows()
        .add_session(HEADPHONES, 11, "browser.exe", true);
    world.windows().session(11, HEADPHONES).status.muted = true;
    world.signal(Event::SessionAdded(session));
    world.messages();
    let mute = format!("{}:mute", on("browser.exe", HEADPHONES));
    world.watch(&[&mute], &[]);
    assert_eq!(world.reported(), [json!({"id":mute,"value":true})]);
}

#[test]
fn 同一程式在兩個裝置只靜音一個_各自沿用() {
    let mut windows = FakeWindows::default();
    windows.add_session(HEADPHONES, 10, "browser.exe", true);
    let mut world = World::new(windows);
    world.set(BROWSER_MUTE, Value::Switch(true));
    world.windows().writes.clear();
    world.start_program(HEADPHONES, 11, "browser.exe", true);
    assert_eq!(world.windows().writes, [""; 0]);
    world.start_program(SPEAKERS, 12, "browser.exe", true);
    assert!(world.windows().session(12, SPEAKERS).status.muted);
}

#[test]
fn 裝置接上時已經有的聲音_不更改靜音() {
    let mut world = World::new(FakeWindows::default());
    world.set(BROWSER_MUTE, Value::Switch(true));
    world.windows().writes.clear();
    {
        let mut windows = world.windows();
        windows.add_device("usb", "USB");
        windows.add_session("usb", 11, "browser.exe", true);
    }
    world.signal(Event::DevicesChanged);
    assert_eq!(world.list().groups.len(), 3);
    assert_eq!(world.windows().writes, [""; 0]);
}

#[test]
fn 啟動時同一程式只有部分靜音_不更改任何設定() {
    let mut windows = FakeWindows::default();
    windows.session(10, SPEAKERS).status.muted = true;
    windows.add_session(SPEAKERS, 11, "browser.exe", true);
    let world = World::new(windows);
    assert_eq!(world.windows().writes, [""; 0]);
}

#[test]
fn 音量表_多條連線取最大值並套用各自的音量() {
    let mut windows = FakeWindows::default();
    windows.add_session(SPEAKERS, 11, "browser.exe", true);
    windows.session(10, SPEAKERS).status.volume = 0.1;
    windows.session(10, SPEAKERS).peaks = vec![1.0, 1.0];
    windows.session(11, SPEAKERS).peaks = vec![0.01];
    windows.session(20, SPEAKERS).status.muted = true;
    let mut world = World::new(windows);
    world.messages();
    let right = format!("device:{SPEAKERS}:2");
    world.watch(
        &[],
        &[&format!("{BROWSER}:1"), &format!("{CHAT}:1"), &right],
    );
    world.mixer.tick_meters();
    assert_eq!(
        world.notifications("meter"),
        [json!({"items":[
            {"id":format!("{BROWSER}:1"),"value":-20.0},
            {"id":format!("{CHAT}:1"),"value":"-inf"},
            {"id":right,"value":-12.04},
        ]})]
    );
}

#[test]
fn 八聲道的裝置_總音量只顯示程式用到的聲道() {
    let mut windows = FakeWindows::default();
    windows.set_channels(HEADPHONES, 8);
    windows.device(HEADPHONES).peaks[5] = 1.0;
    windows.add_session(HEADPHONES, 30, "game.exe", true);
    windows.session(30, HEADPHONES).status.channels = 6;
    let mut world = World::new(windows);
    let meters = world.total(HEADPHONES).meters;
    assert_eq!(meters.len(), 6);
    assert_eq!(
        world
            .fader(&on("game.exe", HEADPHONES))
            .unwrap()
            .meters
            .len(),
        6
    );

    world.messages();
    world.watch(&[], &[&meters[0], &meters[5]]);
    world.mixer.tick_meters();
    assert_eq!(
        world.notifications("meter"),
        [json!({"items":[{"id":meters[0],"value":"-inf"},{"id":meters[5],"value":0.0}]})]
    );
}

/// Windows 對沒在播放的連線回報 0 個聲道。
#[test]
fn 程式停止播放後讀不到聲道數_沿用原本的不更新清單() {
    let mut windows = FakeWindows::default();
    windows.session(10, SPEAKERS).status.channels = 6;
    windows.session(20, SPEAKERS).status.channels = 0;
    let mut world = World::new(windows);
    world.messages();
    let count = |world: &World, id: &str| world.fader(id).unwrap().meters.len();
    assert_eq!(count(&world, CHAT), 2);
    world.windows().session(10, SPEAKERS).status.channels = 0;
    world.play(10, SPEAKERS, false);
    assert_eq!(count(&world, BROWSER), 6);
    assert_eq!(world.notifications("changed").len(), 0);
}

#[test]
fn 八聲道的裝置只播放立體聲或沒有程式_總音量顯示左右聲道() {
    let mut windows = FakeWindows::default();
    windows.set_channels(SPEAKERS, 8);
    windows.set_channels(HEADPHONES, 8);
    let world = World::new(windows);
    assert_eq!(world.total(SPEAKERS).meters.len(), 2);
    assert_eq!(world.total(HEADPHONES).meters.len(), 2);
}

#[test]
fn 裝置改成單聲道_音量表跟著變成一個() {
    let mut world = World::new(FakeWindows::default());
    world.messages();
    world.windows().set_channels(SPEAKERS, 1);
    world.signal(Event::DeviceReset(SPEAKERS.into()));
    world.run(200);
    assert_eq!(world.notifications("changed").len(), 1);
    assert_eq!(world.total(SPEAKERS).meters.len(), 1);
}

#[test]
fn 音量_附上Windows顯示的百分比() {
    let mut windows = FakeWindows::default();
    windows.session(10, SPEAKERS).status.volume = 0.25;
    let mut world = World::new(windows);
    world.messages();
    let volume = format!("device:{SPEAKERS}:volume");
    world.watch(&[&volume, BROWSER_VOLUME, BROWSER_MUTE], &[]);
    assert_eq!(
        world.reported(),
        [
            json!({"id":BROWSER_MUTE,"value":false}),
            json!({"id":BROWSER_VOLUME,"value":-12.04,"display":percent(25.0)}),
            json!({"id":volume,"value":-10.0,"display":percent(52.0)}),
        ]
    );
}

// ---- 移動程式 ----

#[test]
fn 移動播放中的程式_確認後推桿換到新裝置() {
    let mut windows = FakeWindows::default();
    windows.add_session(SPEAKERS, 11, "browser.exe", false);
    let mut world = World::new(windows);
    let option = world.option(BROWSER_OUTPUT).unwrap();
    assert!(option.moves);
    let places: Vec<_> = option.items.into_iter().map(|item| item.group).collect();
    // 「跟隨預設」不代表特定的裝置，其他項目各是一個群組
    assert_eq!(
        places,
        [
            None,
            Some(format!("device:{SPEAKERS}")),
            Some(format!("device:{HEADPHONES}")),
        ]
    );

    world.messages();
    assert_eq!(
        world.choose(BROWSER_OUTPUT, HEADPHONES),
        Vec::<String>::new()
    );
    // 還沒確認之前，推桿留在原處
    assert_eq!(world.places()[0], place(BROWSER, SPEAKERS));
    assert_eq!(world.reported(), Vec::<Json>::new());

    world.run(50);
    // 舊裝置留下的連線不顯示
    assert_eq!(
        world.places(),
        [
            place(&on("browser.exe", HEADPHONES), HEADPHONES),
            place(CHAT, SPEAKERS),
        ]
    );
    assert_eq!(
        world.reported(),
        [json!({"batch":1,"id":BROWSER_OUTPUT,"value":HEADPHONES})]
    );
    // 同一個程式的所有程序一起移動
    assert_eq!(
        world.windows().assigned[&11],
        Assigned::Device(HEADPHONES.to_owned())
    );
}

#[test]
fn 程式沒有移動_逾時後還原指定並說明原因() {
    let mut windows = FakeWindows::default();
    windows.stubborn.insert(10);
    let mut world = World::new(windows);
    world.messages();
    world.choose(BROWSER_OUTPUT, HEADPHONES);
    world.run(1900);
    assert_eq!(world.reported(), Vec::<Json>::new());
    world.run(200);
    assert_eq!(
        world.reported(),
        [json!({"batch":1,"id":BROWSER_OUTPUT,"value":"default","reason":{"key":"error.move"}})]
    );
    assert_eq!(world.windows().assigned[&10], Assigned::Default);
    assert_eq!(world.places()[0], place(BROWSER, SPEAKERS));
}

#[test]
fn 移動期間兩個裝置都有連線_只顯示原本的推桿() {
    let mut windows = FakeWindows::default();
    windows.stubborn.insert(10);
    let mut world = World::new(windows);
    world.choose(BROWSER_OUTPUT, HEADPHONES);
    world.start_program(HEADPHONES, 10, "browser.exe", true);
    assert_eq!(world.places()[0], place(BROWSER, SPEAKERS));
    assert_eq!(world.places().len(), 2);
    world.play(10, SPEAKERS, false);
    assert_eq!(
        world.places()[0],
        place(&on("browser.exe", HEADPHONES), HEADPHONES)
    );
}

#[test]
fn 移動沒在播放的程式_之後在原處播放才說明失敗() {
    let mut windows = FakeWindows::default();
    windows.stubborn.insert(20);
    let mut world = World::new(windows);
    world.messages();
    world.choose(CHAT_OUTPUT, HEADPHONES);
    assert_eq!(
        world.reported(),
        [json!({"batch":1,"id":CHAT_OUTPUT,"value":HEADPHONES})]
    );
    world.run(5000);
    assert_eq!(world.places()[1], place(CHAT, SPEAKERS));

    world.play(20, SPEAKERS, true);
    world.run(300);
    assert_eq!(
        world.reported(),
        [json!({"id":CHAT_OUTPUT,"value":"default","reason":{"key":"error.move"}})]
    );
    assert_eq!(world.windows().assigned[&20], Assigned::Default);
}

#[test]
fn 改回跟隨Windows預設_推桿回到預設裝置() {
    let mut world = World::new(FakeWindows::default());
    world.choose(BROWSER_OUTPUT, HEADPHONES);
    world.run(1000);
    world.messages();
    world.choose(BROWSER_OUTPUT, "default");
    world.run(50);
    assert_eq!(world.places()[0], place(BROWSER, SPEAKERS));
    assert_eq!(
        world.reported(),
        [json!({"batch":2,"id":BROWSER_OUTPUT,"value":"default"})]
    );
}

#[test]
fn 舊裝置上的殘影又開始播放_重新顯示() {
    let mut world = World::new(FakeWindows::default());
    world.choose(BROWSER_OUTPUT, HEADPHONES);
    world.run(1000);
    world.play(10, SPEAKERS, true);
    assert!(world.places().contains(&place(BROWSER, SPEAKERS)));
}

#[test]
fn Windows拒絕移動其中一個程序_全部還原並列為失敗() {
    let mut windows = FakeWindows::default();
    windows.add_session(SPEAKERS, 11, "browser.exe", false);
    windows.protected.insert(11);
    let mut world = World::new(windows);
    assert_eq!(world.choose(BROWSER_OUTPUT, HEADPHONES), ["error.failed"]);
    world.run(3000);
    assert_eq!(world.windows().assigned[&10], Assigned::Default);
    assert_eq!(world.places()[0], place(BROWSER, SPEAKERS));
}

#[test]
fn 指定的裝置被移除_提醒並能改回預設() {
    let mut world = World::new(FakeWindows::default());
    world.choose(BROWSER_OUTPUT, HEADPHONES);
    world.run(1000);
    // 只剩耳機上的連線
    let id = world.windows().session(10, SPEAKERS).session.id;
    world.windows().sessions.remove(&id);
    world.signal(Event::SessionChanged(id));
    world.run(300);
    world.messages();

    world.windows().remove_device(HEADPHONES);
    world.signal(Event::DevicesChanged);
    let notice = &world.notifications("notice")[0];
    assert_eq!(
        notice["title"],
        json!({"key":"notice.stranded.title","args":{"program":"browser"}})
    );
    assert_eq!(
        notice["buttons"][0]["action"],
        json!({"type":"option","id":BROWSER_OUTPUT,"item":"default"})
    );
    // 裝置與推桿都留著，看得出程式在哪裡，也能拖到別的裝置
    let headphones = on("browser.exe", HEADPHONES);
    assert!(world.places().contains(&place(&headphones, HEADPHONES)));
    assert_eq!(missing(&world), [json!("Headphones")]);
    let option = world.option(BROWSER_OUTPUT).unwrap();
    let item = option.items.iter().find(|item| item.id == HEADPHONES);
    let group = format!("device:{HEADPHONES}");
    assert_eq!(item.unwrap().group.as_ref(), Some(&group));
    let volume = format!("{headphones}:volume");
    assert_eq!(world.set(&volume, Value::Level(Db(-9.0))).len(), 1);
    world.messages();
    let default = world.option("defaultDevice").unwrap();
    assert!(default.moves);
    assert!(default.main);
    assert!(!world.option(COMMUNICATIONS).unwrap().main);
    assert_eq!(default.items[0].group, Some(format!("device:{SPEAKERS}")));

    world.choose(BROWSER_OUTPUT, "default");
    assert_eq!(world.windows().assigned[&10], Assigned::Default);
    let messages = world.messages();
    assert!(messages.contains(&("withdraw".to_owned(), json!({"id":BROWSER_OUTPUT}))));
    assert!(messages.contains(&(
        "state".to_owned(),
        json!({"items":[{"batch":3,"id":BROWSER_OUTPUT,"value":"default"}]})
    )));
    assert_eq!(missing(&world), [Json::Null; 0]);
}

/// 不在但仍列出的裝置名稱。
fn missing(world: &World) -> Vec<Json> {
    let groups = world.list().groups.into_iter();
    let missing = groups.filter(|group| group.availability == Availability::Absent);
    missing
        .map(|group| serde_json::to_value(group.name).unwrap())
        .collect()
}

#[test]
fn 開啟前裝置就已經移除_向Windows查名稱_查不到才用通稱_接回後恢復() {
    for (remembered, name) in [
        (Some("USB"), json!("USB")),
        (None, json!({"key":"device.missing"})),
    ] {
        let mut windows = FakeWindows::default();
        windows.assigned.insert(10, Assigned::Device("usb".into()));
        if let Some(name) = remembered {
            windows.remembered.insert("usb".into(), name.into());
        }
        let mut world = World::new(windows);
        assert_eq!(missing(&world), std::slice::from_ref(&name));
        // 改到預設裝置播放的聲音照常列出
        assert!(world.fader(BROWSER).is_some());
        world.messages();
        world.windows().add_device("usb", "USB");
        world.signal(Event::DevicesChanged);
        assert_eq!(world.notifications("changed").len(), 1);
        assert_eq!(missing(&world), [Json::Null; 0]);
        assert_eq!(world.list().groups.len(), 3);
    }
}

#[test]
fn 沒有聲音的程式結束_收回提醒() {
    let mut world = World::new(FakeWindows::default());
    world.choose(BROWSER_OUTPUT, HEADPHONES);
    world.run(1000);
    let id = world.windows().session(10, SPEAKERS).session.id;
    world.windows().sessions.remove(&id);
    world.windows().remove_device(HEADPHONES);
    world.signal(Event::SessionChanged(id));
    world.signal(Event::DevicesChanged);
    world.run(300);
    assert_eq!(world.notifications("notice").len(), 1);
    world.windows().ended.insert(10);
    world.run(6000);
    assert_eq!(world.notifications("withdraw").len(), 1);
}

// ---- 預設裝置與虛擬音效 ----

#[test]
fn 切換預設裝置_以讀回的裝置為準() {
    let mut world = World::new(FakeWindows::default());
    world.messages();
    world.choose("defaultDevice", HEADPHONES);
    assert_eq!(
        world.reported(),
        [json!({"batch":1,"id":"defaultDevice","value":HEADPHONES})]
    );
    world.windows().ignores_default = true;
    world.choose("defaultDevice", SPEAKERS);
    assert_eq!(
        world.reported(),
        [
            json!({"batch":2,"id":"defaultDevice","value":HEADPHONES,"reason":{"key":"error.default"}})
        ]
    );
}

const COMMUNICATIONS: &str = "communicationsDevice";

impl World {
    /// 一般與通訊的預設裝置。
    fn defaults(&self) -> (Option<String>, Option<String>) {
        let windows = self.windows();
        (windows.default.clone(), windows.communications.clone())
    }
}

fn both(general: &str, communications: &str) -> (Option<String>, Option<String>) {
    (Some(general.to_owned()), Some(communications.to_owned()))
}

#[test]
fn 單獨設定通訊裝置_不動預設輸出並回報讀回的裝置() {
    let mut world = World::new(FakeWindows::default());
    let option = world.option(COMMUNICATIONS).unwrap();
    assert_eq!(option.items[1].group, Some(format!("device:{HEADPHONES}")));
    world.messages();
    assert_eq!(world.choose(COMMUNICATIONS, HEADPHONES), [""; 0]);
    assert_eq!(
        world.reported(),
        [json!({"batch":1,"id":COMMUNICATIONS,"value":HEADPHONES})]
    );
    assert_eq!(world.defaults(), both(SPEAKERS, HEADPHONES));
    assert_eq!(
        world.windows().writes,
        [format!("communications-device\t{HEADPHONES}")]
    );
}

/// 三個裝置，通訊裝置原本就和預設輸出不同。
fn separate_defaults() -> World {
    let mut world = World::new(FakeWindows {
        communications: Some(HEADPHONES.into()),
        ..FakeWindows::default()
    });
    world.windows().add_device("usb", "USB");
    world.signal(Event::DevicesChanged);
    world
}

#[test]
fn 改預設輸出_通訊裝置原本不同也一起換() {
    let mut world = separate_defaults();
    world.watch(&[COMMUNICATIONS], &[]);
    world.messages();
    world.choose("defaultDevice", "usb");
    assert_eq!(world.defaults(), both("usb", "usb"));
    assert_eq!(world.reported().len(), 2);
}

#[test]
fn 剛指定過通訊裝置_改預設輸出仍一起換() {
    let mut world = World::new(FakeWindows::default());
    world.choose(COMMUNICATIONS, SPEAKERS);
    world.choose("defaultDevice", HEADPHONES);
    assert_eq!(world.defaults(), both(HEADPHONES, HEADPHONES));
}

#[test]
fn 關閉跟著預設輸出_改預設輸出時通訊裝置不變() {
    let mut world = World::new(FakeWindows::default());
    let values = |value| SettingValues::from([("communicationsFollowDefault".to_owned(), value)]);
    let off = values(SettingValue::Switch(false));
    world.mixer.configure(&off).unwrap();
    world.choose("defaultDevice", HEADPHONES);
    assert_eq!(world.defaults(), both(HEADPHONES, SPEAKERS));
    // 看不懂的設定不套用，維持原本的
    let wrong = values(SettingValue::Number(1.0));
    assert!(world.mixer.configure(&wrong).is_err());
    world.choose("defaultDevice", SPEAKERS);
    world.choose("defaultDevice", HEADPHONES);
    assert_eq!(world.defaults(), both(HEADPHONES, SPEAKERS));
    // 沒有改過的設定是開啟
    world.mixer.configure(&SettingValues::new()).unwrap();
    world.choose("defaultDevice", SPEAKERS);
    world.choose("defaultDevice", HEADPHONES);
    assert_eq!(world.defaults(), both(HEADPHONES, HEADPHONES));
}

#[test]
fn 同時指定兩個預設裝置_不論順序都是指定的結果() {
    for (general, communications) in [
        (HEADPHONES, SPEAKERS),
        (HEADPHONES, HEADPHONES),
        (SPEAKERS, HEADPHONES),
    ] {
        for start in [SPEAKERS, HEADPHONES] {
            for is_general_first in [true, false] {
                let mut world = World::new(FakeWindows {
                    communications: Some(start.into()),
                    ..FakeWindows::default()
                });
                let mut items = [("defaultDevice", general), (COMMUNICATIONS, communications)];
                if !is_general_first {
                    items.reverse();
                }
                let items = items.iter().map(|(id, item)| SetItem {
                    id: (*id).to_owned(),
                    value: Value::Choice((*item).to_owned()),
                    create: false,
                });
                world.set_all(items.collect());
                assert_eq!(
                    world.defaults(),
                    both(general, communications),
                    "{start} {is_general_first}"
                );
            }
        }
    }
}

#[test]
fn 在別處更改或移除通訊裝置_跟著更新() {
    let mut world = World::new(FakeWindows::default());
    world.watch(&[COMMUNICATIONS], &[]);
    world.messages();
    world.windows().communications = Some(HEADPHONES.into());
    world.signal(Event::DevicesChanged);
    assert_eq!(
        world.reported(),
        [json!({"id":COMMUNICATIONS,"value":HEADPHONES})]
    );
    world.windows().remove_device(HEADPHONES);
    world.windows().communications = Some(SPEAKERS.into());
    world.signal(Event::DevicesChanged);
    assert_eq!(world.option(COMMUNICATIONS).unwrap().items.len(), 1);
    assert_eq!(
        world.reported(),
        [json!({"id":COMMUNICATIONS,"value":SPEAKERS})]
    );
    assert_eq!(world.choose(COMMUNICATIONS, HEADPHONES), ["error.device"]);
    assert_eq!(world.windows().writes, [""; 0]);
}

#[test]
fn Windows沒有更改通訊裝置_以讀回的為準並說明原因() {
    let mut world = World::new(FakeWindows {
        ignores_communications: true,
        ..FakeWindows::default()
    });
    world.messages();
    world.choose(COMMUNICATIONS, HEADPHONES);
    assert_eq!(
        world.reported(),
        [
            json!({"batch":1,"id":COMMUNICATIONS,"value":SPEAKERS,"reason":{"key":"error.communications"}})
        ]
    );
    // 跟著換失敗時，預設輸出仍算成功
    world.choose("defaultDevice", HEADPHONES);
    assert_eq!(
        world.reported(),
        [json!({"batch":2,"id":"defaultDevice","value":HEADPHONES})]
    );
}

#[test]
fn 切換虛擬音效_完成後回報並補上重新建立的連線() {
    let mut world = World::new(FakeWindows::default());
    let option = world.option(&spatial(SPEAKERS)).unwrap();
    assert_eq!(
        option.scope,
        Scope::Group {
            id: format!("device:{SPEAKERS}")
        }
    );
    let titles: Vec<_> = option
        .items
        .iter()
        .map(|item| (item.off, item.short_name.clone()))
        .collect();
    assert_eq!(
        titles,
        [(true, None), (false, Some("Windows Sonic".into()))]
    );
    world.messages();
    world.choose(&spatial(SPEAKERS), SONIC);
    // 切換後 Windows 重新建立連線，但沒有通知
    {
        let mut windows = world.windows();
        let old = windows.session(10, SPEAKERS).session.id;
        windows.sessions.remove(&old);
        windows.add_session(SPEAKERS, 10, "browser.exe", true);
    }
    world.run(100);
    assert_eq!(
        world.reported(),
        [json!({"batch":1,"id":spatial(SPEAKERS),"value":SONIC})]
    );
    world.set(BROWSER_VOLUME, Value::Level(Db(-20.0)));
    assert!(world.windows().session(10, SPEAKERS).status.volume < 0.2);
}

/// 四種通知來源：SoundFader、Windows 設定、只有斷線原因，以及三者一起。
#[test]
fn 裝置重建後_程式自己回來且推桿沒有消失過() {
    for source in ["ours", "settings", "reset", "all"] {
        let mut world = World::new(FakeWindows::default());
        let before = world.list();
        if source == "ours" || source == "all" {
            world.choose(&spatial(SPEAKERS), SONIC);
        }
        world.messages();
        let reason = match source {
            "ours" => None,
            "settings" => Some(Event::SpatialChanged(SPEAKERS.into())),
            _ => Some(Event::DeviceReset(SPEAKERS.into())),
        };
        world.rebuild(SPEAKERS, 1, reason);
        assert_eq!(world.places().len(), 2, "{source}");
        world.reconnect(SPEAKERS, 10, "browser.exe", false);
        world.reconnect(SPEAKERS, 20, "chat.exe", false);
        world.windows().writes.clear();
        for _ in 0..200 {
            world.run(50);
            assert_eq!(world.places().len(), 2, "{source}");
        }
        assert_eq!(world.notifications("changed").len(), 0, "{source}");
        assert_eq!(world.list().faders[0].id, before.faders[0].id);
        assert_eq!(world.windows().writes, [""; 0], "重新讀取不能寫入");
    }
}

#[test]
fn 裝置重建後_音量靜音音量表與虛擬音效都能用() {
    let mut world = World::new(FakeWindows::default());
    world.rebuild(SPEAKERS, 1, Some(Event::DeviceReset(SPEAKERS.into())));
    world.reconnect(SPEAKERS, 10, "browser.exe", false);
    world.run(10_000);
    let volume = format!("device:{SPEAKERS}:volume");
    let mute = format!("device:{SPEAKERS}:mute");
    let left = format!("device:{SPEAKERS}:1");
    assert_eq!(world.set(&volume, Value::Level(Db(-20.0))), [""; 0]);
    assert_eq!(world.set(&mute, Value::Switch(true)), [""; 0]);
    assert_eq!(world.set(BROWSER_VOLUME, Value::Level(Db(-20.0))), [""; 0]);
    assert!(world.windows().session(10, SPEAKERS).status.volume < 0.2);
    world.messages();
    world.watch(&[], &[&left, &format!("{BROWSER}:1")]);
    world.mixer.tick_meters();
    assert_eq!(
        world.notifications("meter"),
        [json!({"items":[{"id":left,"value":-6.02},{"id":format!("{BROWSER}:1"),"value":-26.02}]})]
    );
    world.choose(&spatial(SPEAKERS), SONIC);
    world.run(50);
    assert_eq!(
        world.reported(),
        [json!({"batch":4,"id":spatial(SPEAKERS),"value":SONIC})]
    );
}

/// Windows 不一定會通知裝置重建了，也不一定比連線的通知早到。
#[test]
fn 沒有重建的通知_讀到失效時自己重新取得() {
    for lost in [
        Event::DeviceChanged(SPEAKERS.into()),
        Event::SessionChanged(1),
    ] {
        let mut world = World::new(FakeWindows::default());
        world.windows().stale.insert(SPEAKERS.to_owned(), 2);
        world.signal(lost.clone());
        world.run(20_000);
        assert!(world.windows().stale.is_empty(), "{lost:?}");
        assert_eq!(world.places().len(), 2, "{lost:?}");
        assert_eq!(world.mixer.next_deadline(), None);
        assert_eq!(world.set(BROWSER_VOLUME, Value::Level(Db(-20.0))), [""; 0]);
    }
}

#[test]
fn 重新取得太早仍然失效_再試幾次後恢復() {
    let mut world = World::new(FakeWindows::default());
    world.rebuild(SPEAKERS, 4, Some(Event::SpatialChanged(SPEAKERS.into())));
    world.reconnect(SPEAKERS, 10, "browser.exe", false);
    world.messages();
    // 中途裝置清單也變了，讀不到音量的裝置不能因此消失
    world.signal(Event::DevicesChanged);
    assert_eq!(world.list().groups.len(), 2);
    assert!(world.option(&spatial(SPEAKERS)).is_some());
    world.run(5000);
    assert_eq!(world.places()[0], place(BROWSER, SPEAKERS));
    assert_eq!(world.set(BROWSER_VOLUME, Value::Level(Db(-20.0))), [""; 0]);
    assert!(world.windows().session(10, SPEAKERS).status.volume < 0.2);
}

/// 開啟 SoundFader 或插件重新啟動時剛好在重建，之後不會再有通知。
#[test]
fn 啟動時裝置正在重建_重建完成後自己出現且不寫入() {
    let mut windows = FakeWindows::default();
    windows.rebuild(SPEAKERS, 3);
    windows.add_session(SPEAKERS, 10, "browser.exe", true);
    let mut world = World::new(windows);
    assert_eq!(world.list().groups.len(), 1);
    world.messages();
    world.run(5000);
    assert_eq!(world.list().groups.len(), 2);
    assert_eq!(world.places(), [place(BROWSER, SPEAKERS)]);
    assert_eq!(world.notifications("changed").len(), 1);
    assert_eq!(world.windows().writes, [""; 0]);
    assert_eq!(world.set(BROWSER_VOLUME, Value::Level(Db(-20.0))), [""; 0]);
}

#[test]
fn 裝置一直讀不到_試幾次後只等通知且重建的通知到時恢復() {
    let mut windows = FakeWindows::default();
    windows.rebuild(SPEAKERS, 100);
    let mut world = World::new(windows);
    world.run(20_000);
    assert_eq!(world.list().groups.len(), 1);
    assert_eq!(world.mixer.next_deadline(), None);
    let reopened = world.windows().reopened;
    assert!((1..=5).contains(&reopened), "{reopened}");
    world.windows().stale.clear();
    world.signal(Event::DeviceReset(SPEAKERS.into()));
    assert_eq!(world.list().groups.len(), 2);
}

/// 例如音訊服務停止：繼續列出的話，會一直顯示停止前的音量。
#[test]
fn 使用中的裝置一直讀不到_重試期間保留而試完就不列出_恢復後再出現() {
    let mut world = World::new(FakeWindows::default());
    let before = world.list();
    world.rebuild(SPEAKERS, 100, Some(Event::DeviceReset(SPEAKERS.into())));
    world.messages();
    world.run(5000);
    assert_eq!(world.list().groups.len(), 2);
    assert_eq!(world.places().len(), 2);
    world.run(5000);
    assert_eq!(world.list().groups.len(), 1);
    assert_eq!(world.places(), []);
    assert_eq!(world.notifications("changed").len(), 1);
    assert_eq!(world.set(BROWSER_VOLUME, Value::Level(Db(-20.0))).len(), 1);
    assert_eq!(world.mixer.next_deadline(), None);

    world.windows().stale.clear();
    world.signal(Event::DeviceReset(SPEAKERS.into()));
    world.reconnect(SPEAKERS, 10, "browser.exe", false);
    world.reconnect(SPEAKERS, 20, "chat.exe", false);
    let after = world.list();
    let ids = |catalog: &Catalog| {
        let faders = catalog.faders.iter();
        faders.map(|fader| fader.id.clone()).collect::<Vec<_>>()
    };
    assert_eq!(after.groups.len(), 2);
    assert_eq!(ids(&after), ids(&before));
    assert_eq!(world.windows().writes, [""; 0]);
}

#[test]
fn 程式很久才重新連線_期限後先移除且連線時補上() {
    let mut world = World::new(FakeWindows::default());
    world.rebuild(SPEAKERS, 1, Some(Event::DeviceReset(SPEAKERS.into())));
    world.run(2000);
    assert_eq!(world.places().len(), 2);
    world.reconnect(SPEAKERS, 10, "browser.exe", false);
    world.run(20_000);
    // 聊天程式一直沒有回來；之後不再定時讀取，只等通知
    assert_eq!(world.places(), [place(BROWSER, SPEAKERS)]);
    assert_eq!(world.mixer.next_deadline(), None);
    let reopened = world.windows().reopened;
    assert!(reopened <= 5, "{reopened}");
    world.run(3_600_000);
    assert_eq!(world.windows().reopened, reopened);
    world.reconnect(SPEAKERS, 20, "chat.exe", false);
    assert_eq!(world.places().len(), 2);
}

#[test]
fn 重新連線期間程式結束_推桿移除() {
    let mut world = World::new(FakeWindows::default());
    world.windows().ended.insert(20);
    world.rebuild(SPEAKERS, 1, Some(Event::DeviceReset(SPEAKERS.into())));
    world.run(200);
    assert_eq!(world.places(), [place(BROWSER, SPEAKERS)]);
}

#[test]
fn 裝置重建後重新連線_靜音中的維持靜音而解除的不再靜音() {
    for (is_muted, writes) in [(true, &["session-mute\t3\ttrue"][..]), (false, &[])] {
        let mut world = World::new(FakeWindows::default());
        world.set(BROWSER_MUTE, Value::Switch(true));
        world.set(BROWSER_MUTE, Value::Switch(is_muted));
        world.rebuild(SPEAKERS, 1, Some(Event::DeviceReset(SPEAKERS.into())));
        world.run(150);
        world.windows().writes.clear();
        world.reconnect(SPEAKERS, 10, "browser.exe", false);
        world.run(20_000);
        assert_eq!(world.windows().writes, writes);
        // Windows 記得靜音時不必寫入
        world.rebuild(SPEAKERS, 1, Some(Event::DeviceReset(SPEAKERS.into())));
        world.windows().writes.clear();
        world.reconnect(SPEAKERS, 10, "browser.exe", is_muted);
        world.run(20_000);
        assert_eq!(world.windows().writes, [""; 0]);
        world.watch(&[BROWSER_MUTE], &[]);
        assert_eq!(world.reported().last().unwrap()["value"], is_muted);
    }
}

#[test]
fn 重新連線期間解除靜音_程式回來後不會被靜音() {
    let mut world = World::new(FakeWindows::default());
    world.set(BROWSER_MUTE, Value::Switch(true));
    world.rebuild(SPEAKERS, 1, Some(Event::DeviceReset(SPEAKERS.into())));
    world.run(150);
    world.windows().writes.clear();
    world.messages();
    assert_eq!(world.set(BROWSER_MUTE, Value::Switch(false)), [""; 0]);
    assert_eq!(
        world.reported(),
        [json!({"batch":2,"id":BROWSER_MUTE,"value":false})]
    );
    world.reconnect(SPEAKERS, 10, "browser.exe", false);
    world.run(20_000);
    assert_eq!(world.windows().writes, [""; 0]);
}

#[test]
fn 虛擬音效切換失敗_維持原本的格式並說明原因() {
    for (result, reason) in [
        (Some(Err(SpatialError::License)), "error.spatial.license"),
        // Windows 一直沒有回應
        (None, "error.spatial"),
    ] {
        let mut world = World::new(FakeWindows {
            spatial_result: result,
            ..FakeWindows::default()
        });
        world.messages();
        world.choose(&spatial(SPEAKERS), SONIC);
        world.run(3000);
        assert_eq!(
            world.reported(),
            [json!({"batch":1,"id":spatial(SPEAKERS),"value":"off","reason":{"key":reason}})]
        );
    }
}

#[test]
fn 切換格式的結果_不支援只算這個裝置_授權算所有裝置_成功就可以用() {
    let unusable = json!([{
        "in": spatial(SPEAKERS), "item": SONIC, "state": "unusable",
        "note": {"key":"error.spatial.unsupported"},
    }]);
    let license = license(SONIC, None);
    let usable = usable(SPEAKERS, SONIC);
    for (result, expected) in [
        (Err(SpatialError::License), Some(&license)),
        (Err(SpatialError::Unsupported), Some(&unusable)),
        (Err(SpatialError::Denied), None),
        (Err(SpatialError::Failed), None),
        (Ok(()), Some(&usable)),
    ] {
        let mut world = World::new(FakeWindows {
            spatial_result: Some(result),
            ..FakeWindows::default()
        });
        world.messages();
        world.choose(&spatial(SPEAKERS), SONIC);
        world.run(1);
        let states = world.notifications("state");
        assert_eq!(states[0].get("choices"), expected, "{result:?}");
    }
}

#[test]
fn 改選別的才收到前一個格式的結果_只標示前一個且繼續等後來選的() {
    let mut world = World::new(FakeWindows {
        spatial_result: None,
        ..FakeWindows::default()
    });
    world.choose(&spatial(SPEAKERS), SONIC);
    world.choose(&spatial(SPEAKERS), "off");
    world.messages();
    let failed = Err(SpatialError::License);
    world.signal(Event::SpatialFinished(
        SPEAKERS.into(),
        Some(SONIC.into()),
        failed,
    ));
    assert_eq!(
        world.notifications("state"),
        [json!({"choices": license(SONIC, None)})]
    );
    world.signal(Event::SpatialFinished(SPEAKERS.into(), None, Ok(())));
    assert_eq!(
        world.reported(),
        [json!({"batch":2,"id":spatial(SPEAKERS),"value":"off"})]
    );
}

/// 所有裝置都要先取得授權。
fn license(item: &str, command: Option<&str>) -> Json {
    let mut state = json!({
        "in": "spatialFormats", "item": item, "state": "needsAction",
        "label": {"key":"spatial.license"}, "note": {"key":"error.spatial.license"},
    });
    if let Some(command) = command {
        state["command"] = command.into();
    }
    json!([state])
}

fn usable(device: &str, item: &str) -> Json {
    let state = |within: String| json!({"in": within, "item": item, "state": "usable"});
    json!([state("spatialFormats".into()), state(spatial(device))])
}

const ATMOS: &str = "{ATMOS}";
const DTS: &str = "{DTS}";
/// 只有電腦製造商能取得授權
const ULTRA: &str = "{ULTRA}";

fn dolby() -> Provider {
    Provider {
        id: "dolby".into(),
        name: "Dolby Access".into(),
        // 宣告的大小寫和 Windows 的代號可能不同
        formats: vec![ATMOS.to_lowercase()],
        can_open: true,
    }
}

fn dts() -> Provider {
    Provider {
        id: "dts".into(),
        name: "DTS Sound Unbound".into(),
        formats: vec![DTS.into(), ULTRA.into()],
        can_open: true,
    }
}

/// Windows 說每個裝置都支援這些格式，不論有沒有安裝 App。
fn with_formats(providers: Option<Vec<Provider>>) -> World {
    let mut windows = FakeWindows::default();
    for device in &mut windows.devices {
        let formats = &mut device.spatial.as_mut().unwrap().formats;
        for (id, kind) in [
            (ATMOS, FormatKind::App),
            (DTS, FormatKind::App),
            (ULTRA, FormatKind::Manufacturer),
        ] {
            formats.push(SpatialFormat {
                id: id.into(),
                name: Some(id.into()),
                short_name: None,
                kind,
            });
        }
    }
    windows.providers = providers;
    World::new(windows)
}

impl World {
    fn formats(&self, device: &str) -> Vec<String> {
        let items = self.option(&spatial(device)).unwrap().items;
        items.into_iter().map(|item| item.id).collect()
    }

    /// 選一個格式；回傳說明原因的代號，以及項目狀態的改變。
    fn try_format(&mut self, item: &str, result: Result<(), SpatialError>) -> (Json, Json) {
        self.windows().spatial_result = Some(result);
        self.messages();
        assert_eq!(self.choose(&spatial(SPEAKERS), item), [""; 0]);
        self.deliver();
        let states = self.notifications("state");
        let choices = states
            .iter()
            .find_map(|state| state.get("choices").cloned());
        let reported = &states[0]["items"][0];
        (
            json!([reported["value"], reported["reason"]["key"]]),
            choices.unwrap_or_default(),
        )
    }
}

#[test]
fn 提供格式的App有沒有安裝_只列出能用的格式且查詢失敗時照Windows的回答() {
    for (providers, expected) in [
        (Some(vec![]), vec!["off", SONIC]),
        (Some(vec![dolby()]), vec!["off", SONIC, ATMOS]),
        (
            Some(vec![dolby(), dts()]),
            vec!["off", SONIC, ATMOS, DTS, ULTRA],
        ),
        (None, vec!["off", SONIC, ATMOS, DTS, ULTRA]),
    ] {
        let world = with_formats(providers.clone());
        assert_eq!(world.formats(SPEAKERS), expected, "{providers:?}");
        assert_eq!(world.formats(HEADPHONES), expected, "{providers:?}");
    }
}

#[test]
fn 執行中安裝與移除App_清單跟著改變且使用中的格式留著() {
    let mut world = with_formats(Some(vec![]));
    world.messages();
    world.windows().providers = Some(vec![dolby()]);
    world.signal(Event::ProvidersChanged);
    assert_eq!(world.notifications("changed").len(), 1);
    assert_eq!(world.formats(SPEAKERS), ["off", SONIC, ATMOS]);
    world.try_format(ATMOS, Ok(()));
    world.windows().providers = Some(vec![]);
    world.signal(Event::ProvidersChanged);
    assert_eq!(world.formats(SPEAKERS), ["off", SONIC, ATMOS]);
    assert_eq!(world.formats(HEADPHONES), ["off", SONIC]);
}

#[test]
fn 製造商才能授權的格式_預設不列在選單() {
    let world = with_formats(Some(vec![dts()]));
    let option = world.option(&spatial(SPEAKERS)).unwrap();
    let item = |id: &str| {
        let item = option.items.iter().find(|item| item.id == id).unwrap();
        item.hidden
    };
    assert_eq!([item(DTS), item(ULTRA)], [false, true]);
    let other = world.option(&spatial(HEADPHONES)).unwrap();
    assert_eq!(option.display_set, other.display_set);
}

#[test]
fn 沒有授權_維持原本的格式並說明_取得授權後再次選擇就可以用() {
    let mut world = with_formats(Some(vec![dolby(), dts()]));
    world.try_format(SONIC, Ok(()));
    let error = Err(SpatialError::License);
    assert_eq!(
        world.try_format(DTS, error),
        (
            json!([SONIC, "error.spatial.license"]),
            license(DTS, Some("open:dts"))
        )
    );
    // 製造商的授權不能在 App 裡取得，所以沒有開啟 App 的按鈕
    let mut manufacturer = license(ULTRA, None);
    manufacturer[0]["note"] = json!({"key":"error.spatial.manufacturer"});
    assert_eq!(
        world.try_format(ULTRA, error),
        (json!([SONIC, "error.spatial.manufacturer"]), manufacturer)
    );
    // 裝置不支援不是授權問題
    let (reason, state) = world.try_format(ATMOS, Err(SpatialError::Unsupported));
    assert_eq!(reason, json!([SONIC, "error.spatial.unsupported"]));
    assert_eq!(state[0]["state"], "unusable");
    assert_eq!(
        world.try_format(DTS, Ok(())),
        (json!([DTS, null]), usable(SPEAKERS, DTS))
    );
}

#[test]
fn 在Windows換成某個格式_取消它的標示_啟動時讀到的不算() {
    let mut world = with_formats(Some(vec![dolby()]));
    let change = |world: &mut World, format: &str| {
        let mut windows = world.windows();
        windows.device(HEADPHONES).spatial.as_mut().unwrap().current = Some(format.into());
        drop(windows);
        world.messages();
        world.signal(Event::SpatialChanged(HEADPHONES.into()));
        world.notifications("state")
    };
    assert_eq!(
        change(&mut world, ATMOS),
        [json!({"choices": usable(HEADPHONES, ATMOS)})]
    );
    // 通知到了，但格式沒有改變
    assert_eq!(change(&mut world, ATMOS), [Json::Null; 0]);
}

#[test]
fn 開啟提供格式的App_打不開時說明原因且不再提供按鈕_重新安裝後恢復() {
    let mut world = with_formats(Some(vec![dolby()]));
    assert_eq!(world.list().commands[0].id, "open:dolby");
    assert!(world.mixer.command("open:other").is_err());
    let open = world.mixer.command("open:dolby").unwrap();
    assert_eq!(open(), Ok(()));
    assert_eq!(world.windows().writes, ["open\tdolby"]);
    world.messages();

    world.mixer.command_failed("open:dolby");
    let notices = world.notifications("notice");
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0]["title"]["args"]["app"], "Dolby Access");
    assert_eq!(world.list().commands, []);

    world.signal(Event::ProvidersChanged);
    assert_eq!(
        world.notifications("withdraw"),
        [json!({"id": notices[0]["id"]})]
    );
    assert_eq!(world.list().commands[0].id, "open:dolby");
}

#[test]
fn 不認得的Windows版本_只停用移動與切換預設裝置() {
    let mut world = World::new(FakeWindows {
        is_unknown_version: true,
        ..FakeWindows::default()
    });
    assert_eq!(world.option(BROWSER_OUTPUT), None);
    assert_eq!(world.option("defaultDevice"), None);
    assert_eq!(world.option(COMMUNICATIONS), None);
    assert_eq!(
        world.set(BROWSER_MUTE, Value::Switch(true)),
        Vec::<String>::new()
    );
}
