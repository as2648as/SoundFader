//! 按鈕的設定資料。只描述要做什麼，不含程式碼。

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sf_protocol::{Db, Value};

use crate::layout::Id;
use crate::level::{FULL, add, from_user};
use crate::{Error, Key};

pub const COLUMNS: u8 = 8;
pub const ROWS: u8 = 4;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Pad {
    pub x: u8,
    pub y: u8,
    pub w: u8,
    pub h: u8,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub style: PadStyle,
    pub mode: Mode,
    #[serde(default)]
    pub confirm: bool,
    #[serde(default)]
    pub actions: Vec<Action>,
    #[serde(default)]
    pub pick: Pick,
    #[serde(default)]
    pub options: Vec<PadChoice>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PadStyle {
    pub size: u8,
    pub bold: bool,
    pub italic: bool,
    pub align: Align,
    pub color: Option<String>,
    pub background: Option<String>,
}

impl Default for PadStyle {
    fn default() -> Self {
        Self {
            size: 14,
            bold: false,
            italic: false,
            align: Align::Center,
            color: None,
            background: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Align {
    Left,
    #[default]
    Center,
    Right,
}

/// 按法。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Tap,
    Toggle,
    Hold,
    Multi,
}

/// 多選項按鈕按下時做什麼。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Pick {
    #[default]
    Menu,
    Next,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PadChoice {
    pub name: String,
    #[serde(default)]
    pub actions: Vec<Action>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    Mute { target: Target, value: Switching },
    Volume { target: Target, db: Db },
    Adjust { target: Target, by: f64 },
    Scene { scene: Id },
    Option { option: Key, item: String },
    Switch { switch: Key, value: Switching },
    Command { command: Key },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Switching {
    On,
    Off,
    Toggle,
}

impl Switching {
    pub(crate) fn resolve(self, now: bool) -> bool {
        match self {
            Self::On => true,
            Self::Off => false,
            Self::Toggle => !now,
        }
    }
}

/// 動作的對象。同一類是執行與計算時才找出推桿，所以之後才出現的也算。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Target {
    /// 指定的推桿
    Faders(Vec<Id>),
    /// 同一個來源的所有推桿，或 [`Target::MASTER`]
    Kind(Key),
}

impl Target {
    /// 所有總推桿的類別。插件識別碼一定有句點，所以不會撞名。
    pub const MASTER: (&str, &str) = ("soundfader", "master");

    pub fn masters() -> Self {
        let (plugin, id) = Self::MASTER;
        Self::Kind(Key::new(plugin, id))
    }
}

impl Pad {
    /// 每一組動作，以及它是第幾個選項。
    pub fn action_lists(&self) -> impl Iterator<Item = (Option<usize>, &[Action])> {
        let single = (self.mode != Mode::Multi).then_some((None, self.actions.as_slice()));
        let options = if self.mode == Mode::Multi {
            self.options.as_slice()
        } else {
            &[]
        };
        single.into_iter().chain(
            options
                .iter()
                .enumerate()
                .map(|(index, option)| (Some(index), option.actions.as_slice())),
        )
    }

    /// 只檢查按鈕本身；是否重疊與目標是否存在由核心檢查。
    pub(crate) fn check(&self) -> Result<(), Error> {
        let fits = |start: u8, size: u8, limit: u8| {
            size > 0 && start.checked_add(size).is_some_and(|end| end <= limit)
        };
        if !fits(self.x, self.w, COLUMNS) || !fits(self.y, self.h, ROWS) {
            return Err(Error::Invalid("按鈕超出 8 欄 4 列的範圍"));
        }
        if !(11..=28).contains(&self.style.size) {
            return Err(Error::Invalid("字級要在 11 到 28 之間"));
        }
        for color in [&self.style.color, &self.style.background]
            .into_iter()
            .flatten()
        {
            check_color(color)?;
        }
        check_name(&self.text)?;
        if self.confirm && self.mode != Mode::Tap {
            return Err(Error::Invalid("只有「按一下」可以設定再按一次確認"));
        }
        if self.mode == Mode::Multi && !(2..=8).contains(&self.options.len()) {
            return Err(Error::Invalid("多選項要有 2 到 8 個選項"));
        }
        for option in &self.options {
            check_name(&option.name)?;
        }
        for (_, actions) in self.action_lists() {
            for action in actions {
                match action {
                    Action::Command { .. } if self.mode != Mode::Tap => {
                        return Err(Error::Invalid("指令只能放在「按一下」"));
                    }
                    Action::Mute {
                        value: Switching::Toggle,
                        ..
                    }
                    | Action::Switch {
                        value: Switching::Toggle,
                        ..
                    } if self.mode != Mode::Tap => {
                        return Err(Error::Invalid("切換靜音或開關只能放在「按一下」"));
                    }
                    Action::Adjust { by, .. } => {
                        if self.mode == Mode::Multi {
                            return Err(Error::Invalid("增減音量不能放在「多選項」"));
                        }
                        check_step(*by)?;
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    pub(crate) fn overlaps(&self, other: &Self) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }
}

/// 一次增減多少音量。
pub(crate) fn check_step(by: f64) -> Result<(), Error> {
    if (-60.0..=60.0).contains(&by) {
        Ok(())
    } else {
        Err(Error::Invalid("增減音量要在 −60 到 60 dB 之間"))
    }
}

pub(crate) fn check_color(color: &str) -> Result<(), Error> {
    let hex = color.strip_prefix('#').unwrap_or_default();
    if hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(Error::Invalid("顏色要寫成 #rrggbb"))
    }
}

pub(crate) fn check_name(name: &str) -> Result<(), Error> {
    // 換行與改變書寫方向的字元，會讓同意視窗看起來和實際內容不同
    let is_misleading =
        |c: char| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    if name.chars().any(is_misleading) {
        return Err(Error::Invalid("文字不能有換行或控制字元"));
    }
    if name.chars().count() <= 40 {
        Ok(())
    } else {
        Err(Error::Invalid("文字最多 40 個字"))
    }
}

/// 按鈕能改變的一個東西。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Prop {
    pub kind: PropKind,
    /// 推桿或群組的識別碼；`Value` 是選項或開關的 [`Key`]
    pub id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PropKind {
    Volume,
    Mute,
    Value,
}

impl Prop {
    pub(crate) fn volume(id: impl Into<String>) -> Self {
        Self {
            kind: PropKind::Volume,
            id: id.into(),
        }
    }

    pub(crate) fn mute(id: impl Into<String>) -> Self {
        Self {
            kind: PropKind::Mute,
            id: id.into(),
        }
    }

    pub(crate) fn value(key: &Key) -> Self {
        Self {
            kind: PropKind::Value,
            id: key.to_string(),
        }
    }

    /// 比對時不必組出字串。
    pub(crate) fn is_value(&self, plugin: &str, item: &str) -> bool {
        self.kind == PropKind::Value
            && self
                .id
                .strip_prefix(plugin)
                .and_then(|rest| rest.strip_prefix('/'))
                == Some(item)
    }
}

/// 疊加在基本值上的效果。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Shift {
    Level(Db),
    Adjust(f64),
    Mute(bool),
    Value(Value),
}

impl Shift {
    /// 改變的是哪一種東西。
    pub(crate) fn kind(&self) -> PropKind {
        match self {
            Self::Level(_) | Self::Adjust(_) => PropKind::Volume,
            Self::Mute(_) => PropKind::Mute,
            Self::Value(_) => PropKind::Value,
        }
    }

    /// 對同一個東西接在 `before` 後面的結果。
    pub(crate) fn after(&self, before: &Self) -> Self {
        match (before, self) {
            (Self::Level(db), Self::Adjust(by)) => Self::Level(from_user(add(*db, Db(*by)), FULL)),
            (Self::Adjust(before), Self::Adjust(by)) => Self::Adjust(before + by),
            _ => self.clone(),
        }
    }
}

/// 按鈕開啟期間的一個效果。存的是對象，計算時才找推桿：程式換到別的裝置後，新的推桿一出現就有效果。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub target: Subject,
    pub shift: Shift,
    /// 不再受影響的 [`Prop::id`]，例如按鈕開啟期間使用者自己動過的
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub detached: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Subject {
    /// 一支推桿或總推桿
    Fader(Id),
    /// 同一類的所有推桿
    Kind(Key),
    /// 選項或開關
    Value(Key),
}
