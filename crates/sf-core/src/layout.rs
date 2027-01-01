//! 要存檔的版面。插件離線或移除時，仍靠這裡的內容顯示推桿。

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Index, IndexMut};

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use sf_protocol::{Availability, Db, Fader, Group, ItemState, Source};

use crate::Key;
use crate::function::PadChoice;
use crate::level::{DEFAULT_MAX_DB, add};
use crate::pad::{Pad, Target};
use crate::shortcut::Shortcut;

/// 推桿 `f1`、群組 `g1`、按鈕 `p1`。總推桿和其他推桿相同，舊存檔轉換來的沿用群組的識別碼。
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
    /// 舊版的場景中，按鈕區放不下的；清出位置後開啟時會放上去
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unplaced: Vec<PadChoice>,
    /// 使用者選的顯示或隱藏；鍵是選項的代號，有 `displaySet` 時是共用的代號
    pub items: BTreeMap<Key, BTreeMap<String, bool>>,
    /// 插件最後一次說的狀態，沒有的就是可以用；鍵是選項或 `displaySet` 的代號
    pub item_states: BTreeMap<Key, BTreeMap<String, ItemState>>,
    #[serde(flatten)]
    pub saved: Screens<LayoutSaved>,
    /// 功能或按鈕的代號 → 快捷鍵。0.1.0 不接受按鈕有多的欄位，所以不放在按鈕裡
    pub shortcuts: BTreeMap<String, Shortcut>,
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
}

/// 哪一個畫面；要看到什麼、怎麼擺各自一份，聲音、外觀與順序共用。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Screen {
    #[default]
    Main,
    /// 系統匣的小面板，滾輪與圖示的提示也用這一份
    Flyout,
}

/// 每個畫面各自一份的內容。主畫面的存在外層，和還沒有小面板的版本相同；
/// 讀到沒有小面板那一份的存檔時，沿用主畫面的。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    from = "SavedScreens<T>",
    bound(deserialize = "T: Clone + Deserialize<'de>")
)]
pub struct Screens<T> {
    #[serde(flatten)]
    pub main: T,
    pub flyout: T,
}

#[derive(Deserialize)]
struct SavedScreens<T> {
    #[serde(flatten)]
    main: T,
    flyout: Option<T>,
}

impl<T: Clone> From<SavedScreens<T>> for Screens<T> {
    fn from(SavedScreens { main, flyout }: SavedScreens<T>) -> Self {
        let flyout = flyout.unwrap_or_else(|| main.clone());
        Self { main, flyout }
    }
}

impl<T: Clone> Screens<T> {
    /// 每個畫面都相同。
    pub fn same(seen: T) -> Self {
        Self {
            main: seen.clone(),
            flyout: seen,
        }
    }
}

impl<T> Index<Screen> for Screens<T> {
    type Output = T;

    fn index(&self, screen: Screen) -> &T {
        match screen {
            Screen::Main => &self.main,
            Screen::Flyout => &self.flyout,
        }
    }
}

impl<T> IndexMut<Screen> for Screens<T> {
    fn index_mut(&mut self, screen: Screen) -> &mut T {
        match screen {
            Screen::Main => &mut self.main,
            Screen::Flyout => &mut self.flyout,
        }
    }
}

/// 各種排法存的共用內容，以排法的識別碼為鍵；不認得的也原樣保留。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LayoutSaved {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub layout_shared: BTreeMap<String, Json>,
}

/// 使用者在一個畫面上怎麼看這個群組。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GroupSeen {
    /// 使用者選的顯示或隱藏；沒選過時用插件的預設
    pub shown: Option<bool>,
    /// 總覽只顯示名稱與總推桿
    pub folded: bool,
}

/// 使用者在一個畫面上怎麼看這支推桿。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FaderSeen {
    /// 使用者選的顯示或隱藏；沒選過時用插件的預設
    pub shown: Option<bool>,
}

/// 要不要顯示：使用中的一定顯示，再看使用者的選擇，沒選過時用插件的預設。
pub(crate) fn is_shown(in_use: bool, chosen: Option<bool>, by_default: bool) -> bool {
    in_use || chosen.unwrap_or(by_default)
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
    #[serde(flatten)]
    pub seen: Screens<GroupSeen>,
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
    #[serde(flatten)]
    pub seen: Screens<FaderSeen>,
    /// 鎖定在第幾格
    pub slot: Option<usize>,
    /// 外部連線新建立的路由，只能在本機視窗解除靜音
    pub guarded: bool,
    pub level: Level,
    /// 使用者設定的最大音量；沒有時是 [`crate::DEFAULT_MAX_DB`]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_db: Option<f64>,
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
    /// 從 SoundFader 最高能調到多少；實際上還要看軟體的上限。
    pub fn limit(&self) -> Db {
        Db(self.max_db.unwrap_or(DEFAULT_MAX_DB))
    }

    pub fn source_key(&self) -> Option<Key> {
        Some(Key::new(&self.plugin, self.source.as_ref()?))
    }

    /// 動作可以指定的那一類：來源，或總推桿。
    pub fn kind(&self) -> Key {
        let (master, id) = Target::MASTER;
        self.source_key().unwrap_or_else(|| Key::new(master, id))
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
    /// 可能超過最大音量：在軟體裡另外調高的，照實顯示，使用者調整時才降下來
    pub db: Option<Db>,
    pub mute: Option<bool>,
    /// 各音量項目和推桿的差距，只記有差距的
    pub offsets: BTreeMap<String, Db>,
    /// 推桿沒有靜音，但自己是靜音的項目
    pub muted: BTreeSet<String>,
}

impl Level {
    /// 只留下目前的項目。音量最高的不在了，就改以剩下的裡面最高的為準，各項目自己的值不變。
    pub fn keep_only(&mut self, volumes: &[String], mutes: &[String]) {
        self.offsets.retain(|id, _| volumes.contains(id));
        let offset = |id: &String| self.offsets.get(id).copied().unwrap_or(Db(0.0));
        let loudest = volumes.iter().map(offset);
        let loudest = loudest.reduce(|a, b| if a.0 >= b.0 { a } else { b });
        if let Some(loudest) = loudest.filter(|loudest| *loudest != Db(0.0)) {
            self.db = self.db.map(|db| add(db, loudest));
            self.offsets.retain(|_, offset| {
                *offset = Db(offset.0 - loudest.0);
                // 音量最高的是 0；全部沒聲音時看不出差距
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

/// 使用者看到的音量與靜音。
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ShownLevel {
    pub db: Option<Db>,
    pub mute: Option<bool>,
}
