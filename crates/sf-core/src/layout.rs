//! 要存檔的版面。插件離線或移除時，仍靠這裡的內容顯示推桿。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use sf_protocol::{Availability, Db, Fader, Group, Source};

use crate::Key;
use crate::level::add;
use crate::pad::Pad;

/// 推桿 `f1`、群組 `g1`、按鈕 `p1`、場景 `s1`。總推桿和其他推桿相同，舊存檔轉換來的沿用群組的識別碼。
pub type Id = String;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Layout {
    pub next_id: u64,
    pub groups: BTreeMap<Id, GroupLayout>,
    pub group_order: Vec<Id>,
    pub faders: BTreeMap<Id, FaderLayout>,
    /// 使用者對來源的設定，每個群組裡的推桿共用
    pub sources: BTreeMap<Key, SourceLayout>,
    pub pads: BTreeMap<Id, Pad>,
    pub scenes: BTreeMap<Id, Scene>,
    pub scene_order: Vec<Id>,
    /// 每個選項隱藏的項目；插件回報不能用，或使用者選的。
    /// 有 `displaySet` 的選項不使用：0.1.0 存在這裡的紀錄會在讀到清單時清掉
    pub hidden_items: BTreeMap<Key, BTreeSet<String>>,
    /// 使用者替共用的項目勾選過的顯示或隱藏；鍵是插件與 `displaySet` 的代號
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub item_display: BTreeMap<Key, ItemDisplay>,
    /// 有 `displaySet` 的選項裡，插件回報在那個選項不能用的項目
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub unusable_items: BTreeMap<Key, BTreeSet<String>>,
    /// 插件標示的項目；鍵是插件與 `displaySet` 的代號，沒有時是選項的代號
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub marked_items: BTreeMap<Key, BTreeSet<String>>,
    /// 總覽的各種排法存的共用內容，以排法的識別碼為鍵；不認得的也原樣保留
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub layout_shared: BTreeMap<String, Json>,
    /// 由舊版轉換來的群組，更新前沒有顯示的推桿還沒找完，找到時先隱藏。
    /// 值是還要等哪些來源，沒有值是全部
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub unconverted: BTreeMap<Id, Option<BTreeSet<String>>>,
}

impl Layout {
    pub fn new_id(&mut self, prefix: char) -> Id {
        self.next_id += 1;
        format!("{prefix}{}", self.next_id)
    }

    /// 這個群組的總推桿。
    pub fn master_of(&self, group: &str) -> Option<&Id> {
        let mut order = self.groups.get(group)?.order.iter();
        order.find(|id| {
            let fader = self.faders.get(*id);
            fader.is_some_and(|it| it.is_master() && it.listed && it.group == group)
        })
    }

    /// 放進群組的順序；曾經在這裡時回到原位，新的排在最後面的總推桿之前。
    pub fn join(&mut self, group: &str, id: &Id) {
        let Some(group) = self.groups.get_mut(group) else {
            return;
        };
        if !group.order.contains(id) {
            let faders = &self.faders;
            let is_master = |id: &Id| faders.get(id).is_some_and(FaderLayout::is_master);
            let is_master_last = !is_master(id) && group.order.last().is_some_and(is_master);
            let end = group.order.len() - usize::from(is_master_last);
            group.order.insert(end, id.clone());
        }
    }

    /// 更新前就接通、但舊版沒有顯示的推桿。
    pub(crate) fn is_left_over(&self, group: &str, source: Option<&str>) -> bool {
        let waiting = self.unconverted.get(group).zip(source);
        waiting.is_some_and(|(sources, source)| {
            sources
                .as_ref()
                .is_none_or(|sources| sources.contains(source))
        })
    }

    pub fn is_item_hidden(&self, option: &Key, item: &str) -> bool {
        self.hidden_items
            .get(option)
            .is_some_and(|items| items.contains(item))
    }
}

/// 只記使用者動過的項目，其他的用插件的預設。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ItemDisplay {
    pub shown: BTreeSet<String>,
    pub hidden: BTreeSet<String>,
}

/// 使用者自訂的外觀，每一項依序看推桿、來源與插件提供的。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub name: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub title: Option<Title>,
    /// 單獨指定的推桿樣式；沒有時跟著全部推桿。不認得的可能來自別的版本，原樣保留
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
}

impl Look {
    /// 推桿沒有自己設定的部分，用來源的。
    pub fn or(&self, source: &Self) -> Self {
        Self {
            name: self.name.clone().or_else(|| source.name.clone()),
            color: self.color.clone().or_else(|| source.color.clone()),
            icon: self.icon.clone().or_else(|| source.icon.clone()),
            title: self.title.or(source.title),
            style: self.style.clone().or_else(|| source.style.clone()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Title {
    Text,
    Icon,
    Both,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupLayout {
    pub plugin: String,
    pub name: Option<String>,
    /// 使用者選的顯示或隱藏；沒選過時用插件的預設
    pub shown: Option<bool>,
    /// 總覽只顯示名稱與總推桿；舊的存檔沒有
    #[serde(default)]
    pub folded: bool,
    /// 總覽的各種排法替這個群組存的內容，以排法的識別碼為鍵；不認得的也原樣保留
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub layout_data: BTreeMap<String, Json>,
    /// 包含曾經在這裡的推桿，它們回來時才能回到原位
    pub order: Vec<Id>,
    /// 插件最後一次的描述
    pub last: Group,
    /// 插件最後一次有沒有列出；沒有就不顯示，設定留著
    pub listed: bool,
}

/// 一個來源在一個群組的音量與靜音；沒有來源的是這個群組的總推桿。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FaderLayout {
    pub plugin: String,
    pub group: Id,
    /// 插件自己的來源代號
    pub source: Option<String>,
    pub look: Look,
    /// 使用者選的顯示或隱藏；沒選過時用插件的預設
    pub shown: Option<bool>,
    /// 鎖定在第幾格
    pub slot: Option<usize>,
    /// 外部連線新建立的路由，只能在本機視窗解除靜音
    pub guarded: bool,
    pub level: Level,
    /// 插件最後一次的描述；還沒取得時是空的
    pub last: Fader,
    /// 插件最後一次有沒有列出；沒有就不顯示，設定留著
    pub listed: bool,
}

/// 使用者對一個來源的設定。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SourceLayout {
    pub look: Look,
    /// 沒有自訂顏色時使用；有推桿之後才會選
    pub tint: String,
    /// 插件最後一次的描述，離線時仍要能顯示名稱
    pub last: Source,
}

impl FaderLayout {
    pub fn source_key(&self) -> Option<Key> {
        Some(Key::new(&self.plugin, self.source.as_ref()?))
    }

    pub fn is_master(&self) -> bool {
        self.source.is_none()
    }

    /// 軟體裡沒有這條路由。只有這時可以刪除，否則插件會再列出來。
    pub fn is_unlinked(&self) -> bool {
        !self.is_master() && self.listed && self.last.availability == Availability::Unlinked
    }

    /// 是不是同一支推桿。
    pub fn is_same(&self, other: &Self) -> bool {
        self.plugin == other.plugin && self.group == other.group && self.source == other.source
    }
}

/// 使用者設定的基本值，不含總推桿、獨奏與按鈕的效果。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Level {
    /// 可能超過上限：總推桿很低時，在軟體裡另外調高的音量
    pub db: Option<Db>,
    pub mute: Option<bool>,
    /// 各音量項目和推桿的差距，只記有差距的
    pub offsets: BTreeMap<String, Db>,
    /// 推桿沒有靜音，但自己是靜音的項目
    pub muted: BTreeSet<String>,
}

impl Level {
    /// 只留下目前的項目。最大聲的不在了，就改以剩下的裡面最大聲的為準，各項目自己的值不變。
    pub fn keep_only(&mut self, volumes: &[String], mutes: &[String]) {
        self.offsets.retain(|id, _| volumes.contains(id));
        let offset = |id: &String| self.offsets.get(id).copied().unwrap_or(Db(0.0));
        let loudest = volumes.iter().map(offset);
        let loudest = loudest.reduce(|a, b| if a.0 >= b.0 { a } else { b });
        if let Some(loudest) = loudest.filter(|loudest| *loudest != Db(0.0)) {
            self.db = self.db.map(|db| add(db, loudest));
            self.offsets.retain(|_, offset| {
                *offset = Db(offset.0 - loudest.0);
                // 最大聲的是 0；全部沒聲音時看不出差距
                offset.0 < 0.0
            });
        }
        self.muted.retain(|id| mutes.contains(id));
        if !mutes.is_empty() && mutes.iter().all(|id| self.muted.contains(id)) {
            self.mute = Some(true);
            self.muted.clear();
        }
    }
}

/// 所有推桿與總推桿的音量、靜音，以及插件的選項。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub name: String,
    pub values: BTreeMap<Id, SceneValue>,
    /// 選項目前是哪個項目；舊版存的場景沒有
    #[serde(default)]
    pub options: BTreeMap<Key, String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SceneValue {
    pub db: Option<Db>,
    pub mute: Option<bool>,
}
