//! 核心本體：保存狀態、決定要送出什麼，以及先存檔再送出的順序。

use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use serde::{Deserialize, Serialize};
use sf_protocol::{KnownRoute, Scope, Set, SetItem, Text, Value, Watch};

use crate::Key;
use crate::compute::{affects, props_of};
use crate::function::{Function, Path, Until};
use crate::lamp::Countdown;
use crate::layout::{Id, Layout, Level};
use crate::level::same_value;
use crate::pad::{Change, Prop, PropKind, Shift, Subject};
use crate::plugin::{Cause, InFlight, Item, Kind, Outgoing, Pending, Plugin, Queued};
use crate::receipt::{Receipt, Unapplied};
use crate::revert::Unproven;

/// 插件收到設定後要在這個時間內回答，和其他要求的時限相同；一直不回答就視為沒有成功。
pub(crate) const ANSWER_MS: u64 = 5_000;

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
    /// 回覆時附上同一個 `tag`
    List {
        plugin: String,
        tag: u64,
        known: Vec<KnownRoute>,
    },
    Watch {
        plugin: String,
        request: Watch,
    },
    Set {
        plugin: String,
        request: Set,
    },
    Run {
        plugin: String,
        batch: u64,
        request: sf_protocol::Run,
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
    /// 不再執行後面的步驟，已經做的維持不變
    PadStopped {
        pad: Id,
        reason: Stopped,
    },
    /// 按下時亮著的按鈕不是由它開始的，沒有原本的值可以恢復，所以這些維持不變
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
    /// 更新前就接通、但舊版沒有顯示的推桿與群組，已經隱藏
    LeftOver {
        plugin: String,
        found: Vec<Id>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stopped {
    /// 時間到之後很久才輪到執行，例如電腦在睡眠
    Late,
    /// 結束程式
    Quit,
    /// 等待期間，後面的步驟變成要有人在場
    NeedsPerson,
    /// 正在等的插件中斷
    Offline,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    /// 按鈕裡的哪一個功能
    pub at: Path,
    pub what: Failed,
    pub reason: Option<Text>,
    /// 因此從清單隱藏的項目
    pub hidden: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Failed {
    /// 可以用 [`Core::retry_pad`] 重試
    Change(Prop, Shift),
    Command(Key),
}

/// 還原需要的資料，寫入完成後才能送出指令。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    /// 維持到再按一次的效果，重開後仍能結束並恢復
    pub engaged: Vec<EngagedPad>,
    /// 受這些按鈕影響的推桿原本的值，只有受影響的部分
    pub levels: BTreeMap<Id, Level>,
    /// 受這些按鈕影響的選項與開關原本的值
    pub values: BTreeMap<Key, Value>,
    pub restore: Vec<Restore>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EngagedPad {
    #[serde(flatten)]
    pub owner: Owner,
    /// 裡面的第幾個；沒寫就是最外層
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub at: Path,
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

/// 誰的效果。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Owner {
    Pad(Id),
    /// 沒有按鈕，直接執行的功能；內容相同就是同一個
    Function(Box<Function>),
    /// 獨奏的推桿
    Solo(Id),
}

/// 按鈕裡的一個功能。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Spot {
    pub owner: Owner,
    pub at: Path,
}

impl Spot {
    /// 最外層。
    pub fn of(owner: Owner) -> Self {
        Self {
            owner,
            at: Path::new(),
        }
    }

    pub fn child(&self, index: usize) -> Self {
        self.at(&[index])
    }

    pub fn at(&self, inner: &[usize]) -> Self {
        Self {
            owner: self.owner.clone(),
            at: [&self.at, inner].concat(),
        }
    }
}

/// 疊加中的一層。
#[derive(Clone, Debug)]
pub(crate) struct Engaged {
    pub spot: Spot,
    /// 放開就恢復的與獨奏：放開、離線或結束程式時解除
    pub temporary: bool,
    pub changes: Vec<Change>,
}

impl Engaged {
    pub fn is_solo(&self) -> bool {
        matches!(self.spot.owner, Owner::Solo(_))
    }
}

/// 按著，或還沒做完的按鈕。不存檔。
#[derive(Clone, Debug)]
pub(crate) struct Run {
    pub owner: Owner,
    /// 正按著的連線
    pub holder: Option<u64>,
    /// 開始了、要在放開時通知插件的指令
    pub commands: Vec<Spot>,
    pub stop: Option<Stop>,
}

impl Run {
    pub fn new(owner: Owner) -> Self {
        Self {
            owner,
            holder: None,
            commands: Vec::new(),
            stop: None,
        }
    }
}

/// 停在哪裡；做完才繼續後面的步驟。
#[derive(Clone, Debug)]
pub(crate) struct Stop {
    pub at: Path,
    pub reason: Halt,
}

#[derive(Clone, Debug)]
pub(crate) enum Halt {
    Wait(Countdown),
    /// 等開啟選單的人選一個
    Menu {
        actor: u64,
    },
    /// 等插件回覆，而且不再回報還沒做完
    Command {
        command: Key,
        is_answered: bool,
    },
}

/// 和會移動推桿的選項一起指定的音量或靜音。
///
/// 每個群組的音量是分開的，移動前還沒有那一支推桿可以設定，所以新的那支出現時補一次；沒有換過去就不動。
#[derive(Clone, Debug)]
pub(crate) struct Kept {
    /// `detached` 是指定時就已經有的推桿
    pub change: Change,
    /// 哪個選項會移動它
    pub option: Key,
}

/// 等待再按一次確認。
#[derive(Clone, Debug)]
pub(crate) struct Arm {
    pub actor: u64,
    pub spot: Spot,
    pub until: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Core {
    pub(crate) layout: Layout,
    pub(crate) layout_changed: bool,
    pub(crate) plugins: BTreeMap<String, Plugin>,
    /// 剛新增、插件還沒回覆軟體裡有沒有的推桿；值代表是否由外部連線新增
    pub(crate) fresh: BTreeMap<Id, bool>,
    /// 轉換舊存檔後找到並隱藏的推桿與群組，找完才說明
    pub(crate) left_over: BTreeSet<Id>,
    /// 疊加在基本值上的效果，由先開始的到後開始的
    pub(crate) engaged: Vec<Engaged>,
    pub(crate) runs: Vec<Run>,
    pub(crate) held: BTreeMap<Id, u64>,
    pub(crate) arms: Vec<Arm>,
    /// 等推桿換到另一組後要補上的音量與靜音
    pub(crate) kept: Vec<Kept>,
    /// 多選一最後選的
    pub(crate) choices: Vec<(Spot, usize)>,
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
            .filter(|engaged| {
                let function = match &engaged.owner {
                    Owner::Pad(id) => core.layout.pads.get(id).map(|pad| &pad.function),
                    Owner::Function(function) => Some(&**function),
                    Owner::Solo(_) => None,
                };
                let function = function.and_then(|function| function.at(&engaged.at));
                matches!(
                    function,
                    Some(Function::Set {
                        until: Until::Press,
                        ..
                    })
                )
            })
            .map(|engaged| Engaged {
                spot: Spot {
                    owner: engaged.owner,
                    at: engaged.at,
                },
                temporary: false,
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
                let same = |a: Option<&Value>, b: Option<&Value>| {
                    a.zip(b).is_some_and(|(a, b)| same_value(a, b))
                };
                // 獨奏中在軟體裡解除的不搶回來；但其他原因也要它不出聲時，要再送一次
                let is_strip = item.strip.is_some();
                let own = self.without_solo(item, id);
                let own = own.or_else(|| is_strip.then(|| value.clone()));
                let is_due = item.own_target.is_some()
                    && !same(own.as_ref(), item.own_target.as_ref())
                    && !same(own.as_ref(), item.actual.as_ref());
                item.own_target = own;
                let unchanged = same(item.target.as_ref(), Some(&value)) && !is_due;
                let is_touched = touched
                    .iter()
                    .any(|prop| self.affects(prop, name, id, item));
                if unchanged && !is_touched {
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
                    item.pending = Some(Pending::new(value.clone(), self.cause.clone()));
                    item.is_rounded = false;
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
        if self.engaged.iter().any(|engaged| engaged.temporary) {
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
                            .is_some_and(|actual| item.is_rounded || same_value(actual, wrote));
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
                        if item.is_rounded {
                            written.add(item.actual.as_ref());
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

    /// 「切換」按鈕開啟期間，推桿可能不見，例如程式離開這個裝置，之後才關閉按鈕。
    ///
    /// 更新清單或狀態前先記下原本的值，回來時才能恢復；仍然在的，之後重算時會清掉。獨奏與「按住」平常就有紀錄。
    pub(crate) fn remember_toggled(&mut self, name: &str) {
        let mut toggled = Vec::new();
        let pads = self.engaged.iter().filter(|engaged| !engaged.temporary);
        for change in pads.flat_map(|engaged| &engaged.changes) {
            for prop in props_of(&self.layout, change) {
                let is_ours = self.plugin_of(&prop.id) == Some(name);
                if !is_ours || !affects(&self.layout, change, &prop) {
                    continue;
                }
                let (kind, ids) = match prop.kind {
                    PropKind::Volume => (Kind::Volume, self.volumes(&prop.id)),
                    PropKind::Mute => (Kind::Mute, self.mutes(&prop.id)),
                    PropKind::Value | PropKind::Solo => continue,
                };
                for id in ids {
                    let item = Item::new(kind, Some(prop.id.clone()));
                    if let Some(value) = self.target(name, id, &item, false) {
                        toggled.push((id.to_owned(), item, value));
                    }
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

    /// 靜音項目所屬的推桿自己的靜音，不含獨奏與按鈕的效果。推桿已經離開清單也查得到。
    pub(crate) fn own_mute(&mut self, name: &str, id: &str) -> Option<bool> {
        let mut faders = self.layout.faders.iter();
        let (strip, _) =
            faders.find(|(_, it)| it.plugin == name && it.last.mutes.iter().any(|it| it == id))?;
        let strip = strip.clone();
        self.without_pads(|core| core.item_mute(&strip, id, false))
    }

    /// 當作沒有任何按鈕開啟；獨奏照舊。
    pub(crate) fn without_pads<T>(&mut self, work: impl FnOnce(&Self) -> T) -> T {
        let pads = self.set_pads_aside();
        let result = work(self);
        self.put_pads_back(pads);
        result
    }

    pub(crate) fn set_pads_aside(&mut self) -> Vec<Engaged> {
        self.engaged.extract_if(.., |it| !it.is_solo()).collect()
    }

    pub(crate) fn put_pads_back(&mut self, mut pads: Vec<Engaged>) {
        pads.append(&mut self.engaged);
        self.engaged = pads;
    }

    fn session(&self) -> Session {
        let engaged: Vec<_> = self
            .engaged
            .iter()
            .filter(|engaged| !engaged.temporary)
            .map(|engaged| EngagedPad {
                owner: engaged.spot.owner.clone(),
                at: engaged.spot.at.clone(),
                changes: engaged.changes.clone(),
            })
            .collect();
        let mut levels: BTreeMap<Id, Level> = BTreeMap::new();
        let mut values = BTreeMap::new();
        let changes = engaged.iter().flat_map(|engaged| &engaged.changes);
        let props = changes.flat_map(|change| {
            let mut props = props_of(&self.layout, change);
            props.retain(|prop| !change.detached.contains(&prop.id));
            props
        });
        for Prop { kind, id } in props {
            match (kind, self.level(&id)) {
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
                    if let Some(key) = Key::parse(&id) {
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
                            request: Set { batch, items },
                        });
                    }
                    Outgoing::Run { command, .. } => {
                        let request = sf_protocol::Run {
                            command: command.id.clone(),
                            event: command.event,
                        };
                        plugin.in_flight = Some(InFlight {
                            batch,
                            command: Some(command),
                        });
                        self.effects.push(Effect::Run {
                            plugin: name.clone(),
                            batch,
                            request,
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

    /// 有獨奏、按住中或還沒做完的按鈕，或拖曳中的推桿；結束程式時會放開或停止它們。
    pub fn has_temporary(&self) -> bool {
        let mut engaged = self.engaged.iter();
        engaged.any(|engaged| engaged.temporary) || !self.runs.is_empty() || !self.held.is_empty()
    }

    /// 下一個需要呼叫 [`Core::tick`] 的時間。
    pub fn next_deadline(&self) -> Option<u64> {
        let settling = self
            .plugins
            .values()
            .flat_map(|plugin| plugin.items.values())
            .filter(|item| !self.is_held(item))
            .filter_map(|item| item.pending.as_ref()?.deadline);
        let waiting = self.runs.iter().filter_map(|run| match &run.stop {
            Some(Stop {
                reason: Halt::Wait(countdown),
                ..
            }) => Some(countdown.ends),
            _ => None,
        });
        let arms = self.arms.iter().map(|arm| arm.until);
        arms.chain(settling).chain(waiting).min()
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
            self.give_up(&name, ids);
        }
        self.continue_steps(now);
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
        self.detach_where(|_| true, |other| other == prop);
    }

    /// 目前的值是不是按鈕疊加出來的，不是使用者設定的。
    pub(crate) fn is_stacked(&self, prop: &Prop) -> bool {
        let mut engaged = self.engaged.iter();
        engaged.any(|engaged| self.is_affected(engaged, prop))
    }

    /// 按鈕的效果做不到就當作沒按，其他按鈕的效果照舊。不知道是哪一顆時，拿掉最後疊加的。
    pub(crate) fn drop_shift(&mut self, spot: Option<&Spot>, prop: &Prop) {
        let affects = |engaged: &Engaged| self.is_affected(engaged, prop);
        let is_cause = |engaged: &Engaged| Some(&engaged.spot) == spot && affects(engaged);
        let at = self.engaged.iter().position(is_cause);
        let at = at.or_else(|| self.engaged.iter().rposition(affects));
        if let Some(spot) = at.map(|at| self.engaged[at].spot.clone()) {
            self.detach_where(|engaged| engaged.spot == spot, |other| other == prop);
        }
    }

    /// 讓這些按鈕不再影響符合的東西；沒有東西可以影響的按鈕就算關閉。
    pub(crate) fn detach_where(
        &mut self,
        pads: impl Fn(&Engaged) -> bool,
        belongs: impl Fn(&Prop) -> bool,
    ) {
        let layout = &self.layout;
        for engaged in self.engaged.iter_mut().filter(|engaged| pads(engaged)) {
            for change in &mut engaged.changes {
                let props = props_of(layout, change).into_iter();
                let ids = props.filter(|prop| belongs(prop)).map(|prop| prop.id);
                change.detached.extend(ids);
            }
        }
        self.engaged.retain(|engaged| {
            let mut changes = engaged.changes.iter();
            changes.any(|change| is_live(layout, change))
        });
    }

    /// 推桿不再可用：解除它的獨奏、拖曳與指定它、放開就恢復的效果。還原紀錄留著，回來時才能恢復。
    ///
    /// 指到同一類的「按住」仍然有效，程式換到別的裝置時才不會突然出聲。
    pub(crate) fn release_strip(&mut self, strip: &str) {
        self.held.remove(strip);
        self.held_failures.remove(strip);
        let is_fader =
            |change: &Change| matches!(&change.target, Subject::Fader(id) if id == strip);
        for engaged in self.engaged.iter_mut().filter(|engaged| engaged.temporary) {
            engaged.changes.retain(|change| !is_fader(change));
        }
        self.engaged.retain(|engaged| !engaged.changes.is_empty());
    }

    pub(crate) fn drop_temporary(&mut self, belongs: impl Fn(&Prop) -> bool) {
        self.detach_where(|engaged| engaged.temporary, belongs);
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

/// 還有東西受影響。
pub(crate) fn is_live(layout: &Layout, change: &Change) -> bool {
    let mut props = props_of(layout, change).into_iter();
    props.any(|prop| !change.detached.contains(&prop.id))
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
