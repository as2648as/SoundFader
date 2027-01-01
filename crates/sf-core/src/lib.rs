//! 規則與狀態：推桿、獨奏與按鈕。
//!
//! 只做計算，不碰檔案、網路與視窗，也不認識任何特定的外部軟體。
//!
//! 用法：把操作與插件的訊息交給 [`Core`]，再用 [`Core::take_effects`] 取出要做的事並**依序**執行。
//! 時間一律由呼叫端傳入 (單調遞增的毫秒)，所以測試不必等待。

mod arrange;
mod catalog;
mod compute;
mod core;
mod edit;
mod function;
mod items;
mod key;
mod lamp;
mod layout;
mod level;
mod old_pads;
mod operate;
mod pad;
mod plugin;
mod press;
mod readback;
mod receipt;
mod revert;
mod shortcut;

pub use crate::core::{
    Core, Effect, EngagedPad, Event, Failed, Failure, Owner, Restore, Session, Stopped,
};
pub use arrange::is_item_id;
pub use compute::{StripState, Tuning};
pub use edit::{FaderPatch, NewFader, PadPlace, SourcePatch};
pub use function::{Amount, Function, Item, PadChoice, Path, Until};
pub use items::display_key;
pub use key::Key;
pub use lamp::{Countdown, Lamp, Needs, PadState, Pick, Problem, Reason};
pub use layout::{
    FaderLayout, FaderSeen, GroupLayout, GroupSeen, Id, Layout, LayoutSaved, Level, Look, Screen,
    Screens, ShownLevel, SourceLayout, Title,
};
pub use level::{DEFAULT_MAX_DB, FLOOR_DB};
pub use old_pads::{Converted, convert_pads};
pub use operate::By;
pub use pad::{Align, Change, Pad, PadStyle, Prop, PropKind, Shift, Subject, Target};
pub use plugin::{Phase, PluginEvent};
pub use press::{ELSEWHERE, Pressed};
pub use receipt::{Obstacle, Receipt, Unapplied};
pub use shortcut::{Elsewhere, FEATURES, Feature, KEYS, KeyProblem, Keys, Shortcut, ShortcutPatch};

/// 操作不能執行的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    NotFound(String),
    /// 對應的軟體離線，或還沒讀到目前的值
    Offline(String),
    Unsupported(&'static str),
    /// 只能在本機視窗操作
    LocalOnly,
    /// 別人正在拖曳
    Held(String),
    Conflict(String),
    Invalid(&'static str),
    /// 這組按鍵不能當成快捷鍵
    Shortcut(KeyProblem),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound(id) => write!(f, "找不到 {id}"),
            Self::Offline(id) => write!(f, "{id} 目前不能操作"),
            Self::Unsupported(reason) | Self::Invalid(reason) => f.write_str(reason),
            Self::LocalOnly => f.write_str("只能在 SoundFader 視窗操作"),
            Self::Held(id) => write!(f, "{id} 正在被拖曳"),
            Self::Conflict(id) => write!(f, "和 {id} 衝突"),
            Self::Shortcut(problem) => f.write_str(problem.text()),
        }
    }
}

impl std::error::Error for Error {}
