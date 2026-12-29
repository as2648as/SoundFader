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
    /// 自動列出的推桿。需要使用者選「來源 → 群組」才有的推桿不列在這裡，改由 `resolve` 取得
    #[serde(skip_serializing_if = "is_default")]
    pub faders: Vec<Fader>,
    /// 可以接到群組的來源；不支援路由的軟體不用填
    #[serde(skip_serializing_if = "is_default")]
    pub sources: Vec<Source>,
    #[serde(skip_serializing_if = "is_default")]
    pub switches: Vec<Switch>,
    #[serde(skip_serializing_if = "is_default")]
    pub options: Vec<Choice>,
    #[serde(skip_serializing_if = "is_default")]
    pub commands: Vec<Command>,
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
    /// 總音量與總靜音
    #[serde(default, skip_serializing_if = "is_default")]
    pub master: Option<Master>,
    /// 整組的電平，每個聲道一個
    #[serde(default, skip_serializing_if = "is_default")]
    pub meters: Vec<String>,
    /// 可以接收來源的聲道；不支援路由時不用填
    #[serde(default, skip_serializing_if = "is_default")]
    pub channels: Vec<Channel>,
    /// 對應的系統裝置，讓其他插件能替同一個裝置補上選項
    #[serde(default, skip_serializing_if = "is_default")]
    pub system_device: Option<SystemDevice>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub availability: Availability,
    #[serde(default, skip_serializing_if = "is_default")]
    pub when_absent: WhenAbsent,
    /// 預設隱藏；使用者選過顯示或隱藏後，以使用者的為準
    #[serde(default, skip_serializing_if = "is_default")]
    pub hidden: bool,
}

/// 總音量由誰提供。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "by", rename_all = "camelCase")]
pub enum Master {
    /// 軟體沒有總音量，由 SoundFader 計算後加到每支推桿
    Host,
    /// 軟體本身就有總音量
    Plugin {
        volume: String,
        #[serde(default, skip_serializing_if = "is_default")]
        mute: Option<String>,
        range: Range,
    },
}

/// 一支推桿。代號不要包含群組名稱，推桿才能換到別的群組。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Fader {
    pub id: String,
    pub group: String,
    pub name: Label,
    #[serde(default, skip_serializing_if = "is_default")]
    pub icon: Option<String>,
    pub range: Range,
    /// 音量項目，可以有多個；推桿一起移動它們，並保留原本的差距
    #[serde(default, skip_serializing_if = "is_default")]
    pub volumes: Vec<String>,
    /// 靜音項目，可以有多個
    #[serde(default, skip_serializing_if = "is_default")]
    pub mutes: Vec<String>,
    /// 電平項目，每個聲道一個
    #[serde(default, skip_serializing_if = "is_default")]
    pub meters: Vec<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub availability: Availability,
    #[serde(default, skip_serializing_if = "is_default")]
    pub when_absent: WhenAbsent,
    /// 預設隱藏；使用者選過顯示或隱藏後，以使用者的為準
    #[serde(default, skip_serializing_if = "is_default")]
    pub hidden: bool,
    /// 這個值相同的推桿視為同一項，一起隱藏與重新顯示
    #[serde(default, skip_serializing_if = "is_default")]
    pub identity: Option<String>,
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

/// 推桿與群組的標準狀態。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Availability {
    /// 使用中
    #[default]
    Active,
    /// 閒置：變淡，仍可調整
    Idle,
    /// 不存在：依 `whenAbsent` 顯示
    Absent,
}

/// 不存在時怎麼顯示。推桿從 `list` 消失也算不存在。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum WhenAbsent {
    /// 顯示虛線框，等它回來
    #[default]
    Placeholder,
    /// 不列出，編輯版面時也一樣
    Unlisted,
}

/// Windows 的音效裝置。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SystemDevice {
    /// Windows 裝置識別碼；SoundFader 只比對是否相同
    pub id: String,
    pub direction: Direction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    /// 播放裝置
    Playback,
    /// 錄音裝置
    Recording,
}

/// 可以接到群組的聲音來源。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Source {
    pub id: String,
    pub name: Label,
    #[serde(default, skip_serializing_if = "is_default")]
    pub channels: Vec<Channel>,
    /// 接到群組之前的電平，每個聲道一個，順序和 `channels` 相同；讀不到時不用填
    #[serde(default, skip_serializing_if = "is_default")]
    pub meters: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Channel {
    pub id: String,
    pub name: Label,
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
    /// 改變後推桿會換到另一組
    #[serde(default, skip_serializing_if = "is_default")]
    pub moves: bool,
    /// 直接顯示在群組標題
    #[serde(default, skip_serializing_if = "is_default")]
    pub in_title: bool,
    /// 有風險，要再按一次確認
    #[serde(default, skip_serializing_if = "is_default")]
    pub risky: bool,
    /// 消失後再次出現時，要不要重新套用使用者選過的項目
    #[serde(default, skip_serializing_if = "is_default")]
    pub on_return: OnReturn,
    /// 直接顯示在群組標題時使用；沒寫時用 `name`
    #[serde(default, skip_serializing_if = "is_default")]
    pub short_name: Option<Label>,
    /// 標題與選單的小圖示：`check`、`phone` 或 `spatial`；不認得的不顯示
    #[serde(default, skip_serializing_if = "is_default")]
    pub symbol: Option<String>,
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

/// 推桿、群組或裝置消失後再次出現時，怎麼處理使用者選過的項目。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum OnReturn {
    /// 不處理，不覆蓋使用者在系統或軟體內的更改
    #[default]
    Leave,
    /// 和讀回的值不同時，重新套用
    Reapply,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ChoiceItem {
    pub id: String,
    pub name: Label,
    /// 這一項代表的系統裝置識別碼；對應同一個裝置的群組會直接顯示這一項
    #[serde(default, skip_serializing_if = "is_default")]
    pub system_device: Option<String>,
    /// 直接顯示在群組標題時使用；沒寫時用 `name`
    #[serde(default, skip_serializing_if = "is_default")]
    pub short_name: Option<Label>,
    /// 代表關閉；群組標題改顯示選項的名稱，讓人知道這裡可以設定
    #[serde(default, skip_serializing_if = "is_default")]
    pub off: bool,
    /// 補充說明，顯示在勾選清單的名稱下方
    #[serde(default, skip_serializing_if = "is_default")]
    pub note: Option<Label>,
    /// 預設不列在選單，只適用有 `displaySet` 的選項；使用者勾選過之後以使用者的為準
    #[serde(default, skip_serializing_if = "is_default")]
    pub hidden: bool,
    /// 嘗試後可能出現的狀態，例如需要授權；用 `state` 的 `marks` 標示或取消之後才顯示
    #[serde(default, skip_serializing_if = "is_default")]
    pub mark: Option<ItemMark>,
}

/// 項目的狀態標示。標示後仍可選擇，SoundFader 會記住到插件取消為止。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ItemMark {
    /// 名稱旁的短字
    pub label: Label,
    /// 選擇後沒有成功時，顯示在項目下方的說明
    #[serde(default, skip_serializing_if = "is_default")]
    pub body: Option<Label>,
    /// 說明下方的按鈕，內容是 `commands` 裡的指令代號；按鈕的文字是指令的名稱
    #[serde(default, skip_serializing_if = "is_default")]
    pub command: Option<String>,
}

/// 執行一次的動作，沒有持續狀態。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Command {
    pub id: String,
    pub name: Label,
    /// 有風險，要再按一次確認
    #[serde(default, skip_serializing_if = "is_default")]
    pub risky: bool,
}

/// 選項屬於誰、提醒影響誰，或點了提醒要跳到哪裡。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Scope {
    /// 整個插件
    #[default]
    Plugin,
    Group {
        id: String,
    },
    Fader {
        id: String,
    },
    /// 系統裝置；所有對應到這個裝置的群組都會出現，包括其他插件的群組
    SystemDevice {
        id: String,
    },
}
