//! 在其他程式中也有效的快捷鍵：主程式向 Windows 登記，按下與放開時交回來。

use sf_core::{Id, Keys};

/// 要向 Windows 登記的一個快捷鍵。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hotkey {
    /// 功能或按鈕
    pub id: Id,
    pub keys: Keys,
}

/// 沒有生效的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyProblem {
    /// 另一個程式或 Windows 已經使用這組按鍵
    Taken,
    /// 這個環境不能登記，例如測試用的副本
    Unavailable,
}

impl HotkeyProblem {
    /// 畫面用來選擇說明文字。
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Taken => "taken",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotkeyEvent {
    /// 登記的結果；沒有問題時是 `None`
    Registered(Vec<(Hotkey, Option<HotkeyProblem>)>),
    Pressed {
        id: Id,
        /// 正在使用 SoundFader 的視窗
        in_front: bool,
    },
    Released {
        id: Id,
    },
}
