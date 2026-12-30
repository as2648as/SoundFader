//! 核心本體：保存狀態、決定要送出什麼，以及先存檔再送出的順序。

use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use serde::{Deserialize, Serialize};
use sf_protocol::{Resolve, Run, Scope, Set, SetItem, Text, Value, Watch};

use crate::Key;
use crate::catalog::{Lacking, Resolving};
use crate::layout::{FaderLayout, Id, Layout, Level, Origin};
use crate::level::same_value;
use crate::pad::{Change, Prop, PropKind, Shift};
use crate::plugin::{Cause, InFlight, Item, Kind, Outgoing, Pending, Plugin, Queued};
use crate::receipt::{Receipt, Unapplied};
use crate::revert::Unproven;

/// 音量與靜音送出後，等這麼久仍不相符就以實際狀態為準。
const SETTLE_MS: u64 = 500;
/// 選項可能要切換裝置，需要比較久。
const SETTLE_OPTION_MS: u64 = 3_000;

/// 要做的事，必須依序執行。
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// 馬上存檔，存好後呼叫 [`Core::saved`]；靠它還原的調整會等到那時才送出，其他的不必等
    Save {
        /// 第幾次；較新的內容已經包含較舊的，只存最新的即可
        number: u64,
        session: Session,
    },
    /// 版面有變，稍後存檔即可
    LayoutChanged,
    List {
        plugin: String,
    },
    Resolve {
        plugin: String,
        tag: u64,
        request: Resolve,
    },
    Watch {
        plugin: String,
        request: Watch,
    },
    Set {
        plugin: String,
        batch: u64,
        request: Set,
    },
    Run {
        plugin: String,
        batch: u64,
        request: Run,
    },
    Event(Event),
}

/// 需要讓使用者或其他連線知道的事。
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    PadFailed {
        pad: Id,
        failures: Vec<Failure>,
    },
    /// 關閉的「切換」按鈕不是由它開啟的，沒有原本的值可以恢復，所以這些維持不變
    PadKept {
        pad: Id,
        kept: Vec<Prop>,
    },
    OptionFailed {
        option: Key,
        reason: Option<Text>,
        /// 因此從清單隱藏的項目
        hidden: Option<String>,
    },
    CommandFailed {
        command: Key,
        reason: Option<Text>,
    },
    /// 直接調整的音量或靜音沒有生效，或新增的路由無法建立或取得
    FaderFailed {
        fader: Id,
        plugin: String,
        reason: Option<Text>,
    },
    Probed {
        ticket: u64,
        results: Vec<ProbeResult>,
    },
    /// [`Core::follow`] 等的項目全部有結果了
    Settled {
        ticket: u64,
        /// 空的代表全部生效
        unapplied: Vec<Unapplied>,
        /// 至少改變了一項
        has_effect: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    pub what: Failed,
    pub reason: Option<Text>,
    /// 因此從清單隱藏的項目
    pub hidden: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Failed {
    /// 可以用 [`Core::retry_pad`] 重試
    Change(Change),
    Command(Key),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbeResult {
    /// 軟體裡是否已經有這條路由；查不到時是 `None`
    pub exists: Option<bool>,
    /// 已經使用它的推桿
    pub used_by: Option<Id>,
}

/// 還原需要的資料，寫入完成後才能送出指令。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    /// 開啟中的「切換」按鈕，重開後仍能關閉並恢復
    pub engaged: Vec<EngagedPad>,
    /// 受這些按鈕影響的推桿原本的值，只有受影響的部分
    pub levels: BTreeMap<Id, Level>,
    /// 受這些按鈕影響的選項與開關原本的值
    pub values: BTreeMap<Key, Value>,
    pub restore: Vec<Restore>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EngagedPad {
    pub pad: Id,
    pub changes: Vec<Change>,
}

/// 獨奏與按鈕改過的項目。下次啟動時，值仍是我們寫的才還原。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Restore {
    pub item: Key,
    /// 可能留在軟體裡的值；指令還沒確認時不知道軟體收到了哪一個
    pub wrote: Vec<Value>,
    pub original: Value,
}

#[derive(Clone, Debug)]
pub(crate) struct Written {
    pub wrote: Vec<Value>,
    pub original: Value,
}

impl Written {
    fn new(original: Value) -> Self {
        Self {
            wrote: Vec::new(),
            original,
        }
    }

    pub fn includes(&self, value: &Value) -> bool {
        self.wrote.iter().any(|wrote| same_value(wrote, value))
    }

    fn add(&mut self, value: Option<&Value>) {
        if let Some(value) = value
            && !self.includes(value)
        {
            self.wrote.push(value.clone());
        }
    }
}

/// 開啟中的按鈕。
#[derive(Clone, Debug)]
pub(crate) struct Engaged {
    pub pad: Id,
    /// 「按住」：放開、離線或結束程式時解除
    pub temporary: bool,
    pub holders: Vec<u64>,
    pub changes: Vec<Change>,
}

impl Engaged {
    pub(crate) fn affects(&self, prop: &Prop) -> bool {
        let mut changes = self.changes.iter();
        changes.any(|change| !change.detached && change.prop == *prop)
    }
}

/// 和會移動推桿的選項一起指定的音量或靜音。
///
/// 推桿換到另一組後，音量是它在那裡的值，所以換過去時補一次；沒有換過去就不動。
#[derive(Clone, Debug)]
pub(crate) struct Kept {
    pub prop: Prop,
    pub shift: Shift,
    /// 哪個選項會移動它
    pub option: Key,
    /// 已經換到另一組，等讀到那裡的值
    pub moved: bool,
}

/// 等待再按一次確認。
#[derive(Clone, Debug)]
pub(crate) struct Arm {
    pub actor: u64,
    pub what: String,
    pub until: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Core {
    pub(crate) layout: Layout,
    pub(crate) layout_changed: bool,
    pub(crate) plugins: BTreeMap<String, Plugin>,
    /// 目前不在軟體裡的推桿與群組
    pub(crate) missing: BTreeSet<Id>,
    /// 剛新增、還沒取得路由的推桿；值代表是否由外部連線新增
    pub(crate) fresh: BTreeMap<Id, bool>,
    pub(crate) lacking: BTreeMap<Id, Lacking>,
    pub(crate) solo: BTreeSet<Id>,
    pub(crate) engaged: Vec<Engaged>,
    pub(crate) held: BTreeMap<Id, u64>,
    pub(crate) arms: Vec<Arm>,
    /// 等推桿換到另一組後要補上的音量與靜音
    pub(crate) kept: Vec<Kept>,
    /// 多選項按鈕剛選的項目
    pub(crate) chosen: BTreeMap<Id, usize>,
    /// 選項與開關在按鈕開啟前的值，等插件連線後使用
    pub(crate) saved_values: BTreeMap<Key, Value>,
    pub(crate) restore: BTreeMap<Key, Written>,
    /// 使用者或按鈕剛指定的項目；即使目標值沒變，實際值不同時也要再送一次
    pub(crate) touched: Vec<Prop>,
    /// 正在執行的操作，失敗時才知道要通知誰
    pub(crate) cause: Option<Cause>,
    /// 拖曳中的推桿最後一次失敗，放開後才說明；之後又調得到就拿掉
    pub(crate) held_failures: BTreeMap<Id, Event>,
    /// 正在記錄的操作與它排入的項目
    pub(crate) tracked: Option<(usize, Receipt)>,
    /// 等插件確認的操作，鍵是要回報的對象
    pub(crate) receipts: BTreeMap<u64, Receipt>,
    /// 送出後還沒有確認的調整，沒有送到時要退回
    pub(crate) unproven: Vec<Unproven>,
    /// 正在疊加或解除按鈕的效果，送出前要記下還原紀錄
    pub(crate) stacking: bool,
    pub(crate) meters: BTreeSet<Key>,
    pub(crate) resolving: BTreeMap<u64, Resolving>,
    pub(crate) probes: BTreeMap<u64, Vec<ProbeResult>>,
    /// 最後一次要求存檔的內容
    saved: Session,
    /// 要求存檔幾次
    last_save: u64,
    /// 已經存好第幾次
    stored: u64,
    needs_save: bool,
    last_number: u64,
    pub(crate) effects: Vec<Effect>,
}

impl Core {
    pub fn new(layout: Layout, session: Session) -> Self {
        let mut core = Self {
            saved: session.clone(),
            layout,
            ..Self::default()
        };
        core.missing = core
            .layout
            .faders
            .keys()
            .chain(core.layout.groups.keys())
            .cloned()
            .collect();
        for (id, level) in session.levels {
            if let Some(own) = core.level_mut(&id) {
                if level.db.is_some() {
                    own.db = level.db;
                    own.offsets = level.offsets;
                }
                if level.mute.is_some() {
                    own.mute = level.mute;
                    own.muted = level.muted;
                }
            }
        }
        core.engaged = session
            .engaged
            .into_iter()
            .filter(|engaged| core.layout.pads.contains_key(&engaged.pad))
            .map(|engaged| Engaged {
                pad: engaged.pad,
                temporary: false,
                holders: Vec::new(),
                changes: engaged.changes,
            })
            .collect();
        core.saved_values = session.values;
        core.restore = session
            .restore
            .into_iter()
            .map(|entry| {
                let written = Written {
                    wrote: entry.wrote,
                    original: entry.original,
                };
                (entry.item, written)
            })
            .collect();
        core
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub(crate) fn number(&mut self) -> u64 {
        self.last_number += 1;
        self.last_number
    }

    /// 取出要做的事。每次操作或收到訊息後都要呼叫。
    pub fn take_effects(&mut self) -> Vec<Effect> {
        self.refresh();
        self.report_settled();
        let session = self.session();
        let is_saving = mem::take(&mut self.needs_save) || session != self.saved;
        if is_saving {
            self.last_save += 1;
            self.saved.clone_from(&session);
            self.effects.push(Effect::Save {
                number: self.last_save,
                session,
            });
        }
        self.mark_waiting(is_saving);
        self.send();
        if mem::take(&mut self.layout_changed) {
            self.effects.push(Effect::LayoutChanged);
        }
        mem::take(&mut self.effects)
    }

    /// 還原紀錄已經存好第 `number` 次，等它的調整可以送出了。
    pub fn saved(&mut self, number: u64) {
        self.stored = self.stored.max(number);
    }

    /// 這一步的調整還要靠核心以外的紀錄才能復原：即使自己的還原紀錄沒有變，也要先存檔再送出。
    pub fn save_first(&mut self) {
        self.needs_save = true;
    }

    /// 有調整在等還原紀錄存好。
    pub fn is_waiting_for_save(&self, plugin: &str) -> bool {
        let plugin = self.plugins.get(plugin);
        plugin.is_some_and(|plugin| plugin.is_waiting_for_save(self.stored))
    }

    /// 這一步要存檔時，剛排入的調整都要等它；沒有要存的，需要的還原紀錄先前就存過了。
    fn mark_waiting(&mut self, is_saving: bool) {
        let queues = self.plugins.values_mut().flat_map(|it| &mut it.queue);
        for wait in queues.flat_map(Outgoing::waits) {
            if mem::take(&mut wait.is_new) && is_saving {
                wait.save = self.last_save;
            }
        }
    }

    /// 重算所有項目，把有變的排入送出。
    pub(crate) fn refresh(&mut self) {
        let touched = mem::take(&mut self.touched);
        let mut plugins = mem::take(&mut self.plugins);
        for (name, plugin) in &mut plugins {
            if !plugin.connected() {
                continue;
            }
            let resent = self.changing_together(name, plugin, &touched);
            let mut queue = Vec::new();
            for (id, item) in &mut plugin.items {
                // 還沒讀到目前的值就不能送，否則啟動時會改變軟體的設定
                if item.actual.is_none() && !item.create {
                    continue;
                }
                let Some(value) = self.target(name, id, item, true) else {
                    continue;
                };
                let unchanged = item
                    .target
                    .as_ref()
                    .is_some_and(|target| same_value(target, &value));
                if unchanged && !touched.iter().any(|prop| item.belongs(prop, name, id)) {
                    continue;
                }
                let same =
                    |other: Option<&Value>| other.is_some_and(|other| same_value(other, &value));
                let arrived = match &item.pending {
                    Some(pending) => same(Some(&pending.value)),
                    None => same(item.actual.as_ref()),
                };
                if !arrived || resent.contains(id) {
                    // 直接設定的不用記：沒送到就以軟體的值為準，也不必每次拖曳都先存檔
                    let key = Key::new(name, id);
                    if self.stacking || self.restore.contains_key(&key) {
                        self.remember(key, item, &value);
                    }
                    item.pending = Some(Pending {
                        value: value.clone(),
                        batch: None,
                        deadline: None,
                        cause: self.cause.clone(),
                    });
                    queue.push(id.clone());
                }
                if let Some((op, receipt)) = &mut self.tracked
                    && item.pending.is_some()
                {
                    receipt.expect(*op, Key::new(name, id), item, &value);
                }
                item.latest = None;
                item.latest_reason = None;
                item.target = Some(value);
            }
            for id in queue {
                plugin.enqueue(&id);
            }
        }
        self.plugins = plugins;
        self.forget_proven();
        self.update_restore();
    }

    /// 要一起送出的選項與開關，包含已經是那個值的。
    ///
    /// 屬於整個插件的可能互相影響，例如換預設輸出時通訊裝置跟著換。同一次操作指定了好幾個，
    /// 而其中一個要改變時全部送出，插件才知道哪些是使用者指定的。
    fn changing_together(&self, name: &str, plugin: &Plugin, touched: &[Prop]) -> BTreeSet<String> {
        let is_wide = |id: &str| {
            let mut options = plugin.catalog.options.iter();
            options.all(|option| option.id != id || option.scope == Scope::Plugin)
        };
        let mut is_changing = false;
        let mut together = BTreeSet::new();
        for prop in touched.iter().filter(|prop| prop.kind == PropKind::Value) {
            let Some(key) = Key::parse(&prop.id).filter(|key| key.plugin == *name) else {
                continue;
            };
            let Some(item) = plugin.items.get(&key.id).filter(|_| is_wide(&key.id)) else {
                continue;
            };
            let pending = item.pending.as_ref().map(|pending| &pending.value);
            let current = pending.or(item.actual.as_ref());
            is_changing |= self.target(name, &key.id, item, true).as_ref() != current;
            together.insert(key.id);
        }
        if !is_changing {
            together.clear();
        }
        together
    }

    /// 記下暫時效果改過的項目與解除後的值。
    ///
    /// 已經解除但還沒確認的也要留著，避免送出前就異常結束。
    pub(crate) fn update_restore(&mut self) {
        let mut restore = mem::take(&mut self.restore);
        restore.retain(|key, written| {
            let Some(plugin) = self.plugins.get(&key.plugin) else {
                return true;
            };
            let Some(item) = plugin.items.get(&key.id).filter(|_| plugin.connected()) else {
                return true;
            };
            let Some(target) = &item.target else {
                return true;
            };
            written.original.clone_from(target);
            item.pending.is_some()
        });
        if !self.solo.is_empty() || self.engaged.iter().any(|engaged| engaged.temporary) {
            for (name, plugin) in &self.plugins {
                if !plugin.connected() {
                    continue;
                }
                for (id, item) in &plugin.items {
                    let Some(wrote) = &item.target else { continue };
                    // 已經在軟體裡另外改掉的，不算是我們寫的
                    let ours = item.pending.is_some()
                        || item
                            .actual
                            .as_ref()
                            .is_some_and(|actual| same_value(actual, wrote));
                    if !ours {
                        continue;
                    }
                    if let Some(original) = self.target(name, id, item, false)
                        && !same_value(wrote, &original)
                    {
                        let written = restore
                            .entry(Key::new(name, id))
                            .or_insert_with(|| Written::new(original.clone()));
                        written.original = original;
                        if item.pending.is_some() {
                            written.add(item.actual.as_ref());
                        } else {
                            written.wrote.clear();
                        }
                        written.add(Some(wrote));
                    }
                }
            }
        }
        self.restore = restore;
    }

    /// 送出前記下軟體裡可能的值；確認前就異常結束時，下次啟動仍認得是我們寫的。
    pub(crate) fn remember(&mut self, key: Key, item: &Item, value: &Value) {
        let written = self
            .restore
            .entry(key)
            .or_insert_with(|| Written::new(value.clone()));
        written.original.clone_from(value);
        written.add(item.actual.as_ref());
        written.add(item.pending.as_ref().map(|pending| &pending.value));
        written.add(Some(value));
    }

    /// 推桿可能換用別的項目，例如程式移到另一個裝置。「切換」按鈕的效果屬於推桿，不能留在原本的項目。
    ///
    /// 合併清單前先記下原本的值；仍在推桿上的，之後重算時會清掉。獨奏與「按住」平常就有紀錄。
    pub(crate) fn remember_toggled(&mut self, name: &str) {
        let mut toggled = Vec::new();
        let pads = self.engaged.iter().filter(|engaged| !engaged.temporary);
        for change in pads.flat_map(|engaged| &engaged.changes) {
            let Prop { kind, id: strip } = &change.prop;
            let fader = self.layout.faders.get(strip);
            let Some(Origin::Listed { fader }) = fader
                .filter(|fader| fader.plugin == name && !change.detached)
                .map(|fader| &fader.origin)
            else {
                continue;
            };
            let (kind, ids) = match kind {
                PropKind::Volume => (Kind::Volume, &fader.volumes),
                PropKind::Mute => (Kind::Mute, &fader.mutes),
                PropKind::Value => continue,
            };
            for id in ids {
                let item = Item::new(kind, Some(strip.clone()));
                if let Some(value) = self.target(name, id, &item, false) {
                    toggled.push((id.clone(), item, value));
                }
            }
        }
        for (id, item, value) in toggled {
            let own = self.without_pads(|core| core.target(name, &id, &item, false));
            if let Some(own) = own.filter(|own| !same_value(own, &value)) {
                let written = self
                    .restore
                    .entry(Key::new(name, &id))
                    .or_insert_with(|| Written::new(own.clone()));
                written.original = own;
                written.add(Some(&value));
            }
        }
    }

    /// 插件會讓新增的聲音照抄同一個程式的靜音，但不知道哪些是按鈕或獨奏暫時造成的。
    ///
    /// 收到「清單變了」時就要記下：等清單送到時可能已經解除，看不出來了。
    pub(crate) fn note_copied_mutes(&mut self, name: &str) {
        let Some(mut plugin) = self.plugins.remove(name) else {
            return;
        };
        // 每個程式的靜音：是不是全部靜音，以及是不是全部由使用者靜音
        let mut mutes: BTreeMap<Key, (bool, bool)> = BTreeMap::new();
        self.without_pads(|core| {
            for (id, item) in &plugin.items {
                let (Kind::Mute, Some(Value::Switch(on))) = (item.kind, &item.actual) else {
                    continue;
                };
                let fader = item
                    .strip
                    .as_ref()
                    .and_then(|it| core.layout.faders.get(it));
                if let Some(identity) = fader.and_then(FaderLayout::identity) {
                    let own = core.target(name, id, item, false) == Some(Value::Switch(true));
                    let (all_on, all_own) = mutes.entry(identity).or_insert((true, true));
                    *all_on &= on;
                    *all_own &= own;
                }
            }
        });
        let copied = mutes.into_iter().filter(|(_, (on, own))| *on && !own);
        plugin.copied_mutes.extend(copied.map(|(id, _)| id));
        self.plugins.insert(name.to_owned(), plugin);
    }

    /// 新出現的項目若是照抄來的靜音，第一次讀到時還原。推桿自己就設定成靜音的不算。
    pub(crate) fn undo_copied_mutes<'a>(
        &mut self,
        name: &str,
        copied: &BTreeSet<Key>,
        added: impl Iterator<Item = (&'a String, &'a Item)>,
    ) {
        for (id, item) in added.filter(|(_, item)| item.kind == Kind::Mute) {
            let fader = item.strip.as_ref();
            let Some(fader) = fader.and_then(|it| self.layout.faders.get(it)) else {
                continue;
            };
            let is_copied = fader.identity().is_some_and(|it| copied.contains(&it));
            if is_copied && fader.level.mute != Some(true) {
                self.restore
                    .entry(Key::new(name, id))
                    .or_insert_with(|| Written {
                        wrote: vec![Value::Switch(true)],
                        original: Value::Switch(false),
                    });
            }
        }
    }

    /// 當作沒有任何按鈕開啟。
    pub(crate) fn without_pads<T>(&mut self, work: impl FnOnce(&Self) -> T) -> T {
        let engaged = mem::take(&mut self.engaged);
        let result = work(self);
        self.engaged = engaged;
        result
    }

    fn session(&self) -> Session {
        let engaged: Vec<_> = self
            .engaged
            .iter()
            .filter(|engaged| !engaged.temporary)
            .map(|engaged| EngagedPad {
                pad: engaged.pad.clone(),
                changes: engaged.changes.clone(),
            })
            .collect();
        let mut levels: BTreeMap<Id, Level> = BTreeMap::new();
        let mut values = BTreeMap::new();
        for change in engaged.iter().flat_map(|engaged| &engaged.changes) {
            if change.detached {
                continue;
            }
            let id = &change.prop.id;
            match (change.prop.kind, self.level(id)) {
                // 只記受影響的部分；否則按鈕開啟期間，每次拖曳其他部分都要先存檔
                (PropKind::Volume, Some(level)) => {
                    let saved = levels.entry(id.clone()).or_default();
                    saved.db = level.db;
                    saved.offsets.clone_from(&level.offsets);
                }
                (PropKind::Mute, Some(level)) => {
                    let saved = levels.entry(id.clone()).or_default();
                    saved.mute = level.mute;
                    saved.muted.clone_from(&level.muted);
                }
                (PropKind::Value, _) => {
                    if let Some(key) = Key::parse(id) {
                        let base = self
                            .item(&key)
                            .and_then(|item| item.base.as_ref())
                            .or(self.saved_values.get(&key));
                        values.extend(base.map(|base| (key, base.clone())));
                    }
                }
                _ => {}
            }
        }
        Session {
            engaged,
            levels,
            values,
            restore: self
                .restore
                .iter()
                .map(|(item, written)| Restore {
                    item: item.clone(),
                    wrote: written.wrote.clone(),
                    original: written.original.clone(),
                })
                .collect(),
        }
    }

    fn send(&mut self) {
        let mut plugins = mem::take(&mut self.plugins);
        for (name, plugin) in &mut plugins {
            if !plugin.connected() {
                continue;
            }
            while plugin.in_flight.is_none() {
                let Some(outgoing) = plugin.take_ready(self.stored) else {
                    break;
                };
                let batch = self.number();
                match outgoing {
                    Outgoing::Set(queued) => {
                        let mut items = Vec::with_capacity(queued.len());
                        for Queued { id, value, .. } in queued {
                            let Some(item) = plugin.items.get_mut(&id) else {
                                continue;
                            };
                            let Some(pending) = &mut item.pending else {
                                continue;
                            };
                            let value = value.unwrap_or_else(|| pending.value.clone());
                            if same_value(&value, &pending.value) {
                                pending.batch = Some(batch);
                            }
                            items.push(SetItem {
                                id,
                                value,
                                create: item.create,
                            });
                        }
                        if items.is_empty() {
                            continue;
                        }
                        // 先靜音、最後才解除，調整音量的過程才不會突然變大聲
                        items.sort_by_key(|item| match item.value {
                            Value::Switch(true) => 0,
                            Value::Switch(false) => 2,
                            _ => 1,
                        });
                        plugin.in_flight = Some(InFlight {
                            batch,
                            command: None,
                        });
                        self.effects.push(Effect::Set {
                            plugin: name.clone(),
                            batch,
                            request: Set { items },
                        });
                    }
                    Outgoing::Run { command, pad, .. } => {
                        plugin.in_flight = Some(InFlight {
                            batch,
                            command: Some((Key::new(name, &command), pad)),
                        });
                        self.effects.push(Effect::Run {
                            plugin: name.clone(),
                            batch,
                            request: Run { command },
                        });
                    }
                }
            }
        }
        self.plugins = plugins;
    }

    /// 送出的設定與指令是否都有結果。關閉插件前要先等到，否則最後的還原可能沒送到軟體。
    pub fn is_settled(&self, plugin: &str) -> bool {
        self.plugins.get(plugin).is_none_or(|plugin| {
            !plugin.connected()
                || plugin.in_flight.is_none()
                    && plugin.queue.is_empty()
                    && plugin.items.values().all(|item| item.pending.is_none())
        })
    }

    /// 有獨奏、按住中的按鈕或拖曳中的推桿；結束程式時會放開它們，聲音會跟著改變。
    pub fn has_temporary(&self) -> bool {
        let is_pressed = self.engaged.iter().any(|engaged| engaged.temporary);
        is_pressed || !self.solo.is_empty() || !self.held.is_empty()
    }

    /// 下一個需要呼叫 [`Core::tick`] 的時間。
    pub fn next_deadline(&self) -> Option<u64> {
        let settling = self
            .plugins
            .values()
            .flat_map(|plugin| plugin.items.values())
            .filter(|item| !self.is_held(item))
            .filter_map(|item| item.pending.as_ref()?.deadline);
        self.arms.iter().map(|arm| arm.until).chain(settling).min()
    }

    /// 處理到期的確認與讀回。
    pub fn tick(&mut self, now: u64) {
        self.arms.retain(|arm| arm.until > now);
        let mut late = Vec::new();
        for (name, plugin) in &self.plugins {
            let expired = |item: &Item| {
                !self.is_held(item)
                    && item
                        .pending
                        .as_ref()
                        .and_then(|pending| pending.deadline)
                        .is_some_and(|deadline| deadline <= now)
            };
            let ids: Vec<String> = plugin
                .items
                .iter()
                .filter(|(_, item)| expired(item))
                .map(|(id, _)| id.clone())
                .collect();
            if !ids.is_empty() {
                late.push((name.clone(), ids));
            }
        }
        for (name, ids) in late {
            self.give_up(&name, ids.into_iter().map(|id| (id, None)), false);
        }
    }

    /// 拖曳中的推桿以手的位置為準，暫時不管讀回值。
    pub(crate) fn is_held(&self, item: &Item) -> bool {
        item.kind == Kind::Volume
            && item
                .strip
                .as_ref()
                .is_some_and(|strip| self.held.contains_key(strip))
    }

    /// 使用者自己動過之後，這一項不再受任何按鈕影響。
    pub(crate) fn detach(&mut self, prop: &Prop) {
        for engaged in &mut self.engaged {
            for change in &mut engaged.changes {
                change.detached |= change.prop == *prop;
            }
        }
        self.engaged
            .retain(|engaged| engaged.changes.iter().any(|change| !change.detached));
    }

    /// 目前的值是不是按鈕疊加出來的，不是使用者設定的。
    pub(crate) fn is_stacked(&self, prop: &Prop) -> bool {
        self.engaged.iter().any(|engaged| engaged.affects(prop))
    }

    /// 按鈕的效果做不到就當作沒按，其他按鈕的效果照舊。不知道是哪一顆時，拿掉最後疊加的。
    pub(crate) fn drop_shift(&mut self, pad: Option<&str>, prop: &Prop) {
        let affects = |engaged: &Engaged| engaged.affects(prop);
        let is_cause = |engaged: &Engaged| Some(engaged.pad.as_str()) == pad && affects(engaged);
        let at = self.engaged.iter().position(is_cause);
        let Some(at) = at.or_else(|| self.engaged.iter().rposition(affects)) else {
            return;
        };
        let engaged = &mut self.engaged[at];
        for change in &mut engaged.changes {
            change.detached |= change.prop == *prop;
        }
        if engaged.changes.iter().all(|change| change.detached) {
            self.engaged.remove(at);
        }
    }

    pub(crate) fn settle_time(kind: Kind) -> u64 {
        match kind {
            Kind::Volume | Kind::Mute => SETTLE_MS,
            Kind::Free => SETTLE_OPTION_MS,
        }
    }

    /// 推桿不再可用：解除它的獨奏、「按住」與拖曳。還原紀錄留著，回來時才能恢復。
    pub(crate) fn release_strip(&mut self, strip: &str) {
        self.solo.remove(strip);
        self.held.remove(strip);
        self.held_failures.remove(strip);
        self.drop_temporary(|prop| prop.kind != PropKind::Value && prop.id == strip);
    }

    pub(crate) fn drop_temporary(&mut self, belongs: impl Fn(&Prop) -> bool) {
        for engaged in &mut self.engaged {
            if engaged.temporary {
                engaged.changes.retain(|change| !belongs(&change.prop));
            }
        }
        self.engaged.retain(|engaged| !engaged.changes.is_empty());
    }

    /// 目前的值，用在失敗後重試。
    pub(crate) fn intended(&self, item: &Item, value: &Value) -> Option<Shift> {
        match (item.kind, &item.strip) {
            (Kind::Volume, Some(strip)) => self.shown_volume(strip).map(Shift::Level),
            (Kind::Mute, Some(strip)) => self.mute(strip, true).map(Shift::Mute),
            (Kind::Free, _) => Some(Shift::Value(value.clone())),
            _ => None,
        }
    }
}

impl Item {
    pub(crate) fn belongs(&self, prop: &Prop, plugin: &str, id: &str) -> bool {
        match (self.kind, &self.strip) {
            (Kind::Volume, Some(strip)) => prop.kind == PropKind::Volume && prop.id == *strip,
            (Kind::Mute, Some(strip)) => prop.kind == PropKind::Mute && prop.id == *strip,
            (Kind::Free, _) => prop.is_value(plugin, id),
            _ => false,
        }
    }

    pub(crate) fn prop(&self, plugin: &str, id: &str) -> Option<Prop> {
        match (self.kind, &self.strip) {
            (Kind::Volume, Some(strip)) => Some(Prop::volume(strip)),
            (Kind::Mute, Some(strip)) => Some(Prop::mute(strip)),
            (Kind::Free, _) => Some(Prop::value(&Key::new(plugin, id))),
            _ => None,
        }
    }
}
