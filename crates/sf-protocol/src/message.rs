//! 每個方法的參數與結果。

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};

use crate::{
    Availability, Catalog, Configure, Db, Form, Info, Label, Scope, Text, Value, is_default,
};

/// SoundFader 送出、等待插件回覆的方法。
pub trait Request: Serialize + DeserializeOwned {
    const METHOD: &'static str;
    type Result: Serialize + DeserializeOwned;
}

/// 不需要回覆的通知。
pub trait Notification: Serialize + DeserializeOwned {
    const METHOD: &'static str;
}

macro_rules! requests {
    ($($params:ty => $method:literal, $result:ty;)*) => {
        $(impl Request for $params {
            const METHOD: &'static str = $method;
            type Result = $result;
        })*
    };
}

macro_rules! notifications {
    ($($params:ty => $method:literal;)*) => {
        $(impl Notification for $params {
            const METHOD: &'static str = $method;
        })*
    };
}

requests! {
    Initialize => "initialize", Initialized;
    List => "list", Catalog;
    Watch => "watch", Done;
    Set => "set", Done;
    Run => "run", Done;
    Configure => "configure", Done;
    GetIcon => "icon", Icon;
}

notifications! {
    Shutdown => "shutdown";
    State => "state";
    Meter => "meter";
    Status => "status";
    Info => "info";
    Form => "settings";
    Changed => "changed";
    Notice => "notice";
    Withdraw => "withdraw";
}

/// 啟動後的第一個訊息，交換協定版本。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Initialize {
    pub protocol: String,
    pub host: HostInfo,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct HostInfo {
    pub name: String,
    pub version: String,
}

/// 插件使用的協定版本；不相容時由 SoundFader 結束插件並說明原因。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Initialized {
    pub protocol: String,
}

/// 取得群組、推桿、來源、開關、選項與指令。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct List {
    /// SoundFader 在可以接收來源的群組裡已經有的推桿，包含使用者剛新增的。每一支都要列出目前的狀態，
    /// 而且要先向軟體查過，不能用舊的結果。沒有路由的插件忽略它
    #[serde(default, skip_serializing_if = "is_default")]
    pub known: Vec<KnownRoute>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct KnownRoute {
    pub group: String,
    pub source: String,
}

/// 指定要回報哪些項目，取代上一次的指定。插件要馬上用 `state` 回報每個項目目前的值。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Watch {
    /// 音量、靜音、開關與選項的代號；不認得的略過
    pub items: Vec<String>,
    /// 電平的代號；不認得的略過
    pub meters: Vec<String>,
}

/// 設定一批項目，回覆只代表收到。之後不論值有沒有改變，每個項目都要用 `state` 回答一次，並寫上同一個 `batch`。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Set {
    /// 這一次的編號。同一個項目又收到更新的設定時，只需要回答最新的編號
    pub batch: u64,
    pub items: Vec<SetItem>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SetItem {
    pub id: String,
    pub value: Value,
    /// 允許建立還不存在的路由。插件必須先靜音再建立；沒寫時不能建立，要回答原因
    #[serde(default, skip_serializing_if = "is_default")]
    pub create: bool,
}

/// 執行指令。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Run {
    pub command: String,
    /// 只有 `hold` 或 `stateful` 的指令會收到 `start` 以外的
    #[serde(default, skip_serializing_if = "is_default")]
    pub event: RunEvent,
}

/// 按鈕怎麼了。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum RunEvent {
    /// 按下，而且指令不亮、也沒有還沒做完的事
    #[default]
    Start,
    /// 手放開了，或沒有人能繼續按著；只有 `hold` 的指令會收到
    Release,
    /// 按下，而且指令亮著或還沒做完；按鈕被修改或刪除時也會收到
    End,
}

/// 完成，沒有其他內容。
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(from = "IgnoredAny")]
pub struct Done {}

impl From<IgnoredAny> for Done {
    fn from(_: IgnoredAny) -> Self {
        Self {}
    }
}

/// 依代號取得圖示內容。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct GetIcon {
    pub id: String,
}

/// 圖示內容，解碼後最大 256 KB。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Icon {
    #[serde(rename = "type")]
    pub kind: IconKind,
    /// base64
    pub data: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum IconKind {
    #[serde(rename = "image/png")]
    Png,
    #[serde(rename = "image/svg+xml")]
    Svg,
}

impl Icon {
    pub const MAX_BYTES: usize = 256 * 1024;

    pub fn png(bytes: &[u8]) -> Self {
        Self {
            kind: IconKind::Png,
            data: BASE64.encode(bytes),
        }
    }

    pub fn svg(source: &str) -> Self {
        Self {
            kind: IconKind::Svg,
            data: BASE64.encode(source),
        }
    }

    /// 取得圖檔內容，並確認大小與格式。
    pub fn decode(&self) -> Result<Vec<u8>, String> {
        // 先看編碼後的長度，太大就不必解碼
        if self.data.len() > Self::MAX_BYTES.div_ceil(3) * 4 {
            return Err("圖示超過 256 KB".to_owned());
        }
        let bytes = BASE64
            .decode(&self.data)
            .map_err(|error| format!("圖示不是正確的 base64：{error}"))?;
        if bytes.len() > Self::MAX_BYTES {
            return Err("圖示超過 256 KB".to_owned());
        }
        let valid = match self.kind {
            IconKind::Png => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            IconKind::Svg => std::str::from_utf8(&bytes).is_ok_and(|text| text.contains("<svg")),
        };
        if valid {
            Ok(bytes)
        } else {
            Err("圖示內容和標示的格式不符".to_owned())
        }
    }
}

/// 準備結束；插件要在 2 秒內自行結束。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Shutdown {}

/// 實際的值，以及推桿、來源與群組的狀態。只需要列出有變動的部分。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct State {
    /// `watch` 指定的項目，以及剛才 `set` 的項目 (不論有沒有在 `watch` 裡)
    #[serde(skip_serializing_if = "is_default")]
    pub items: Vec<StateItem>,
    /// 不受 `watch` 限制，改變時就回報
    #[serde(skip_serializing_if = "is_default")]
    pub faders: Vec<AvailabilityItem>,
    /// 不受 `watch` 限制，改變時就回報
    #[serde(skip_serializing_if = "is_default")]
    pub groups: Vec<AvailabilityItem>,
    /// 不受 `watch` 限制，改變時就回報
    #[serde(skip_serializing_if = "is_default")]
    pub sources: Vec<AvailabilityItem>,
    /// 選項的項目能不能用；只列出有變動的，SoundFader 會記住
    #[serde(skip_serializing_if = "is_default")]
    pub choices: Vec<ChoiceState>,
    /// `stateful` 的指令目前的狀態，不受 `watch` 限制，改變時就回報
    #[serde(skip_serializing_if = "is_default")]
    pub commands: Vec<CommandState>,
}

/// 指令的狀態。執行指令後，先送出狀態再回覆 `run`，「依序執行」才知道要不要等它做完。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct CommandState {
    pub id: String,
    /// 亮燈；代表再按一次會關掉
    #[serde(default, skip_serializing_if = "is_default")]
    pub lit: bool,
    /// 還沒做完
    #[serde(default, skip_serializing_if = "is_default")]
    pub busy: bool,
    /// 按鈕上的第二行
    #[serde(default, skip_serializing_if = "is_default")]
    pub text: Option<Label>,
    /// 還剩多久 (毫秒)，由畫面倒數
    #[serde(default, skip_serializing_if = "is_default")]
    pub left_ms: Option<u64>,
    /// 目前不能按的原因
    #[serde(default, skip_serializing_if = "is_default")]
    pub blocked: Option<Text>,
}

/// 選項的一個項目目前能不能用。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ChoiceState {
    /// 選項的代號，或 `displaySet` 的代號 (套用到共用的全部選項)；選項自己的狀態優先
    #[serde(rename = "in")]
    pub within: String,
    pub item: String,
    #[serde(flatten)]
    pub state: ItemState,
}

/// 項目的狀態，以及要顯示給使用者的說明。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ItemState {
    pub state: Usability,
    /// 名稱旁的短字
    #[serde(default, skip_serializing_if = "is_default")]
    pub label: Option<Label>,
    /// 選擇後沒有成功時，顯示在項目下方的說明
    #[serde(default, skip_serializing_if = "is_default")]
    pub note: Option<Label>,
    /// 說明下方的按鈕，內容是 `commands` 裡的指令代號；按鈕的文字是指令的名稱
    #[serde(default, skip_serializing_if = "is_default")]
    pub command: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Usability {
    /// 可以用；清掉之前記住的狀態
    #[default]
    Usable,
    /// 要先處理才能用，例如取得授權；仍列在選單，也可以選
    NeedsAction,
    /// 不能用，例如裝置不支援；使用者沒有選過要不要顯示時，不列在選單
    Unusable,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct StateItem {
    pub id: String,
    /// 只有回答設定做不到、又讀不到目前的值時可以不寫
    #[serde(default, skip_serializing_if = "is_default")]
    pub value: Option<Value>,
    /// 軟體自己怎麼顯示這個音量，例如百分比；滑鼠移到推桿的音量時顯示
    #[serde(default, skip_serializing_if = "is_default")]
    pub display: Option<Label>,
    /// 設定沒有成功時，顯示給使用者的原因。值不同又沒寫原因，代表軟體的刻度比較粗
    #[serde(default, skip_serializing_if = "is_default")]
    pub reason: Option<Text>,
    /// 回答哪一次 `set`；沒寫代表不是 SoundFader 造成的改變
    #[serde(default, skip_serializing_if = "is_default")]
    pub batch: Option<u64>,
    /// 插件為了避免突然出聲，自己照抄了哪一個靜音項目。SoundFader 會改成那支推桿自己的靜音，
    /// 不含獨奏與按鈕暫時的效果
    #[serde(default, skip_serializing_if = "is_default")]
    pub copied_from: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct AvailabilityItem {
    pub id: String,
    pub availability: Availability,
}

/// 即時電平：取樣峰值，單位是 dBFS，大於 0 是過載。要照實回報，超過 0 時不可截成 0。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Meter {
    pub items: Vec<MeterItem>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct MeterItem {
    pub id: String,
    pub value: Db,
}

/// 被控制軟體的連線狀態。`initialize` 之後要主動送一次，改變時再送。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Status {
    pub connection: Connection,
    /// 離線的原因與解法
    #[serde(default, skip_serializing_if = "is_default")]
    pub reason: Option<Text>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Connection {
    Connected,
    #[default]
    Offline,
    Restarting,
}

/// 清單變了，請重新 `list`。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Changed {}

/// 狀況出現時送出提醒；同一個代號再送一次會取代原本的內容，插件結束時自動收回。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Notice {
    pub id: String,
    pub level: Level,
    pub title: Text,
    /// 沒有項目時使用
    #[serde(default, skip_serializing_if = "is_default")]
    pub body: Option<Text>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub items: Vec<NoticeItem>,
    /// 最多兩個，其中一個可設為主要
    #[serde(default, skip_serializing_if = "is_default")]
    #[cfg_attr(feature = "schema", schemars(length(max = 2)))]
    pub buttons: Vec<NoticeButton>,
    /// 影響範圍
    #[serde(default, skip_serializing_if = "is_default")]
    pub scope: Scope,
}

/// 決定燈號顏色。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Level {
    #[default]
    Info,
    Warning,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct NoticeItem {
    pub title: Text,
    #[serde(default, skip_serializing_if = "is_default")]
    pub body: Option<Text>,
    /// 點了要跳到哪裡
    #[serde(default, skip_serializing_if = "is_default")]
    pub target: Option<Scope>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct NoticeButton {
    pub label: Text,
    pub action: NoticeAction,
    #[serde(default, skip_serializing_if = "is_default")]
    pub primary: bool,
}

/// 按鈕只能對應 `list` 已提供的指令或選項。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum NoticeAction {
    Command { id: String },
    Option { id: String, item: String },
}

/// 狀況解除，收回提醒。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Withdraw {
    pub id: String,
}

/// JSON-RPC 的錯誤。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct RpcError {
    pub code: i32,
    /// 給開發者看的說明，只寫進紀錄檔
    pub message: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub data: Option<ErrorData>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ErrorData {
    /// 顯示給使用者的原因
    #[serde(default, skip_serializing_if = "is_default")]
    pub reason: Option<Text>,
}

impl RpcError {
    pub const INVALID_REQUEST: i32 = -32600;
    pub const METHOD_NOT_FOUND: i32 = -32601;
    pub const INVALID_PARAMS: i32 = -32602;
    pub const INTERNAL: i32 = -32603;
    /// 要求正確，但軟體做不到
    pub const FAILED: i32 = -32000;

    pub fn new(code: i32, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    pub fn method_not_found(method: &str) -> Self {
        Self::new(
            Self::METHOD_NOT_FOUND,
            format!("method not found: {method}"),
        )
    }

    pub fn invalid_params(message: impl fmt::Display) -> Self {
        Self::new(Self::INVALID_PARAMS, format!("invalid params: {message}"))
    }

    /// 軟體做不到，並附上顯示給使用者的原因。
    pub fn failed(message: impl Into<String>, reason: Text) -> Self {
        Self {
            data: Some(ErrorData {
                reason: Some(reason),
            }),
            ..Self::new(Self::FAILED, message)
        }
    }
}

impl fmt::Display for RpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.message, self.code)
    }
}

impl std::error::Error for RpcError {}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    #[test]
    fn 圖示符合標示的格式_取得原本的內容() {
        let source = "<svg xmlns=\"http://www.w3.org/2000/svg\"/>";
        assert_eq!(Icon::svg(source).decode().unwrap(), source.as_bytes());
    }

    #[test]
    fn 圖示內容和標示的格式不符_拒絕() {
        assert!(Icon::png(b"<svg/>").decode().is_err());
    }

    #[test]
    fn 圖示超過256KB_拒絕() {
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.resize(256 * 1024, 0);
        assert!(Icon::png(&png).decode().is_ok());
        png.push(0);
        assert!(Icon::png(&png).decode().is_err());
    }
}
