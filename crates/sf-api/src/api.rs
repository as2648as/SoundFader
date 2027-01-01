//! 控制接口本體：連線、權限、訊息，以及把核心要做的事轉給主程式。

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json, json};
use sf_core::{
    By, Core, ELSEWHERE, Effect, Elsewhere, Failure, Feature, Id, Key, Keys, Layout, Phase,
    PluginEvent, Session,
};
use sf_protocol::{Ability, Catalog, Configure, Label, List, Run, Set, SettingValues, Text, Watch};

use crate::changes::{self, describe};
use crate::execute::{State, press_result};
use crate::hotkey::{Hotkey, HotkeyEvent, HotkeyProblem};
use crate::message::{Messages, MessagesFile};
use crate::meters::{MeterFormat, MeterTable, Meters};
use crate::module::{Declared, ModuleFile, ModuleItem, ModuleState, ModuleView};
use crate::operation::{Level, Op, Operation};
use crate::remembered::{BackgroundImage, Remembered};
use crate::settings::{AccessLevel, Place, Settings, upgrade};
use crate::undo::UndoRecord;
use crate::update::{UpdateAction, UpdateRecord};
use crate::view::{Inputs, Snapshot};
use crate::{ApiError, ConnectionId, ErrorCode, Say};
use configure::Asked;
use confirm::Awaiting;
use editing::Editing;
use update::Updates;

mod approval;
mod configure;
mod confirm;
mod editing;
mod report;
mod summary;
mod update;

const MAX_ACTIVITY: usize = 200;
const MAX_UNDO: usize = 20;
/// 同一個外部連線名稱最多幾份等待決定的提案，避免洗掉畫面。
const MAX_PROPOSALS: usize = 4;
const FILE_VERSION: u32 = 2;

/// 由主程式傳入，測試不必等待。
#[derive(Clone, Copy, Debug)]
pub struct Time {
    /// 單調遞增的毫秒，用來計算時限；不受使用者調整時鐘影響
    pub ticks: u64,
    /// UTC 毫秒，用來記錄訊息時間
    pub utc: u64,
}

/// 誰連進來。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Client {
    /// 本機的 SoundFader 視窗，權限全開
    Window,
    /// 系統匣選單。也是本機的使用者，但看不到畫面、不能按住，所以要確認的不能從這裡按
    Tray,
    /// 外部連線的名稱，例如 `ai`；權限由使用者設定，預設關閉
    External(String),
}

impl Client {
    fn name(&self) -> &str {
        match self {
            Self::Window => "window",
            Self::Tray => "tray",
            Self::External(name) => name,
        }
    }

    fn say(name: &str) -> Say {
        match name {
            "window" | "ai" => Say::key(format!("client.{name}")),
            name => name.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Request {
    pub id: u64,
    pub method: String,
    #[serde(default)]
    pub params: Option<Json>,
}

/// 主程式要做的事，必須依序執行。
#[derive(Clone, Debug, PartialEq)]
pub enum Output {
    Reply {
        connection: ConnectionId,
        id: u64,
        result: Result<Json, ApiError>,
    },
    Notify {
        connection: ConnectionId,
        method: &'static str,
        params: Json,
    },
    /// 馬上存檔，存好後呼叫 [`Api::saved`]；靠它還原的調整會等到那時才送出，其他的不必等
    SaveNow {
        /// 第幾次；較新的內容已經包含較舊的，只存最新的即可
        number: u64,
        session: Box<SessionFile>,
    },
    /// 有變更，稍後用 [`Api`] 對應的方法取得內容再存檔即可
    Save(File),
    /// 回覆用 [`Api::plugin`] 交回來
    Plugin {
        plugin: String,
        request: PluginRequest,
    },
    /// 完成後用 [`Api::finish`] 回覆
    App { ticket: u64, action: AppAction },
    /// 結果用 [`Api::update_event`] 交回來
    Update(UpdateAction),
    /// 向 Windows 登記的快捷鍵換成這些，原本的取消；結果、按下與放開用 [`Api::hotkey`] 交回來
    Hotkeys(Vec<Hotkey>),
    /// 叫出視窗並帶到最上層
    ShowWindow,
    /// 顯示或隱藏視窗，和系統匣選單的第一項相同
    ToggleWindow,
    /// 找找看這些插件控制的軟體有沒有在執行；內容是程式名稱的開頭。找到的用 [`Api::software_found`] 交回來
    FindSoftware(BTreeMap<String, Vec<String>>),
    /// 權限被關閉，要中斷連線
    Disconnect(ConnectionId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum File {
    Layout,
    Settings,
    Messages,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PluginRequest {
    /// 回覆時附上同一個 `tag`
    List {
        tag: u64,
        request: List,
    },
    Watch(Watch),
    Set(Set),
    Run {
        batch: u64,
        request: Run,
    },
    /// 啟動後的第一次沒有 `ticket`；回覆用 [`PluginEvent::Answered`]
    Configure {
        ticket: Option<u64>,
        request: Configure,
    },
    /// 開啟插件自己的視窗
    Open {
        ticket: u64,
        request: Run,
    },
}

/// 需要檔案、視窗或插件管理員的操作，由主程式執行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppAction {
    EnablePlugin(String),
    DisablePlugin(String),
    RestartPlugin(String),
    AddPlugin,
    RemovePlugin(String),
    CheckPlugin(String),
    ChooseImage,
    /// 開啟放紀錄檔的資料夾
    OpenLogs,
    /// 把紀錄檔與設定摘要存成一個檔案；位置由使用者選
    ExportLogs,
    /// 再載入一次這些插件在畫面裡執行的檔案
    RestartModules(Vec<String>),
    /// AI 工具要啟動哪個程式
    AccessSetup,
    PluginTexts {
        plugin: String,
        language: String,
    },
    PluginIcon {
        plugin: String,
        icon: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginInfo {
    pub id: String,
    pub name: Label,
    pub version: String,
    /// 內建插件不需要另外同意
    pub builtin: bool,
    /// 內建插件在清單的順序；外部插件由畫面依名稱排列
    pub order: usize,
    /// 讀不出來時是空的
    pub provides: Vec<Ability>,
    /// 控制的軟體，寫執行中程式名稱的開頭；有寫的內建插件不會自動啟用，偵測到才提示
    pub detect: Vec<String>,
}

impl PluginInfo {
    pub(crate) fn say_name(&self) -> Say {
        Say::label(&self.id, &self.name)
    }

    /// 有獨立執行的程式，才有連線狀態。
    pub fn has_device(&self) -> bool {
        // 讀不出來的當成有，才會顯示成無法啟動
        self.provides.is_empty() || self.provides.contains(&Ability::Device)
    }

    /// 內建的排法與樣式是主畫面的基底，不能停用。
    fn is_essential(&self) -> bool {
        let provides = |ability| self.provides.contains(&ability);
        self.builtin
            && !self.has_device()
            && (provides(Ability::Layouts) || provides(Ability::Styles))
    }
}

/// `settings.json` 的內容。讀取用 [`SettingsFile::read`]，舊版的格式才會轉換。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsFile {
    /// 讀到的檔案是第幾版的格式；存檔時一律是 [`SettingsFile::VERSION`]
    pub version: u32,
    pub settings: Settings,
    pub remembered: Remembered,
    pub plugins: BTreeSet<String>,
    /// 處理過哪些內建插件：自動啟用、提示過或使用者自己啟用的；其他的是還沒用過。0.1.0 沒有這個欄位
    #[serde(skip_serializing_if = "Option::is_none")]
    pub known: Option<BTreeSet<String>>,
    /// 使用者同意啟用外部插件時，檔案的指紋；改變後要重新同意
    pub approved: BTreeMap<String, String>,
    /// 使用者改過的插件設定
    pub configured: BTreeMap<String, SettingValues>,
    /// 插件自己判斷的切法，重新開啟後送回給它；見 [`Configure::learned`]
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub learned: BTreeMap<String, BTreeMap<String, String>>,
    pub access: BTreeMap<String, AccessLevel>,
    pub updates: Option<UpdateRecord>,
    /// 剛由收合側欄轉換而來，清單還沒顯示原本展開的輸出，見 [`show_opened`](crate::show_opened)
    #[serde(skip)]
    pub was_side: bool,
}

impl SettingsFile {
    /// 目前的格式。改變格式時加一，並在 `settings/old.rs` 轉換舊版。
    pub const VERSION: u32 = 3;
    /// 從這一版開始沒有收合側欄等舊的排法。
    pub const NEW_LAYOUTS: u32 = 2;

    /// 內容不正確，或由更新的版本寫入時是 `None`。
    pub fn read(json: &[u8]) -> Option<Self> {
        let mut file: Json = serde_json::from_slice(json).ok()?;
        let version = file.get("version")?.as_u64()?;
        if version > Self::VERSION.into() {
            return None;
        }
        let was_side = version < Self::VERSION.into() && upgrade(&mut file, version);
        let file: Self = serde_json::from_value(file).ok()?;
        Some(Self { was_side, ..file })
    }

    /// 由舊版的格式轉換而來，還沒存成目前的格式。
    pub fn is_converted(&self) -> bool {
        self.version < Self::VERSION
    }
}

/// `session.json` 裡和控制接口有關的內容。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionFile {
    pub version: u32,
    pub core: Session,
    /// 還沒決定保留或復原的改動，重開後仍可復原
    pub undo: Vec<UndoRecord>,
}

#[derive(Clone, Debug, Default)]
pub struct Files {
    pub layout: Layout,
    pub settings: SettingsFile,
    pub session: SessionFile,
    pub messages: MessagesFile,
}

/// 誰改了什麼；連續的同一種操作合併成一筆。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Activity {
    pub time: u64,
    pub actor: String,
    pub method: String,
    pub target: Option<String>,
    pub count: u32,
}

#[derive(Clone, Debug)]
struct Connection {
    client: Client,
    subscribed: bool,
}

#[derive(Clone, Debug)]
struct Proposal {
    connection: ConnectionId,
    client: String,
    change: Change,
}

/// 等使用者同意的改動。
#[derive(Clone, Debug)]
enum Change {
    Ops(Vec<Op>),
    /// 復原先前的改動，內容是 [`UndoRecord::id`]
    Undo(String),
}

#[derive(Clone, Copy, Debug)]
struct Ticket {
    connection: ConnectionId,
    request: u64,
}

pub struct Api {
    state: State,
    remembered: Remembered,
    plugins: BTreeMap<String, PluginInfo>,
    enabled: BTreeSet<String>,
    /// 處理過的內建插件，不再自動啟用或提示
    known: BTreeSet<String>,
    /// 啟用中的插件在畫面裡執行的檔案
    modules: BTreeMap<(String, Ability), ModuleView>,
    approved: BTreeMap<String, String>,
    configured: BTreeMap<String, SettingValues>,
    learned: BTreeMap<String, BTreeMap<String, String>>,
    refused: BTreeMap<String, Option<Text>>,
    /// 等插件回覆的設定與視窗，依送出的順序
    asked: BTreeMap<u64, Asked>,
    /// 外部連線的調整，等插件確認後回報
    awaiting: BTreeMap<u64, Awaiting>,
    access: BTreeMap<String, AccessLevel>,
    messages: Messages,
    /// 存不進去時是設定資料夾
    unsaved: Option<String>,
    proposals: BTreeMap<String, Proposal>,
    /// 失敗訊息對應的按鈕與項目，用來重試；不存檔
    failures: BTreeMap<String, (Id, Vec<Failure>)>,
    /// 失敗訊息對應的隱藏項目，用來重新顯示；不存檔
    hidden_items: BTreeMap<String, Vec<(Key, String)>>,
    undos: Vec<UndoRecord>,
    undo_changed: bool,
    editing: Editing,
    connections: BTreeMap<ConnectionId, Connection>,
    tickets: BTreeMap<u64, Ticket>,
    activity: VecDeque<Activity>,
    meters: Meters,
    /// 上一次送給訂閱者的內容
    snapshot: Snapshot,
    rev: u64,
    session: Session,
    /// `session` 是第幾次要求存檔的
    session_number: u64,
    settings_changed: bool,
    recent: Recent,
    updates: Updates,
    last_number: u64,
    /// 最後一次交給主程式登記的快捷鍵
    hotkeys: Vec<Hotkey>,
    /// 沒有生效的快捷鍵；按鍵改變後就不算
    hotkey_problems: BTreeMap<Id, (Keys, HotkeyProblem)>,
    /// 正在指定新的快捷鍵的連線
    recording: Option<ConnectionId>,
    outputs: Vec<Output>,
    /// 稍後才有結果的回覆；排在變更通知之後
    answers: Vec<Output>,
}

/// 這次開啟後用過的排法與樣式，最近的在最後面。
#[derive(Default)]
struct Recent {
    layouts: Vec<String>,
    styles: Vec<String>,
}

impl Recent {
    fn note(&mut self, settings: &Settings) {
        for (list, now) in [
            (&mut self.layouts, &settings.layout),
            (&mut self.styles, &settings.style),
        ] {
            if list.last() != Some(now) {
                list.retain(|id| id != now);
                list.push(now.clone());
            }
        }
    }
}

/// 正在處理的要求。
struct Caller {
    connection: ConnectionId,
    request: u64,
    client: Client,
    by: By,
    level: Level,
}

/// 之後才會回覆，或立刻回覆的內容。
enum Answer {
    Now(Json),
    Later,
}

impl Api {
    pub fn new(files: Files, plugins: Vec<PluginInfo>, time: Time) -> Self {
        let session = files.session.core.clone();
        let mut core = Core::new(files.layout, session.clone());
        let updates = Updates::new(files.settings.updates);
        let mut enabled = files.settings.plugins;
        // 舊版可以停用
        let essential = plugins.iter().filter(|plugin| plugin.is_essential());
        enabled.extend(essential.map(|plugin| plugin.id.clone()));
        for plugin in &plugins {
            if plugin.has_device() && enabled.contains(&plugin.id) {
                core.add_plugin(&plugin.id);
            }
        }
        let mut access = files.settings.access;
        access.entry("ai".to_owned()).or_insert(AccessLevel::Off);
        let undoable = files
            .session
            .undo
            .iter()
            .filter_map(|undo| undo.message.clone())
            .collect();
        let numbers = files.session.undo.iter().filter_map(|undo| {
            let number = undo.id.strip_prefix('u')?;
            number.parse().ok()
        });
        let placed = core.place_scenes("場景");
        let mut api = Self {
            state: State {
                core,
                settings: files.settings.settings,
                declared: Arc::default(),
                editing: false,
                skipped: false,
                lost_shortcuts: Vec::new(),
            },
            remembered: files.settings.remembered,
            plugins: plugins
                .into_iter()
                .map(|plugin| (plugin.id.clone(), plugin))
                .collect(),
            enabled,
            known: files.settings.known.unwrap_or_default(),
            modules: BTreeMap::new(),
            approved: files.settings.approved,
            configured: files.settings.configured,
            learned: files.settings.learned,
            refused: BTreeMap::new(),
            asked: BTreeMap::new(),
            awaiting: BTreeMap::new(),
            access,
            messages: Messages::load(files.messages, &undoable, time.utc),
            unsaved: None,
            proposals: BTreeMap::new(),
            failures: BTreeMap::new(),
            hidden_items: BTreeMap::new(),
            last_number: numbers.max().unwrap_or(0),
            undos: files.session.undo,
            undo_changed: false,
            editing: Editing::default(),
            connections: BTreeMap::new(),
            tickets: BTreeMap::new(),
            activity: VecDeque::new(),
            meters: Meters::default(),
            snapshot: Snapshot::default(),
            rev: 0,
            session,
            session_number: 0,
            settings_changed: false,
            recent: Recent::default(),
            updates,
            hotkeys: Vec::new(),
            hotkey_problems: BTreeMap::new(),
            recording: None,
            outputs: Vec::new(),
            answers: Vec::new(),
        };
        api.explain_scenes(placed, time);
        api
    }

    pub fn layout(&self) -> &Layout {
        self.state.core.layout()
    }

    pub fn settings_file(&self) -> SettingsFile {
        SettingsFile {
            version: SettingsFile::VERSION,
            settings: self.state.settings.clone(),
            remembered: self.remembered.clone(),
            plugins: self.enabled.clone(),
            known: Some(self.known.clone()),
            approved: self.approved.clone(),
            configured: self.configured.clone(),
            learned: self.learned.clone(),
            access: self.access.clone(),
            updates: self.updates.record(),
            was_side: false,
        }
    }

    pub fn messages_file(&self) -> MessagesFile {
        self.messages.file()
    }

    /// 主程式啟動時要執行的插件。
    pub fn enabled_plugins(&self) -> impl Iterator<Item = &PluginInfo> {
        self.plugins
            .values()
            .filter(|plugin| self.enabled.contains(&plugin.id))
    }

    /// 加入或更新一個插件；外部插件加入後預設不啟用。
    pub fn install(&mut self, plugin: PluginInfo, time: Time) -> Vec<Output> {
        self.plugins.insert(plugin.id.clone(), plugin);
        self.flush(time)
    }

    /// 插件在畫面裡執行的檔案準備好了，或不能使用。
    pub fn set_module(
        &mut self,
        plugin: &str,
        ability: Ability,
        file: ModuleFile,
        time: Time,
    ) -> Vec<Output> {
        let key = (plugin.to_owned(), ability);
        self.modules.insert(key, ModuleView::new(file));
        self.declare();
        self.flush(time)
    }

    /// 停用後不再提供檔案。
    fn forget_modules(&mut self, plugin: &str) {
        self.modules.retain(|(owner, _), _| owner != plugin);
        self.declare();
    }

    fn declare(&mut self) {
        let modules = self.modules.iter();
        let modules = modules.map(|((_, ability), module)| (*ability, module));
        self.state.declared = Arc::new(Declared::new(modules));
    }

    fn report_module(
        &mut self,
        plugin: String,
        ability: Ability,
        load: u64,
        items: Option<Vec<ModuleItem>>,
    ) -> Result<(), ApiError> {
        let key = (plugin, ability);
        let module = self.modules.get_mut(&key);
        // 停用或重新提供後才送達的結果不算
        match module.filter(|module| module.load == Some(load)) {
            Some(module) => module.report(&key.0, items)?,
            None => return Ok(()),
        }
        self.declare();
        Ok(())
    }

    /// 在畫面裡執行的檔案有沒有壞掉的；沒有這種檔案時是 `None`。
    pub fn has_failed_module(&self, plugin: &str) -> Option<bool> {
        let own = self.modules.iter().filter(|((id, _), _)| id == plugin);
        own.map(|(_, module)| module.state == ModuleState::Failed)
            .reduce(|a, b| a || b)
    }

    /// 裝置的程式不會自己恢復，要重新啟動。
    pub fn is_device_broken(&self, plugin: &str) -> bool {
        let phase = self.state.core.phase(plugin);
        matches!(phase, Phase::Failed | Phase::Incompatible)
    }

    pub fn uninstall(&mut self, plugin: &str, time: Time) -> Vec<Output> {
        self.forget_modules(plugin);
        self.plugins.remove(plugin);
        self.settings_changed |= self.enabled.remove(plugin);
        self.settings_changed |= self.approved.remove(plugin).is_some();
        self.settings_changed |= self.configured.remove(plugin).is_some();
        self.settings_changed |= self.learned.remove(plugin).is_some();
        let widgets = &mut self.state.settings.widgets;
        let own = widgets.extract_if(.., |id, _| {
            id.split_once('/').is_some_and(|(owner, _)| owner == plugin)
        });
        self.settings_changed |= own.count() > 0;
        self.state.core.remove_plugin(plugin);
        self.meters.silence(plugin);
        self.flush(time)
    }

    /// 記下使用者同意啟用時的檔案指紋。
    pub fn approve(&mut self, plugin: &str, fingerprint: String, time: Time) -> Vec<Output> {
        self.approved.insert(plugin.to_owned(), fingerprint);
        self.settings_changed = true;
        self.flush(time)
    }

    pub fn approved(&self, plugin: &str) -> Option<&str> {
        self.approved.get(plugin).map(String::as_str)
    }

    /// 檔案和同意時不同：停用並告訴使用者，要重新啟用才會執行。
    pub fn withdraw_approval(&mut self, plugin: &str, time: Time) -> Vec<Output> {
        self.forget_modules(plugin);
        self.settings_changed |= self.enabled.remove(plugin);
        self.settings_changed |= self.approved.remove(plugin).is_some();
        let stopped = PluginEvent::Stopped(Phase::Disabled);
        self.state.core.plugin_event(plugin, stopped, time.ticks);
        self.post_changed(plugin, time);
        self.flush(time)
    }

    pub fn connect(&mut self, client: Client) -> Result<ConnectionId, ApiError> {
        if self.access_of(&client) == Some(AccessLevel::Off) {
            return Err(ApiError::new(ErrorCode::Denied, "這個連線沒有開放"));
        }
        self.last_number += 1;
        let connection = Connection {
            client,
            subscribed: false,
        };
        self.connections.insert(self.last_number, connection);
        Ok(self.last_number)
    }

    pub fn disconnect(&mut self, connection: ConnectionId, time: Time) -> Vec<Output> {
        if self.connections.remove(&connection).is_some() {
            self.state.core.release_actor(connection, time.ticks);
            self.meters.unsubscribe(&mut self.state.core, connection);
            self.set_busy(connection, false);
            self.end_editing(connection);
            self.recording.take_if(|current| *current == connection);
            self.tickets
                .retain(|_, ticket| ticket.connection != connection);
        }
        self.flush(time)
    }

    /// `None` 是本機的使用者，沒有限制。
    fn access_of(&self, client: &Client) -> Option<AccessLevel> {
        match client {
            Client::Window | Client::Tray => None,
            Client::External(name) => {
                Some(self.access.get(name).copied().unwrap_or(AccessLevel::Off))
            }
        }
    }

    pub fn handle(
        &mut self,
        connection: ConnectionId,
        request: Request,
        time: Time,
    ) -> Vec<Output> {
        let id = request.id;
        let result = match self.dispatch(connection, request, time) {
            Ok(Answer::Now(json)) => Some(Ok(json)),
            Ok(Answer::Later) => None,
            Err(error) => Some(Err(error)),
        };
        let mut outputs = self.flush(time);
        // 變更通知先送，畫面收到回覆時就已經有新的值，不會閃回舊的
        if let Some(result) = result {
            outputs.push(Output::Reply {
                connection,
                id,
                result,
            });
        }
        outputs
    }

    /// 主程式完成 [`Output::App`] 的動作。
    pub fn finish(
        &mut self,
        ticket: u64,
        result: Result<Json, ApiError>,
        time: Time,
    ) -> Vec<Output> {
        self.reply_later(ticket, result);
        self.flush(time)
    }

    fn reply_later(&mut self, ticket: u64, result: Result<Json, ApiError>) {
        if let Some(ticket) = self.tickets.remove(&ticket) {
            self.answers.push(Output::Reply {
                connection: ticket.connection,
                id: ticket.request,
                result,
            });
        }
    }

    pub fn plugin(&mut self, plugin: &str, event: PluginEvent, time: Time) -> Vec<Output> {
        self.page_event(plugin, &event);
        self.state.core.plugin_event(plugin, event, time.ticks);
        if !self.is_connected(plugin) {
            self.meters.silence(plugin);
        }
        self.flush(time)
    }

    /// 即時電平不經過狀態快照；用 [`Api::meter_frame`] 取出。
    pub fn meter(&mut self, plugin: &str, meter: &sf_protocol::Meter) {
        self.meters.update(plugin, meter);
    }

    /// 正在訂閱即時電平的連線；沒有人訂閱時主程式不必計時。
    pub fn meter_subscribers(&self) -> impl Iterator<Item = (ConnectionId, MeterFormat)> {
        self.meters.subscribers()
    }

    /// 二進位格式的一筆即時電平，寫進可以重複使用的 `frame`。沒有訂閱時回傳 false。
    pub fn meter_frame(&self, connection: ConnectionId, frame: &mut Vec<u8>) -> bool {
        self.meters.binary(connection, frame)
    }

    /// JSON 格式的一筆即時電平。
    pub fn meter_json(&self, connection: ConnectionId) -> Option<Output> {
        let (version, levels) = self.meters.levels(connection)?;
        Some(Output::Notify {
            connection,
            method: "meters",
            params: json!({ "version": version, "db": levels }),
        })
    }

    /// 下一個需要呼叫 [`Api::tick`] 的時間。
    pub fn next_deadline(&self) -> Option<u64> {
        let core = self.state.core.next_deadline();
        core.into_iter().chain(self.updates.next_deadline()).min()
    }

    pub fn tick(&mut self, time: Time) -> Vec<Output> {
        self.state.core.tick(time.ticks);
        self.poll_updates(time);
        self.flush(time)
    }

    /// 存檔讀不出來時告訴使用者；`restored` 代表已經用備份恢復。
    pub fn report_damaged(&mut self, file: &str, restored: bool, time: Time) -> Vec<Output> {
        self.post_damaged(file, restored, time);
        self.flush(time)
    }

    /// 開啟時轉換了舊版的存檔，結果有和更新前不同的地方。
    ///
    /// `joined` 是合併成一支的推桿原本的名稱；`hidden` 是拆開後多出來、先隱藏的推桿；
    /// `has_lost_undo` 是更新前的 AI 改動不能復原了。
    pub fn report_converted(
        &mut self,
        joined: &[Label],
        hidden: &[Id],
        has_lost_undo: bool,
        time: Time,
    ) -> Vec<Output> {
        self.post_converted(joined, has_lost_undo, time);
        let plugin = hidden.first().and_then(|id| self.layout().faders.get(id));
        if let Some(plugin) = plugin.map(|fader| fader.plugin.clone()) {
            self.post_left_over(&plugin, hidden, time);
        }
        self.flush(time)
    }

    /// [`Output::SaveNow`] 已經寫好第 `number` 次，或存不進去而不再等。
    ///
    /// `unsaved` 是設定資料夾，有檔案持續存不進去時才有，要告訴使用者。
    pub fn saved(&mut self, number: u64, unsaved: Option<String>, time: Time) -> Vec<Output> {
        self.state.core.saved(number);
        self.unsaved = unsaved;
        self.flush(time)
    }

    /// 有調整在等還原紀錄存好，還沒送給插件。
    pub fn is_waiting_for_save(&self, plugin: &str) -> bool {
        self.state.core.is_waiting_for_save(plugin)
    }

    /// 換成新的背景圖片。位置與縮放屬於原本那一張，所以重設；其他調整保留。
    pub fn set_image(&mut self, name: String, time: Time) -> Vec<Output> {
        self.state.settings.background.place = Place::default();
        self.remembered.image = Some(BackgroundImage { name });
        self.settings_changed = true;
        self.flush(time)
    }

    /// 主視窗從看不到變成看得到。
    pub fn window_shown(&mut self, time: Time) -> Vec<Output> {
        self.find_software();
        self.flush(time)
    }

    /// 還沒用過的內建插件，看到它控制的軟體在執行就提示一次。教學期間的訊息不會跳出來，所以等看完教學。
    fn find_software(&mut self) {
        if !self.remembered.knows_tour() {
            return;
        }
        let unused = self.plugins.values().filter(|plugin| {
            plugin.builtin && !plugin.detect.is_empty() && !self.known.contains(&plugin.id)
        });
        let wanted: BTreeMap<_, _> = unused
            .map(|plugin| (plugin.id.clone(), plugin.detect.clone()))
            .collect();
        if !wanted.is_empty() {
            self.outputs.push(Output::FindSoftware(wanted));
        }
    }

    /// [`Output::FindSoftware`] 找到這些插件控制的軟體正在執行。
    pub fn software_found(&mut self, plugins: &[String], time: Time) -> Vec<Output> {
        for id in plugins {
            // 貼出時就記住，不論使用者有沒有理它
            if self.known.insert(id.clone()) {
                self.settings_changed = true;
                self.post_detected(id, time);
            }
        }
        self.flush(time)
    }

    /// 調整群組的預設順序；不算使用者的操作，所以沒有紀錄。
    pub fn order_groups(&mut self, ids: &[Id], time: Time) -> Vec<Output> {
        // 沒有這個群組時維持原本的順序
        let _ = self.state.core.order_groups(ids);
        self.flush(time)
    }

    pub fn phase(&self, plugin: &str) -> Phase {
        self.state.core.phase(plugin)
    }

    /// 是否已經連到軟體。
    pub fn is_connected(&self, plugin: &str) -> bool {
        self.phase(plugin) == Phase::Connected
    }

    /// 插件最後一次的清單。
    pub fn catalog(&self, plugin: &str) -> Option<&Catalog> {
        self.state.core.catalog(plugin)
    }

    /// 送出的設定是否都有結果；結束或停用插件前要先等到。
    pub fn is_settled(&self, plugin: &str) -> bool {
        self.state.core.is_settled(plugin)
    }

    /// 有還沒回覆的操作，例如等插件接受設定。
    pub fn is_waiting(&self) -> bool {
        !(self.tickets.is_empty() && self.asked.is_empty())
    }

    /// 在其他程式中也有效的快捷鍵：登記的結果，以及按下與放開。
    pub fn hotkey(&mut self, event: HotkeyEvent, time: Time) -> Vec<Output> {
        match event {
            HotkeyEvent::Registered(results) => {
                for (Hotkey { id, keys }, problem) in results {
                    match problem {
                        Some(problem) => self.hotkey_problems.insert(id, (keys, problem)),
                        None => self.hotkey_problems.remove(&id),
                    };
                }
            }
            // 送出後才取消的不算
            HotkeyEvent::Pressed { id, .. } if self.hotkeys.iter().all(|one| one.id != id) => {}
            HotkeyEvent::Pressed { id, in_front } => {
                self.note_activity(time);
                if let Some(feature) = Feature::find(&id) {
                    self.run_feature(feature, in_front);
                } else if self
                    .state
                    .core
                    .press_pad(ELSEWHERE, &id, &[], time.ticks)
                    .is_ok()
                {
                    // 軟體離線等不能操作的時候，和按下變灰的按鈕相同，不做任何事
                    self.retire_failures(&id);
                    let method = "pad.press".to_owned();
                    self.record(Client::Window.name(), method, Some(id), time.utc);
                }
            }
            // 按住時刪除的按鈕已經放開
            HotkeyEvent::Released { id } => drop(self.state.core.release_pad(ELSEWHERE, &id)),
        }
        self.flush(time)
    }

    /// 需要畫面的功能由畫面執行。`in_front` 是正在使用 SoundFader 的視窗。
    fn run_feature(&mut self, feature: &Feature, in_front: bool) {
        if feature.elsewhere == Elsewhere::Host {
            self.outputs.push(Output::ToggleWindow);
            return;
        }
        let opens = feature.elsewhere == Elsewhere::Open && !in_front;
        if opens {
            self.outputs.push(Output::ShowWindow);
        }
        for (id, connection) in &self.connections {
            if connection.client == Client::Window {
                self.outputs.push(Output::Notify {
                    connection: *id,
                    method: "shortcut.run",
                    params: json!({ "id": feature.id, "opens": opens }),
                });
            }
        }
    }

    /// 需要登記的有變時交給主程式。
    fn sync_hotkeys(&mut self) {
        let wanted = match self.recording {
            Some(_) => Vec::new(),
            None => self.state.core.global_shortcuts(),
        };
        let same = |(old, new): (&Hotkey, &(Id, Keys))| (&old.id, old.keys) == (&new.0, new.1);
        if self.hotkeys.len() == wanted.len() && self.hotkeys.iter().zip(&wanted).all(same) {
            return;
        }
        let wanted = wanted.into_iter().map(|(id, keys)| Hotkey { id, keys });
        self.hotkeys = wanted.collect();
        self.outputs.push(Output::Hotkeys(self.hotkeys.clone()));
    }

    /// 放開所有「按住」的按鈕。電腦鎖定或睡眠後收不到放開的通知，不能讓麥克風一直開著。
    pub fn release_pads(&mut self, time: Time) -> Vec<Output> {
        self.state.core.drop_holds(None);
        self.flush(time)
    }

    /// 結束程式前解除獨奏與「按住」。主程式要等插件確認或逾時才關閉插件。
    pub fn shutdown(&mut self, time: Time) -> Vec<Output> {
        self.state.core.release_temporary(None);
        self.flush(time)
    }

    /// 等不到插件確認就要結束程式：沒有送到的調整退回，下次開啟時總推桿才不會停在新的值。
    pub fn abandon(&mut self, time: Time) -> Vec<Output> {
        self.state.core.abandon();
        self.flush(time)
    }

    fn dispatch(
        &mut self,
        connection: ConnectionId,
        request: Request,
        time: Time,
    ) -> Result<Answer, ApiError> {
        let Request {
            id: request,
            method,
            params,
        } = request;
        let client = self
            .connections
            .get(&connection)
            .map(|connection| connection.client.clone())
            .ok_or_else(|| ApiError::new(ErrorCode::Denied, "連線已經結束"))?;
        let target = params
            .as_ref()
            .and_then(|params| params.get("id")?.as_str())
            .map(str::to_owned);
        let (level, operation) = Operation::parse(&method, params.clone())?;
        if let Some(access) = self.access_of(&client) {
            let denied = || Err(ApiError::new(ErrorCode::Denied, "這個連線的權限不夠"));
            match (level, access) {
                (Level::Window, _) => return Err(ApiError::local_only()),
                (_, AccessLevel::Off) => return denied(),
                (Level::View, _) => {}
                (_, AccessLevel::View) => return denied(),
                (Level::Edit, AccessLevel::Control) => return denied(),
                (Level::Edit, _) if method.starts_with("plugin.") => {
                    return Err(ApiError::local_only());
                }
                (Level::Edit, _) => {
                    let op = Op {
                        method,
                        params,
                        alias: None,
                    };
                    let change = Change::Ops(vec![op]);
                    return Ok(Answer::Now(
                        self.propose(connection, &client, change, time)?,
                    ));
                }
                (Level::Control, _) => {}
            }
        }
        if level != Level::View {
            self.note_activity(time);
        }
        let caller = Caller {
            connection,
            request,
            by: By {
                actor: connection,
                local: client == Client::Window,
                can_hold: client == Client::Window,
            },
            client,
            level,
        };
        let answer = self.execute(&caller, operation, time)?;
        let quiet = method == "fader.hold" || method.starts_with("message.");
        let noted = matches!(level, Level::Control | Level::Edit) || method == "edit.undo";
        if noted && !quiet {
            self.record(caller.client.name(), method, target, time.utc);
        }
        Ok(answer)
    }

    fn execute(
        &mut self,
        caller: &Caller,
        operation: Operation,
        time: Time,
    ) -> Result<Answer, ApiError> {
        let Caller {
            connection,
            client,
            by,
            ..
        } = caller;
        let (connection, by) = (*connection, *by);
        let is_editing = self.is_editing(connection);
        let core = &mut self.state.core;
        let json = match operation {
            Operation::StateGet {} => {
                self.refresh_snapshot(time);
                self.snapshot.json(self.rev, time.ticks)?
            }
            Operation::StateSubscribe {} => {
                self.refresh_snapshot(time);
                if let Some(connection) = self.connections.get_mut(&connection) {
                    connection.subscribed = true;
                }
                self.snapshot.json(self.rev, time.ticks)?
            }
            Operation::StateUnsubscribe {} => {
                if let Some(connection) = self.connections.get_mut(&connection) {
                    connection.subscribed = false;
                }
                json!({})
            }
            Operation::MetersSubscribe {
                faders,
                sources,
                format,
            } => {
                let table = self
                    .meters
                    .subscribe(core, connection, faders, sources, format);
                serde_json::to_value(table).map_err(ApiError::invalid)?
            }
            Operation::MetersUnsubscribe {} => {
                self.meters.unsubscribe(core, connection);
                json!({})
            }
            Operation::ActivityGet {} => json!({ "entries": self.activity }),

            Operation::FaderSolo { id, solo } => {
                if solo && !self.state.settings.solo_button {
                    return Err(ApiError::new(ErrorCode::Unsupported, "獨奏按鈕已經關閉"));
                }
                core.set_solo(&id, solo)?;
                json!({})
            }
            Operation::FaderHold { id, held } => {
                core.hold_fader(by, &id, held, time.ticks)?;
                json!({})
            }
            Operation::PadPress { id, at } => {
                let pressed = core.press_pad(by, &id, &at, time.ticks)?;
                self.retire_failures(&id);
                press_result(pressed)
            }
            Operation::PadRelease { id } => {
                core.release_pad(by, &id)?;
                json!({})
            }
            Operation::PadClose { id } => {
                core.close_pad(&id)?;
                json!({})
            }
            Operation::FunctionRun { function } => {
                press_result(core.run_function(by, function, time.ticks)?)
            }

            Operation::WindowToggle {} => {
                self.outputs.push(Output::ToggleWindow);
                json!({})
            }
            Operation::ShortcutRecord { on } => {
                if on {
                    self.recording = Some(connection);
                } else {
                    self.recording.take_if(|current| *current == connection);
                }
                json!({})
            }
            Operation::MessageRead { ids } => {
                self.messages.read(ids.as_deref());
                json!({})
            }
            Operation::MessageDismiss { id } => {
                self.dismiss(&id)?;
                json!({})
            }
            Operation::MessageClear {} => {
                self.keep_all();
                self.messages.clear();
                json!({})
            }
            Operation::MessageAct { id, button } => {
                return self.act(caller, &id, &button, time);
            }

            Operation::ChangesPreview { ops } => {
                let mut next = self.state.clone();
                changes::run(&mut next, by, &ops, time)?;
                json!({
                    "items": describe(&self.state, &next),
                    "needsApproval": !by.local && needs_approval(&ops),
                })
            }
            Operation::ChangesApply { ops } => {
                if !by.local && needs_approval(&ops) {
                    if self.access_of(client) != Some(AccessLevel::Ask) {
                        return Err(ApiError::new(ErrorCode::Denied, "這個連線不能改版面"));
                    }
                    self.propose(connection, client, Change::Ops(ops), time)?
                } else {
                    let (undo, items, receipt) = self.apply_batch(client.name(), by, &ops, time)?;
                    if !by.local {
                        let awaiting = Awaiting::Applied { undo, items };
                        return Ok(self.answer_when_settled(caller, awaiting, receipt));
                    }
                    json!({ "status": "applied", "undo": undo })
                }
            }
            Operation::ChangesUndo { undo } => return self.undo(caller, undo.as_deref(), time),

            Operation::PluginTexts { plugin, language } => {
                self.installed(&plugin)?;
                let action = AppAction::PluginTexts { plugin, language };
                return Ok(self.ask_app(caller, action));
            }
            Operation::PluginIcon { plugin, icon } => {
                self.installed(&plugin)?;
                let action = AppAction::PluginIcon { plugin, icon };
                return Ok(self.ask_app(caller, action));
            }
            Operation::PluginCheck { id } => {
                self.installed(&id)?;
                return Ok(self.ask_app(caller, AppAction::CheckPlugin(id)));
            }
            Operation::PluginEnable { id } => return self.enable(caller, id),
            Operation::PluginDisable { id } => {
                if self.installed(&id)?.is_essential() {
                    let reason = "內建的排法與樣式不能停用";
                    return Err(ApiError::new(ErrorCode::Unsupported, reason));
                }
                self.turn_off(&id, time);
                return Ok(self.ask_app(caller, AppAction::DisablePlugin(id)));
            }
            Operation::PluginRestart { id } => {
                self.installed(&id)?;
                return Ok(self.ask_app(caller, AppAction::RestartPlugin(id)));
            }
            Operation::PluginAdd {} => {
                return Ok(self.ask_app(caller, AppAction::AddPlugin));
            }
            Operation::PluginRemove { id } => {
                if self.installed(&id)?.builtin {
                    return Err(ApiError::new(ErrorCode::Unsupported, "內建插件不能移除"));
                }
                self.turn_off(&id, time);
                return Ok(self.ask_app(caller, AppAction::RemovePlugin(id)));
            }
            Operation::PluginConfigure { id, values } => {
                self.configure(caller, id, values)?;
                return Ok(Answer::Later);
            }
            Operation::PluginWindow { id } => {
                self.open_window(caller, id)?;
                return Ok(Answer::Later);
            }
            Operation::ImageChoose {} => {
                return Ok(self.ask_app(caller, AppAction::ChooseImage));
            }
            Operation::LogsOpen {} => {
                return Ok(self.ask_app(caller, AppAction::OpenLogs));
            }
            Operation::LogsExport {} => {
                return Ok(self.ask_app(caller, AppAction::ExportLogs));
            }
            Operation::AccessSetup {} => {
                return Ok(self.ask_app(caller, AppAction::AccessSetup));
            }
            Operation::UpdateCheck {} => self.request_check()?,
            Operation::UpdateInstall {} => self.request_install()?,
            Operation::EditBegin {} => {
                self.begin_editing(connection);
                json!({})
            }
            Operation::EditEnd {} => {
                self.end_editing(connection);
                json!({})
            }
            Operation::EditStep {} => {
                self.next_step(connection);
                json!({})
            }
            Operation::EditUndo {} => self.undo_step(caller)?,
            Operation::PageActivity { busy } => {
                self.set_busy(connection, busy);
                json!({})
            }
            Operation::PageSeen { guide } => {
                if self.remembered.seen.insert(guide) {
                    self.settings_changed = true;
                    // 教學剛看完，視窗已經開著
                    self.find_software();
                }
                json!({})
            }
            Operation::PageFold { section, folded } => {
                let all = &mut self.remembered.folded;
                self.settings_changed |= if folded {
                    all.insert(section)
                } else {
                    all.remove(&section)
                };
                json!({})
            }
            Operation::PageModule {
                plugin,
                ability,
                load,
                items,
            } => {
                self.report_module(plugin, ability, load, items)?;
                json!({})
            }
            Operation::AccessSet { client, level } => {
                self.set_access(client, level, time);
                json!({})
            }

            operation @ (Operation::FaderRemove { .. } | Operation::PadRemove { .. })
                if !is_editing =>
            {
                let before = self.state.clone();
                self.state.edit(by, operation, time)?;
                json!({ "undo": self.remember_undo(client.name(), &before, None)? })
            }
            operation if is_editing && caller.level == Level::Edit => {
                self.edit_step(caller, operation, time)?
            }
            operation => {
                let settings = self.state.settings.clone();
                let result = self.state.edit(by, operation, time)?;
                self.settings_changed |= settings != self.state.settings;
                result
            }
        };
        Ok(Answer::Now(json))
    }

    fn enable(&mut self, caller: &Caller, id: String) -> Result<Answer, ApiError> {
        let plugin = self.installed(&id)?;
        let (has_device, builtin) = (plugin.has_device(), plugin.builtin);
        if self.enabled.insert(id.clone()) {
            if has_device {
                self.state.core.add_plugin(&id);
            }
            self.settings_changed = true;
        }
        if builtin {
            self.settings_changed |= self.known.insert(id.clone());
            self.close_detected(&id);
        }
        Ok(self.ask_app(caller, AppAction::EnablePlugin(id)))
    }

    /// 停用後就無法再送出，先恢復獨奏與「按住」改掉的部分。
    fn turn_off(&mut self, id: &str, time: Time) {
        self.state.core.release_temporary(Some(id));
        self.flush_effects(time);
        self.settings_changed |= self.enabled.remove(id);
        self.leave(id);
        self.forget_modules(id);
    }

    /// 正在用這個插件的排法或樣式時，換回上一個還在的；這次開啟後沒有用過別的就用預設的。
    /// 小面板的排法很少換，所以一律換回預設的。
    fn leave(&mut self, plugin: &str) {
        let owner = |id: &str| id.split_once('/').map(|(owner, _)| owner.to_owned());
        let default = Settings::default();
        self.recent.note(&self.state.settings);
        let last = |list: &[String], default: &str| {
            let mut used = list.iter().rev();
            let left = used.find(|id| owner(id).is_some_and(|owner| self.enabled.contains(&owner)));
            left.map_or_else(|| default.to_owned(), Clone::clone)
        };
        let settings = &self.state.settings;
        let mut change = Map::new();
        if owner(&settings.layout).as_deref() == Some(plugin) {
            let layout = last(&self.recent.layouts, &default.layout);
            change.insert("layout".to_owned(), layout.into());
        }
        if owner(&settings.flyout).as_deref() == Some(plugin) {
            change.insert("flyout".to_owned(), default.flyout.into());
        }
        if owner(&settings.style).as_deref() == Some(plugin) {
            let style = last(&self.recent.styles, &default.style);
            change.insert("style".to_owned(), style.into());
        }
        if let Ok(next) = settings.patched(&change.into(), &self.state.declared) {
            self.state.settings = next;
        }
    }

    fn installed(&self, id: &str) -> Result<&PluginInfo, ApiError> {
        self.plugins.get(id).ok_or_else(|| ApiError::not_found(id))
    }

    /// 之後才能回覆的要求。
    fn ticket(&mut self, caller: &Caller) -> u64 {
        self.last_number += 1;
        let ticket = Ticket {
            connection: caller.connection,
            request: caller.request,
        };
        self.tickets.insert(self.last_number, ticket);
        self.last_number
    }

    fn ask_app(&mut self, caller: &Caller, action: AppAction) -> Answer {
        let ticket = self.ticket(caller);
        self.outputs.push(Output::App { ticket, action });
        Answer::Later
    }

    fn set_access(&mut self, client: String, level: AccessLevel, time: Time) {
        // 要在中斷連線之前，對方才收得到通知
        if level != AccessLevel::Ask {
            self.close_proposals(&client);
        }
        if level == AccessLevel::Off {
            let closed: Vec<ConnectionId> = self
                .connections
                .iter()
                .filter(|(_, connection)| connection.client == Client::External(client.clone()))
                .map(|(id, _)| *id)
                .collect();
            for id in closed {
                self.connections.remove(&id);
                self.state.core.release_actor(id, time.ticks);
                self.meters.unsubscribe(&mut self.state.core, id);
                self.outputs.push(Output::Disconnect(id));
            }
        }
        self.access.insert(client, level);
        self.settings_changed = true;
    }

    fn record(&mut self, actor: &str, method: String, target: Option<String>, time: u64) {
        if let Some(last) = self.activity.front_mut()
            && last.actor == actor
            && last.method == method
            && last.target == target
        {
            last.time = time;
            last.count += 1;
            return;
        }
        self.activity.push_front(Activity {
            time,
            actor: actor.to_owned(),
            method,
            target,
            count: 1,
        });
        self.activity.truncate(MAX_ACTIVITY);
    }

    /// 每次操作或收到訊息後，把結果依序交給主程式。
    fn flush(&mut self, time: Time) -> Vec<Output> {
        self.advance_update();
        self.recent.note(&self.state.settings);
        for (connection, table) in self.meters.rebuild(&mut self.state.core) {
            self.notify_table(connection, &table);
        }
        self.flush_effects(time);
        self.post_lost_shortcuts(time);
        self.sync_hotkeys();
        self.messages.sync_conditions(self.conditions(), time.utc);
        if self.connections.values().any(|other| other.subscribed) {
            self.refresh_snapshot(time);
        }
        if std::mem::take(&mut self.settings_changed) {
            self.outputs.push(Output::Save(File::Settings));
        }
        if std::mem::take(&mut self.messages.changed) {
            self.outputs.push(Output::Save(File::Messages));
        }
        self.outputs.append(&mut self.answers);
        std::mem::take(&mut self.outputs)
    }

    fn notify_table(&mut self, connection: ConnectionId, table: &MeterTable) {
        self.outputs.push(Output::Notify {
            connection,
            method: "meters.table",
            params: json!(table),
        });
    }

    fn flush_effects(&mut self, time: Time) {
        if std::mem::take(&mut self.undo_changed) {
            self.state.core.save_first();
        }
        for effect in self.state.core.take_effects() {
            let (plugin, request) = match effect {
                Effect::Save { number, session } => {
                    self.session = session;
                    self.session_number = number;
                    self.save_session();
                    continue;
                }
                Effect::LayoutChanged => {
                    self.outputs.push(Output::Save(File::Layout));
                    continue;
                }
                Effect::Event(event) => {
                    self.event(event, time);
                    continue;
                }
                Effect::List { plugin, tag, known } => {
                    let request = List { known };
                    (plugin, PluginRequest::List { tag, request })
                }
                Effect::Watch { plugin, request } => (plugin, PluginRequest::Watch(request)),
                Effect::Set { plugin, request } => (plugin, PluginRequest::Set(request)),
                Effect::Run {
                    plugin,
                    batch,
                    request,
                } => (plugin, PluginRequest::Run { batch, request }),
            };
            self.outputs.push(Output::Plugin { plugin, request });
        }
        // 插件確認復原後，紀錄才會改變；沒有調整要等它
        if std::mem::take(&mut self.undo_changed) {
            self.save_session();
        }
    }

    fn save_session(&mut self) {
        let undecided = self.undos.iter().filter(|undo| undo.message.is_some());
        self.outputs.push(Output::SaveNow {
            number: self.session_number,
            session: Box::new(SessionFile {
                version: FILE_VERSION,
                core: self.session.clone(),
                undo: undecided.cloned().collect(),
            }),
        });
    }

    /// 重算快照，並把有變的部分送給訂閱者。
    fn refresh_snapshot(&mut self, time: Time) {
        let snapshot = self.build_snapshot();
        // 都是自己定義的型別，不會有無法轉成 JSON 的內容
        let Ok(Some(state)) = snapshot.changes(&self.snapshot) else {
            return;
        };
        self.snapshot = snapshot;
        self.rev += 1;
        let params = json!({ "rev": self.rev, "ticks": time.ticks, "state": state });
        for (id, connection) in &self.connections {
            if connection.subscribed {
                self.outputs.push(Output::Notify {
                    connection: *id,
                    method: "state.changed",
                    params: params.clone(),
                });
            }
        }
    }

    fn build_snapshot(&self) -> Snapshot {
        Snapshot::build(&Inputs {
            core: &self.state.core,
            plugins: &self.plugins,
            enabled: &self.enabled,
            modules: &self.modules,
            configured: &self.configured,
            refused: &self.refused,
            messages: self.messages.entries(),
            settings: &self.state.settings,
            remembered: &self.remembered,
            access: &self.access,
            update: self.updates.view(&self.state.settings),
            undo_steps: self.editing.len(),
            hotkey_problems: &self.hotkey_problems,
            clients: &|connection| {
                let connection = self.connections.get(&connection)?;
                Some(connection.client.name().to_owned())
            },
        })
    }
}

fn needs_approval(ops: &[Op]) -> bool {
    ops.iter()
        .any(|op| Level::of(&op.method) == Some(Level::Edit))
}
