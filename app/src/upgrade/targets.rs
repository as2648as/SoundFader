//! 按鈕與場景的對象：舊的推桿代號現在是哪幾支，以及哪些改成指到程式。

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Value as Json, json};
use sf_core::{
    Change, EngagedPad, Id, Key, Owner, Path, PropKind, Shift, ShownLevel, Subject, Target,
};
use sf_protocol::Db;

use super::old;

/// 舊的一支推桿現在的其中一支。
#[derive(Clone, Debug)]
pub struct Link {
    pub id: Id,
    /// 和原本的推桿差多少，拆開後才不會變大聲
    pub shift: Db,
    /// 同一支推桿的舊紀錄，只有另一筆沒有寫的才使用
    pub is_stale: bool,
}

/// 程式主要的那一支推桿。
#[derive(Clone, Debug)]
pub struct Program {
    pub key: Key,
    /// 這個程式其他的推桿
    pub others: Vec<Id>,
}

#[derive(Default)]
pub struct Targets {
    pub links: BTreeMap<Id, Vec<Link>>,
    /// 鍵是新的代號
    pub programs: BTreeMap<Id, Program>,
    /// 舊的來源切開後成為哪幾個
    pub sources: BTreeMap<Key, Vec<Key>>,
}

/// 場景裡的一項，給按鈕的轉換使用。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item {
    pub target: Target,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub db: Option<Db>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mute: Option<bool>,
}

/// 按鈕與場景用到的推桿。
pub fn used(old: &old::Layout) -> BTreeSet<Id> {
    let pads = old.pads.values().flat_map(|pad| {
        let options = pad["options"].as_array().into_iter().flatten();
        let lists = options.map(|option| &option["actions"]);
        lists.chain([&pad["actions"]])
    });
    let actions = pads.flat_map(|actions| actions.as_array().into_iter().flatten());
    let ids = actions.flat_map(|action| action["target"]["ids"].as_array().into_iter().flatten());
    let ids = ids.filter_map(Json::as_str).map(str::to_owned);
    let scenes = old.scenes.values();
    ids.chain(scenes.flat_map(|scene| scene.values.keys().cloned()))
        .collect()
}

fn add(a: Db, b: Db) -> Db {
    // 負無限大加減任何數字仍是負無限大
    Db(a.0 + b.0)
}

impl Targets {
    /// 找不到的原樣保留，之後仍標示找不到。
    fn links(&self, id: &str) -> Vec<Link> {
        self.links.get(id).cloned().unwrap_or_else(|| {
            vec![Link {
                id: id.to_owned(),
                shift: Db(0.0),
                is_stale: false,
            }]
        })
    }

    /// 只有一支的程式之後換裝置也有效。有好幾支時只有靜音指到程式，
    /// 音量與解除靜音留在原本那一支，才不會讓另一個輸出突然變大聲。
    fn program(&self, id: &str, is_muting: bool) -> Option<&Key> {
        let program = self.programs.get(id)?;
        (is_muting || program.others.is_empty()).then_some(&program.key)
    }

    /// `pads` 的內容，只換掉對象。
    pub fn pad(&self, mut pad: Json) -> Json {
        self.actions(pad.get_mut("actions"));
        let options = pad.get_mut("options").and_then(Json::as_array_mut);
        for option in options.into_iter().flatten() {
            self.actions(option.get_mut("actions"));
        }
        pad
    }

    fn actions(&self, actions: Option<&mut Json>) {
        if let Some(actions) = actions.and_then(Json::as_array_mut) {
            *actions = std::mem::take(actions)
                .into_iter()
                .flat_map(|action| self.action(action))
                .collect();
        }
    }

    /// 同時指到程式與推桿時分成連續的兩個。
    fn action(&self, action: Json) -> Vec<Json> {
        let target = &action["target"];
        let key = target["id"].as_str().and_then(Key::parse);
        let targets: Vec<(Target, Db)> = match (target["type"].as_str(), key) {
            (Some("masters"), _) => vec![(Target::masters(), Db(0.0))],
            (Some("source" | "identity"), Some(key)) => {
                let keys = self.sources.get(&key).cloned();
                let keys = keys.unwrap_or_else(|| vec![key]).into_iter();
                keys.map(|key| (Target::Kind(key), Db(0.0))).collect()
            }
            (Some("faders"), _) => {
                let is_muting = action["type"] == "mute" && action["value"] != "off";
                let ids = target["ids"].as_array().into_iter().flatten();
                self.faders(ids.filter_map(Json::as_str), is_muting)
            }
            // 沒有對象的動作，或內容不正確的照原樣留著
            _ => return vec![action],
        };
        // 只有指定的音量和推桿原本的音量有關
        let is_volume = action["type"] == "volume";
        let mut actions: Vec<(Target, Db)> = Vec::new();
        for (target, shift) in targets {
            let shift = if is_volume { shift } else { Db(0.0) };
            match (&target, actions.last_mut()) {
                (Target::Faders(ids), Some((Target::Faders(same), other))) if *other == shift => {
                    same.extend(ids.iter().cloned());
                }
                _ => actions.push((target, shift)),
            }
        }
        actions
            .into_iter()
            .map(|(target, shift)| {
                let mut action = action.clone();
                action["target"] = json!(target);
                if shift != Db(0.0)
                    && let Ok(db) = serde_json::from_value(action["db"].take())
                {
                    action["db"] = json!(add(db, shift));
                }
                action
            })
            .collect()
    }

    /// 指到程式的在前。
    fn faders<'a>(&self, ids: impl Iterator<Item = &'a str>, is_muting: bool) -> Vec<(Target, Db)> {
        let (mut kinds, mut faders) = (Vec::new(), Vec::new());
        for link in ids.flat_map(|id| self.links(id)) {
            let (list, target) = match self.program(&link.id, is_muting) {
                Some(key) => (&mut kinds, Target::Kind(key.clone())),
                None => (&mut faders, Target::Faders(vec![link.id])),
            };
            if list.iter().all(|(other, _)| *other != target) {
                list.push((target, link.shift));
            }
        }
        kinds.append(&mut faders);
        kinds
    }

    /// 每支推桿在場景裡的值。好幾支合併成一支時採用比較小聲的。
    fn values(&self, scene: &old::Scene) -> BTreeMap<Id, ShownLevel> {
        let mut values: BTreeMap<Id, ShownLevel> = BTreeMap::new();
        for is_stale in [false, true] {
            for (id, value) in &scene.values {
                let links = self.links(id).into_iter();
                for link in links.filter(|link| link.is_stale == is_stale) {
                    let db = value.db.map(|db| add(db, link.shift));
                    let own = values.entry(link.id).or_default();
                    if is_stale {
                        own.db = own.db.or(db);
                        own.mute = own.mute.or(value.mute);
                    } else {
                        own.db = match (own.db, db) {
                            (Some(own), Some(db)) => Some(Db(own.0.min(db.0))),
                            (own, db) => own.or(db),
                        };
                        own.mute = own.mute.max(value.mute);
                    }
                }
            }
        }
        values
    }

    /// 依套用的順序：先指到程式的，再指定某一支的，各支自己的音量才不會被蓋掉。
    pub fn scene(&self, scene: &old::Scene) -> Vec<Item> {
        let (mut kinds, mut faders) = (Vec::new(), Vec::new());
        for (id, ShownLevel { db, mute }) in self.values(scene) {
            let own = |db, mute| Item {
                target: Target::Faders(vec![id.clone()]),
                db,
                mute,
            };
            let kind = |key: &Key, db, mute| Item {
                target: Target::Kind(key.clone()),
                db,
                mute,
            };
            if let Some(key) = self.program(&id, false) {
                kinds.push(kind(key, db, mute));
            } else if let Some(key) = self.program(&id, mute == Some(true)) {
                kinds.push(kind(key, None, mute));
                faders.push(own(db, None));
            } else {
                faders.push(own(db, mute));
            }
        }
        kinds.append(&mut faders);
        kinds.retain(|item| item.db.is_some() || item.mute.is_some());
        kinds
    }

    /// 開啟中的切換按鈕。效果改成跟著對象，但不會影響原本沒有受影響的推桿。
    pub fn engaged(&self, engaged: old::Engaged) -> EngagedPad {
        let mut changes: Vec<Change> = Vec::new();
        for old in engaged.changes {
            let old::Change {
                prop,
                shift,
                detached,
            } = old;
            if prop.kind == PropKind::Value {
                changes.extend(Key::parse(&prop.id).map(|key| Change {
                    target: Subject::Value(key),
                    shift,
                    detached: detached.then_some(prop.id).into_iter().collect(),
                }));
                continue;
            }
            for link in self.links(&prop.id) {
                let is_muting = shift == Shift::Mute(true);
                let (target, others) = match self.program(&link.id, is_muting) {
                    Some(key) => (
                        Subject::Kind(key.clone()),
                        self.programs[&link.id].others.as_slice(),
                    ),
                    None => (Subject::Fader(link.id.clone()), [].as_slice()),
                };
                let shift = match shift {
                    Shift::Level(db) => Shift::Level(add(db, link.shift)),
                    ref shift => shift.clone(),
                };
                let own = detached.then(|| link.id.clone());
                let change = Change {
                    target,
                    shift,
                    detached: own.into_iter().chain(others.iter().cloned()).collect(),
                };
                if !changes.contains(&change) {
                    changes.push(change);
                }
            }
        }
        // 對象相同的只留一個，原本就受影響的推桿不能因此脫離
        let mut merged: Vec<Change> = Vec::new();
        for change in changes {
            let is_same =
                |other: &&mut Change| other.target == change.target && other.shift == change.shift;
            match merged.iter_mut().find(is_same) {
                Some(other) => other.detached.retain(|id| change.detached.contains(id)),
                None => merged.push(change),
            }
        }
        EngagedPad {
            owner: Owner::Pad(engaged.pad),
            at: Path::new(),
            changes: merged,
        }
    }
}
