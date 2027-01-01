//! 規則需要的系統功能。真的實作在 [`crate::windows_audio`]，測試換成假的，就不會改到電腦的音效。

use std::path::PathBuf;

use sf_protocol::Label;

pub type SessionId = u64;

/// 啟用中的播放裝置。
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    /// Windows 裝置識別碼
    pub id: String,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeviceStatus {
    /// 單位是 dB
    pub volume: f64,
    /// Windows 音量滑桿的位置，0 到 1；和 dB 的對應由裝置決定，不能自己換算
    pub scalar: f32,
    pub muted: bool,
    pub min: f64,
    pub max: f64,
    pub channels: usize,
}

/// 程式在某個裝置上建立的一條音訊連線。同一個程式可以有很多條。
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub id: SessionId,
    pub device: String,
    pub process_id: u32,
    pub program: Program,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    /// 執行檔名稱的小寫。不用完整路徑，因為有些程式更新後會換資料夾
    pub id: String,
    /// 系統音效沒有名稱
    pub name: Option<String>,
    /// 執行檔與修改時間；讀不到時沒有圖示
    pub icon: Option<(PathBuf, u64)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SessionStatus {
    pub playing: bool,
    /// 0 到 1 的振幅
    pub volume: f32,
    pub muted: bool,
    /// 沒在播放時可能是 0
    pub channels: usize,
}

/// 為什麼讀不到一條連線。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    Ended,
    /// 裝置的音訊重建了，原本取得的介面都失效，要由 [`Audio::reopen`] 重新取得
    Invalidated,
}

/// 裝置的虛擬音效。
#[derive(Clone, Debug, PartialEq)]
pub struct Spatial {
    /// Windows 說這個裝置支援的格式；不代表提供它的 App 已經安裝
    pub formats: Vec<SpatialFormat>,
    /// 使用中的格式代號；沒有開啟時是 `None`
    pub current: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpatialFormat {
    pub id: String,
    /// 產品名稱，不翻譯；不認得的格式是 `None`
    pub name: Option<String>,
    /// 顯示在群組標題的短名稱
    pub short_name: Option<Label>,
    pub kind: FormatKind,
}

/// 格式由誰提供，決定什麼時候列出。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatKind {
    /// Windows 內建，不需要安裝
    Builtin,
    /// 由 App 提供
    App,
    /// 由 App 提供，但只有電腦製造商能取得授權
    Manufacturer,
}

/// 宣告提供虛擬音效格式的 App。
#[derive(Clone, Debug, PartialEq)]
pub struct Provider {
    pub id: String,
    pub name: String,
    /// 格式代號，大小寫可能和 [`SpatialFormat::id`] 不同
    pub formats: Vec<String>,
    pub can_open: bool,
}

/// 開啟 App；可能要等一段時間，不能在處理音效的執行緒執行。
pub type OpenApp = Box<dyn FnOnce() -> Result<(), String> + Send>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpatialError {
    Denied,
    License,
    Unsupported,
    Failed,
}

/// 預設裝置的用途。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// 一般與多媒體，兩者一起設定
    General,
    /// 通話
    Communications,
}

/// 程式被指定到哪裡播放。
#[derive(Clone, Debug, PartialEq)]
pub enum Assigned {
    Default,
    Device(String),
}

/// 系統通知。只說明哪裡變了，目前的值一律重新讀取，才不會用到過期的內容。
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// 裝置增減、改名，或換了預設裝置
    DevicesChanged,
    DeviceChanged(String),
    /// 裝置的格式改變，Windows 重建了它的音訊；原本取得的介面可能都失效了
    DeviceReset(String),
    SessionAdded(Session),
    SessionChanged(SessionId),
    SpatialChanged(String),
    /// 安裝、更新或移除了提供格式的 App
    ProvidersChanged,
    /// [`Audio::set_spatial`] 完成
    /// 切換這個裝置的格式 (`None` 是關閉) 有結果了
    SpatialFinished(String, Option<String>, Result<(), SpatialError>),
}

pub trait Audio {
    /// 系統送出的原始通知，在工作執行緒轉成 [`Event`]。
    type Signal: Send + 'static;

    fn translate(&mut self, signal: Self::Signal) -> Option<Event>;

    /// 啟用中的裝置；同時開始接收新裝置的通知。正在重建、暫時讀不到的也要列出。
    fn devices(&mut self) -> Vec<Device>;
    /// 沒有啟用的裝置的名稱，例如已經拔掉的；Windows 不記得時是 `None`。
    fn device_name(&self, device: &str) -> Option<String>;
    /// 重新取得這個裝置的所有介面，不改變任何設定。失敗時沿用原本的。
    fn reopen(&mut self, device: &str);
    /// 介面失效或還沒取得時回傳 `None`。
    fn device_status(&self, device: &str) -> Option<DeviceStatus>;
    fn default_device(&self, role: Role) -> Option<String>;
    /// 裝置上還沒結束的連線。重複呼叫時，同一條連線要有相同的編號。
    fn sessions(&mut self, device: &str) -> Vec<Session>;
    fn session_status(&mut self, session: SessionId) -> Result<SessionStatus, Lost>;
    fn is_running(&self, process_id: u32) -> bool;

    fn set_device_volume(&mut self, device: &str, volume: f64) -> Result<(), String>;
    fn set_device_mute(&mut self, device: &str, muted: bool) -> Result<(), String>;
    fn set_session_volume(&mut self, session: SessionId, volume: f32) -> Result<(), String>;
    fn set_session_mute(&mut self, session: SessionId, muted: bool) -> Result<(), String>;

    /// 每個聲道的取樣峰值，0 到 1；1 是 0 dBFS，Windows 不會提供更高的值。
    fn device_peaks(&self, device: &str) -> Vec<f32>;
    /// 還沒套用這條連線的音量與靜音。
    fn session_peaks(&self, session: SessionId) -> Vec<f32>;

    /// 這個版本的 Windows 不支援時是 `false`。
    fn can_set_default(&self) -> bool;
    /// 只更改這個用途。
    fn set_default_device(&mut self, device: &str, role: Role) -> Result<(), String>;

    /// 這個版本的 Windows 不支援時回傳 `None`。
    fn assigned_device(&self, process_id: u32) -> Option<Assigned>;
    /// 成功只代表 Windows 接受了，程式不一定會移動。
    fn assign_device(&mut self, process_id: u32, assigned: &Assigned) -> Result<(), String>;

    /// 裝置不支援虛擬音效時回傳 `None`。
    fn spatial(&self, device: &str) -> Option<Spatial>;
    /// 開始切換，完成後送出 [`Event::SpatialFinished`]。
    fn set_spatial(&mut self, device: &str, format: Option<&str>);
    /// 已安裝、宣告提供格式的 App。還沒查完或查詢失敗時是 `None`。
    fn providers(&self) -> Option<Vec<Provider>>;
    fn open_app(&self, id: &str) -> OpenApp;

    /// 執行檔的圖示，格式是 PNG。
    fn icon(&self, program: &std::path::Path) -> Option<Vec<u8>>;
}
