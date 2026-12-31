//! 快捷鍵：一組按鍵對應一件事，執行 SoundFader 的一個功能，或按一顆自訂按鈕。
//!
//! 記錄的是按鍵在鍵盤上的位置，寫法和瀏覽器的 `KeyboardEvent.code` 相同，所以換鍵盤配置或開著輸入法時都按得到。

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::core::{Core, Owner};
use crate::lamp::Reason;
use crate::layout::{Id, Layout};
use crate::press::ELSEWHERE;

/// 可以用快捷鍵執行的功能。設定頁、畫面的按鍵處理與 AI 工具都讀這份清單。
///
/// 名稱在語言檔的 `shortcut.<代號>`，執行方式在 `ui/shortcuts/features.ts`。
#[derive(Clone, Copy, Debug)]
pub struct Feature {
    pub id: &'static str,
    /// 預設的按鍵。新功能一律不預設，才不會搶走使用者已經指定的
    keys: Option<Keys>,
    /// 固定的按鍵，不能更改
    pub fixed: bool,
    pub elsewhere: Elsewhere,
}

/// 在其他程式中按下時怎麼執行。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Elsewhere {
    /// 直接執行，視窗縮在系統匣時也一樣
    Run,
    /// 先叫出視窗再執行，因為看不到畫面時沒有意義
    Open,
    /// 由主程式自己執行，和畫面無關，所以畫面還沒載入或看不到時也一樣
    Host,
    /// 不能設成在其他程式中也有效，以及原因
    Never(KeyProblem),
}

impl Feature {
    const fn new(id: &'static str, elsewhere: Elsewhere) -> Self {
        Self {
            id,
            keys: None,
            fixed: false,
            elsewhere,
        }
    }

    const fn ctrl(mut self, key: &'static str) -> Self {
        self.keys = Some(Keys {
            ctrl: true,
            alt: false,
            shift: false,
            win: false,
            key,
        });
        self
    }

    const fn fixed(mut self) -> Self {
        self.fixed = true;
        self
    }

    pub fn find(id: &str) -> Option<&'static Self> {
        FEATURES.iter().find(|feature| feature.id == id)
    }

    pub fn default_keys(&self) -> Option<Keys> {
        self.keys
    }
}

pub const FEATURES: [Feature; 16] = [
    Feature::new("edit", Elsewhere::Open),
    Feature::new("undo", Elsewhere::Never(KeyProblem::Window)).ctrl("KeyZ"),
    Feature::new("settings", Elsewhere::Open),
    // 顯示或隱藏 SoundFader
    Feature::new("window", Elsewhere::Host),
    // 對滑鼠指著的推桿
    Feature::new("mute", Elsewhere::Never(KeyProblem::Pointer)),
    Feature::new("solo", Elsewhere::Never(KeyProblem::Pointer)),
    // 工具列上第幾個排法
    Feature::new("layout1", Elsewhere::Run),
    Feature::new("layout2", Elsewhere::Run),
    Feature::new("layout3", Elsewhere::Run),
    Feature::new("layout4", Elsewhere::Run),
    Feature::new("layout5", Elsewhere::Run),
    Feature::new("layout6", Elsewhere::Run),
    Feature::new("layout7", Elsewhere::Run),
    Feature::new("layout8", Elsewhere::Run),
    Feature::new("layout9", Elsewhere::Run),
    Feature::new("reload", Elsewhere::Never(KeyProblem::Window))
        .ctrl("KeyR")
        .fixed(),
];

/// 可以使用的按鍵。
#[rustfmt::skip]
pub const KEYS: [&str; 113] = [
    "KeyA", "KeyB", "KeyC", "KeyD", "KeyE", "KeyF", "KeyG", "KeyH", "KeyI", "KeyJ", "KeyK", "KeyL", "KeyM",
    "KeyN", "KeyO", "KeyP", "KeyQ", "KeyR", "KeyS", "KeyT", "KeyU", "KeyV", "KeyW", "KeyX", "KeyY", "KeyZ",
    "Digit0", "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9",
    "Minus", "Equal", "BracketLeft", "BracketRight", "Backslash", "Semicolon", "Quote", "Backquote",
    "Comma", "Period", "Slash", "IntlBackslash", "IntlRo", "IntlYen",
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
    "F13", "F14", "F15", "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23", "F24",
    "Numpad0", "Numpad1", "Numpad2", "Numpad3", "Numpad4", "Numpad5", "Numpad6", "Numpad7", "Numpad8", "Numpad9",
    "NumpadAdd", "NumpadSubtract", "NumpadMultiply", "NumpadDivide", "NumpadDecimal",
    "Insert", "Delete", "Home", "End", "PageUp", "PageDown", "Backspace", "Pause",
    "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Tab", "Enter", "NumpadEnter", "Space", "Escape",
    "MediaPlayPause", "MediaStop", "MediaTrackNext", "MediaTrackPrevious",
    "AudioVolumeUp", "AudioVolumeDown", "AudioVolumeMute",
];

/// 用來操作畫面的按鍵。
const NAVIGATION: [&str; 9] = [
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "Tab",
    "Enter",
    "NumpadEnter",
    "Space",
    "Escape",
];

/// 一組按鍵，寫成 `Ctrl+Alt+Shift+Win+KeyM`。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Keys {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// [`KEYS`] 其中一個
    pub key: &'static str,
}

impl Keys {
    /// 組合鍵的順序不限；有不認得的部分時是 `None`。
    pub fn parse(text: &str) -> Option<Self> {
        let (modifiers, key) = text
            .rsplit_once('+')
            .map_or((None, text), |(modifiers, key)| (Some(modifiers), key));
        let mut keys = Self {
            ctrl: false,
            alt: false,
            shift: false,
            win: false,
            key: KEYS.into_iter().find(|known| *known == key)?,
        };
        for modifier in modifiers.into_iter().flat_map(|all| all.split('+')) {
            match modifier {
                "Ctrl" => keys.ctrl = true,
                "Alt" => keys.alt = true,
                "Shift" => keys.shift = true,
                "Win" => keys.win = true,
                _ => return None,
            }
        }
        Some(keys)
    }

    /// 只按這個鍵，或只加上 Shift。
    fn is_plain(&self) -> bool {
        !(self.ctrl || self.alt || self.win)
    }

    /// 不是打字用的按鍵，在其他程式中攔下也不影響輸入。
    fn is_reserved(&self) -> bool {
        let number = self.key.strip_prefix('F');
        !self.is_plain()
            || number.is_some_and(|number| matches!(number.parse(), Ok(13..=24)))
            || self.key.starts_with("Media")
            || self.key.starts_with("Audio")
    }

    fn check(&self) -> Result<(), Error> {
        if self.is_plain() && NAVIGATION.contains(&self.key) {
            return Err(Error::Shortcut(KeyProblem::Navigation));
        }
        if self.alt && self.key == "F4" {
            return Err(Error::Shortcut(KeyProblem::System));
        }
        Ok(())
    }
}

impl fmt::Display for Keys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (is_held, name) in [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
            (self.win, "Win+"),
        ] {
            if is_held {
                f.write_str(name)?;
            }
        }
        f.write_str(self.key)
    }
}

/// 不能這樣設定的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyProblem {
    /// 單獨按時用來操作畫面
    Navigation,
    /// Windows 用來關閉視窗
    System,
    /// 在其他程式中也有效時，會攔下打字用的按鍵
    Typing,
    /// 這顆按鈕需要在其他程式中做不到的事
    Pad(Reason),
    /// 要用滑鼠指著推桿才知道是哪一支
    Pointer,
    /// 只和 SoundFader 視窗裡的內容有關
    Window,
}

impl KeyProblem {
    /// 畫面用來選擇說明文字。
    pub fn code(self) -> &'static str {
        match self {
            Self::Navigation => "navigation",
            Self::System => "system",
            Self::Typing => "typing",
            Self::Pad(reason) => reason.code(),
            Self::Pointer => "pointer",
            Self::Window => "window",
        }
    }

    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::Navigation => {
                "方向鍵、Tab、Enter、空白鍵與 Esc 是操作畫面用的，要加上 Ctrl、Alt 或 Win"
            }
            Self::System => "Alt+F4 是 Windows 用來關閉視窗的",
            Self::Typing => {
                "在其他程式中也有效的按鍵要包含 Ctrl、Alt 或 Win，或使用 F13 到 F24、媒體鍵"
            }
            Self::Pad(Reason::Menu) => "這顆按鈕要從選單選，不能在其他程式中使用",
            Self::Pad(_) => "這顆按鈕要在 SoundFader 視窗確認，不能在其他程式中使用",
            Self::Pointer => "這項功能要用滑鼠指著推桿，不能在其他程式中使用",
            Self::Window => "這項功能只在 SoundFader 視窗內有用，不能在其他程式中使用",
        }
    }
}

/// 存檔的內容。按鈕沒有設定時不存；功能沒有存的用預設值，存成沒有按鍵的是使用者清除了。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcut {
    pub keys: Option<String>,
    /// 在其他程式中也有效
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub global: bool,
}

/// 沒寫的欄位不變。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShortcutPatch {
    pub keys: Option<Option<String>>,
    pub global: Option<bool>,
    /// 這組按鍵已經有別的用途時換過來，原本的變成沒有設定
    pub replace: bool,
}

impl Layout {
    /// 這個功能或按鈕目前的按鍵；沒有設定，或沒有這個項目時是 `None`。
    pub fn keys_of(&self, id: &str) -> Option<Keys> {
        let saved = self.shortcuts.get(id);
        match Feature::find(id) {
            Some(feature) if feature.fixed || saved.is_none() => feature.keys,
            None if !self.pads.contains_key(id) => None,
            _ => Keys::parse(saved?.keys.as_ref()?),
        }
    }

    /// 使用者要不要它在其他程式中也有效；之後變成不能用時仍然保留。
    pub fn is_global(&self, id: &str) -> bool {
        self.shortcuts.get(id).is_some_and(|saved| saved.global) && self.keys_of(id).is_some()
    }

    /// 除了 `id` 以外，誰在使用這組按鍵。
    fn other_user(&self, keys: Keys, id: &str) -> Option<&str> {
        let features = FEATURES.iter().map(|feature| feature.id);
        features
            .chain(self.pads.keys().map(String::as_str))
            .find(|other| *other != id && self.keys_of(other) == Some(keys))
    }

    fn assign(&mut self, id: &str, keys: Option<Keys>, global: bool) {
        let usual = Feature::find(id).and_then(|feature| feature.keys);
        if usual == keys && !global {
            self.shortcuts.remove(id);
        } else {
            let shortcut = Shortcut {
                keys: keys.map(|keys| keys.to_string()),
                global,
            };
            self.shortcuts.insert(id.to_owned(), shortcut);
        }
    }

    /// 復原成 `self` 時，回來的快捷鍵可能已經有別的用途：保留目前的，回來的留空。回傳留空的項目。
    pub(crate) fn yield_shortcuts(&mut self, current: &Self) -> Vec<Id> {
        let features = FEATURES.iter().map(|feature| feature.id.to_owned());
        let ids: Vec<Id> = features.chain(self.pads.keys().cloned()).collect();
        let mut lost = Vec::new();
        for id in ids {
            let keys = self.keys_of(&id);
            if let Some(keys) = keys.filter(|_| keys != current.keys_of(&id))
                && self.other_user(keys, &id).is_some()
            {
                self.assign(&id, None, false);
                lost.push(id);
            }
        }
        lost
    }
}

impl Core {
    /// 設定一個功能或按鈕的快捷鍵。同一組按鍵只能指定一次。
    pub fn set_shortcut(&mut self, id: &str, patch: ShortcutPatch) -> Result<(), Error> {
        let feature = Feature::find(id);
        if feature.is_none() && !self.layout.pads.contains_key(id) {
            return Err(Error::NotFound(id.to_owned()));
        }
        if feature.is_some_and(|feature| feature.fixed) {
            return Err(Error::Unsupported("這個快捷鍵是固定的，不能更改"));
        }
        let keys = match patch.keys {
            Some(Some(text)) => {
                let keys = Keys::parse(&text);
                Some(keys.ok_or(Error::Invalid("不認得這組按鍵，要寫成 Ctrl+Alt+KeyM"))?)
            }
            Some(None) => None,
            None => self.layout.keys_of(id),
        };
        // 清除後沒有按鍵，也就不會在其他程式中有效
        let global = patch.global.unwrap_or_else(|| self.layout.is_global(id)) && keys.is_some();
        let mut changed = vec![id.to_owned()];
        if let Some(keys) = keys {
            keys.check()?;
            let problem = self.elsewhere_problem(id, keys).filter(|_| global);
            // 之後才加上確認的按鈕仍然可以換按鍵，只是沒有生效
            if let Some(problem) = problem
                && (patch.global.is_some() || problem == KeyProblem::Typing)
            {
                return Err(Error::Shortcut(problem));
            }
            if let Some(user) = self.layout.other_user(keys, id) {
                let user = user.to_owned();
                if !patch.replace || Feature::find(&user).is_some_and(|user| user.fixed) {
                    return Err(Error::Conflict(user));
                }
                self.layout.assign(&user, None, false);
                changed.push(user);
            }
        }
        self.layout.assign(id, keys, global);
        self.layout_changed = true;
        for id in changed {
            self.drop_holds(Some(&id));
        }
        Ok(())
    }

    /// 用這組按鍵時，為什麼現在不能從其他程式按；可以時是 `None`。按鈕能不能按和其他來源用同一個檢查。
    fn elsewhere_problem(&self, id: &str, keys: Keys) -> Option<KeyProblem> {
        let problem = match (Feature::find(id), self.layout.pads.get(id)) {
            (Some(feature), _) => match feature.elsewhere {
                Elsewhere::Never(problem) => Some(problem),
                Elsewhere::Run | Elsewhere::Open | Elsewhere::Host => None,
            },
            (None, Some(pad)) => {
                let aim = self.aim(&Owner::Pad(id.to_owned()), &pad.function, &[]);
                ELSEWHERE.lacks(aim.needs).map(KeyProblem::Pad)
            }
            (None, None) => None,
        };
        problem.or_else(|| (!keys.is_reserved()).then_some(KeyProblem::Typing))
    }

    /// 為什麼不能在其他程式中也有效；可以，或沒有按鍵時是 `None`。
    pub fn global_problem(&self, id: &str) -> Option<KeyProblem> {
        self.elsewhere_problem(id, self.layout.keys_of(id)?)
    }

    /// 現在要在其他程式中也有效的功能與按鈕。
    pub fn global_shortcuts(&self) -> Vec<(Id, Keys)> {
        let ids = self.layout.shortcuts.keys();
        let ids = ids.filter(|id| self.layout.is_global(id) && self.global_problem(id).is_none());
        ids.filter_map(|id| Some((id.clone(), self.layout.keys_of(id)?)))
            .collect()
    }
}
