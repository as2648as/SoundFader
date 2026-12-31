//! 控制接口：操作清單、狀態格式與權限檢查。
//!
//! 畫面、AI 與遠端共用這一套接口，所有修改都從這裡進入核心。
//!
//! 這裡不碰檔案、網路與插件程序：主程式把收到的內容交給 [`Api`]，再依序執行 [`Output`]。

mod api;
mod changes;
mod error;
mod execute;
mod hotkey;
mod message;
mod meters;
mod module;
mod operation;
mod page;
mod remembered;
mod say;
mod setting_changes;
mod settings;
mod undo;
mod update;
mod view;

pub use api::{
    Activity, Api, AppAction, Client, File, Files, Output, PluginInfo, PluginRequest, Request,
    SessionFile, SettingsFile, Time,
};
pub use error::{ApiError, ErrorCode};
pub use hotkey::{Hotkey, HotkeyEvent, HotkeyProblem};
pub use message::{Button, Jump, JumpKind, Message, MessageItem, MessagesFile, Outcome};
pub use meters::{Column, MeterFormat, MeterTable};
pub use module::{ModuleFile, ModuleItem, ModuleProblem};
pub use operation::Level;
pub use remembered::{BackgroundImage, Remembered};
pub use say::{Say, SayArg};
pub use settings::{AccessLevel, Background, BackgroundSource, Language, Settings, show_opened};
pub use undo::UndoRecord;
pub use update::{
    Release, UpdateAction, UpdateEvent, UpdateMode, UpdateProblem, UpdateRecord, UpdateSetup,
    UpdateStep,
};
pub use view::Snapshot;

/// 連線的編號，不會重複使用。
pub type ConnectionId = u64;
