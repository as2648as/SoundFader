//! 插件描述自己能控制什麼。所有代號由插件決定，SoundFader 不解讀內容。

use serde::{Deserialize, Serialize};

use crate::{Db, Label, is_default};

/// `list` 的結果。陣列的順序就是預設的顯示順序。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct Catalog {
    #[serde(skip_serializing_if = "is_default")]
    pub groups: Vec<Group>,
    /// 軟體裡目前有的推桿，加上 `list` 的 `known` 問到的每一支。沒列出來的不會顯示
    #[serde(skip_serializing_if = "is_default")]
    pub faders: Vec<Fader>,
    /// 推桿的來源，例如程式或輸入裝置
    #[serde(skip_serializing_if = "is_default")]
    pub sources: Vec<Source>,
    #[serde(skip_serializing_if = "is_default")]
    pub switches: Vec<Switch>,
    #[serde(skip_serializing_if = "is_default")]
    pub options: Vec<Choice>,
    #[serde(skip_serializing_if = "is_default")]
    pub commands: Vec<Command>,
    /// 還在找其他接通的路由；找完後送出 [`crate::Changed`]
    #[serde(skip_serializing_if = "is_default")]
    pub searching: bool,
}

/// 一組推桿，加上可有可無的能力；沒寫的能力不會顯示。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: String,
    pub name: Label,
    /// 圖示代號，內容由 `icon` 取得；圖示更新時換一個代號
    #[serde(default, skip_serializing_if = "is_default")]
    pub icon: Option<String>,
    /// 使用者可以把來源接到這裡
    #[serde(default, skip_serializing_if = "is_default")]
    pub routable: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub availability: Availability,
    /// 預設隱藏；使用者選過顯示或隱藏後，以使用者的為準
    #[serde(default, skip_serializing_if = "is_default")]
    pub hidden: bool,
}

/// 一支推桿：一個來源在一個群組的音量與靜音，來源與群組相同就是同一支。名稱與圖示屬於來源。
///
/// 沒有來源的是這個群組的總輸出，一個群組最多一支。軟體沒有總音量時不寫 `volumes`，由 `SoundFader`
/// 計算後加到同一個群組的其他推桿；總靜音也一樣，兩者分開判斷。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Fader {
    /// 只在這次連線使用，用來回報狀態與指定選項屬於誰
    pub id: String,
    pub group: String,
    /// 沒寫就是這個群組的總輸出
    #[serde(default, skip_serializing_if = "is_default")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub range: Range,
    /// 音量項目，可以有多個；推桿一起移動它們，並保留原本的差距。只列目前接通的，增減時送出 [`crate::Changed`]；
    /// 狀態是 `unlinked` 時列出接通後會有的，設定它們要加上 `"create": true`
    #[serde(default, skip_serializing_if = "is_default")]
    pub volumes: Vec<String>,
    /// 靜音項目，可以有多個。沒有順序，也不必和音量成對；其他和 `volumes` 相同
    #[serde(default, skip_serializing_if = "is_default")]
    pub mutes: Vec<String>,
    /// 電平項目，每個聲道一個
    #[serde(default, skip_serializing_if = "is_default")]
    pub meters: Vec<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub availability: Availability,
    /// 預設隱藏；使用者選過顯示或隱藏後，以使用者的為準
    #[serde(default, skip_serializing_if = "is_default")]
    pub hidden: bool,
}

/// 推桿可用的範圍。插件收到超出範圍的值時，套用上下限。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Range {
    #[serde(default = "silence", skip_serializing_if = "is_silence")]
    pub min: Db,
    pub max: Db,
}

impl Default for Range {
    fn default() -> Self {
        Self {
            min: Db::SILENCE,
            max: Db(0.0),
        }
    }
}

fn silence() -> Db {
    Db::SILENCE
}

fn is_silence(value: &Db) -> bool {
    *value == Db::SILENCE
}

/// 推桿、來源與群組的狀態，由好到差。推桿取自己、來源與群組中最差的，插件不必重複寫。
///
/// 從清單消失代表沒有這個東西，不會顯示。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Availability {
    /// 使用中
    #[default]
    Active,
    /// 閒置：變淡，仍可調整
    Idle,
    /// 裝置或來源不在，不知道有沒有接通：顯示虛線框，等它回來
    Absent,
    /// 裝置都在，但軟體裡沒有這條路由
    Unlinked,
}

impl Availability {
    /// 可以調整。
    pub fn is_present(self) -> bool {
        self < Self::Absent
    }
}

/// 聲音的來源，例如程式或輸入裝置。每個群組裡的推桿共用它的名稱與圖示。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Source {
    pub id: String,
    pub name: Label,
    /// 圖示代號，內容由 `icon` 取得；圖示更新時換一個代號
    #[serde(default, skip_serializing_if = "is_default")]
    pub icon: Option<String>,
    /// 使用者可以把它接到群組
    #[serde(default, skip_serializing_if = "is_default")]
    pub routable: bool,
    /// 接到群組之前的電平，每個聲道一個；讀不到時不用填
    #[serde(default, skip_serializing_if = "is_default")]
    pub meters: Vec<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub availability: Availability,
}

/// 和推桿無關的開關，可以放到按鈕上。推桿的靜音寫在推桿裡，不用另外列。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Switch {
    pub id: String,
    pub name: Label,
}

/// 從幾個項目選一個。目前是哪個由 `state` 回報，值是項目的代號。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub id: String,
    pub name: Label,
    /// 屬於誰，決定顯示在哪個選單
    #[serde(default, skip_serializing_if = "is_default")]
    pub scope: Scope,
    pub items: Vec<ChoiceItem>,
    /// 改變後推桿會換到另一組；屬於來源的選項，使用者可以把它的推桿拖到項目的 `group`
    #[serde(default, skip_serializing_if = "is_default")]
    pub moves: bool,
    /// 直接顯示在群組標題
    #[serde(default, skip_serializing_if = "is_default")]
    pub in_title: bool,
    /// 有風險，要再按一次確認
    #[serde(default, skip_serializing_if = "is_default")]
    pub risky: bool,
    /// 直接顯示在群組標題時使用；沒寫時用 `name`
    #[serde(default, skip_serializing_if = "is_default")]
    pub short_name: Option<Label>,
    /// 標題與選單的小圖示，內容由 `icon` 取得；只取形狀，顏色跟著文字
    #[serde(default, skip_serializing_if = "is_default")]
    pub icon: Option<String>,
    /// 標題的標籤用強調的顏色
    #[serde(default, skip_serializing_if = "is_default")]
    pub accent: bool,
    /// 決定主要輸出，例如系統的預設輸出：目前的項目代表的群組就是主要輸出。只能用在屬於整個插件、項目有 `group` 的選項
    #[serde(default, skip_serializing_if = "is_default")]
    pub main: bool,
    /// 使用者可以勾選哪些項目要列在選單；同一個插件裡 `id` 相同的選項共用一份勾選
    #[serde(default, skip_serializing_if = "is_default")]
    pub display_set: Option<DisplaySet>,
}

/// 多個選項共用的顯示設定。這些選項裡代號相同的項目視為同一項。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DisplaySet {
    pub id: String,
    /// 選單裡用來開啟勾選清單的文字
    pub label: Label,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ChoiceItem {
    pub id: String,
    pub name: Label,
    /// 這一項代表的群組，只能是自己的。那個群組會直接顯示這一項；屬於來源又有 `moves` 的選項不顯示，改為推桿可以拖過去
    #[serde(default, skip_serializing_if = "is_default")]
    pub group: Option<String>,
    /// 直接顯示在群組標題時使用；沒寫時用 `name`
    #[serde(default, skip_serializing_if = "is_default")]
    pub short_name: Option<Label>,
    /// 代表關閉；群組標題改顯示選項的名稱，讓人知道這裡可以設定
    #[serde(default, skip_serializing_if = "is_default")]
    pub off: bool,
    /// 補充說明，顯示在勾選清單的名稱下方
    #[serde(default, skip_serializing_if = "is_default")]
    pub note: Option<Label>,
    /// 預設不列在選單；使用者選過要不要顯示之後，以使用者的為準
    #[serde(default, skip_serializing_if = "is_default")]
    pub hidden: bool,
}

/// 按鈕可以執行的動作。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Command {
    pub id: String,
    pub name: Label,
    /// 有風險，要再按一次確認
    #[serde(default, skip_serializing_if = "is_default")]
    pub risky: bool,
    /// 使用者能不能放到按鈕，沒寫是可以；只給提醒或插件頁使用的寫 `false`
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub assignable: bool,
    /// 要按住才有作用，放開時會收到 `release`；看不到畫面或不能按住的地方 (例如 AI) 不能執行
    #[serde(default, skip_serializing_if = "is_default")]
    pub hold: bool,
    /// 會用 `state` 的 `commands` 回報狀態；亮著或還沒做完時，再按一次收到 `end`
    #[serde(default, skip_serializing_if = "is_default")]
    pub stateful: bool,
}

impl Default for Command {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: Label::default(),
            risky: false,
            assignable: true,
            hold: false,
            stateful: false,
        }
    }
}

fn yes() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde 只接受參考
fn is_yes(value: &bool) -> bool {
    *value
}

/// 選項屬於誰、提醒影響誰，或點了提醒要跳到哪裡。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Scope {
    Group {
        id: String,
    },
    Fader {
        id: String,
    },
    /// 這個來源在每個群組的推桿
    Source {
        id: String,
    },
    /// 整個插件。不認得的也當成這一種，協定拿掉某一種時，舊的插件仍能使用
    #[default]
    #[serde(other)]
    Plugin,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 舊插件的選項屬於系統裝置_清單仍能讀取且當成屬於整個插件() {
        let scope = r#"{"type":"systemDevice","id":"speakers"}"#;
        assert_eq!(serde_json::from_str(scope).ok(), Some(Scope::Plugin));
        let own = r#"{"type":"plugin"}"#;
        assert_eq!(serde_json::from_str(own).ok(), Some(Scope::Plugin));
    }
}
