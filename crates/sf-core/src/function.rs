//! 按鈕接上的功能：只有四種，加上插件的指令，可以放進彼此裡面。
//!
//! 只描述要做什麼；怎麼開始與結束在 `operate.rs`，亮不亮在 `lamp.rs`。

use serde::{Deserialize, Serialize};
use sf_protocol::Db;

use crate::pad::{Target, check_name, check_step};
use crate::{Error, Key};

/// 從按鈕的功能往裡走：依序執行的第幾步、多選一的第幾個。空的是最外層。
pub type Path = Vec<usize>;

/// 一顆按鈕的內容上限，只用來防止異常的內容。
const MAX_PARTS: usize = 500;
const MAX_DEPTH: usize = 10;
const MAX_WAIT_SECONDS: u32 = 24 * 60 * 60;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Function {
    /// 讓選到的東西變成指定的樣子
    Set {
        #[serde(default)]
        until: Until,
        #[serde(default)]
        items: Vec<Item>,
        /// 存之前把內容換成目前的狀態；存起來的不會有
        #[serde(default, skip_serializing_if = "is_false")]
        capture: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        confirm: bool,
    },
    /// 由上到下執行
    Sequence {
        #[serde(default)]
        steps: Vec<Function>,
        #[serde(default, skip_serializing_if = "is_false")]
        confirm: bool,
    },
    /// 選一個。`next` 是換到下一個，否則開啟選單
    Choose {
        #[serde(default, skip_serializing_if = "is_false")]
        next: bool,
        choices: Vec<PadChoice>,
        #[serde(default, skip_serializing_if = "is_false")]
        confirm: bool,
    },
    /// 時間到才算做完
    Wait {
        seconds: u32,
        #[serde(default, skip_serializing_if = "is_false")]
        confirm: bool,
    },
    /// 由插件執行
    Command {
        command: Key,
        #[serde(default, skip_serializing_if = "is_false")]
        confirm: bool,
    },
}

fn is_false(value: &bool) -> bool {
    !value
}

/// 調整維持到什麼時候。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Until {
    /// 直接改變目前的值
    #[default]
    Stay,
    /// 疊上一層，再按一次時拿掉
    Press,
    /// 疊上一層，放開時拿掉
    Release,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PadChoice {
    #[serde(default)]
    pub name: String,
    pub function: Function,
}

/// 調整的一項。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "ItemJson", into = "ItemJson")]
pub enum Item {
    Faders {
        target: Target,
        level: Option<Amount>,
        mute: Option<bool>,
    },
    Option {
        option: Key,
        item: String,
    },
    Switch {
        switch: Key,
        on: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Amount {
    /// 設為
    To(Db),
    /// 增減
    By(f64),
}

/// 存檔與傳送時的寫法：種類由有哪些欄位決定。
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ItemJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    faders: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<Key>,
    #[serde(skip_serializing_if = "Option::is_none")]
    db: Option<Db>,
    #[serde(skip_serializing_if = "Option::is_none")]
    by: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mute: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    option: Option<Key>,
    #[serde(skip_serializing_if = "Option::is_none")]
    item: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    switch: Option<Key>,
    #[serde(skip_serializing_if = "Option::is_none")]
    on: Option<bool>,
}

impl From<Item> for ItemJson {
    fn from(item: Item) -> Self {
        let mut json = Self::default();
        match item {
            Item::Faders {
                target,
                level,
                mute,
            } => {
                match target {
                    Target::Faders(ids) => json.faders = Some(ids),
                    Target::Kind(kind) => json.kind = Some(kind),
                }
                match level {
                    Some(Amount::To(db)) => json.db = Some(db),
                    Some(Amount::By(by)) => json.by = Some(by),
                    None => {}
                }
                json.mute = mute;
            }
            Item::Option { option, item } => {
                json.option = Some(option);
                json.item = Some(item);
            }
            Item::Switch { switch, on } => {
                json.switch = Some(switch);
                json.on = Some(on);
            }
        }
        json
    }
}

impl TryFrom<ItemJson> for Item {
    type Error = &'static str;

    fn try_from(json: ItemJson) -> Result<Self, Self::Error> {
        match json {
            ItemJson {
                faders,
                kind,
                db,
                by,
                mute,
                option: None,
                item: None,
                switch: None,
                on: None,
            } => {
                let target = match (faders, kind) {
                    (Some(ids), None) => Target::Faders(ids),
                    (None, Some(kind)) => Target::Kind(kind),
                    _ => return Err("要寫 faders、kind、option 或 switch 其中一個"),
                };
                let level = match (db, by) {
                    (Some(_), Some(_)) => return Err("db 與 by 只能寫一個"),
                    (Some(db), None) => Some(Amount::To(db)),
                    (None, by) => by.map(Amount::By),
                };
                if level.is_none() && mute.is_none() {
                    return Err("推桿要寫 db、by 或 mute");
                }
                Ok(Self::Faders {
                    target,
                    level,
                    mute,
                })
            }
            ItemJson {
                faders: None,
                kind: None,
                db: None,
                by: None,
                mute: None,
                option: Some(option),
                item: Some(item),
                switch: None,
                on: None,
            } => Ok(Self::Option { option, item }),
            ItemJson {
                faders: None,
                kind: None,
                db: None,
                by: None,
                mute: None,
                option: None,
                item: None,
                switch: Some(switch),
                on: Some(on),
            } => Ok(Self::Switch { switch, on }),
            _ => Err("一項只能調整推桿、選項或開關其中一種"),
        }
    }
}

impl Default for Function {
    fn default() -> Self {
        Self::set(Until::Stay, Vec::new())
    }
}

impl Function {
    pub fn set(until: Until, items: Vec<Item>) -> Self {
        Self::Set {
            until,
            items,
            capture: false,
            confirm: false,
        }
    }

    pub fn sequence(steps: Vec<Self>) -> Self {
        Self::Sequence {
            steps,
            confirm: false,
        }
    }

    pub fn command(command: Key) -> Self {
        Self::Command {
            command,
            confirm: false,
        }
    }

    pub fn wait(seconds: u32) -> Self {
        Self::Wait {
            seconds,
            confirm: false,
        }
    }

    /// 選項換成某個項目，並維持這樣。
    pub fn option(option: Key, item: String) -> Self {
        Self::set(Until::Stay, vec![Item::Option { option, item }])
    }

    /// 使用者設定的「要再按一次確認」。
    pub fn confirm(&self) -> bool {
        match self {
            Self::Set { confirm, .. }
            | Self::Sequence { confirm, .. }
            | Self::Choose { confirm, .. }
            | Self::Wait { confirm, .. }
            | Self::Command { confirm, .. } => *confirm,
        }
    }

    pub(crate) fn set_confirm(&mut self, on: bool) {
        match self {
            Self::Set { confirm, .. }
            | Self::Sequence { confirm, .. }
            | Self::Choose { confirm, .. }
            | Self::Wait { confirm, .. }
            | Self::Command { confirm, .. } => *confirm = on,
        }
    }

    /// 裡面的功能。
    pub fn children(&self) -> Vec<&Self> {
        match self {
            Self::Sequence { steps, .. } => steps.iter().collect(),
            Self::Choose { choices, .. } => choices.iter().map(|it| &it.function).collect(),
            _ => Vec::new(),
        }
    }

    fn child(&self, index: usize) -> Option<&Self> {
        match self {
            Self::Sequence { steps, .. } => steps.get(index),
            Self::Choose { choices, .. } => choices.get(index).map(|it| &it.function),
            _ => None,
        }
    }

    pub fn at(&self, path: &[usize]) -> Option<&Self> {
        path.iter()
            .try_fold(self, |inner, index| inner.child(*index))
    }

    /// 自己與裡面的每一個功能，以及在哪裡。
    pub fn walk(&self) -> Vec<(Path, &Self)> {
        let mut found = Vec::new();
        self.collect(&mut Vec::new(), &mut found);
        found
    }

    fn collect<'a>(&'a self, at: &mut Path, found: &mut Vec<(Path, &'a Self)>) {
        found.push((at.clone(), self));
        for (index, child) in self.children().into_iter().enumerate() {
            at.push(index);
            child.collect(at, found);
            at.pop();
        }
    }

    /// 每一項調整，以及在哪裡。
    pub fn items(&self) -> impl Iterator<Item = (Path, usize, &Item)> {
        self.walk().into_iter().flat_map(|(at, function)| {
            let items = match function {
                Self::Set { items, .. } => items.as_slice(),
                _ => &[],
            };
            let items = items.iter().enumerate();
            items.map(move |(index, item)| (at.clone(), index, item))
        })
    }

    /// 每一個調整，用來換掉它的內容。
    pub(crate) fn sets_mut(&mut self, change: &mut impl FnMut(&mut bool, &mut Vec<Item>)) {
        match self {
            Self::Set { capture, items, .. } => change(capture, items),
            Self::Sequence { steps, .. } => {
                for step in steps {
                    step.sets_mut(change);
                }
            }
            Self::Choose { choices, .. } => {
                for choice in choices {
                    choice.function.sets_mut(change);
                }
            }
            Self::Wait { .. } | Self::Command { .. } => {}
        }
    }

    /// 只檢查內容本身；對象是否存在由核心檢查。
    pub(crate) fn check(&self) -> Result<(), Error> {
        let mut parts = 0;
        self.check_inner(1, &mut parts)
    }

    fn check_inner(&self, depth: usize, parts: &mut usize) -> Result<(), Error> {
        *parts += 1;
        if let Self::Set { items, .. } = self {
            *parts += items.len();
        }
        if depth > MAX_DEPTH || *parts > MAX_PARTS {
            return Err(Error::Invalid("一顆按鈕最多 500 項、10 層"));
        }
        match self {
            Self::Set { items, .. } => {
                for item in items {
                    if let Item::Faders {
                        level: Some(Amount::By(by)),
                        ..
                    } = item
                    {
                        check_step(*by)?;
                    }
                }
            }
            Self::Choose { choices, .. } => {
                if choices.is_empty() {
                    return Err(Error::Invalid("多選一至少要有一個選項"));
                }
                for choice in choices {
                    check_name(&choice.name)?;
                }
            }
            Self::Wait { seconds, .. } => {
                if !(1..=MAX_WAIT_SECONDS).contains(seconds) {
                    return Err(Error::Invalid("等待要在 1 秒到 24 小時之間"));
                }
            }
            Self::Sequence { .. } | Self::Command { .. } => {}
        }
        for child in self.children() {
            child.check_inner(depth + 1, parts)?;
        }
        Ok(())
    }
}
