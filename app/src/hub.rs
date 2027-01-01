//! 把控制接口、插件管理員與存檔接起來。
//!
//! 所有事情都在同一個 task 依序處理：先執行完一次操作的所有 [`Output`]，才處理下一件事。
//! 需要等待的工作 (插件的回覆、停止插件、存檔) 放在別的地方，完成後再把結果送回來。

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::future::{Future, poll_fn};
use std::io;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::Poll;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value as Json, json};
use sf_api::{
    Api, ApiError, AppAction, Client, ConnectionId, ErrorCode, File, HotkeyEvent, MeterFormat,
    ModuleFile, ModuleProblem, Output, PluginRequest, Remembered, Request, SessionFile, Settings,
    Time, UpdateAction, UpdateEvent,
};
use sf_core::{Id, Phase, PluginEvent};
use sf_host::{
    End, Log, Logs, PackageError, Plugin, PluginHost, PluginMessage, PluginPackage, Timing,
};
use sf_protocol::{Ability, GetIcon, Manifest, SettingValue};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::AbortHandle;
use tokio::time::{Instant, MissedTickBehavior, interval, sleep_until};

use crate::hotkeys::{Hotkeys, OpenKeyboard};
use crate::links::Links;
use crate::modules::Modules;
use crate::pick::Picker;
use crate::pipe;
use crate::plugins::{self, Arrived, Installed, Keeper, ask, load_failure, translate};
use crate::saver::{Saved, Saver};
use crate::storage::{Content, Converted, SavedViews, Storage, VERSION, WindowPlace};
use crate::texts;
use crate::update::Updater;
use crate::{backdrop, diagnostics, external, running};

/// 最久多久重新看一次有沒有到期的事。
const LONGEST_SLEEP: Duration = Duration::from_secs(30);
const METER_INTERVAL: Duration = Duration::from_millis(33);
/// 變更後多久存檔。
const SAVE_DELAY: Duration = Duration::from_millis(500);
/// 結束或停用插件前，最多等多久讓送出的設定與操作得到結果。
const SETTLE_LIMIT: Duration = Duration::from_millis(1500);
/// 結束程式時，從開始結束起最多等多久讓檔案寫完。
const SAVE_LIMIT: Duration = Duration::from_secs(5);
/// 畫面連續失敗幾次以後不再自動重新載入。
const MAX_RELOADS: u32 = 3;
/// 畫面這麼久沒有再失敗，就重新計算次數。
const STABLE: Duration = Duration::from_secs(5 * 60);
/// 還沒處理的插件訊息上限；超過時暫停讀取插件。
const MAX_WAITING: usize = 256;
/// 結束程式時，最多等多久讓紀錄檔寫完。
const LOG_LIMIT: Duration = Duration::from_secs(1);

pub struct Config {
    pub data: PathBuf,
    pub logs: Logs,
    /// 放進診斷資料的執行環境
    pub environment: String,
    pub plugins: Vec<Installed>,
    pub timing: Timing,
    pub picker: Arc<dyn Picker>,
    /// 沒有時不提供更新
    pub updater: Option<Arc<dyn Updater>>,
    /// 沒有時不登記在其他程式中也有效的快捷鍵，並說明不能使用
    pub keyboard: Option<OpenKeyboard>,
    /// 叫出視窗並帶到最上層；不能等它完成
    pub show_window: Arc<dyn Fn() + Send + Sync>,
    /// 顯示或隱藏視窗；不能等它完成
    pub toggle_window: Arc<dyn Fn() + Send + Sync>,
    /// 執行中的程式的執行檔名稱
    pub programs: Arc<dyn Fn() -> Vec<String> + Send + Sync>,
}

/// 一條連線的另一端，例如視窗。內容會依序送達。
pub trait Port: Send + 'static {
    fn reply(&self, id: u64, result: Result<Json, ApiError>);
    fn notify(&self, method: &str, params: Json);
    /// 二進位格式的即時電平。
    fn meters(&self, frame: &[u8]);
}

enum Input {
    Connect(
        Client,
        Box<dyn Port>,
        oneshot::Sender<Result<ConnectionId, ApiError>>,
    ),
    Disconnect(ConnectionId),
    Request(ConnectionId, Request),
    /// 插件對要求的回覆；數字是送出時的 [`Slot::epoch`]
    Answer(String, u64, Box<PluginEvent>),
    Finish(u64, Result<Json, ApiError>),
    WindowMoved(WindowPlace),
    /// 選好背景圖片；`None` 是取消
    ImageChosen(u64, io::Result<Option<String>>),
    /// 選好外部插件的資料夾
    FolderChosen(u64, Option<PathBuf>),
    /// 已經複製到插件區
    Added(u64, Result<Box<Installed>, ApiError>),
    /// 檔案和使用者同意時不同
    Unapproved(String),
    /// 檔案已經刪除
    Removed(u64, String, io::Result<()>),
    Update(UpdateEvent),
    Saved(Saved),
    PageFailed(bool, oneshot::Sender<bool>),
    PageAnswered,
    PageStuck,
    SkipViews,
    ReleasePads,
    WindowShown,
    /// 這些插件控制的軟體正在執行
    SoftwareFound(Vec<String>),
    Hotkey(HotkeyEvent),
    Shutdown(bool, oneshot::Sender<bool>),
}

/// 送出操作的入口，可以複製到其他執行緒使用。
#[derive(Clone)]
pub struct Hub {
    inputs: mpsc::UnboundedSender<Input>,
    settings: watch::Receiver<Settings>,
    remembered: watch::Receiver<Remembered>,
    modules: Modules,
    has_views: watch::Receiver<bool>,
    window: Option<WindowPlace>,
}

impl Hub {
    /// 讀取存檔並啟動插件。要在 tokio runtime 內呼叫。
    pub fn start(config: Config) -> io::Result<Self> {
        let (sender, received) = mpsc::unbounded_channel();
        let worker = Worker::new(config, sender.clone())?;
        let hub = Self {
            inputs: sender,
            settings: worker.settings.subscribe(),
            remembered: worker.remembered.subscribe(),
            modules: worker.modules.clone(),
            has_views: worker.has_views.subscribe(),
            window: worker.window,
        };
        tokio::spawn(worker.run(received));
        Ok(hub)
    }

    /// 目前的設定，改變時會收到通知。視窗與系統匣依它調整。
    pub fn settings(&self) -> watch::Receiver<Settings> {
        self.settings.clone()
    }

    pub fn remembered(&self) -> watch::Receiver<Remembered> {
        self.remembered.clone()
    }

    /// 目前開放給畫面的插件檔案。
    pub fn modules(&self) -> &Modules {
        &self.modules
    }

    /// 目前有沒有載入外部的排法、樣式或小工具。它們和畫面在一起執行，可能讓畫面停住。
    pub fn has_views(&self) -> watch::Receiver<bool> {
        self.has_views.clone()
    }

    /// 畫面程序結束了，包含停住後由主程式結束的。回傳要不要自動重新載入；程式正在結束時是 `None`。
    ///
    /// 第一次照常載入；接著又失敗時，先不載入外部的排法、樣式與小工具。`reopens` 是要整個程式重新開啟才能恢復。
    pub async fn page_failed(&self, reopens: bool) -> Option<bool> {
        let (reply, decided) = oneshot::channel();
        let _ = self.inputs.send(Input::PageFailed(reopens, reply));
        decided.await.ok()
    }

    /// 畫面已經正常顯示。
    pub fn page_answered(&self) {
        let _ = self.inputs.send(Input::PageAnswered);
    }

    /// 結束程式時畫面停住了，下次先不載入外部的排法、樣式與小工具。
    pub fn page_stuck(&self) {
        let _ = self.inputs.send(Input::PageStuck);
    }

    /// 電腦鎖定或進入睡眠，收不到按鍵放開：放開所有「按住」的按鈕。
    pub fn release_pads(&self) {
        let _ = self.inputs.send(Input::ReleasePads);
    }

    /// 使用者要求先不使用外部的排法、樣式與小工具，重新開啟後仍然有效。
    pub fn skip_views(&self) {
        let _ = self.inputs.send(Input::SkipViews);
    }

    /// 主視窗從看不到變成看得到。
    pub fn window_shown(&self) {
        let _ = self.inputs.send(Input::WindowShown);
    }

    /// 上次關閉時視窗的位置。
    pub fn window(&self) -> Option<WindowPlace> {
        self.window
    }

    /// 記住視窗的位置，稍後存檔。
    pub fn window_moved(&self, place: WindowPlace) {
        let _ = self.inputs.send(Input::WindowMoved(place));
    }

    pub async fn connect(
        &self,
        client: Client,
        port: Box<dyn Port>,
    ) -> Result<ConnectionId, ApiError> {
        let (reply, connected) = oneshot::channel();
        let _ = self.inputs.send(Input::Connect(client, port, reply));
        connected
            .await
            .unwrap_or_else(|_| Err(ApiError::new(ErrorCode::Failed, "程式正在結束")))
    }

    pub fn disconnect(&self, connection: ConnectionId) {
        let _ = self.inputs.send(Input::Disconnect(connection));
    }

    /// 結果由 [`Port::reply`] 送回。
    pub fn request(&self, connection: ConnectionId, request: Request) {
        let _ = self.inputs.send(Input::Request(connection, request));
    }

    /// 做完先前送出的操作、解除獨奏與「按住」、存檔並結束所有插件，完成後才返回。
    /// 已經在結束時會一起等到完成。
    ///
    /// 回傳接著要不要安裝更新；不能安裝時 `may_install` 是 `false`，例如電腦正在關機。
    pub async fn shutdown(&self, may_install: bool) -> bool {
        let (done, finished) = oneshot::channel();
        let _ = self.inputs.send(Input::Shutdown(may_install, done));
        finished.await.unwrap_or(false)
    }
}

/// 一次讀好的插件，內容已經核對過。
struct Opened {
    package: PluginPackage,
    modules: ModuleContents,
}

type ModuleContents = BTreeMap<Ability, io::Result<Vec<u8>>>;

struct Slot {
    installed: Installed,
    handle: Option<Plugin>,
    /// 插件每次重新開始就加一，用來丟掉上一次執行時送出的要求
    epoch: u64,
}

/// 等還原的設定確認後才停止的插件。
struct Stopping {
    plugin: String,
    ticket: u64,
    /// 停止後刪除檔案
    removes: bool,
    /// 還在等還原紀錄存好時是 `None`，那時設定還沒送出
    deadline: Option<Instant>,
}

struct Worker {
    api: Api,
    saver: Saver,
    session: SessionFile,
    /// `session` 是第幾次的還原紀錄
    session_number: u64,
    slots: BTreeMap<String, Slot>,
    modules: Modules,
    has_views: watch::Sender<bool>,
    /// 先不載入的外部插件與原因，使用者再試一次前不提供檔案
    withheld: BTreeMap<String, ModuleProblem>,
    /// 畫面停住或結束後還沒恢復；這時結束程式，下次就不載入外部的排法、樣式與小工具
    is_page_down: bool,
    page_failures: u32,
    page_failed_at: Instant,
    /// 接著要重新開啟程式，讓下一個程式接續計算次數
    reopens: bool,
    /// 內建插件的順序
    order: Vec<String>,
    /// 由我們排的輸出順序，開啟時還沒有任何輸出才有；和目前不同代表使用者調整過，之後不再排
    arranged: Option<Vec<Id>>,
    ports: HashMap<ConnectionId, Box<dyn Port>>,
    keeper: Keeper,
    arrived: mpsc::Receiver<(String, Arrived)>,
    inputs: mpsc::UnboundedSender<Input>,
    picker: Arc<dyn Picker>,
    updater: Option<Arc<dyn Updater>>,
    hotkeys: Hotkeys,
    show_window: Arc<dyn Fn() + Send + Sync>,
    toggle_window: Arc<dyn Fn() + Send + Sync>,
    programs: Arc<dyn Fn() -> Vec<String> + Send + Sync>,
    /// 正在下載的更新
    download: Option<AbortHandle>,
    data: PathBuf,
    /// 改變後還沒交給存檔流程的檔案
    unsaved: Vec<File>,
    /// 存檔失敗的原因；全部存好後是 `None`
    save_error: Option<String>,
    settings: watch::Sender<Settings>,
    remembered: watch::Sender<Remembered>,
    window: Option<WindowPlace>,
    save_at: Option<Instant>,
    stopping: Vec<Stopping>,
    links: Links,
    /// 結束期間又要求結束的，要一起等到完成
    quitting: Vec<oneshot::Sender<bool>>,
    log: Log,
    logs: Logs,
    environment: String,
    started: Instant,
    frame: Vec<u8>,
}

impl Slot {
    fn new(installed: Installed) -> Self {
        Self {
            installed,
            handle: None,
            epoch: 0,
        }
    }
}

impl Worker {
    fn new(mut config: Config, inputs: mpsc::UnboundedSender<Input>) -> io::Result<Self> {
        let started = Instant::now();
        let time = time_since(started);
        let (mut storage, mut loaded) = Storage::open(&config.data, time.utc)?;
        plugins::enable_new(&mut loaded.files.settings, &config.plugins, loaded.is_new);
        let added = external::list(&config.data).into_iter();
        config
            .plugins
            .extend(added.map(|(id, dir)| plugins::external(id, dir)));
        let logs = config.logs;
        let log = logs.log("soundfader");
        let mut session = loaded.files.session.clone();
        session.version = VERSION as u32;
        let infos = config
            .plugins
            .iter()
            .map(|plugin| plugin.info.clone())
            .collect();
        let remembered = &mut loaded.files.settings.remembered;
        if !backdrop::has_image(&config.data) {
            // 圖片被移走或沒有一起搬過來
            remembered.image = None;
        }
        let has_outputs = !loaded.files.layout.group_order.is_empty();
        let arranged = (!has_outputs).then(Vec::new);
        let settings = watch::Sender::new(loaded.files.settings.settings.clone());
        let remembered = watch::Sender::new(loaded.files.settings.remembered.clone());
        let api = Api::new(loaded.files, infos, time);

        let order = config
            .plugins
            .iter()
            .filter(|plugin| plugin.info.builtin)
            .map(|plugin| plugin.info.id.clone())
            .collect();
        let (arrivals, arrived) = mpsc::channel(MAX_WAITING);
        let keeper = Keeper::new(PluginHost::new(logs.clone(), config.timing), arrivals);
        let slots = config
            .plugins
            .into_iter()
            .map(|installed| (installed.info.id.clone(), Slot::new(installed)))
            .collect();
        let reports = inputs.clone();
        let pressed = inputs.clone();
        let saver = Saver::start(
            move |content| storage.write(content),
            move |saved| drop(reports.send(Input::Saved(saved))),
        )?;
        let mut worker = Self {
            api,
            saver,
            session,
            session_number: 0,
            slots,
            modules: Modules::default(),
            has_views: watch::Sender::new(false),
            withheld: withheld(&loaded.views),
            is_page_down: false,
            page_failures: loaded.views.page_failures,
            page_failed_at: started,
            reopens: false,
            order,
            arranged,
            ports: HashMap::new(),
            keeper,
            arrived,
            inputs,
            picker: config.picker,
            updater: config.updater,
            hotkeys: Hotkeys::new(config.keyboard, move |event| {
                let _ = pressed.send(Input::Hotkey(event));
            }),
            show_window: config.show_window,
            toggle_window: config.toggle_window,
            programs: config.programs,
            download: None,
            data: config.data,
            unsaved: loaded.unsaved,
            save_error: None,
            settings,
            remembered,
            window: loaded.window,
            save_at: None,
            stopping: Vec::new(),
            links: Links::default(),
            quitting: Vec::new(),
            log,
            logs,
            environment: config.environment,
            started,
            frame: Vec::new(),
        };
        // 恢復或重設的內容馬上寫回，之後才不會又不見
        if !worker.unsaved.is_empty() {
            worker.save_all();
        }
        for damaged in loaded.damaged {
            worker
                .log
                .error("app", &format!("{} 不能使用", damaged.file));
            let time = worker.time();
            let outputs = worker
                .api
                .report_damaged(&damaged.file, damaged.restored, time);
            worker.perform(outputs);
        }
        if loaded.converted != Converted::default() {
            let Converted {
                joined,
                hidden,
                has_lost_undo,
            } = loaded.converted;
            let time = worker.time();
            let outputs = worker
                .api
                .report_converted(&joined, &hidden, has_lost_undo, time);
            worker.perform(outputs);
        }
        if let Some(updater) = &worker.updater {
            let setup = updater.setup();
            let time = worker.time();
            let outputs = worker.api.set_updater(setup, time);
            worker.perform(outputs);
        }
        let enabled: Vec<(String, String)> = worker
            .api
            .enabled_plugins()
            .map(|plugin| (plugin.id.clone(), plugin.version.clone()))
            .collect();
        let plugins = enabled
            .iter()
            .map(|(id, version)| format!("{id} {version}"));
        let plugins = plugins.collect::<Vec<_>>().join("、");
        let language = json!(worker.settings.borrow().language);
        let language = language.as_str().unwrap_or_default();
        let text = format!("介面語言 {language}，啟用的插件：{plugins}");
        worker.log.write("start", &text);
        for (id, _) in enabled {
            let outputs = worker.start_plugin(&id, true, true);
            // 還沒有插件連線，不會有要送給插件的要求
            worker.perform(outputs);
        }
        Ok(worker)
    }

    fn time(&self) -> Time {
        time_since(self.started)
    }

    async fn run(mut self, mut inputs: mpsc::UnboundedReceiver<Input>) {
        let mut meters = interval(METER_INTERVAL);
        // 電腦睡眠後不補送
        meters.set_missed_tick_behavior(MissedTickBehavior::Skip);
        let (may_install, finished) = loop {
            let has_meters = self.api.meter_subscribers().next().is_some();
            let wake = self.next_wake();
            tokio::select! {
                Some(input) = inputs.recv() => match input {
                    Input::Shutdown(may_install, finished) => break (may_install, finished),
                    input => self.input(input).await,
                },
                Some((plugin, arrived)) = self.arrived.recv() => self.arrive(&plugin, arrived).await,
                () = sleep_until(wake.unwrap_or_else(Instant::now)), if wake.is_some() => {
                    self.wake().await;
                }
                _ = meters.tick(), if has_meters => self.send_meters(),
            }
            self.finish_stopping();
        };
        let installs = self.api.installs_on_quit(may_install);
        self.shutdown(inputs).await;
        let _ = finished.send(installs);
    }

    async fn shutdown(mut self, mut inputs: mpsc::UnboundedReceiver<Input>) {
        // 之後按下的不算；按住的由下面放開
        self.hotkeys.set(Vec::new());
        let save_limit = Instant::now() + SAVE_LIMIT;
        let time = self.time();
        let outputs = self.api.shutdown(time);
        self.run_outputs(outputs).await;
        // 解除獨奏的設定要等還原紀錄存好才會送出，送出後才開始計算插件的時限
        let is_sent = |worker: &Self| {
            let mut plugins = worker.slots.keys();
            !plugins.any(|id| worker.api.is_waiting_for_save(id))
        };
        self.settle(&mut inputs, save_limit, is_sent).await;
        if is_sent(&self) {
            let limit = Instant::now() + SETTLE_LIMIT;
            self.settle(&mut inputs, limit, Self::is_done).await;
        }
        // 插件馬上就要停止，不會再送出要求
        let outputs = self.api.abandon(self.time());
        self.perform(outputs);
        self.save_all();
        // 不再接收插件的訊息，否則插件管理員會等我們
        drop(self.arrived);
        tokio::join!(self.saver.close(save_limit), self.keeper.shutdown());
        self.log.write("app", "已結束");
        let logs = self.logs;
        let _ = tokio::task::spawn_blocking(move || logs.flush(LOG_LIMIT)).await;
    }

    /// 結束期間繼續處理先前的操作，直到完成或到期。
    async fn settle(
        &mut self,
        inputs: &mut mpsc::UnboundedReceiver<Input>,
        limit: Instant,
        is_done: impl Fn(&Self) -> bool,
    ) {
        while Instant::now() < limit && !is_done(self) {
            let wake = self.next_wake().map_or(limit, |wake| wake.min(limit));
            tokio::select! {
                Some(input) = inputs.recv() => match input {
                    // 先前的操作要做完，不再接受新的
                    Input::Connect(..) | Input::Request(..) | Input::Update(_) => {}
                    Input::Shutdown(_, finished) => self.quitting.push(finished),
                    input => self.input(input).await,
                },
                Some((plugin, arrived)) = self.arrived.recv() => self.arrive(&plugin, arrived).await,
                () = sleep_until(wake) => self.wake().await,
            }
            self.finish_stopping();
        }
    }

    /// 送出的設定都已經確認，操作也都有結果。
    fn is_done(&self) -> bool {
        self.stopping.is_empty()
            && !self.api.is_waiting()
            && self.slots.keys().all(|id| self.api.is_settled(id))
    }

    async fn input(&mut self, input: Input) {
        let time = self.time();
        let outputs = match input {
            Input::Connect(client, port, reply) => {
                let connected = self.api.connect(client);
                if let Ok(connection) = connected {
                    self.ports.insert(connection, port);
                }
                let _ = reply.send(connected);
                return;
            }
            Input::Disconnect(connection) => {
                self.ports.remove(&connection);
                self.api.disconnect(connection, time)
            }
            Input::Request(connection, request) => self.api.handle(connection, request, time),
            Input::Finish(ticket, result) => self.api.finish(ticket, result, time),
            Input::Answer(plugin, epoch, event) => {
                if self.epoch(&plugin) != Some(epoch) {
                    return;
                }
                let is_catalog = matches!(*event, PluginEvent::Listed { .. });
                let current = &self.api.layout().group_order;
                self.arranged.take_if(|arranged| arranged != current);
                let outputs = self.api.plugin(&plugin, *event, time);
                self.note_link(&plugin, None);
                self.run_outputs(outputs).await;
                if is_catalog && self.arranged.is_some() {
                    let order = self.default_order();
                    let outputs = self.api.order_groups(&order, time);
                    self.run_outputs(outputs).await;
                    self.arranged = Some(order);
                }
                return;
            }
            Input::WindowMoved(place) => {
                self.window = Some(place);
                self.save_at.get_or_insert(Instant::now() + SAVE_DELAY);
                return;
            }
            Input::ImageChosen(ticket, chosen) => {
                let result = match chosen {
                    Ok(name) => {
                        if let Some(name) = &name {
                            let outputs = self.api.set_image(name.clone(), time);
                            self.run_outputs(outputs).await;
                        }
                        Ok(json!({ "name": name }))
                    }
                    Err(error) => Err(ApiError::new(ErrorCode::Failed, error.to_string())),
                };
                self.api.finish(ticket, result, time)
            }
            Input::FolderChosen(ticket, None) => {
                self.api.finish(ticket, Ok(json!({ "id": null })), time)
            }
            Input::FolderChosen(ticket, Some(folder)) => match self.check_new(&folder) {
                Ok(package) => {
                    let (inputs, data) = (self.inputs.clone(), self.data.clone());
                    // 舊版可能還在停止，排在它後面
                    self.keeper.then(move || {
                        let id = package.manifest.id.clone();
                        let added = external::copy(&data, &package)
                            .map(|dir| Box::new(plugins::external(id, dir)))
                            .map_err(|error| ApiError::new(ErrorCode::Failed, error.to_string()));
                        let _ = inputs.send(Input::Added(ticket, added));
                    });
                    return;
                }
                Err(error) => self.api.finish(ticket, Err(error), time),
            },
            Input::Added(ticket, added) => {
                let result = match added {
                    Ok(installed) => {
                        let info = installed.info.clone();
                        self.slots.insert(info.id.clone(), Slot::new(*installed));
                        let id = json!({ "id": info.id });
                        let outputs = self.api.install(info, time);
                        self.run_outputs(outputs).await;
                        Ok(id)
                    }
                    Err(error) => Err(error),
                };
                self.api.finish(ticket, result, time)
            }
            Input::Unapproved(id) => self.api.withdraw_approval(&id, time),
            Input::Removed(ticket, id, removed) => {
                let result = match removed {
                    Ok(()) => {
                        self.slots.remove(&id);
                        self.forgive(&id);
                        let outputs = self.api.uninstall(&id, time);
                        self.run_outputs(outputs).await;
                        Ok(json!({}))
                    }
                    Err(error) => Err(ApiError::new(ErrorCode::Failed, error.to_string())),
                };
                self.api.finish(ticket, result, time)
            }
            Input::Update(event) => self.api.update_event(event, time),
            Input::Saved(saved) => self.saved(saved),
            Input::PageFailed(reopens, reply) => {
                let outputs = self.page_failed(reopens);
                self.run_outputs(outputs).await;
                let _ = reply.send(self.page_failures <= MAX_RELOADS);
                return;
            }
            Input::PageAnswered => {
                if std::mem::take(&mut self.is_page_down) {
                    self.save_session();
                }
                return;
            }
            Input::PageStuck => {
                self.log.error("app", "結束時畫面沒有回應");
                self.is_page_down = true;
                self.save_session();
                return;
            }
            Input::SkipViews => self.withhold(ModuleProblem::Skipped),
            Input::ReleasePads => self.api.release_pads(time),
            Input::WindowShown => self.api.window_shown(time),
            Input::SoftwareFound(plugins) => self.api.software_found(&plugins, time),
            Input::Hotkey(event) => self.api.hotkey(event, time),
            // 結束由 `run` 處理
            Input::Shutdown(..) => return,
        };
        self.run_outputs(outputs).await;
    }

    async fn arrive(&mut self, plugin: &str, arrived: Arrived) {
        if !self.slots.contains_key(plugin) {
            // 已經移除的插件最後送出的內容
            return;
        }
        let event = match arrived {
            Arrived::Handle(handle) => {
                if let Some(slot) = self.slots.get_mut(plugin) {
                    slot.handle = Some(handle);
                }
                return;
            }
            Arrived::Event(sf_host::PluginEvent::Message(PluginMessage::Meter(meter))) => {
                self.api.meter(plugin, &meter);
                return;
            }
            Arrived::Event(event) => event,
        };
        let failure = match &event {
            sf_host::PluginEvent::Restarting { failure, .. }
            | sf_host::PluginEvent::Ended(End::GaveUp(failure)) => Some(failure.to_string()),
            _ => None,
        };
        let Some(event) = translate(event) else {
            return;
        };
        if matches!(event, PluginEvent::Starting | PluginEvent::Restarting)
            && let Some(slot) = self.slots.get_mut(plugin)
        {
            slot.epoch += 1;
        }
        let is_enabled = self.api.enabled_plugins().any(|info| info.id == plugin);
        if matches!(event, PluginEvent::Stopped(Phase::Disabled)) && is_enabled {
            // 重新啟動的中間過程，接著就會收到 Starting
            return;
        }
        let time = self.time();
        let outputs = self.api.plugin(plugin, event, time);
        self.note_link(plugin, failure.as_deref());
        self.run_outputs(outputs).await;
    }

    fn note_link(&mut self, plugin: &str, failure: Option<&str>) {
        let phase = self.api.phase(plugin);
        let change = self.links.change(plugin, phase, failure, Instant::now());
        match (change, failure) {
            (Some(text), Some(_)) => self.log.error(plugin, &text),
            (Some(text), None) => self.log.write(plugin, &text),
            (None, _) => {}
        }
    }

    fn epoch(&self, plugin: &str) -> Option<u64> {
        self.slots.get(plugin).map(|slot| slot.epoch)
    }

    // ---- 執行輸出 ----

    async fn run_outputs(&mut self, outputs: Vec<Output>) {
        for request in self.perform(outputs) {
            self.send_request(request).await;
        }
    }

    /// 依序執行。要送給插件的要求照順序回傳，由呼叫端送出。
    ///
    /// 存檔在這裡同步完成，所以一定早於後面的要求。
    fn perform(&mut self, outputs: Vec<Output>) -> Vec<(String, PluginRequest)> {
        let mut queue = VecDeque::from(outputs);
        let mut requests = Vec::new();
        while let Some(output) = queue.pop_front() {
            match output {
                Output::Reply {
                    connection,
                    id,
                    result,
                } => {
                    if let Some(port) = self.ports.get(&connection) {
                        port.reply(id, result);
                    }
                }
                Output::Notify {
                    connection,
                    method,
                    params,
                } => {
                    if let Some(port) = self.ports.get(&connection) {
                        port.notify(method, params);
                    }
                }
                Output::SaveNow { number, session } => {
                    self.session = *session;
                    self.session_number = number;
                    self.save_session();
                }
                Output::Save(file) => {
                    if file == File::Settings {
                        let file = self.api.settings_file();
                        self.settings.send_replace(file.settings);
                        self.remembered.send_replace(file.remembered);
                    }
                    self.save_soon(file);
                }
                Output::Plugin { plugin, request } => requests.push((plugin, request)),
                Output::App { ticket, action } => queue.extend(self.act(ticket, action)),
                Output::Update(action) => self.update(action),
                Output::Hotkeys(wanted) => self.hotkeys.set(wanted),
                Output::ShowWindow => (self.show_window)(),
                Output::ToggleWindow => (self.toggle_window)(),
                Output::FindSoftware(wanted) => self.find_software(wanted),
                Output::Disconnect(connection) => {
                    self.ports.remove(&connection);
                }
            }
        }
        requests
    }

    /// 只看執行中的程式名稱，不啟動插件，也不連到任何軟體。
    fn find_software(&self, wanted: BTreeMap<String, Vec<String>>) {
        let (programs, inputs) = (self.programs.clone(), self.inputs.clone());
        tokio::task::spawn_blocking(move || {
            let programs = programs();
            let running = wanted.into_iter();
            let running = running.filter(|(_, names)| running::is_running(&programs, names));
            let found = running.map(|(plugin, _)| plugin).collect();
            let _ = inputs.send(Input::SoftwareFound(found));
        });
    }

    /// 送出要求後不等回覆。
    async fn send_request(&mut self, (plugin, request): (String, PluginRequest)) {
        let Some((handle, epoch)) = self
            .slots
            .get(&plugin)
            .and_then(|slot| Some((slot.handle.clone()?, slot.epoch)))
        else {
            return;
        };
        if let PluginRequest::Configure { request, .. } = &request {
            // 插件可能把收到的設定印出來，所以在它收到之前就先隱藏
            for value in request.values.values() {
                if let SettingValue::Text(text) = value {
                    self.logs.hide(text);
                }
            }
        }
        let inputs = self.inputs.clone();
        let mut work: Pin<Box<dyn Future<Output = ()> + Send>> = Box::pin(async move {
            if let Some(event) = ask(handle, request).await {
                let _ = inputs.send(Input::Answer(plugin, epoch, Box::new(event)));
            }
        });
        // 先推進一次，讓要求排進插件的佇列；直接交給其他 task 時，先後順序不固定
        let is_finished = poll_fn(|context| Poll::Ready(work.as_mut().poll(context).is_ready()));
        if !is_finished.await {
            tokio::spawn(work);
        }
    }

    fn act(&mut self, ticket: u64, action: AppAction) -> Vec<Output> {
        let time = self.time();
        let done = Ok(json!({}));
        let result = match action {
            AppAction::EnablePlugin(id) => {
                self.forgive(&id);
                // 加入的提示只出現一次，還沒存好就中斷的話不會再問，所以不等存檔的間隔
                self.save_at = Some(Instant::now());
                let mut outputs = self.approve(&id);
                outputs.extend(self.start_plugin(&id, true, true));
                outputs.extend(self.api.finish(ticket, done, time));
                return outputs;
            }
            AppAction::RestartPlugin(id) => {
                // 只有一邊壞掉時，另一邊照常使用
                let has_failed_module = self.api.has_failed_module(&id);
                let is_device_broken = self.api.is_device_broken(&id);
                let device = is_device_broken || has_failed_module != Some(true);
                let modules = !is_device_broken || has_failed_module != Some(false);
                if modules {
                    self.forgive(&id);
                }
                let mut outputs = self.start_plugin(&id, device, modules);
                outputs.extend(self.api.finish(ticket, done, time));
                return outputs;
            }
            AppAction::DisablePlugin(ref plugin) | AppAction::RemovePlugin(ref plugin) => {
                self.modules.withdraw(plugin);
                self.update_has_views();
                self.stopping.push(Stopping {
                    plugin: plugin.clone(),
                    ticket,
                    removes: matches!(action, AppAction::RemovePlugin(_)),
                    deadline: None,
                });
                return Vec::new();
            }
            AppAction::PluginTexts { plugin, language } => match self.slots.get(&plugin) {
                Some(Slot { installed, .. }) => {
                    texts::load(&installed.locales(), &installed.default_locale(), &language)
                        .map(|texts| json!({ "texts": texts }))
                        .map_err(|error| ApiError::new(ErrorCode::Failed, error))
                }
                None => Err(ApiError::new(ErrorCode::NotFound, plugin)),
            },
            AppAction::PluginIcon { plugin, icon } => {
                self.fetch_icon(ticket, &plugin, icon);
                return Vec::new();
            }
            AppAction::RestartModules(plugins) => {
                let mut outputs = Vec::new();
                for plugin in plugins {
                    self.forgive(&plugin);
                    outputs.extend(self.start_plugin(&plugin, false, true));
                }
                outputs.extend(self.api.finish(ticket, done, time));
                return outputs;
            }
            AppAction::AccessSetup => {
                pipe::setup(&self.data).map_err(|error| ApiError::new(ErrorCode::Failed, error))
            }
            AppAction::ChooseImage => {
                let (picker, data) = (self.picker.clone(), self.data.clone());
                let inputs = self.inputs.clone();
                // 等使用者選擇時，推桿仍要能操作
                tokio::task::spawn_blocking(move || {
                    let chosen = picker
                        .image()
                        .map(|path| backdrop::adopt_image(&data, &path))
                        .transpose();
                    let _ = inputs.send(Input::ImageChosen(ticket, chosen));
                });
                return Vec::new();
            }
            AppAction::OpenLogs => {
                let (picker, logs) = (self.picker.clone(), self.logs.clone());
                self.finish_later(ticket, move || {
                    logs.flush(LOG_LIMIT);
                    std::fs::create_dir_all(logs.dir())?;
                    picker.show(logs.dir())?;
                    Ok(json!({}))
                });
                return Vec::new();
            }
            AppAction::ExportLogs => {
                let (picker, logs) = (self.picker.clone(), self.logs.clone());
                let (environment, settings) = (self.environment.clone(), self.api.summary());
                self.finish_later(ticket, move || {
                    let target = picker.save(&diagnostics::file_name());
                    if let Some(target) = &target {
                        logs.flush(LOG_LIMIT);
                        diagnostics::export(target, &logs, &environment, &settings)?;
                    }
                    Ok(json!({ "saved": target.is_some() }))
                });
                return Vec::new();
            }
            AppAction::AddPlugin => {
                let (picker, inputs) = (self.picker.clone(), self.inputs.clone());
                tokio::task::spawn_blocking(move || {
                    let _ = inputs.send(Input::FolderChosen(ticket, picker.folder()));
                });
                return Vec::new();
            }
            AppAction::CheckPlugin(_) => Err(ApiError::new(
                ErrorCode::Unsupported,
                "這一版還沒有這個功能",
            )),
        };
        self.api.finish(ticket, result, time)
    }

    /// 在可以等待檔案與視窗的執行緒執行，完成後才回覆。
    fn finish_later(&self, ticket: u64, work: impl FnOnce() -> io::Result<Json> + Send + 'static) {
        let inputs = self.inputs.clone();
        tokio::task::spawn_blocking(move || {
            let result =
                work().map_err(|error| ApiError::new(ErrorCode::Failed, error.to_string()));
            let _ = inputs.send(Input::Finish(ticket, result));
        });
    }

    fn update(&mut self, action: UpdateAction) {
        let Some(updater) = self.updater.clone() else {
            return;
        };
        let inputs = self.inputs.clone();
        let report = move |event| {
            let _ = inputs.send(Input::Update(event));
        };
        match action {
            UpdateAction::Check { beta } => {
                let work = updater.check(beta);
                tokio::spawn(async move { report(UpdateEvent::Checked(work.await)) });
            }
            UpdateAction::Download => {
                let progress = report.clone();
                let progress = move |percent| progress(UpdateEvent::Progress(percent));
                let work = updater.download(Box::new(progress));
                let task = tokio::spawn(async move { report(UpdateEvent::Downloaded(work.await)) });
                self.download = Some(task.abort_handle());
            }
            UpdateAction::Discard => {
                if let Some(download) = self.download.take() {
                    download.abort();
                }
                updater.discard();
            }
            UpdateAction::Install { quiet } => updater.restart(quiet),
            UpdateAction::OpenPage => updater.open_page(),
        }
    }

    /// 選到的資料夾能不能加入。
    fn check_new(&self, folder: &std::path::Path) -> Result<PluginPackage, ApiError> {
        let package = PluginPackage::load(folder).map_err(|error| {
            let code = match error {
                PackageError::Incompatible { .. } => ErrorCode::Unsupported,
                PackageError::Unreadable(_) | PackageError::Invalid(_) => ErrorCode::InvalidParams,
            };
            ApiError::new(code, error.to_string())
        })?;
        let id = &package.manifest.id;
        // 內建的不必同意就會執行，不能被取代
        if plugins::is_builtin(id) {
            return Err(ApiError::new(
                ErrorCode::InvalidParams,
                "和內建插件的識別碼相同",
            ));
        }
        if self.api.enabled_plugins().any(|info| info.id == *id) {
            return Err(ApiError::new(ErrorCode::Conflict, "要先停用目前的版本"));
        }
        Ok(package)
    }

    /// 使用者剛同意啟用，記下目前的檔案內容。內建插件不必同意。
    fn approve(&mut self, id: &str) -> Vec<Output> {
        let slot = self
            .slots
            .get(id)
            .filter(|slot| !slot.installed.info.builtin);
        let Some(slot) = slot else {
            return Vec::new();
        };
        match external::read(&slot.installed.dir) {
            Ok(contents) => self.api.approve(id, contents.fingerprint, self.time()),
            Err(error) => {
                // 讀不到的檔案無法核對，啟動時會視為沒有同意
                self.log.error("app", &format!("無法讀取 {id}：{error}"));
                Vec::new()
            }
        }
    }

    /// 讀取插件。外部插件的檔案和使用者同意時不同時是 `None`。
    fn read(&self, installed: &Installed) -> Option<Result<Opened, PackageError>> {
        if installed.info.builtin {
            return Some(installed.load().map(|package| {
                let read = |(ability, path): (&Ability, &PathBuf)| (*ability, std::fs::read(path));
                let modules = package.modules.iter().map(read).collect();
                Opened { package, modules }
            }));
        }
        let mut contents = external::read(&installed.dir).ok()?;
        if self.api.approved(&installed.info.id) != Some(&contents.fingerprint) {
            return None;
        }
        let package = contents
            .package
            .and_then(|package| installed.adapt(package));
        Some(package.map(|package| {
            let missing = || io::Error::from(io::ErrorKind::NotFound);
            let mut read = |ability| contents.modules.remove(&ability).ok_or_else(missing);
            let abilities = package.modules.keys();
            let modules = abilities
                .map(|ability| (*ability, read(*ability)))
                .collect();
            Opened { package, modules }
        }))
    }

    /// 啟動或重新啟動；`device` 是獨立執行的程式，`modules` 是在畫面裡執行的檔案。
    fn start_plugin(&mut self, id: &str, device: bool, modules: bool) -> Vec<Output> {
        // 剛要求停用又啟用時，不能再停止它
        for stopping in self
            .stopping
            .extract_if(.., |stopping| stopping.plugin == id)
        {
            let _ = self
                .inputs
                .send(Input::Finish(stopping.ticket, Ok(json!({}))));
        }
        let Some(slot) = self.slots.get(id) else {
            return Vec::new();
        };
        let Some(opened) = self.read(&slot.installed) else {
            self.log
                .error("app", &format!("{id} 的檔案和同意時不同，沒有啟動"));
            self.modules.withdraw(id);
            self.update_has_views();
            self.keeper.stop(id.to_owned());
            let _ = self.inputs.send(Input::Unapproved(id.to_owned()));
            return Vec::new();
        };
        let opened = match opened {
            Ok(opened) => opened,
            Err(error) => {
                self.log.error("app", &format!("無法啟動 {id}：{error}"));
                let event = load_failure(&error);
                let _ = self
                    .inputs
                    .send(Input::Answer(id.to_owned(), slot.epoch, Box::new(event)));
                return Vec::new();
            }
        };
        let mut outputs = self.refresh_info(id, &opened.package.manifest);
        if modules {
            outputs.extend(self.publish_modules(id, opened.modules));
        }
        if device && opened.package.has_device() {
            self.keeper.start(opened.package);
        }
        outputs
    }

    fn refresh_info(&mut self, id: &str, manifest: &Manifest) -> Vec<Output> {
        let time = self.time();
        let Some(slot) = self.slots.get_mut(id) else {
            return Vec::new();
        };
        let before = slot.installed.info.clone();
        slot.installed.refresh(manifest);
        let info = slot.installed.info.clone();
        if info == before {
            return Vec::new();
        }
        self.api.install(info, time)
    }

    /// 開放給畫面載入。
    fn publish_modules(&mut self, id: &str, modules: ModuleContents) -> Vec<Output> {
        let time = self.time();
        let mut outputs = Vec::new();
        for (ability, content) in modules {
            let file = match content {
                _ if self.withheld.contains_key(id) => ModuleFile::Failed(self.withheld[id]),
                Ok(content) => ModuleFile::Ready(self.modules.publish(id, ability, content)),
                Err(error) => {
                    self.log
                        .error("app", &format!("無法讀取 {id} 的 {ability:?}：{error}"));
                    ModuleFile::Failed(ModuleProblem::Unreadable)
                }
            };
            outputs.extend(self.api.set_module(id, ability, file, time));
        }
        self.update_has_views();
        outputs
    }

    // ---- 畫面停住或結束 ----

    /// 目前載入排法、樣式或小工具的外部插件。畫面停住時無法分辨是哪一個造成的，所以一律一起處理。
    fn external_views(&self) -> Vec<String> {
        let external = self.api.enabled_plugins().filter(|info| !info.builtin);
        let loaded = external.filter(|info| self.modules.offers(&info.id));
        loaded.map(|info| info.id.clone()).collect()
    }

    fn update_has_views(&self) {
        let has_views = !self.external_views().is_empty();
        self.has_views
            .send_if_modified(|current| std::mem::replace(current, has_views) != has_views);
    }

    /// 先不載入外部的排法、樣式與小工具。
    fn withhold(&mut self, problem: ModuleProblem) -> Vec<Output> {
        let time = self.time();
        let mut outputs = Vec::new();
        for id in self.external_views() {
            self.modules.withdraw(&id);
            let provides = self
                .slots
                .get(&id)
                .map(|slot| &slot.installed.info.provides);
            for ability in provides.into_iter().flatten() {
                if *ability != Ability::Device {
                    let file = ModuleFile::Failed(problem);
                    outputs.extend(self.api.set_module(&id, *ability, file, time));
                }
            }
            self.log.write(
                "app",
                &format!("先不載入 {id} 的排法、樣式與小工具：{problem:?}"),
            );
            self.withheld.insert(id, problem);
        }
        self.update_has_views();
        self.save_session();
        outputs
    }

    fn page_failed(&mut self, reopens: bool) -> Vec<Output> {
        let now = Instant::now();
        if now - self.page_failed_at >= STABLE {
            self.page_failures = 0;
        }
        self.page_failed_at = now;
        self.page_failures += 1;
        self.is_page_down = true;
        self.reopens = reopens;
        self.log.error(
            "app",
            &format!("畫面結束了，連續第 {} 次", self.page_failures),
        );
        if self.page_failures > 1 {
            return self.withhold(ModuleProblem::Stuck);
        }
        self.save_session();
        Vec::new()
    }

    /// 使用者決定再試一次，之後的失敗重新計算。
    fn forgive(&mut self, id: &str) {
        if self.withheld.remove(id).is_some() {
            self.page_failures = 0;
            self.save_session();
        }
    }

    /// 還原的設定都確認後，才停止插件。
    fn finish_stopping(&mut self) {
        let (api, now) = (&self.api, Instant::now());
        let ready = self.stopping.extract_if(.., |stopping| {
            if stopping.deadline.is_none() && !api.is_waiting_for_save(&stopping.plugin) {
                stopping.deadline = Some(now + SETTLE_LIMIT);
            }
            api.is_settled(&stopping.plugin) || stopping.deadline.is_some_and(|at| at <= now)
        });
        for Stopping {
            plugin,
            ticket,
            removes,
            ..
        } in ready
        {
            self.keeper.stop(plugin.clone());
            let inputs = self.inputs.clone();
            if !removes {
                let _ = inputs.send(Input::Finish(ticket, Ok(json!({}))));
                continue;
            }
            let dir = self
                .slots
                .get(&plugin)
                .map(|slot| slot.installed.dir.clone());
            self.keeper.then(move || {
                let removed = dir.map_or(Ok(()), std::fs::remove_dir_all);
                let _ = inputs.send(Input::Removed(ticket, plugin, removed));
            });
        }
    }

    fn fetch_icon(&self, ticket: u64, plugin: &str, icon: String) {
        let handle = self.slots.get(plugin).and_then(|slot| slot.handle.clone());
        let inputs = self.inputs.clone();
        tokio::spawn(async move {
            let failed = |reason: String| ApiError::new(ErrorCode::Failed, reason);
            let result = match handle {
                Some(handle) => match handle.request(&GetIcon { id: icon }).await {
                    // 內容來自插件，確認大小與格式後才交給畫面
                    Ok(icon) => icon.decode().map_err(failed).and_then(|_| {
                        serde_json::to_value(&icon).map_err(|e| failed(e.to_string()))
                    }),
                    Err(error) => Err(failed(error.to_string())),
                },
                None => Err(ApiError::new(ErrorCode::Offline, "插件沒有在執行")),
            };
            let _ = inputs.send(Input::Finish(ticket, result));
        });
    }

    // ---- 輸出的順序 ----

    /// 還沒有任何輸出時依內建插件的順序排列，不受哪個插件先連上影響。同一個插件內維持原本的順序。
    ///
    /// 其他時候新的輸出一律接在最後，已經排過的不動。
    fn default_order(&self) -> Vec<String> {
        let layout = self.api.layout();
        let mut order = layout.group_order.clone();
        order.sort_by_key(|id| {
            let plugin = layout.groups.get(id).map(|group| &group.plugin);
            // 外部插件排在內建的後面
            let position = self.order.iter().position(|other| Some(other) == plugin);
            position.unwrap_or(self.order.len())
        });
        order
    }

    // ---- 時間 ----

    fn next_wake(&self) -> Option<Instant> {
        let deadline = self
            .api
            .next_deadline()
            .map(|ticks| self.started + Duration::from_millis(ticks))
            // 電腦睡眠時計時器會停住；醒來後要重新比較時間，才不會晚一整段睡眠的時間才發現
            .map(|at| at.min(Instant::now() + LONGEST_SLEEP));
        let stopping = self.stopping.iter();
        let stopping = stopping.filter_map(|stopping| stopping.deadline);
        deadline
            .into_iter()
            .chain(self.save_at)
            .chain(stopping)
            .min()
    }

    async fn wake(&mut self) {
        if self.save_at.is_some_and(|at| at <= Instant::now()) {
            self.save_all();
        }
        let time = self.time();
        if self.api.next_deadline().is_some_and(|at| at <= time.ticks) {
            let outputs = self.api.tick(time);
            self.run_outputs(outputs).await;
        }
    }

    fn send_meters(&mut self) {
        let mut json = Vec::new();
        for (connection, format) in self.api.meter_subscribers() {
            match format {
                MeterFormat::Binary => {
                    if self.api.meter_frame(connection, &mut self.frame)
                        && let Some(port) = self.ports.get(&connection)
                    {
                        port.meters(&self.frame);
                    }
                }
                MeterFormat::Json => json.extend(self.api.meter_json(connection)),
            }
        }
        // 只有通知，不會有要送給插件的要求
        self.perform(json);
    }

    // ---- 存檔 ----

    fn save_soon(&mut self, file: File) {
        if !self.unsaved.contains(&file) {
            self.unsaved.push(file);
        }
        self.save_at.get_or_insert(Instant::now() + SAVE_DELAY);
    }

    /// 交出最新的內容，由 [`Saver`] 寫入；存不進去時也由它補存。
    fn save_all(&mut self) {
        self.save_at = None;
        for file in std::mem::take(&mut self.unsaved) {
            self.save(match file {
                File::Layout => Content::layout(self.api.layout()),
                File::Settings => Content::settings(&self.api.settings_file()),
                File::Messages => Content::messages(&self.api.messages_file()),
            });
        }
        self.save_session();
    }

    fn save_session(&mut self) {
        let because = |problem| {
            let ids = self.withheld.iter().filter(move |(_, it)| **it == problem);
            ids.map(|(id, _)| id.clone())
        };
        let mut views = SavedViews {
            stuck: because(ModuleProblem::Stuck).collect(),
            skipped: because(ModuleProblem::Skipped).collect(),
            page_failures: if self.reopens { self.page_failures } else { 0 },
        };
        // 要重新開啟才能恢復時，不代表是外部插件造成的，由次數決定
        if self.is_page_down && !self.reopens {
            views.stuck.extend(self.external_views());
        }
        self.save(Content::session(
            self.session_number,
            &self.session,
            self.window,
            &views,
        ));
    }

    fn save(&self, content: serde_json::Result<Content>) {
        match content {
            Ok(content) => self.saver.save(content),
            // 都是自己定義的型別，不會有無法轉成 JSON 的內容
            Err(error) => self.log.error("app", &format!("無法存檔：{error}")),
        }
    }

    /// 存檔流程的回報：送出等著的調整，並說明存不進去的狀況。
    fn saved(&mut self, Saved { number, trouble }: Saved) -> Vec<Output> {
        let is_lasting = trouble.as_ref().is_some_and(|trouble| trouble.is_lasting);
        let error = trouble.map(|trouble| trouble.error);
        if error != self.save_error {
            match &error {
                Some(error) => self.log.error("app", &format!("存檔失敗：{error}")),
                None => self.log.write("app", "已經補存"),
            }
            self.save_error = error;
        }
        let folder = is_lasting.then(|| self.data.display().to_string());
        self.api.saved(number, folder, self.time())
    }
}

/// 上次開啟時決定先不載入的外部插件。
fn withheld(saved: &SavedViews) -> BTreeMap<String, ModuleProblem> {
    let of = |ids: &BTreeSet<String>, problem| {
        let ids = ids.iter().cloned();
        ids.map(|id| (id, problem)).collect::<Vec<_>>()
    };
    let stuck = of(&saved.stuck, ModuleProblem::Stuck);
    let skipped = of(&saved.skipped, ModuleProblem::Skipped);
    stuck.into_iter().chain(skipped).collect()
}

fn time_since(started: Instant) -> Time {
    let utc = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Time {
        ticks: started.elapsed().as_millis() as u64,
        utc: utc.as_millis() as u64,
    }
}
