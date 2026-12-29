//! 要存檔的版面。插件離線或移除時，仍靠這裡的內容顯示推桿。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use sf_protocol::{ChannelPair, Db, Fader, Group, Label, Master, Source};

use crate::Key;
use crate::pad::Pad;

/// 推桿 `f1`、群組 `g1`、按鈕 `p1`、場景 `s1`。總推桿沿用群組的識別碼。
pub type Id = String;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Layout {
    pub next_id: u64,
    pub groups: BTreeMap<Id, GroupLayout>,
    pub group_order: Vec<Id>,
    pub faders: BTreeMap<Id, FaderLayout>,
    pub pads: BTreeMap<Id, Pad>,
    pub scenes: BTreeMap<Id, Scene>,
    pub scene_order: Vec<Id>,
    /// 視為同一項的推桿，使用者選過的顯示或隱藏；之後才出現的也適用
    pub hidden: BTreeMap<Key, bool>,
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
}

impl Layout {
    pub(crate) fn new_id(&mut self, prefix: char) -> Id {
        self.next_id += 1;
        format!("{prefix}{}", self.next_id)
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

/// 使用者自訂的外觀；沒有設定時用插件提供的或預設值。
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
    pub hidden: Option<bool>,
    /// 總覽只顯示名稱與總推桿；舊的存檔沒有
    #[serde(default)]
    pub folded: bool,
    /// 總覽的各種排法替這個群組存的內容，以排法的識別碼為鍵；不認得的也原樣保留
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub layout_data: BTreeMap<String, Json>,
    /// 包含總推桿 (群組自己的識別碼)，以及曾經在這裡的推桿，它們回來時才能回到原位
    pub order: Vec<Id>,
    /// 總推桿
    pub look: Look,
    pub slot: Option<usize>,
    pub level: Level,
    /// 插件最後一次的描述
    pub last: Group,
}

impl GroupLayout {
    pub(crate) fn host_master(&self) -> bool {
        matches!(self.last.master, Some(Master::Host))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FaderLayout {
    pub plugin: String,
    pub group: Id,
    pub origin: Origin,
    pub look: Look,
    /// 沒有自訂顏色時使用；同一個來源在每個群組都相同
    pub tint: String,
    pub hidden: Option<bool>,
    /// 鎖定在第幾格
    pub slot: Option<usize>,
    /// 外部連線新建立的路由，只能在本機視窗解除靜音
    pub guarded: bool,
    pub level: Level,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Origin {
    /// 插件自動列出，只能隱藏
    Listed { fader: Box<Fader> },
    /// 使用者選「來源 → 群組」新增，可以刪除
    Routes { routes: Vec<Route> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Route {
    pub source: String,
    #[serde(default)]
    pub channels: Vec<ChannelPair>,
    /// 來源的名稱
    pub name: Label,
    /// 用到來源的第幾個聲道，從 1 開始；沒有指定聲道時是空的。來源不在清單時仍要能顯示名稱，所以存下來
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub numbers: Vec<usize>,
    /// 插件最後一次的描述；還沒取得時是空的
    pub fader: Option<Fader>,
}

impl Route {
    pub(crate) fn number_channels(&mut self, source: &Source) {
        let ids = source.channels.iter().map(|channel| &channel.id);
        self.numbers = (1..)
            .zip(ids)
            .filter(|(_, id)| self.channels.iter().any(|pair| pair.from == **id))
            .map(|(number, _)| number)
            .collect();
    }
}

impl Origin {
    /// 目前綁定的插件推桿。
    pub fn parts(&self) -> impl Iterator<Item = &Fader> {
        let (listed, routes) = match self {
            Self::Listed { fader } => (Some(&**fader), [].as_slice()),
            Self::Routes { routes } => (None, routes.as_slice()),
        };
        listed
            .into_iter()
            .chain(routes.iter().filter_map(|route| route.fader.as_ref()))
    }

    pub(crate) fn parts_mut(&mut self) -> impl Iterator<Item = &mut Fader> {
        let (listed, routes) = match self {
            Self::Listed { fader } => (Some(&mut **fader), [].as_mut_slice()),
            Self::Routes { routes } => (None, routes.as_mut_slice()),
        };
        listed
            .into_iter()
            .chain(routes.iter_mut().filter_map(|route| route.fader.as_mut()))
    }
}

impl FaderLayout {
    pub fn identity(&self) -> Option<Key> {
        match &self.origin {
            Origin::Listed { fader } => fader
                .identity
                .as_ref()
                .map(|identity| Key::new(&self.plugin, identity)),
            Origin::Routes { .. } => None,
        }
    }

    pub fn routes(&self) -> &[Route] {
        match &self.origin {
            Origin::Listed { .. } => &[],
            Origin::Routes { routes } => routes,
        }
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
