//! 第 1 版的 `layout.json` 與 `session.json`。三個版本 (0.1.0 與兩個開發版) 的差別只是有沒有某些欄位。

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::Value as Json;
use sf_core::{Id, Key, Level, Look, Prop, Restore, Shift};
use sf_protocol::{Availability, Db, Label, Range, Value};

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Layout {
    pub next_id: u64,
    pub groups: BTreeMap<Id, Group>,
    pub group_order: Vec<Id>,
    pub faders: BTreeMap<Id, Fader>,
    pub pads: BTreeMap<Id, Json>,
    pub scenes: BTreeMap<Id, Scene>,
    pub scene_order: Vec<Id>,
    /// 視為同一項的推桿一起隱藏
    pub hidden: BTreeMap<Key, bool>,
    pub hidden_items: BTreeMap<Key, BTreeSet<String>>,
    pub item_display: BTreeMap<Key, ItemDisplay>,
    pub unusable_items: BTreeMap<Key, BTreeSet<String>>,
    pub marked_items: BTreeMap<Key, BTreeSet<String>>,
    pub layout_shared: BTreeMap<String, Json>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ItemDisplay {
    pub shown: BTreeSet<String>,
    pub hidden: BTreeSet<String>,
}

/// 總推桿的外觀、位置與音量存在群組裡。
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub plugin: String,
    pub name: Option<String>,
    pub hidden: Option<bool>,
    #[serde(default)]
    pub folded: bool,
    #[serde(default)]
    pub layout_data: BTreeMap<String, Json>,
    pub order: Vec<Id>,
    pub look: Look,
    pub slot: Option<usize>,
    pub level: Level,
    pub last: LastGroup,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastGroup {
    pub id: String,
    pub name: Label,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub master: Option<Master>,
    #[serde(default)]
    pub meters: Vec<String>,
    /// 有內容就是可以接收來源
    #[serde(default)]
    pub channels: Vec<Json>,
    #[serde(default)]
    pub availability: Availability,
    #[serde(default)]
    pub when_absent: WhenAbsent,
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Deserialize)]
#[serde(tag = "by", rename_all = "camelCase")]
pub enum Master {
    Host,
    Plugin {
        volume: String,
        #[serde(default)]
        mute: Option<String>,
        range: Range,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WhenAbsent {
    #[default]
    Placeholder,
    /// 插件還沒有列出時不顯示
    Unlisted,
}

#[derive(Deserialize)]
pub struct Fader {
    pub plugin: String,
    pub group: Id,
    pub origin: Origin,
    pub look: Look,
    pub tint: String,
    pub hidden: Option<bool>,
    pub slot: Option<usize>,
    pub guarded: bool,
    pub level: Level,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Origin {
    /// 插件列出的
    Listed { fader: Box<Part> },
    /// 使用者選「來源 → 群組」新增的，可以有好幾個來源
    Routes { routes: Vec<Route> },
}

#[derive(Deserialize)]
pub struct Route {
    pub source: String,
    #[serde(default)]
    pub channels: Vec<Channels>,
    /// 來源的名稱
    pub name: Label,
    pub fader: Option<Part>,
}

#[derive(Deserialize)]
pub struct Channels {
    pub from: String,
    pub to: String,
}

/// 插件最後一次的描述。
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub id: String,
    pub name: Label,
    #[serde(default)]
    pub icon: Option<String>,
    pub range: Range,
    #[serde(default)]
    pub volumes: Vec<String>,
    #[serde(default)]
    pub mutes: Vec<String>,
    #[serde(default)]
    pub meters: Vec<String>,
    #[serde(default)]
    pub availability: Availability,
    #[serde(default)]
    pub when_absent: WhenAbsent,
    #[serde(default)]
    pub hidden: bool,
    /// 同一個程式在每個裝置的推桿都相同
    #[serde(default)]
    pub identity: Option<String>,
}

#[derive(Deserialize)]
pub struct Scene {
    pub name: String,
    pub values: BTreeMap<Id, SceneValue>,
    #[serde(default)]
    pub options: BTreeMap<Key, String>,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default)]
pub struct SceneValue {
    pub db: Option<Db>,
    pub mute: Option<bool>,
}

/// `session.json` 的 `core`。
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Session {
    pub engaged: Vec<Engaged>,
    pub levels: BTreeMap<Id, Level>,
    pub values: BTreeMap<Key, Value>,
    pub restore: Vec<Restore>,
}

#[derive(Deserialize)]
pub struct Engaged {
    pub pad: Id,
    pub changes: Vec<Change>,
}

#[derive(Deserialize)]
pub struct Change {
    pub prop: Prop,
    pub shift: Shift,
    /// 使用者自己動過，不再受按鈕影響
    #[serde(default)]
    pub detached: bool,
}
