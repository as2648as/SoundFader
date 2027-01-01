//! 測試用的主程式：依序執行控制接口的輸出，插件換成 `sf-core` 測試的假軟體。
#![allow(dead_code)]

#[path = "../../../sf-core/tests/support/mod.rs"]
pub mod core;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde_json::{Value as Json, json};
use sf_api::{
    AccessLevel, Api, ApiError, AppAction, Client, ConnectionId, Files, Hotkey, Output, PluginInfo,
    PluginRequest, Request, SessionFile, SettingsFile, Time, UpdateAction,
};
use sf_core::{Effect, PluginEvent};
use sf_protocol::{Ability, Connection, Status};

#[allow(unused_imports)]
pub use self::core::{APPS, MIXER, Software, on};

pub struct Rig {
    pub api: Api,
    pub time: Time,
    pub software: BTreeMap<String, Software>,
    pub window: ConnectionId,
    pub replies: Vec<(u64, Result<Json, ApiError>)>,
    pub notes: Vec<(ConnectionId, &'static str, Json)>,
    pub app: Vec<(u64, AppAction)>,
    pub closed: Vec<ConnectionId>,
    /// 送給插件的設定與開啟視窗；由測試回覆
    pub asked: Vec<PluginRequest>,
    /// 要主程式做的更新工作；由測試回報結果
    pub updates: Vec<UpdateAction>,
    /// 目前要登記的快捷鍵
    pub hotkeys: Vec<Hotkey>,
    /// 叫出視窗的次數
    pub shown: usize,
    /// 顯示或隱藏視窗的次數
    pub toggled: usize,
    /// 要主程式找的軟體
    pub wanted: Vec<BTreeMap<String, Vec<String>>>,
    pub session: SessionFile,
    /// 存檔停住，只留最新的一次
    pub is_disk_paused: bool,
    unsaved: Option<(u64, SessionFile)>,
    /// 每次送出設定時，已經存檔的復原資料筆數
    pub undo_before_set: Vec<usize>,
    last_request: u64,
    queue: VecDeque<Output>,
    performing: bool,
    /// 暫停的軟體還沒處理的要求
    unanswered: Vec<(String, Effect)>,
}

pub fn plugins() -> Vec<PluginInfo> {
    let info = |id: &str, builtin: bool| PluginInfo {
        id: id.to_owned(),
        name: id.into(),
        version: "1.0".to_owned(),
        builtin,
        order: 0,
        provides: vec![Ability::Device],
        detect: Vec::new(),
    };
    vec![
        info(MIXER, true),
        info(APPS, true),
        info("test.external", false),
    ]
}

impl Rig {
    pub fn new() -> Self {
        let settings = SettingsFile {
            plugins: BTreeSet::from([MIXER.to_owned(), APPS.to_owned()]),
            access: BTreeMap::from([("ai".to_owned(), AccessLevel::Ask)]),
            ..SettingsFile::default()
        };
        Self::open(Files {
            settings,
            ..Files::default()
        })
    }

    pub fn open(files: Files) -> Self {
        let time = Time {
            ticks: 1_000,
            utc: 1_800_000_000_000,
        };
        let session = files.session.clone();
        let mut api = Api::new(files, plugins(), time);
        let window = api.connect(Client::Window).unwrap();
        Self {
            api,
            time,
            software: BTreeMap::from([
                (MIXER.to_owned(), self::core::mixer()),
                (APPS.to_owned(), self::core::apps()),
            ]),
            window,
            replies: Vec::new(),
            notes: Vec::new(),
            app: Vec::new(),
            closed: Vec::new(),
            asked: Vec::new(),
            updates: Vec::new(),
            hotkeys: Vec::new(),
            shown: 0,
            toggled: 0,
            wanted: Vec::new(),
            session,
            is_disk_paused: false,
            unsaved: None,
            undo_before_set: Vec::new(),
            last_request: 0,
            queue: VecDeque::new(),
            performing: false,
            unanswered: Vec::new(),
        }
    }

    /// 用存檔重新開啟；軟體保留目前的值。
    pub fn reopen(self) -> Self {
        let mut next = Self::open(Files {
            layout: self.api.layout().clone(),
            settings: self.api.settings_file(),
            session: self.session,
            messages: self.api.messages_file(),
        });
        next.software = self.software;
        next
    }

    pub fn ai(&mut self) -> ConnectionId {
        self.api.connect(Client::External("ai".to_owned())).unwrap()
    }

    pub fn event(&mut self, plugin: &str, event: PluginEvent) {
        let outputs = self.api.plugin(plugin, event, self.time);
        self.perform(outputs);
    }

    pub fn status(&mut self, plugin: &str, connection: Connection) {
        let status = Status {
            connection,
            ..Status::default()
        };
        self.event(plugin, PluginEvent::Status(status));
    }

    pub fn start(&mut self, plugin: &str) {
        self.event(plugin, PluginEvent::Starting);
        self.status(plugin, Connection::Connected);
    }

    /// 插件不再回覆，要求先留著。
    pub fn pause(&mut self, plugin: &str) {
        self.software.get_mut(plugin).unwrap().paused = true;
    }

    /// 處理留著的要求，之後照常回覆。
    pub fn resume(&mut self, plugin: &str) {
        self.software.get_mut(plugin).unwrap().paused = false;
        let own = self.unanswered.extract_if(.., |(name, _)| name == plugin);
        for (_, effect) in own.collect::<Vec<_>>() {
            for event in self.software.get_mut(plugin).unwrap().answer(effect) {
                self.event(plugin, event);
            }
        }
    }

    /// 插件太久沒有回覆而重新啟動；留著的要求不會執行。
    pub fn restart(&mut self, plugin: &str) {
        self.event(plugin, PluginEvent::Restarting);
        self.unanswered.clear();
        self.software.get_mut(plugin).unwrap().paused = false;
    }

    pub fn wait(&mut self, ms: u64) {
        self.time.ticks += ms;
        let outputs = self.api.tick(self.time);
        self.perform(outputs);
    }

    /// 依序執行；執行中又產生的輸出排在後面，和真正的主程式相同。
    pub fn perform(&mut self, outputs: Vec<Output>) {
        self.queue.extend(outputs);
        if std::mem::replace(&mut self.performing, true) {
            return;
        }
        while let Some(output) = self.queue.pop_front() {
            match output {
                Output::Reply { id, result, .. } => self.replies.push((id, result)),
                Output::Notify {
                    connection,
                    method,
                    params,
                } => self.notes.push((connection, method, params)),
                Output::SaveNow { number, session } => {
                    self.unsaved = Some((number, *session));
                    let outputs = self.store();
                    self.queue.extend(outputs);
                }
                Output::Save(_) => {}
                Output::App { ticket, action } => self.app.push((ticket, action)),
                Output::Update(action) => self.updates.push(action),
                Output::Disconnect(connection) => self.closed.push(connection),
                Output::Hotkeys(hotkeys) => self.hotkeys = hotkeys,
                Output::ShowWindow => self.shown += 1,
                Output::ToggleWindow => self.toggled += 1,
                Output::FindSoftware(wanted) => self.wanted.push(wanted),
                Output::Plugin { plugin, request } => {
                    let name = plugin.clone();
                    if let PluginRequest::Configure { .. } | PluginRequest::Open { .. } = request {
                        self.asked.push(request);
                        continue;
                    }
                    let effect = match request {
                        PluginRequest::List { tag, request } => Effect::List {
                            plugin,
                            tag,
                            known: request.known,
                        },
                        PluginRequest::Watch(request) => Effect::Watch { plugin, request },
                        PluginRequest::Set(request) => {
                            self.undo_before_set.push(self.session.undo.len());
                            Effect::Set { plugin, request }
                        }
                        PluginRequest::Run { batch, request } => Effect::Run {
                            plugin,
                            batch,
                            request,
                        },
                        PluginRequest::Configure { .. } | PluginRequest::Open { .. } => {
                            unreachable!("上面處理過")
                        }
                    };
                    let software = self.software.get_mut(&name).unwrap();
                    if software.paused {
                        self.unanswered.push((name, effect));
                        continue;
                    }
                    for event in software.answer(effect) {
                        self.event(&name, event);
                    }
                }
            }
        }
        self.performing = false;
    }

    fn store(&mut self) -> Vec<Output> {
        if self.is_disk_paused {
            return Vec::new();
        }
        let Some((number, session)) = self.unsaved.take() else {
            return Vec::new();
        };
        self.session = session;
        self.api.saved(number, None, self.time)
    }

    /// 停住的存檔恢復正常。
    pub fn resume_disk(&mut self) {
        self.is_disk_paused = false;
        let outputs = self.store();
        self.perform(outputs);
    }

    /// 送出操作；結果要稍後才有時是 `None`。
    pub fn send(
        &mut self,
        connection: ConnectionId,
        method: &str,
        params: Json,
    ) -> Option<Result<Json, ApiError>> {
        self.last_request += 1;
        let request = Request {
            id: self.last_request,
            method: method.to_owned(),
            params: Some(params),
        };
        let outputs = self.api.handle(connection, request, self.time);
        self.perform(outputs);
        let at = self
            .replies
            .iter()
            .position(|(id, _)| *id == self.last_request)?;
        Some(self.replies.remove(at).1)
    }

    /// 之前送出、當時還沒有結果的操作。
    pub fn late_reply(&mut self) -> Option<Result<Json, ApiError>> {
        self.replies.pop().map(|(_, result)| result)
    }

    pub fn call(
        &mut self,
        connection: ConnectionId,
        method: &str,
        params: Json,
    ) -> Result<Json, ApiError> {
        self.send(connection, method, params).unwrap()
    }

    /// 視窗送出操作，並預期成功。
    pub fn run(&mut self, method: &str, params: Json) -> Json {
        self.call(self.window, method, params).unwrap()
    }

    pub fn state(&mut self) -> Json {
        self.run("state.get", json!({}))
    }

    pub fn group(&mut self, name: &str) -> String {
        let state = self.state();
        let groups = state["groups"].as_object().unwrap();
        groups
            .iter()
            .find(|(_, group)| group["defaultName"] == name)
            .map(|(id, _)| id.clone())
            .unwrap()
    }

    /// 群組的總推桿。
    pub fn master(&mut self, group: &str) -> String {
        let group = self.group(group);
        let state = self.state();
        let mut faders = state["faders"].as_object().unwrap().iter();
        let master = faders.find(|(_, it)| it["master"] == true && it["group"] == *group);
        master.unwrap().0.clone()
    }

    pub fn add(&mut self, source: &str, group: &str) -> String {
        let group = self.group(group);
        let source = format!("{MIXER}/{source}");
        let added = self.run("fader.add", json!({ "group": group, "source": source }));
        added["id"].as_str().unwrap().to_owned()
    }

    /// 在軟體裡中斷路由，寫成 `<來源>><群組>`。只有中斷的推桿可以刪除。
    pub fn unlink(&mut self, route: &str) {
        let software = self.software.get_mut(MIXER).unwrap();
        let prefix = format!("{route}.");
        let items = std::mem::take(&mut software.values);
        let (gone, left) = items
            .into_iter()
            .partition(|(id, _)| id.starts_with(&prefix));
        software.values = left;
        software.unlinked = gone;
        self.event(MIXER, PluginEvent::Changed);
    }

    /// 重新接通剛才中斷的路由。
    pub fn relink(&mut self) {
        let software = self.software.get_mut(MIXER).unwrap();
        let gone = std::mem::take(&mut software.unlinked);
        software.values.extend(gone);
        self.event(MIXER, PluginEvent::Changed);
    }

    /// 靜音一支推桿的切換按鈕。
    pub fn mute_pad(&mut self, x: u8, fader: &str) -> String {
        let added = self.run("pad.add", mute_pad(x, fader));
        added["id"].as_str().unwrap().to_owned()
    }

    /// 記下目前的狀態，做成可以直接執行的功能。
    pub fn capture(&mut self) -> Json {
        let pad = json!({
            "x": 7, "y": 3, "w": 1, "h": 1,
            "function": { "type": "set", "capture": true },
        });
        let pad = self.run("pad.add", pad);
        let function = self.state()["pads"][pad["id"].as_str().unwrap()]["function"].clone();
        self.run("pad.remove", pad);
        function
    }

    pub fn messages(&mut self, kind: &str) -> Vec<Json> {
        let state = self.state();
        let messages = state["messages"].as_object().unwrap();
        messages
            .values()
            .filter(|message| message["kind"] == kind)
            .cloned()
            .collect()
    }
}

/// 和主程式讀取 `settings.json` 相同。
pub fn saved_settings(file: Json) -> SettingsFile {
    SettingsFile::read(file.to_string().as_bytes()).unwrap()
}

pub fn mute_pad(x: u8, fader: &str) -> Json {
    json!({
        "x": x, "y": 0, "w": 1, "h": 1, "text": "靜音",
        "function": { "type": "set", "until": "press", "items": [{ "faders": [fader], "mute": true }] },
    })
}

/// `function.run` 的參數：執行插件的指令。
pub fn run_command(command: &str) -> Json {
    json!({ "function": { "type": "command", "command": command } })
}

/// `function.run` 的參數：把選項換成某個項目。
pub fn set_option(option: &str, item: &str) -> Json {
    json!({ "function": { "type": "set", "items": [{ "option": option, "item": item }] } })
}
