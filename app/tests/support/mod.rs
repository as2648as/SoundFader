//! 用真的插件程式執行主程式：Matrix 插件連到假的 Matrix，Windows 插件接上假的 Windows 音效。
//!
//! 測試只等「看得到的結果」，不等固定的時間；[`WATCHDOG`] 只用來避免卡住。
#![allow(dead_code)]

pub mod updater;

use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};
use sf_api::{ApiError, Client, ConnectionId, HotkeyProblem, Request};
use sf_core::Keys;
use sf_host::{Logs, Timing};
use sf_matrix_sim::{Matrix, Server};
use soundfader_app::hotkeys::{Combo, Keyboard, OpenKeyboard, Waker};
use soundfader_app::hub::{Config, Hub, Port};
use soundfader_app::pick::Picker;
use soundfader_app::tray_link::TrayLink;
use soundfader_app::update::Updater;
use soundfader_app::{pipe, plugins};
use tokio::runtime::Runtime;
use tokio::sync::mpsc;
use windows::Win32::Foundation::{ERROR_IO_PENDING, HANDLE};
use windows::Win32::Storage::FileSystem::FILE_FLAG_OVERLAPPED;
use windows::Win32::System::IO::{DeviceIoControl, OVERLAPPED};
use windows::Win32::System::Ioctl::FSCTL_REQUEST_BATCH_OPLOCK;

const WATCHDOG: Duration = Duration::from_secs(20);

pub const MATRIX: &str = "soundfader.matrix";
pub const WINDOWS: &str = "soundfader.windows";
pub const LAYOUTS: &str = "soundfader.layouts";
pub const STYLES: &str = "soundfader.styles";
pub const SPEAKERS: &str = "{0.0.0.00000000}.{speakers}";
pub const HEADPHONES: &str = "{0.0.0.00000000}.{headphones}";

/// 建置成範例的測試用程式，見 `app/Cargo.toml`。
pub fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("..")
        .join(if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        })
        .join("examples")
        .join(format!("{name}.exe"))
}

/// 只有排法的插件資料夾。測試不執行畫面，內容只用來確認提供的是哪一份。
pub fn write_layouts(dir: &Path, id: &str, script: &str) {
    write_module(dir, id, "layouts", script);
}

/// 只有一種在畫面裡執行的能力；`ability` 是 `layouts` 或 `styles`。
pub fn write_module(dir: &Path, id: &str, ability: &str, script: &str) {
    fs::create_dir_all(dir).unwrap();
    let file = format!("{ability}.js");
    let manifest = json!({
        "id": id, "name": id, "version": "1.0", "protocol": "0.2", ability: file,
    });
    fs::write(dir.join("plugin.json"), manifest.to_string()).unwrap();
    fs::write(dir.join(file), script).unwrap();
}

/// 假的鍵盤：記住登記了哪些快捷鍵，由測試決定按著哪一組。
#[derive(Default)]
pub struct FakeKeyboard {
    state: Mutex<Pressing>,
    changed: Condvar,
}

#[derive(Default)]
struct Pressing {
    registered: BTreeMap<i32, Combo>,
    /// 換成 Y 與 Z 對調的鍵盤配置，例如德文
    is_german: bool,
    /// 別的程式已經使用的按鍵
    taken: Vec<String>,
    down: Option<Combo>,
    pressed: VecDeque<i32>,
    is_in_front: bool,
    is_awake: bool,
    /// 正在使用這個鍵盤的執行緒
    users: usize,
}

fn modifiers(keys: Keys) -> [bool; 4] {
    [keys.ctrl, keys.alt, keys.shift, keys.win]
}

impl Pressing {
    fn combo(&self, keys: Keys) -> Combo {
        let place = match keys.key {
            "KeyY" if self.is_german => "KeyZ",
            "KeyZ" if self.is_german => "KeyY",
            key => key,
        };
        let key = sf_core::KEYS.iter().position(|key| *key == place).unwrap() as u16;
        Combo { keys, key }
    }
}

impl FakeKeyboard {
    fn opener(self: Arc<Self>) -> OpenKeyboard {
        Arc::new(move || {
            self.state.lock().unwrap().users += 1;
            Box::new(KeyboardUser(self.clone()))
        })
    }

    pub fn take(&self, keys: &str) {
        self.state.lock().unwrap().taken.push(keys.to_owned());
    }

    pub fn set_in_front(&self, is_in_front: bool) {
        self.state.lock().unwrap().is_in_front = is_in_front;
    }

    pub fn registered(&self) -> Vec<String> {
        let state = self.state.lock().unwrap();
        let mut keys: Vec<_> = state
            .registered
            .values()
            .map(|combo| combo.keys.to_string())
            .collect();
        keys.sort();
        keys
    }

    /// 有沒有任何執行緒在等按鍵。
    pub fn is_in_use(&self) -> bool {
        self.state.lock().unwrap().users > 0
    }

    /// 登記的都是目前的配置在那個位置的按鍵。
    pub fn follows_layout(&self) -> bool {
        let state = self.state.lock().unwrap();
        let mut registered = state.registered.values();
        registered.len() == 2 && registered.all(|combo| state.combo(combo.keys) == *combo)
    }

    pub fn set_german(&self) {
        self.state.lock().unwrap().is_german = true;
    }

    /// 按著這幾個位置的按鍵；和 Windows 一樣，只看它們在目前的配置是哪個按鍵。
    #[track_caller]
    pub fn press(&self, keys: &str) {
        let mut state = self.state.lock().unwrap();
        let down = state.combo(Keys::parse(keys).unwrap());
        let mut registered = state.registered.iter();
        let slot = registered
            .find(|(_, own)| own.key == down.key && modifiers(own.keys) == modifiers(down.keys));
        let slot = *slot.expect("沒有登記這組快捷鍵").0;
        state.down = Some(down);
        state.pressed.push_back(slot);
        self.changed.notify_all();
    }

    /// 放開其中一個鍵。
    pub fn release(&self) {
        self.state.lock().unwrap().down = None;
    }
}

struct KeyboardUser(Arc<FakeKeyboard>);

impl Drop for KeyboardUser {
    fn drop(&mut self) {
        self.0.state.lock().unwrap().users -= 1;
    }
}

impl Keyboard for KeyboardUser {
    fn key_at(&self, keys: Keys) -> Option<u16> {
        Some(self.0.state.lock().unwrap().combo(keys).key)
    }

    fn register(&mut self, slot: i32, combo: Combo) -> Result<(), HotkeyProblem> {
        let mut state = self.0.state.lock().unwrap();
        let is_same =
            |own: &Combo| own.key == combo.key && modifiers(own.keys) == modifiers(combo.keys);
        if state.taken.contains(&combo.keys.to_string()) || state.registered.values().any(is_same) {
            return Err(HotkeyProblem::Taken);
        }
        state.registered.insert(slot, combo);
        Ok(())
    }

    fn unregister(&mut self, slot: i32) {
        self.0.state.lock().unwrap().registered.remove(&slot);
    }

    fn is_down(&self, combo: Combo) -> bool {
        self.0.state.lock().unwrap().down == Some(combo)
    }

    fn is_in_front(&self) -> bool {
        self.0.state.lock().unwrap().is_in_front
    }

    fn wait(&mut self, limit: Duration) -> Option<i32> {
        let state = self.0.state.lock().unwrap();
        let is_idle = |state: &mut Pressing| state.pressed.is_empty() && !state.is_awake;
        let waited = self.0.changed.wait_timeout_while(state, limit, is_idle);
        let mut state = waited.unwrap().0;
        state.is_awake = false;
        state.pressed.pop_front()
    }

    fn waker(&self) -> Waker {
        let keyboard = self.0.clone();
        Box::new(move || {
            keyboard.state.lock().unwrap().is_awake = true;
            keyboard.changed.notify_all();
        })
    }
}

fn count(calls: &Arc<AtomicUsize>) -> Arc<dyn Fn() + Send + Sync> {
    let calls = calls.clone();
    Arc::new(move || {
        calls.fetch_add(1, Ordering::SeqCst);
    })
}

/// 一份設定、一組插件資料夾與一個假的 Matrix；可以重複開啟主程式。
pub struct World {
    pub server: Server,
    pub dir: PathBuf,
    /// 選檔視窗的答案；沒有時是取消
    pub chosen: Arc<Chosen>,
    pub updater: Option<Arc<dyn Updater>>,
    /// 沒有時和測試用的副本相同，不能登記快捷鍵
    pub keyboard: Option<Arc<FakeKeyboard>>,
    /// 叫出視窗的次數
    pub shown: Arc<AtomicUsize>,
    /// 顯示或隱藏視窗的次數
    pub toggled: Arc<AtomicUsize>,
    pub environment: String,
    /// 執行中的程式
    pub programs: Arc<Mutex<Vec<String>>>,
}

#[derive(Default)]
pub struct Chosen(pub Mutex<Option<PathBuf>>);

impl Picker for Chosen {
    fn image(&self) -> Option<PathBuf> {
        self.0.lock().unwrap().clone()
    }

    fn folder(&self) -> Option<PathBuf> {
        self.image()
    }

    fn save(&self, _: &str) -> Option<PathBuf> {
        self.image()
    }

    fn show(&self, folder: &Path) -> io::Result<()> {
        *self.0.lock().unwrap() = Some(folder.to_owned());
        Ok(())
    }
}

impl World {
    pub fn new(test: &str) -> Self {
        Self::with(test, Matrix::default())
    }

    pub fn with(test: &str, matrix: Matrix) -> Self {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("app")
            .join(test);
        // 上一次測試中斷時，插件可能晚一點才結束
        for _ in 0..100 {
            if !dir.exists() || fs::remove_dir_all(&dir).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let world = Self {
            server: Server::start(matrix).unwrap(),
            dir,
            chosen: Arc::default(),
            updater: None,
            keyboard: None,
            shown: Arc::default(),
            toggled: Arc::default(),
            environment: "SoundFader".to_owned(),
            programs: Arc::default(),
        };
        // 開啟時要換成假 Matrix 的連接埠；沒有換掉就連不上
        world.install("matrix", "soundfader-matrix.exe", &["--port", "1"]);
        let journal = world.dir.join("windows.txt");
        let journal = journal.to_str().unwrap();
        world.install("windows", "soundfader-windows.exe", &["--journal", journal]);
        write_layouts(&world.plugin("layouts"), LAYOUTS, "export default []");
        write_module(
            &world.plugin("styles"),
            STYLES,
            "styles",
            "export default []",
        );
        world
    }

    pub fn install(&self, name: &str, program: &str, arguments: &[&str]) {
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../plugins")
            .join(name);
        let target = self.plugin(name);
        fs::create_dir_all(target.join("locales")).unwrap();
        let built = example(&format!("test-{name}-plugin"));
        fs::copy(&built, target.join(program)).expect("要用 cargo test 一起建置測試用的插件");
        for locale in fs::read_dir(source.join("locales")).unwrap() {
            let locale = locale.unwrap();
            fs::copy(
                locale.path(),
                target.join("locales").join(locale.file_name()),
            )
            .unwrap();
        }
        let manifest = fs::read(source.join("plugin.json")).unwrap();
        let mut manifest: Json = serde_json::from_slice(&manifest).unwrap();
        manifest["run"] = json!([&[program], arguments].concat());
        for ability in ["layouts", "styles"] {
            if let Some(file) = manifest[ability].as_str() {
                fs::write(target.join(file), "export default []").unwrap();
            }
        }
        fs::write(target.join("plugin.json"), manifest.to_string()).unwrap();
    }

    pub fn plugin(&self, name: &str) -> PathBuf {
        self.dir.join("plugins").join(name)
    }

    /// 開啟主程式，並像視窗一樣訂閱狀態。第一次開啟時加入 Matrix，測試才有它的推桿。
    pub fn open(&self) -> App {
        let is_new = !self.dir.join("data/settings.json").exists();
        let mut app = self.open_plain();
        if is_new {
            app.run("plugin.enable", json!({ "id": MATRIX }));
            // 存好之前就強制結束的話，下次開啟不會啟用
            app.until(|_| self.has_saved_plugin(MATRIX));
        }
        app
    }

    /// 存檔裡的插件是不是已經啟用。
    pub fn has_saved_plugin(&self, plugin: &str) -> bool {
        let text = fs::read(self.dir.join("data/settings.json")).unwrap_or_default();
        let settings: Json = serde_json::from_slice(&text).unwrap_or_default();
        let enabled = settings["plugins"].as_array();
        enabled.is_some_and(|ids| ids.iter().any(|id| id == plugin))
    }

    /// 照使用者實際開啟的樣子，不加入 Matrix。
    pub fn open_plain(&self) -> App {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let (sender, seen) = mpsc::unbounded_channel();
        let logs = Logs::open(self.dir.join("data/logs"));
        let (hub, window) = runtime.block_on(async {
            let hub = Hub::start(Config {
                logs: logs.clone(),
                environment: self.environment.clone(),
                data: self.dir.join("data"),
                plugins: plugins::builtin(&self.dir.join("plugins"), Some(self.server.port())),
                timing: Timing::default(),
                picker: self.chosen.clone(),
                updater: self.updater.clone(),
                keyboard: self.keyboard.clone().map(FakeKeyboard::opener),
                show_window: count(&self.shown),
                toggle_window: count(&self.toggled),
                programs: Arc::new({
                    let programs = self.programs.clone();
                    move || programs.lock().unwrap().clone()
                }),
            })
            .unwrap();
            let window = hub.connect(Client::Window, Box::new(TestPort(sender)));
            let window = window.await.unwrap();
            pipe::start(&hub, &self.dir.join("data"), logs.log("connections"));
            (hub, window)
        });
        let mut app = App {
            runtime,
            logs,
            hub,
            window,
            seen,
            state: Json::Null,
            frames: Vec::new(),
            notes: Vec::new(),
            last_request: 0,
        };
        app.state = app.run("state.subscribe", json!({}));
        app
    }

    /// 送給假 Matrix 的設定與指令；查詢不算。
    pub fn matrix_writes(&self) -> Vec<String> {
        self.server.matrix().take_commands()
    }

    /// 到目前為止對假 Windows 音效的寫入。
    pub fn windows_writes(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join("windows.txt"))
            .unwrap_or_default()
            .lines()
            .filter_map(|line| Some(line.strip_prefix("write\t")?.to_owned()))
            .collect()
    }

    /// 程式出現或結束，例如 `start` 加上裝置、程序編號與執行檔。
    pub fn windows_event(&self, fields: &[&str]) {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join("windows.txt"))
            .unwrap();
        let line = format!("event\t{}\n", fields.join("\t"));
        file.write_all(line.as_bytes()).unwrap();
    }

    #[track_caller]
    pub fn assert_no_writes(&self) {
        assert_eq!(self.matrix_writes(), [""; 0]);
        assert_eq!(self.windows_writes(), [""; 0]);
    }
}

impl App {
    /// 像系統匣一樣連到同一個主程式。
    pub fn tray(&self) -> TrayLink {
        let connected = TrayLink::connect(&self.hub);
        self.runtime.block_on(connected).unwrap()
    }
}

/// 停住一個檔案的下一次存檔，像磁碟很久沒有回應；丟棄後才會繼續。
///
/// 使用 Windows 的 oplock：別人要開啟這個檔案時，會等到我們放開。不占用處理器，也不增加磁碟的負擔。
pub struct Stall {
    file: fs::File,
    /// 有人在等時由系統填入結果
    status: &'static AtomicUsize,
}

impl Stall {
    /// `name` 是 `layout`、`settings`、`messages` 或 `session`。
    pub fn new(world: &World, name: &str) -> Self {
        Self::on(&world.dir.join(format!("data/{name}.json.tmp")))
    }

    /// 停住這個檔案的下一次開啟。
    pub fn on(file: &Path) -> Self {
        let limit = Instant::now() + WATCHDOG;
        loop {
            // 剛好正在存檔時不能用，等它寫完
            if let Some(stall) = Self::take(file) {
                return stall;
            }
            assert!(Instant::now() < limit, "停不住 {file:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn take(draft: &Path) -> Option<Self> {
        let mut options = OpenOptions::new();
        options.create(true).truncate(false).write(true);
        options.custom_flags(FILE_FLAG_OVERLAPPED.0);
        let file = options.open(draft).ok()?;
        // 放開檔案後系統仍可能寫入，所以不收回
        let asked: *mut OVERLAPPED = Box::leak(Box::default());
        // SAFETY: 檔案還開著，而且 `asked` 一直有效。
        let result = unsafe {
            DeviceIoControl(
                HANDLE(file.as_raw_handle()),
                FSCTL_REQUEST_BATCH_OPLOCK,
                None,
                0,
                None,
                0,
                None,
                Some(asked),
            )
        };
        let is_taken = result.is_err_and(|error| error.code() == ERROR_IO_PENDING.to_hresult());
        // SAFETY: `Internal` 對齊而且一直有效，之後只當成原子變數讀取。
        let status = unsafe { AtomicUsize::from_ptr(&raw mut (*asked).Internal) };
        is_taken.then_some(Self { file, status })
    }

    /// 已經有人要寫這個檔案，正在等。
    pub fn is_waiting(&self) -> bool {
        self.status.load(Ordering::Acquire) != STATUS_PENDING
    }
}

/// 還沒有人要開啟檔案。
const STATUS_PENDING: usize = 0x103;

enum Seen {
    Reply(u64, Result<Json, ApiError>),
    Notify(String, Json),
    Frame(Instant, Vec<u8>),
}

struct TestPort(mpsc::UnboundedSender<Seen>);

impl Port for TestPort {
    fn reply(&self, id: u64, result: Result<Json, ApiError>) {
        let _ = self.0.send(Seen::Reply(id, result));
    }

    fn notify(&self, method: &str, params: Json) {
        let _ = self.0.send(Seen::Notify(method.to_owned(), params));
    }

    fn meters(&self, frame: &[u8]) {
        let _ = self.0.send(Seen::Frame(Instant::now(), frame.to_vec()));
    }
}

pub struct App {
    runtime: Runtime,
    pub logs: Logs,
    hub: Hub,
    window: ConnectionId,
    seen: mpsc::UnboundedReceiver<Seen>,
    /// 合併變更後的完整狀態
    pub state: Json,
    pub frames: Vec<(Instant, Vec<u8>)>,
    /// 狀態變更以外的通知
    pub notes: Vec<(String, Json)>,
    last_request: u64,
}

impl App {
    fn next(&mut self) -> Option<(u64, Result<Json, ApiError>)> {
        let seen = self.receive(WATCHDOG).expect("等不到預期的結果");
        self.take(seen)
    }

    fn receive(&mut self, limit: Duration) -> Option<Seen> {
        let seen = self
            .runtime
            .block_on(async { tokio::time::timeout(limit, self.seen.recv()).await });
        seen.ok().map(|seen| seen.expect("主程式提早結束"))
    }

    fn take(&mut self, seen: Seen) -> Option<(u64, Result<Json, ApiError>)> {
        match seen {
            Seen::Reply(id, result) => return Some((id, result)),
            Seen::Frame(at, frame) => self.frames.push((at, frame)),
            Seen::Notify(method, params) if method == "state.changed" => {
                merge(&mut self.state, &params);
            }
            Seen::Notify(method, params) => self.notes.push((method, params)),
        }
        None
    }

    /// 畫面依編號取得插件的檔案；沒有開放時是 `None`。
    pub fn module(&self, plugin: &str, ability: &str, load: &Json) -> Option<String> {
        let content = self
            .hub
            .modules()
            .get(&format!("/{plugin}/{ability}/{load}"))?;
        Some(String::from_utf8(content.to_vec()).unwrap())
    }

    /// 送出後不等結果。
    pub fn send(&mut self, method: &str, params: Json) -> u64 {
        self.last_request += 1;
        let id = self.last_request;
        let request = Request {
            id,
            method: method.to_owned(),
            params: Some(params),
        };
        self.hub.request(self.window, request);
        id
    }

    pub fn call(&mut self, method: &str, params: Json) -> Result<Json, ApiError> {
        let id = self.send(method, params);
        loop {
            if let Some((reply, result)) = self.next()
                && reply == id
            {
                return result;
            }
        }
    }

    pub fn run(&mut self, method: &str, params: Json) -> Json {
        self.call(method, params).unwrap()
    }

    /// 等到畫面收到 `method` 這種通知，回傳它的內容。
    pub fn note(&mut self, method: &str) -> Json {
        loop {
            if let Some(at) = self.notes.iter().position(|(name, _)| name == method) {
                return self.notes.remove(at).1;
            }
            self.next();
        }
    }

    /// 電腦鎖定或進入睡眠。
    pub fn leave_computer(&self) {
        self.hub.release_pads();
    }

    /// 等到狀態符合條件。條件也可以是軟體那一邊的值，它改變時不會有通知，所以要反覆確認。
    #[track_caller]
    pub fn until(&mut self, is_ready: impl Fn(&Json) -> bool) {
        let limit = Instant::now() + WATCHDOG;
        while !is_ready(&self.state) {
            assert!(Instant::now() < limit, "狀態一直不符合{}", self.summary());
            if let Some(seen) = self.receive(Duration::from_millis(5)) {
                self.take(seen);
            }
        }
    }

    fn summary(&self) -> String {
        let mut text = String::new();
        for plugin in entries(&self.state, "plugins") {
            text += &format!("\n{} {}", plugin["id"], plugin["state"]);
        }
        for fader in entries(&self.state, "faders") {
            text += "\n";
            for field in [
                "id",
                "plugin",
                "group",
                "defaultNames",
                "db",
                "mute",
                "enabled",
                "availability",
            ] {
                text += &format!("{field}={} ", fader[field]);
            }
        }
        text
    }

    /// 等到再收到幾筆即時電平，用來確認這段時間沒有發生別的事。
    pub fn frames(&mut self, count: usize) {
        let end = self.frames.len() + count;
        while self.frames.len() < end {
            self.next();
        }
    }

    /// 兩個插件都連線，而且所有推桿都能操作。裝置不在的群組不算。
    #[track_caller]
    pub fn until_ready(&mut self, matrix_faders: usize) {
        self.until(|state| {
            let faders = entries(state, "faders");
            let of = |plugin: &str| {
                let own = faders.iter().filter(|fader| fader["plugin"] == plugin);
                own.filter(|fader| fader["enabled"] == true).count()
            };
            let masters = entries(state, "groups")
                .iter()
                .filter(|group| group["plugin"] == MATRIX && group["availability"] != "absent")
                .count();
            // 假的 Windows 音效有兩個裝置與兩個程式
            of(MATRIX) == masters + matrix_faders && of(WINDOWS) == 4
        });
    }

    /// 像畫面一樣訂閱所有推桿的即時電平。
    pub fn watch_meters(&mut self) -> Json {
        let faders: Vec<String> = self.state["faders"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        self.run(
            "meters.subscribe",
            json!({ "faders": faders, "format": "binary" }),
        )
    }

    /// 插件已經找完接通的路由。
    pub fn until_searched(&mut self) {
        self.until(|state| {
            let plugin = &state["plugins"][MATRIX];
            plugin["listed"] == true && plugin["searching"] == false
        });
    }

    pub fn group(&self, name: &str) -> String {
        let groups = entries(&self.state, "groups");
        let group = groups.iter().find(|group| group["defaultName"] == name);
        let group = group.unwrap_or_else(|| panic!("沒有群組 {name}"));
        group["id"].as_str().unwrap().to_owned()
    }

    /// 群組裡某個名稱的推桿。
    /// 群組的總輸出。
    pub fn master(&self, group: &str) -> String {
        let group = self.group(group);
        let faders = entries(&self.state, "faders");
        let mut faders = faders.iter();
        let master = faders.find(|it| it["group"] == *group && it["master"] == true);
        master.unwrap()["id"].as_str().unwrap().to_owned()
    }

    pub fn fader(&self, name: &str, group: &str) -> String {
        let group = self.group(group);
        let faders = entries(&self.state, "faders");
        let fader = faders
            .iter()
            .find(|fader| fader["group"] == *group && fader["defaultNames"] == json!([name]));
        let fader = fader.unwrap_or_else(|| panic!("沒有推桿 {name}"));
        fader["id"].as_str().unwrap().to_owned()
    }

    /// 像畫面重新載入：新的連線取代原本的，再重新取得完整狀態。
    pub fn reload(&mut self) {
        let (sender, seen) = mpsc::unbounded_channel();
        self.hub.disconnect(self.window);
        let connected = self.hub.connect(Client::Window, Box::new(TestPort(sender)));
        self.window = self.runtime.block_on(connected).unwrap();
        self.seen = seen;
        self.frames.clear();
        self.state = self.run("state.subscribe", json!({}));
    }

    /// 畫面程序結束，連線跟著中斷。回傳要不要自動重新載入，要的話就像新的畫面一樣重新連上。
    pub fn fail_page(&mut self, reopens: bool) -> bool {
        self.hub.disconnect(self.window);
        let reloads = self.runtime.block_on(self.hub.page_failed(reopens));
        let reloads = reloads.expect("程式還沒有結束");
        if reloads && !reopens {
            self.reload();
        }
        reloads
    }

    pub fn hub(&self) -> &Hub {
        &self.hub
    }

    /// 正常關閉。回傳接著要不要安裝更新。
    pub fn close(self) -> bool {
        let installs = self.runtime.block_on(self.hub.shutdown(true));
        self.runtime.shutdown_timeout(WATCHDOG);
        installs
    }

    /// 正在結束時又要求一次，例如按了關閉後 Windows 接著關機；第二次完成時執行 `check`。
    pub fn close_twice(self, check: impl FnOnce()) {
        let second = async {
            self.hub.shutdown(false).await;
            check();
        };
        self.runtime
            .block_on(async { tokio::join!(self.hub.shutdown(true), second) });
        self.runtime.shutdown_timeout(WATCHDOG);
    }

    /// 像被工作管理員強制結束：沒有機會還原與存檔，插件也一起結束。
    pub fn kill(self) {
        self.runtime.shutdown_timeout(WATCHDOG);
    }
}

pub fn entries<'a>(state: &'a Json, collection: &str) -> Vec<&'a Json> {
    let entries = state[collection].as_object();
    entries.map_or_else(Vec::new, |entries| entries.values().collect())
}

/// 和介面相同的合併方式：依識別碼的集合只送有變的項目，`null` 是移除；其他欄位整份換掉。
fn merge(state: &mut Json, change: &Json) {
    if state.is_null() {
        return;
    }
    assert_eq!(change["rev"], state["rev"].as_u64().unwrap() + 1);
    state["rev"] = change["rev"].clone();
    for (name, value) in change["state"].as_object().unwrap() {
        let wholes = [
            "groupOrder",
            "main",
            "layoutShared",
            "sources",
            "settings",
            "access",
            "update",
            "undoSteps",
            "features",
        ];
        if wholes.contains(&name.as_str()) {
            state[name] = value.clone();
            continue;
        }
        let record = state[name].as_object_mut().unwrap();
        for (id, entry) in value.as_object().unwrap() {
            if entry.is_null() {
                record.remove(id);
            } else {
                record.insert(id.clone(), entry.clone());
            }
        }
    }
}
