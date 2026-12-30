//! 舊版的按鈕與場景轉成接上功能的按鈕。只在讀到舊的版面時用到。
//!
//! 對象已經由存檔轉換換成新的寫法，這裡只轉換按法與動作。

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value as Json;
use sf_protocol::Db;

use crate::Key;
use crate::function::{Amount, Function, Item, PadChoice, Until};
use crate::layout::Id;
use crate::pad::{Pad, PadStyle, Target};

/// 轉換的結果。
#[derive(Debug, Default, PartialEq)]
pub struct Converted {
    pub pads: BTreeMap<Id, Pad>,
    /// 沒有按鈕使用的場景，存進 [`crate::Layout::unplaced`]，開啟時放到按鈕區
    pub unplaced: Vec<PadChoice>,
}

#[derive(Deserialize)]
struct OldPad {
    x: u8,
    y: u8,
    w: u8,
    h: u8,
    #[serde(default)]
    text: String,
    #[serde(default)]
    style: PadStyle,
    mode: Mode,
    #[serde(default)]
    confirm: bool,
    #[serde(default)]
    actions: Vec<Action>,
    #[serde(default)]
    pick: Pick,
    #[serde(default)]
    options: Vec<OldChoice>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Mode {
    Tap,
    Toggle,
    Hold,
    Multi,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Pick {
    #[default]
    Menu,
    Next,
}

#[derive(Deserialize)]
struct OldChoice {
    name: String,
    #[serde(default)]
    actions: Vec<Action>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Action {
    Mute { target: Target, value: Switching },
    Volume { target: Target, db: Db },
    Adjust { target: Target, by: f64 },
    Scene { scene: Id },
    Option { option: Key, item: String },
    Switch { switch: Key, value: Switching },
    Command { command: Key },
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Switching {
    On,
    Off,
    Toggle,
}

#[derive(Deserialize)]
struct OldScene {
    id: Id,
    name: String,
    #[serde(default)]
    values: Vec<OldValue>,
    #[serde(default)]
    options: BTreeMap<Key, String>,
}

#[derive(Deserialize)]
struct OldValue {
    target: Target,
    db: Option<Db>,
    mute: Option<bool>,
}

impl OldScene {
    fn items(&self) -> Vec<Item> {
        let values = self.values.iter();
        let values = values.filter(|value| value.db.is_some() || value.mute.is_some());
        let values = values.map(|value| Item::Faders {
            target: value.target.clone(),
            level: value.db.map(Amount::To),
            mute: value.mute,
        });
        let options = self.options.iter().map(|(option, item)| Item::Option {
            option: option.clone(),
            item: item.clone(),
        });
        values.chain(options).collect()
    }
}

/// `scenes` 依原本的順序。
pub fn convert_pads(pads: Json, scenes: Vec<Json>) -> serde_json::Result<Converted> {
    let pads: BTreeMap<Id, OldPad> = serde_json::from_value(pads)?;
    let scenes = scenes.into_iter().map(serde_json::from_value);
    let scenes: Vec<OldScene> = scenes.collect::<Result<_, _>>()?;
    let lists = pads.values().flat_map(|pad| {
        let options = pad.options.iter().map(|option| &option.actions);
        std::iter::once(&pad.actions).chain(options)
    });
    let used: Vec<&Id> = lists
        .flatten()
        .filter_map(|action| match action {
            Action::Scene { scene } => Some(scene),
            _ => None,
        })
        .collect();
    let unplaced = scenes.iter().filter(|scene| !used.contains(&&scene.id));
    let unplaced = unplaced.map(|scene| PadChoice {
        name: scene.name.clone(),
        function: Function::set(Until::Stay, scene.items()),
    });
    let unplaced = unplaced.collect();
    let pads = pads.into_iter().map(|(id, pad)| (id, pad.convert(&scenes)));
    Ok(Converted {
        pads: pads.collect(),
        unplaced,
    })
}

impl OldPad {
    fn convert(self, scenes: &[OldScene]) -> Pad {
        let mut function = match self.mode {
            Mode::Tap => function_of(&self.actions, Until::Stay, scenes),
            Mode::Toggle => function_of(&self.actions, Until::Press, scenes),
            Mode::Hold => function_of(&self.actions, Until::Release, scenes),
            Mode::Multi => {
                let choices = self.options.into_iter().map(|option| PadChoice {
                    name: option.name,
                    function: function_of(&option.actions, Until::Stay, scenes),
                });
                Function::Choose {
                    next: matches!(self.pick, Pick::Next),
                    choices: choices.collect(),
                    confirm: false,
                }
            }
        };
        function.set_confirm(self.confirm);
        Pad {
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.h,
            text: self.text,
            style: self.style,
            function,
        }
    }
}

/// 指令與切換各自成為一個功能，前後的調整各合成一個，順序不變。
fn function_of(actions: &[Action], until: Until, scenes: &[OldScene]) -> Function {
    let mut parts = Vec::new();
    let mut items = Vec::new();
    for action in actions {
        let own = match action {
            Action::Command { command } => Function::command(command.clone()),
            Action::Mute {
                target,
                value: Switching::Toggle,
            } => Function::set(Until::Press, vec![mute(target.clone(), true)]),
            Action::Switch {
                switch,
                value: Switching::Toggle,
            } => {
                let switch = switch.clone();
                Function::set(Until::Press, vec![Item::Switch { switch, on: true }])
            }
            _ => {
                for item in items_of(action, scenes) {
                    push(&mut items, item);
                }
                continue;
            }
        };
        if !items.is_empty() {
            parts.push(Function::set(until, std::mem::take(&mut items)));
        }
        parts.push(own);
    }
    if !items.is_empty() || parts.is_empty() {
        parts.push(Function::set(until, items));
    }
    if parts.len() == 1 {
        parts.remove(0)
    } else {
        Function::sequence(parts)
    }
}

fn mute(target: Target, on: bool) -> Item {
    Item::Faders {
        target,
        level: None,
        mute: Some(on),
    }
}

fn items_of(action: &Action, scenes: &[OldScene]) -> Vec<Item> {
    let level = |target: &Target, amount: Amount| Item::Faders {
        target: target.clone(),
        level: Some(amount),
        mute: None,
    };
    vec![match action {
        Action::Mute { target, value } => mute(target.clone(), !matches!(value, Switching::Off)),
        Action::Volume { target, db } => level(target, Amount::To(*db)),
        Action::Adjust { target, by } => level(target, Amount::By(*by)),
        Action::Scene { scene } => {
            return match scenes.iter().find(|other| other.id == *scene) {
                Some(scene) => scene.items(),
                // 沒有對象的調整沒有作用，並標示找不到
                None => vec![mute(Target::Faders(Vec::new()), true)],
            };
        }
        Action::Option { option, item } => Item::Option {
            option: option.clone(),
            item: item.clone(),
        },
        Action::Switch { switch, value } => Item::Switch {
            switch: switch.clone(),
            on: !matches!(value, Switching::Off),
        },
        // 自成一個功能，不在調整裡
        Action::Command { .. } => return Vec::new(),
    }]
}

/// 連續而且對象相同的音量與靜音合成一項。
fn push(items: &mut Vec<Item>, item: Item) {
    if let (
        Some(Item::Faders {
            target: last,
            level: last_level,
            mute: last_mute,
        }),
        Item::Faders {
            target,
            level,
            mute,
        },
    ) = (items.last_mut(), &item)
        && last == target
        && !(last_level.is_some() && level.is_some())
        && !(last_mute.is_some() && mute.is_some())
    {
        *last_level = last_level.or(*level);
        *last_mute = last_mute.or(*mute);
        return;
    }
    items.push(item);
}
