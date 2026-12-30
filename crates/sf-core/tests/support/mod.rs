//! 測試用的假軟體：收到核心要做的事就立刻執行並回報，時間由測試控制。`sf-api` 的測試也使用。
#![allow(dead_code)]
// 協定之後還會加欄位，先寫 `..default()`，到時測試才不必一起改
#![allow(clippy::needless_update)]

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use sf_core::{
    Amount, By, Core, Effect, Event, Function, Id, Item, Key, Layout, NewFader, Pad, PadStyle,
    Phase, PluginEvent, Session, Target, Until,
};
use sf_protocol::{
    Availability, Catalog, Choice, ChoiceItem, ChoiceState, Command, Connection, Db, Fader, Group,
    ItemState, KnownRoute, Range, RunEvent, SetItem, Source, State, StateItem, Status, Switch,
    Text, Usability, Value,
};

/// 支援路由的軟體，總音量由 SoundFader 計算。
pub const MIXER: &str = "test.mixer";
/// 推桿自動列出的軟體，本身就有總音量。
pub const APPS: &str = "test.apps";

pub const ME: By = By {
    actor: 1,
    local: true,
    can_hold: true,
};
pub const REMOTE: By = By {
    actor: 2,
    local: false,
    can_hold: false,
};

pub fn db(value: f64) -> Value {
    Value::Level(Db(value))
}

pub fn on(value: bool) -> Value {
    Value::Switch(value)
}

pub fn choice(item: &str) -> Value {
    Value::Choice(item.to_owned())
}

pub struct Software {
    pub catalog: Catalog,
    pub values: BTreeMap<String, Value>,
    /// 改了前者時後者跟著改，除非同時指定了後者
    pub follows: Option<(&'static str, &'static str)>,
    /// 還沒有人問，就已經找到的路由，寫成 `<來源>><群組>`；其他的問到才知道
    pub found: BTreeSet<String>,
    /// 剛中斷的項目，之後可以接回來
    pub unlinked: BTreeMap<String, Value>,
    /// 裝置不在的來源
    pub absent: BTreeSet<String>,
    /// 收到設定也不會改變，而且一直不回答的項目
    pub stuck: BTreeSet<String>,
    /// 回答做不到的項目
    pub refused: BTreeSet<String>,
    /// 軟體的刻度：設定成任何音量都停在這個值
    pub steps: BTreeMap<String, Value>,
    /// 音量超過上限時停在上限，並說明原因
    pub limits: BTreeMap<String, Db>,
    /// 最後一次設定的編號
    pub batch: u64,
    /// 插件自己先靜音的項目，以及它照抄的對象；回報過就清掉
    pub copied: BTreeMap<String, String>,
    /// 選了會說不能用的項目
    pub unusable: BTreeSet<String>,
    /// 收到的設定，依順序
    pub sent: Vec<SetItem>,
    /// 收到的設定與指令，依順序
    pub log: Vec<String>,
    /// 收到的指令是按下、放開或結束，依順序
    pub events: Vec<RunEvent>,
    /// 暫停處理，要求先留著
    pub paused: bool,
    waiting: Vec<Effect>,
    connected: bool,
}

pub struct Desk {
    pub core: Core,
    pub now: u64,
    pub software: BTreeMap<String, Software>,
    /// 最後一次存檔的還原資料
    pub session: Session,
    pub events: Vec<Event>,
    /// 每次送出設定時，已經存檔的還原資料
    pub saved_before_set: Vec<Session>,
    /// 存檔停住，要求先留著
    pub is_disk_paused: bool,
    unsaved: VecDeque<(u64, Session)>,
}

impl Desk {
    pub fn new() -> Self {
        Self::open(Layout::default(), Session::default())
    }

    pub fn open(layout: Layout, session: Session) -> Self {
        let mut core = Core::new(layout, session.clone());
        core.add_plugin(MIXER);
        core.add_plugin(APPS);
        Self {
            core,
            now: 1_000,
            software: BTreeMap::from([(MIXER.to_owned(), mixer()), (APPS.to_owned(), apps())]),
            session,
            events: Vec::new(),
            saved_before_set: Vec::new(),
            is_disk_paused: false,
            unsaved: VecDeque::new(),
        }
    }

    /// 用同一份存檔重新開啟；軟體沒有關閉，保留目前的值。
    pub fn reopen(self) -> Self {
        let mut next = Self::open(self.core.layout().clone(), self.session);
        next.software = self.software;
        for software in next.software.values_mut() {
            software.connected = false;
            software.waiting.clear();
            software.sent.clear();
            software.log.clear();
        }
        next.now = self.now;
        next
    }

    pub fn connect(&mut self, plugin: &str) {
        self.core
            .plugin_event(plugin, PluginEvent::Starting, self.now);
        self.status(plugin, Connection::Connected);
    }

    pub fn status(&mut self, plugin: &str, connection: Connection) {
        let software = self.software.get_mut(plugin).unwrap();
        software.connected = connection == Connection::Connected;
        if !software.connected {
            software.waiting.clear();
        }
        let status = Status {
            connection,
            ..Status::default()
        };
        self.core
            .plugin_event(plugin, PluginEvent::Status(status), self.now);
        self.run();
    }

    pub fn event(&mut self, plugin: &str, event: PluginEvent) {
        self.core.plugin_event(plugin, event, self.now);
        self.run();
    }

    /// 執行核心要做的事，直到沒有為止。
    pub fn run(&mut self) {
        loop {
            let effects = self.core.take_effects();
            if effects.is_empty() {
                return;
            }
            for effect in effects {
                self.perform(effect);
            }
        }
    }

    fn perform(&mut self, effect: Effect) {
        let plugin = match &effect {
            Effect::Save { number, session } => {
                self.unsaved.push_back((*number, session.clone()));
                if !self.is_disk_paused {
                    self.store(usize::MAX);
                }
                return;
            }
            Effect::LayoutChanged => return,
            Effect::Event(event) => {
                self.events.push(event.clone());
                return;
            }
            Effect::Set { plugin, .. } => {
                self.saved_before_set.push(self.session.clone());
                plugin.clone()
            }
            Effect::List { plugin, .. }
            | Effect::Watch { plugin, .. }
            | Effect::Run { plugin, .. } => plugin.clone(),
        };
        let software = self.software.get_mut(&plugin).unwrap();
        if software.paused {
            software.waiting.push(effect);
            return;
        }
        for event in software.answer(effect) {
            self.core.plugin_event(&plugin, event, self.now);
        }
    }

    fn store(&mut self, count: usize) {
        let count = count.min(self.unsaved.len());
        for (number, session) in self.unsaved.drain(..count) {
            self.session = session;
            self.core.saved(number);
        }
    }

    /// 停住的存檔寫好最早的一次。
    pub fn save_one(&mut self) {
        self.store(1);
        self.run();
    }

    /// 停住的存檔恢復正常。
    pub fn resume_disk(&mut self) {
        self.is_disk_paused = false;
        self.store(usize::MAX);
        self.run();
    }

    pub fn pause(&mut self, plugin: &str) {
        self.software.get_mut(plugin).unwrap().paused = true;
    }

    /// 暫停時只處理一個要求；核心接著要求的仍在等。
    pub fn step(&mut self, plugin: &str) {
        let software = self.software.get_mut(plugin).unwrap();
        let effect = software.waiting.remove(0);
        for event in software.answer(effect) {
            self.core.plugin_event(plugin, event, self.now);
        }
        self.run();
    }

    pub fn resume(&mut self, plugin: &str) {
        let software = self.software.get_mut(plugin).unwrap();
        software.paused = false;
        for effect in std::mem::take(&mut software.waiting) {
            self.perform(effect);
        }
        self.run();
    }

    /// 使用者在軟體裡另外改了值。
    pub fn change(&mut self, plugin: &str, id: &str, value: Value) {
        self.change_all(plugin, &[id], value);
    }

    /// 一次改多個項目，插件用同一則訊息回報。
    pub fn change_all(&mut self, plugin: &str, ids: &[&str], value: Value) {
        let software = self.software.get_mut(plugin).unwrap();
        for id in ids {
            software.values.insert((*id).to_owned(), value.clone());
        }
        let state = software.state(ids.iter().map(|id| (*id).to_owned()));
        self.event(plugin, state);
    }

    /// 插件回報一個值，不一定是目前的。
    pub fn reads(&mut self, plugin: &str, id: &str, value: Value) {
        let items = vec![StateItem {
            id: id.to_owned(),
            value: Some(value),
            ..StateItem::default()
        }];
        let state = State {
            items,
            ..State::default()
        };
        self.event(plugin, PluginEvent::State(state));
    }

    /// 插件回答某一次設定。
    pub fn answers(
        &mut self,
        plugin: &str,
        batch: u64,
        id: &str,
        value: Value,
        reason: Option<&str>,
    ) {
        let item = StateItem {
            id: id.to_owned(),
            value: Some(value),
            reason: reason.map(Text::new),
            batch: Some(batch),
            ..StateItem::default()
        };
        let state = State {
            items: vec![item],
            ..State::default()
        };
        self.event(plugin, PluginEvent::State(state));
    }

    pub fn relist(&mut self, plugin: &str) {
        self.event(plugin, PluginEvent::Changed);
    }

    pub fn wait(&mut self, ms: u64) {
        self.now += ms;
        self.core.tick(self.now);
        self.run();
    }

    pub fn value(&self, plugin: &str, id: &str) -> &Value {
        &self.software[plugin].values[id]
    }

    pub fn sent(&self, plugin: &str) -> &[SetItem] {
        &self.software[plugin].sent
    }

    pub fn forget_sent(&mut self) {
        for software in self.software.values_mut() {
            software.sent.clear();
            software.log.clear();
        }
        self.saved_before_set.clear();
    }

    pub fn group(&self, plugin: &str, id: &str) -> Id {
        let groups = &self.core.layout().groups;
        groups
            .iter()
            .find(|(_, group)| group.plugin == plugin && group.last.id == id)
            .map(|(id, _)| id.clone())
            .unwrap()
    }

    /// 群組的總推桿。
    pub fn master(&self, plugin: &str, group: &str) -> Id {
        let layout = self.core.layout();
        let master = layout.master_of(&self.group(plugin, group));
        master.unwrap().clone()
    }

    /// 自動列出的推桿。
    pub fn listed(&self, id: &str) -> Id {
        let faders = &self.core.layout().faders;
        faders
            .iter()
            .find(|(_, fader)| fader.plugin == APPS && fader.last.id == id)
            .map(|(id, _)| id.clone())
            .unwrap()
    }

    pub fn try_add(&mut self, by: By, source: &str, group: &str) -> Result<Id, sf_core::Error> {
        let group = self.group(MIXER, group);
        let new = NewFader {
            group,
            source: Key::new(MIXER, source),
            name: None,
            color: None,
            icon: None,
        };
        let id = self.core.add_fader(by, new);
        self.run();
        id
    }

    pub fn add(&mut self, source: &str, group: &str) -> Id {
        self.try_add(ME, source, group).unwrap()
    }

    /// 某一支推桿上的程式，`mutes` 是 `<代號>.mute`。
    pub fn is_app_muted(&self, id: &str) -> bool {
        *self.value(APPS, &format!("{id}.mute")) == on(true)
    }

    /// 程式開始在裝置播放，推桿的代號是 `<程式>@<裝置>`。第一次播放時，插件照抄它在別處的靜音。
    pub fn play_on(&mut self, program: &str, device: &str) {
        let software = self.software.get_mut(APPS).unwrap();
        let fader = app_on(program, device);
        let (volume, mute) = (fader.volumes[0].clone(), fader.mutes[0].clone());
        if !software.values.contains_key(&mute) {
            let others = software.catalog.faders.iter();
            let mut others = others.filter(|it| it.source.as_deref() == Some(program));
            let muted = others.find(|it| software.values[&it.mutes[0]] == on(true));
            if let Some(muted) = muted {
                software.copied.insert(mute.clone(), muted.mutes[0].clone());
            }
            software.values.insert(mute, on(muted.is_some()));
            software.values.insert(volume, db(-5.0));
        }
        software.catalog.faders.push(fader);
        self.relist(APPS);
    }

    /// 推桿從清單消失，例如程式不再使用那個裝置。
    pub fn leave(&mut self, id: &str) {
        let software = self.software.get_mut(APPS).unwrap();
        software.catalog.faders.retain(|fader| fader.id != id);
        self.relist(APPS);
    }

    /// 插件找到這條已經接通的路由，自動列出。
    pub fn find(&mut self, source: &str, group: &str) -> Id {
        let software = self.software.get_mut(MIXER).unwrap();
        software.found.insert(format!("{source}>{group}"));
        self.relist(MIXER);
        self.route(source, group).unwrap()
    }

    /// 這條路由的推桿。
    pub fn route(&self, source: &str, group: &str) -> Option<Id> {
        let group = self.group(MIXER, group);
        let mut faders = self.core.layout().faders.iter();
        let found =
            faders.find(|(_, it)| it.group == group && it.source.as_deref() == Some(source));
        found.map(|(id, _)| id.clone())
    }

    /// 在軟體裡中斷路由。
    pub fn unlink(&mut self, route: &str) {
        let software = self.software.get_mut(MIXER).unwrap();
        let prefix = format!("{route}.");
        software.values.retain(|id, _| !id.starts_with(&prefix));
        self.relist(MIXER);
    }

    pub fn volume(&mut self, id: &str, value: f64) {
        self.core.set_volume(ME, id, Db(value)).unwrap();
        self.run();
    }

    pub fn mute(&mut self, id: &str, value: bool) {
        self.core.set_mute(ME, id, value).unwrap();
        self.run();
    }

    pub fn option(&mut self, id: &str, item: &str) {
        let function = Function::option(Key::new(APPS, id), item.to_owned());
        self.core.run_function(ME, function, self.now).unwrap();
        self.run();
    }

    /// 記下目前狀態的按鈕。
    pub fn capture(&mut self) -> Id {
        self.function(Function::Set {
            until: Until::Stay,
            items: Vec::new(),
            capture: true,
            confirm: false,
        })
    }

    pub fn solo(&mut self, id: &str, value: bool) {
        self.core.set_solo(id, value).unwrap();
        self.run();
    }

    pub fn pad(&mut self, until: Until, items: Vec<Item>) -> Id {
        self.function(Function::set(until, items))
    }

    pub fn function(&mut self, function: Function) -> Id {
        let used = self.core.layout().pads.len() as u8;
        let id = self
            .core
            .add_pad(Pad {
                x: used % 8,
                y: used / 8,
                w: 1,
                h: 1,
                text: String::new(),
                style: PadStyle::default(),
                function,
            })
            .unwrap();
        self.run();
        id
    }

    /// 選多選一的一項。
    pub fn choose(&mut self, id: &str, at: &[usize]) {
        self.core.press_pad(ME, id, at, self.now).unwrap();
        self.run();
    }

    pub fn press(&mut self, id: &str) {
        self.core.press_pad(ME, id, &[], self.now).unwrap();
        self.run();
    }

    pub fn release(&mut self, id: &str) {
        self.core.release_pad(ME, id).unwrap();
        self.run();
    }

    pub fn shown(&self, id: &str) -> Option<f64> {
        self.core.strip(id).db.map(|db| db.0)
    }

    pub fn muted(&self, id: &str) -> bool {
        self.core.strip(id).mute.unwrap()
    }

    pub fn phase(&self, plugin: &str) -> Phase {
        self.core.phase(plugin)
    }
}

impl Software {
    fn new(catalog: Catalog, values: &[(&str, Value)]) -> Self {
        Self {
            catalog,
            values: values
                .iter()
                .map(|(id, value)| ((*id).to_owned(), value.clone()))
                .collect(),
            follows: None,
            found: BTreeSet::new(),
            unlinked: BTreeMap::new(),
            absent: BTreeSet::new(),
            stuck: BTreeSet::new(),
            refused: BTreeSet::new(),
            steps: BTreeMap::new(),
            limits: BTreeMap::new(),
            batch: 0,
            copied: BTreeMap::new(),
            unusable: BTreeSet::new(),
            sent: Vec::new(),
            log: Vec::new(),
            events: Vec::new(),
            paused: false,
            waiting: Vec::new(),
            connected: false,
        }
    }

    fn state(&mut self, ids: impl Iterator<Item = String>) -> PluginEvent {
        let copied = &mut self.copied;
        PluginEvent::State(State {
            items: ids
                .filter_map(|id| {
                    let value = self.values.get(&id).cloned()?;
                    Some(StateItem {
                        copied_from: copied.remove(&id),
                        id,
                        value: Some(value),
                        ..StateItem::default()
                    })
                })
                .collect(),
            ..State::default()
        })
    }

    pub fn answer(&mut self, effect: Effect) -> Vec<PluginEvent> {
        match effect {
            Effect::List { tag, known, .. } => {
                let catalog = self.list(&known);
                vec![PluginEvent::Listed { tag, catalog }]
            }
            Effect::Watch { request, .. } => vec![self.state(request.items.into_iter())],
            Effect::Set { request, .. } => {
                let batch = request.batch;
                self.batch = batch;
                let mut state = State::default();
                let own = |id: &str| request.items.iter().find(|item| item.id == id);
                if let Some((leader, follower)) = self.follows
                    && let (Some(item), None) = (own(leader), own(follower))
                {
                    self.values.insert(follower.to_owned(), item.value.clone());
                    state.items.push(StateItem {
                        id: follower.to_owned(),
                        value: Some(item.value.clone()),
                        ..StateItem::default()
                    });
                }
                for SetItem { id, value, create } in request.items {
                    self.sent.push(SetItem {
                        id: id.clone(),
                        value: value.clone(),
                        create,
                    });
                    self.log.push(format!("{id}={value:?}"));
                    if self.stuck.contains(&id) {
                        continue;
                    }
                    let is_missing = !create && !self.values.contains_key(&id);
                    let limit = self.limits.get(&id).copied();
                    let limit = limit.filter(|max| matches!(value, Value::Level(db) if db > *max));
                    let unusable = match &value {
                        Value::Choice(choice) => self.unusable.get(choice),
                        _ => None,
                    };
                    let reason = if self.refused.contains(&id) || is_missing {
                        Some("error.refused")
                    } else if let Some(choice) = unusable {
                        state.choices.push(unusable_item(&id, choice));
                        Some("error.license")
                    } else if let Some(max) = limit {
                        self.values.insert(id.clone(), Value::Level(max));
                        Some("error.limited")
                    } else {
                        let value = self.steps.get(&id).cloned().unwrap_or(value);
                        self.values.insert(id.clone(), value);
                        None
                    };
                    state.items.push(StateItem {
                        value: self.values.get(&id).cloned(),
                        reason: reason.map(Text::new),
                        batch: Some(batch),
                        id,
                        ..StateItem::default()
                    });
                }
                vec![
                    PluginEvent::State(state),
                    PluginEvent::SetDone {
                        batch,
                        result: Ok(()),
                    },
                ]
            }
            Effect::Run { batch, request, .. } => {
                self.log.push(request.command);
                self.events.push(request.event);
                vec![PluginEvent::RunDone {
                    batch,
                    result: Ok(()),
                }]
            }
            Effect::Save { .. } | Effect::LayoutChanged | Effect::Event(_) => Vec::new(),
        }
    }

    pub fn list(&self, known: &[KnownRoute]) -> Catalog {
        let known = known.iter().map(|it| (it.source.clone(), it.group.clone()));
        let found = self.found.iter().filter_map(|route| route.split_once('>'));
        let found = found.map(|(source, group)| (source.to_owned(), group.to_owned()));
        let routes: BTreeSet<(String, String)> = found.chain(known).collect();
        let mut catalog = self.catalog.clone();
        let routes = routes
            .iter()
            .map(|(source, group)| self.route(source, group));
        catalog.faders.extend(routes);
        catalog
    }

    fn route(&self, source: &str, group: &str) -> Fader {
        let id = format!("{source}>{group}");
        let prefix = format!("{id}.");
        let linked = self.values.keys().filter(|item| item.starts_with(&prefix));
        let linked: Vec<String> = linked.cloned().collect();
        let availability = if self.absent.contains(source) {
            Availability::Absent
        } else if linked.is_empty() {
            Availability::Unlinked
        } else {
            Availability::Active
        };
        let items = if linked.is_empty() {
            ["left", "right", "mute"]
                .map(|it| format!("{id}.{it}"))
                .to_vec()
        } else {
            linked
        };
        let (mutes, volumes) = items.into_iter().partition(|item| item.ends_with("mute"));
        Fader {
            id,
            availability,
            group: group.to_owned(),
            source: Some(source.to_owned()),
            range: Range {
                max: Db(12.0),
                ..Range::default()
            },
            volumes,
            mutes,
            ..Fader::default()
        }
    }
}

pub fn mixer() -> Software {
    let group = |id: &str| Group {
        id: id.to_owned(),
        name: id.into(),
        routable: true,
        ..Group::default()
    };
    let source = |id: &str| Source {
        id: id.to_owned(),
        name: id.into(),
        routable: true,
        ..Source::default()
    };
    let catalog = Catalog {
        groups: vec![group("main"), group("phones")],
        faders: ["main", "phones"].map(master).to_vec(),
        sources: ["mic", "music", "web", "chat"].map(source).to_vec(),
        commands: vec![
            Command {
                id: "restart".to_owned(),
                name: "Restart".into(),
                risky: true,
                ..Command::default()
            },
            Command {
                id: "tap".to_owned(),
                name: "Tap".into(),
                ..Command::default()
            },
        ],
        ..Catalog::default()
    };
    Software::new(
        catalog,
        &[
            ("mic>main.left", db(-12.0)),
            ("mic>main.right", db(-12.0)),
            ("mic>main.mute", on(false)),
            ("music>main.left", db(-6.0)),
            ("music>main.right", db(-9.0)),
            ("music>main.mute", on(false)),
            ("web>main.left", db(-9.0)),
            ("web>main.right", db(-9.0)),
            ("web>main.mute", on(true)),
            ("mic>phones.left", db(0.0)),
            ("mic>phones.right", db(0.0)),
            ("mic>phones.mute", on(false)),
        ],
    )
}

/// 由 SoundFader 計算的總推桿。
pub fn master(group: &str) -> Fader {
    Fader {
        id: format!("{group}.master"),
        group: group.to_owned(),
        ..Fader::default()
    }
}

pub fn app(id: &str, group: &str) -> Fader {
    Fader {
        id: id.to_owned(),
        group: group.to_owned(),
        source: Some(id.to_owned()),
        volumes: vec![format!("{id}.volume")],
        mutes: vec![format!("{id}.mute")],
        ..Fader::default()
    }
}

/// 程式在某個裝置上的推桿；音量與靜音的項目固定屬於那個裝置。
pub fn app_on(program: &str, device: &str) -> Fader {
    Fader {
        source: Some(program.to_owned()),
        ..app(&format!("{program}@{device}"), device)
    }
}

/// 不能接到群組的來源。
pub fn program(id: &str) -> Source {
    Source {
        id: id.to_owned(),
        name: id.into(),
        ..Source::default()
    }
}

pub fn apps() -> Software {
    let catalog = Catalog {
        groups: vec![
            Group {
                id: "speakers".to_owned(),
                name: "Speakers".into(),
                ..Group::default()
            },
            Group {
                id: "headset".to_owned(),
                name: "Headset".into(),
                ..Group::default()
            },
        ],
        sources: ["browser", "game"].map(program).to_vec(),
        faders: vec![
            app("browser", "speakers"),
            app("game", "speakers"),
            Fader {
                volumes: vec!["speakers.volume".to_owned()],
                mutes: vec!["speakers.mute".to_owned()],
                ..master("speakers")
            },
        ],
        switches: vec![Switch {
            id: "night".to_owned(),
            name: "Night".into(),
        }],
        options: vec![Choice {
            id: "effect".to_owned(),
            name: "Effect".into(),
            items: ["off", "hall", "room"]
                .map(|id| ChoiceItem {
                    id: id.to_owned(),
                    name: id.into(),
                    ..ChoiceItem::default()
                })
                .to_vec(),
            ..Choice::default()
        }],
        ..Catalog::default()
    };
    Software::new(
        catalog,
        &[
            ("speakers.volume", db(-10.0)),
            ("speakers.mute", on(false)),
            ("browser.volume", db(-3.0)),
            ("browser.mute", on(false)),
            ("game.volume", db(-5.0)),
            ("game.mute", on(false)),
            ("night", on(false)),
            ("effect", Value::Choice("off".to_owned())),
        ],
    )
}

pub fn faders(ids: &[&Id]) -> Target {
    Target::Faders(ids.iter().map(|id| (*id).clone()).collect())
}

/// 同一個來源的所有推桿。
pub fn kind(plugin: &str, source: &str) -> Target {
    Target::Kind(Key::new(plugin, source))
}

pub fn mute_item(target: Target, on: bool) -> Item {
    Item::Faders {
        target,
        level: None,
        mute: Some(on),
    }
}

pub fn level_item(target: Target, value: f64) -> Item {
    Item::Faders {
        target,
        level: Some(Amount::To(Db(value))),
        mute: None,
    }
}

pub fn adjust_item(target: Target, by: f64) -> Item {
    Item::Faders {
        target,
        level: Some(Amount::By(by)),
        mute: None,
    }
}

pub fn mute_action(ids: &[&Id]) -> Item {
    mute_item(faders(ids), true)
}

pub fn level_action(id: &Id, value: f64) -> Item {
    level_item(faders(&[id]), value)
}

pub fn item_state(within: &str, item: &str, state: Usability) -> ChoiceState {
    ChoiceState {
        within: within.to_owned(),
        item: item.to_owned(),
        state: ItemState {
            state,
            ..ItemState::default()
        },
    }
}

pub fn unusable_item(option: &str, item: &str) -> ChoiceState {
    item_state(option, item, Usability::Unusable)
}
