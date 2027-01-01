//! 訊息視窗的內容。只存代號與參數，切換語言後舊訊息也會跟著換。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use sf_core::{Id, Key};

use crate::Say;

const MAX_MESSAGES: usize = 100;
/// 提醒的狀況代號開頭，後面接 [`Key`]
pub(crate) const NOTICE: &str = "notice:";
/// 偵測到還沒用過的插件控制的軟體
pub(crate) const DETECTED: &str = "plugin.detected";
const MAX_AGE_MS: u64 = 30 * 24 * 60 * 60 * 1000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    /// UTC 毫秒
    pub time: u64,
    pub kind: String,
    pub level: MessageLevel,
    pub title: Say,
    pub body: Option<Say>,
    pub items: Vec<MessageItem>,
    pub buttons: Vec<Button>,
    pub target: Option<Jump>,
    pub read: bool,
    /// 剛才的操作有結果要看，或需要使用者決定
    pub attention: bool,
    pub outcome: Option<Outcome>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MessageLevel {
    Info,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MessageItem {
    pub title: Say,
    pub body: Vec<Say>,
    pub target: Option<Jump>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Button {
    pub id: String,
    pub label: Say,
    pub primary: bool,
}

/// 點了要跳到哪裡。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Jump {
    #[serde(rename = "type")]
    pub kind: JumpKind,
    pub id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JumpKind {
    Fader,
    Group,
    Pad,
    Settings,
    Plugin,
}

impl Jump {
    pub(crate) fn new(kind: JumpKind, id: impl Into<String>) -> Self {
        Self {
            kind,
            id: id.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Kept,
    Undone,
    Retried,
    /// 隱藏的項目已經重新顯示
    Shown,
}

/// `messages.json` 的內容。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MessagesFile {
    pub version: u32,
    pub messages: Vec<Message>,
}

impl MessagesFile {
    /// 第 1 版可以跳到場景，現在場景是按鈕的內容，所以不再跳轉。
    pub fn convert(file: &mut Json) {
        let messages = file.get_mut("messages").and_then(Json::as_array_mut);
        for message in messages.into_iter().flatten() {
            let drop_scene = |target: Option<&mut Json>| {
                if let Some(target) = target.filter(|target| target["type"] == "scene") {
                    *target = Json::Null;
                }
            };
            drop_scene(message.get_mut("target"));
            let items = message.get_mut("items").and_then(Json::as_array_mut);
            for item in items.into_iter().flatten() {
                drop_scene(item.get_mut("target"));
            }
        }
    }

    /// 有些推桿合併成一支，跳過去的目標也要跟著換。
    pub fn rename(&mut self, merged: &BTreeMap<Id, Id>) {
        for message in &mut self.messages {
            let items = message.items.iter_mut().map(|item| &mut item.target);
            for target in items.chain([&mut message.target]).flatten() {
                if target.kind == JumpKind::Fader
                    && let Some(id) = merged.get(&target.id)
                {
                    target.id.clone_from(id);
                }
            }
        }
    }
}

impl Message {
    pub(crate) fn new(kind: &str, title: Say) -> Self {
        Self {
            id: String::new(),
            time: 0,
            kind: kind.to_owned(),
            level: MessageLevel::Info,
            title,
            body: None,
            items: Vec::new(),
            buttons: Vec::new(),
            target: None,
            read: false,
            attention: false,
            outcome: None,
        }
    }

    pub(crate) fn button(mut self, id: &str, primary: bool) -> Self {
        self.buttons.push(Button {
            id: id.to_owned(),
            label: Say::key(format!("button.{id}")),
            primary,
        });
        self
    }

    /// 還沒決定的提案與 AI 改動不能清掉。
    fn undecided(&self) -> bool {
        self.outcome.is_none() && self.kind == "change.proposal"
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Messages {
    entries: BTreeMap<String, Message>,
    /// 還成立的狀況：代號對應到訊息。解除時移除，不存檔
    conditions: BTreeMap<String, Option<Id>>,
    last_number: u64,
    pub changed: bool,
}

impl Messages {
    /// 重開後，狀況重新判斷；失敗的動作只留紀錄，因為當時的狀態可能已經不同。
    pub fn load(file: MessagesFile, undoable: &BTreeSet<String>, now: u64) -> Self {
        let mut messages = Self::default();
        for mut message in file.messages {
            if message.kind.starts_with("plugin.") || message.undecided() {
                continue;
            }
            if message.kind == "change.applied" {
                if message.outcome.is_none() && !undoable.contains(&message.id) {
                    message.outcome = Some(Outcome::Kept);
                    message.buttons.clear();
                }
            } else {
                message.buttons.clear();
            }
            let number = message.id.trim_start_matches('m').parse().unwrap_or(0);
            messages.last_number = messages.last_number.max(number);
            messages.entries.insert(message.id.clone(), message);
        }
        messages.prune(now);
        messages
    }

    pub fn file(&self) -> MessagesFile {
        let live: BTreeSet<_> = self.conditions.values().flatten().collect();
        MessagesFile {
            version: 2,
            messages: self
                .entries
                .values()
                .filter(|message| !live.contains(&message.id))
                .cloned()
                .collect(),
        }
    }

    pub fn entries(&self) -> &BTreeMap<String, Message> {
        &self.entries
    }

    pub fn get(&self, id: &str) -> Option<&Message> {
        self.entries.get(id)
    }

    /// 提醒來自哪個插件的哪一則。
    pub fn notice(&self, id: &str) -> Option<Key> {
        let (key, _) = self
            .conditions
            .iter()
            .find(|(_, message)| message.as_deref() == Some(id))?;
        Key::parse(key.strip_prefix(NOTICE)?)
    }

    pub fn next_id(&self) -> String {
        format!("m{}", self.last_number + 1)
    }

    pub fn post(&mut self, mut message: Message, now: u64) -> String {
        message.id = self.next_id();
        message.time = now;
        self.last_number += 1;
        let id = message.id.clone();
        self.entries.insert(id.clone(), message);
        self.prune(now);
        self.changed = true;
        id
    }

    /// 同一個對象的同一種訊息只留最新的一則。沿用原本的編號，連續失敗時畫面才不會一直重新跳出。
    pub fn renew(&mut self, mut message: Message, now: u64) {
        let is_same = |old: &&Message| {
            old.kind == message.kind && old.target.is_some() && old.target == message.target
        };
        let Some(old) = self.entries.values().find(is_same) else {
            self.post(message, now);
            return;
        };
        message.id.clone_from(&old.id);
        message.time = now;
        self.entries.insert(message.id.clone(), message);
        self.changed = true;
    }

    fn prune(&mut self, now: u64) {
        let live: BTreeSet<_> = self.conditions.values().flatten().cloned().collect();
        let keep = |message: &Message| message.undecided() || live.contains(&message.id);
        self.entries
            .retain(|_, message| keep(message) || message.time + MAX_AGE_MS > now);
        while self.entries.len() > MAX_MESSAGES {
            let oldest = self
                .entries
                .values()
                .filter(|message| !keep(message))
                .min_by_key(|message| message.time)
                .map(|message| message.id.clone());
            let Some(oldest) = oldest else { break };
            self.entries.remove(&oldest);
        }
    }

    /// 讓狀況訊息和實際狀況一致。使用者關掉的，在解除前不再出現。
    pub fn sync_conditions(&mut self, current: BTreeMap<String, Message>, now: u64) {
        let ended: Vec<String> = self
            .conditions
            .keys()
            .filter(|key| !current.contains_key(*key))
            .cloned()
            .collect();
        for key in ended {
            if let Some(id) = self.conditions.remove(&key).flatten() {
                self.entries.remove(&id);
                self.changed = true;
            }
        }
        for (key, message) in current {
            match self.conditions.get(&key) {
                None => {
                    let id = self.post(message, now);
                    self.conditions.insert(key, Some(id));
                }
                Some(Some(id)) => {
                    // 插件用相同代號更新內容
                    if let Some(old) = self.entries.get_mut(id) {
                        let updated = Message {
                            id: old.id.clone(),
                            time: old.time,
                            read: old.read,
                            ..message
                        };
                        if *old != updated {
                            *old = Message {
                                time: now,
                                read: false,
                                ..updated
                            };
                            self.changed = true;
                        }
                    }
                }
                Some(None) => {}
            }
        }
    }

    pub fn read(&mut self, ids: Option<&[String]>) {
        for message in self.entries.values_mut() {
            if !message.read && ids.is_none_or(|ids| ids.contains(&message.id)) {
                message.read = true;
                self.changed = true;
            }
        }
    }

    pub fn dismiss(&mut self, id: &str) {
        for message in self.conditions.values_mut() {
            if message.as_deref() == Some(id) {
                *message = None;
            }
        }
        self.changed |= self.entries.remove(id).is_some();
    }

    /// 這個對象的這種訊息已經處理過。
    pub fn withdraw(&mut self, kind: &str, target: &Jump) {
        let gone = self.entries.extract_if(.., |_, message| {
            message.kind == kind && message.target.as_ref() == Some(target)
        });
        self.changed |= gone.count() > 0;
    }

    /// 留下還成立的狀況與還沒決定的提案。
    pub fn clear(&mut self) {
        let live: BTreeSet<_> = self.conditions.values().flatten().cloned().collect();
        self.entries
            .retain(|id, message| message.undecided() || live.contains(id));
        self.changed = true;
    }

    /// 換掉提案的內容，並重新引起注意。
    pub fn revise(&mut self, id: &str, body: Say, items: Vec<MessageItem>) {
        if let Some(message) = self.entries.get_mut(id) {
            message.body = Some(body);
            message.items = items;
            message.read = false;
            self.changed = true;
        }
    }

    pub fn finish(&mut self, id: &str, outcome: Outcome) {
        if let Some(message) = self.entries.get_mut(id) {
            message.outcome = Some(outcome);
            message.buttons.clear();
            message.read = true;
            self.changed = true;
        }
    }

    /// 按鈕又按過一次，先前失敗的項目不能再重試；同一顆按鈕只留最新的失敗。
    pub fn retire(&mut self, kind: &str, target: &Jump) -> Vec<String> {
        let retired: Vec<String> = self
            .entries
            .values()
            .filter(|message| {
                message.kind == kind
                    && message.target.as_ref() == Some(target)
                    && !message.buttons.is_empty()
            })
            .map(|message| message.id.clone())
            .collect();
        for id in &retired {
            if let Some(message) = self.entries.get_mut(id) {
                message.buttons.clear();
                self.changed = true;
            }
        }
        retired
    }
}
