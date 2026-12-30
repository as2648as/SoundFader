//! 控制操作：推桿、靜音、獨奏、按鈕、場景、選項與指令。

use sf_protocol::{Availability, Choice, Db, Scope, Value};

use crate::core::{Arm, Core, Effect, Engaged, Event, Kept};
use crate::level::{add, from_user};
use crate::pad::{Action, Mode, Pad, Pick, Prop, PropKind, Shift, check_step};
use crate::plugin::Cause;
use crate::receipt::Obstacle;
use crate::{Change, Error, Key};

/// 再按一次確認的時限。
const CONFIRM_MS: u64 = 3_000;

/// 誰在操作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct By {
    /// 連線的編號
    pub actor: u64,
    /// 是否為本機的 SoundFader 視窗
    pub local: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    Done,
    /// 還沒執行，等待在時限內再按一次
    Confirm,
}

/// 一個動作對一個對象的效果。
#[derive(Clone, Debug)]
pub(crate) struct Hit {
    pub prop: Prop,
    pub shift: Shift,
}

impl Core {
    /// 回傳實際採用的音量。
    pub fn set_volume(&mut self, by: By, id: &str, db: Db) -> Result<Db, Error> {
        self.find_strip(id)?;
        let range = self
            .range(id)
            .ok_or(Error::Unsupported("這支推桿沒有音量"))?;
        if db.0.is_nan() {
            return Err(Error::Invalid("音量要是數字"));
        }
        let prop = Prop::volume(id);
        self.operable(&prop, by)?;
        let db = from_user(db, range);
        self.adjust(&prop, &Shift::Level(db));
        Ok(db)
    }

    pub fn set_mute(&mut self, by: By, id: &str, on: bool) -> Result<(), Error> {
        self.find_strip(id)?;
        if !self.can_mute(id) {
            return Err(Error::Unsupported("這支推桿沒有靜音"));
        }
        let hit = Hit {
            prop: Prop::mute(id),
            shift: Shift::Mute(on),
        };
        self.operable(&hit.prop, by)?;
        self.guard(by, std::slice::from_ref(&hit))?;
        self.adjust(&hit.prop, &hit.shift);
        Ok(())
    }

    /// 直接調整一支推桿；失敗時說明的是它，總推桿連帶改變的推桿不另外說明。
    fn adjust(&mut self, prop: &Prop, shift: &Shift) {
        self.apply(prop, shift);
        self.refresh_for(Cause::Strip(prop.id.clone()));
    }

    /// 馬上重算，之後失敗時才知道是這個操作造成的。
    pub(crate) fn refresh_for(&mut self, cause: Cause) {
        self.cause = Some(cause);
        self.refresh();
        self.cause = None;
    }

    pub fn set_solo(&mut self, id: &str, on: bool) -> Result<(), Error> {
        self.find_strip(id)?;
        if !self.layout.faders.contains_key(id) {
            return Err(Error::Unsupported("總推桿沒有獨奏"));
        }
        if !on {
            self.solo.remove(id);
        } else if self.ready(id) {
            self.solo.insert(id.to_owned());
        } else {
            return Err(Error::Offline(id.to_owned()));
        }
        Ok(())
    }

    pub fn clear_solos(&mut self) {
        self.solo.clear();
    }

    /// 開始或結束拖曳。拖曳期間忽略讀回值，也不接受其他人的調整。
    pub fn hold_fader(&mut self, by: By, id: &str, held: bool, now: u64) -> Result<(), Error> {
        self.find_strip(id)?;
        let holder = self.held.get(id).copied();
        if holder.is_some_and(|holder| holder != by.actor) {
            return if held {
                Err(Error::Held(id.to_owned()))
            } else {
                Ok(())
            };
        }
        if held {
            self.operable(&Prop::volume(id), by)?;
            self.held.insert(id.to_owned(), by.actor);
        } else if self.held.remove(id).is_some() {
            self.settle_held(id, now);
        }
        Ok(())
    }

    pub fn press_pad(&mut self, by: By, id: &str, now: u64) -> Result<Pressed, Error> {
        let pad = self.find_pad(id)?;
        if pad.mode == Mode::Multi {
            if pad.pick == Pick::Menu {
                return Err(Error::Invalid("這顆按鈕要指定選項"));
            }
            let current = self
                .current_option(id, &pad)
                .or_else(|| self.chosen.get(id).copied());
            let next = current.map_or(0, |current| (current + 1) % pad.options.len());
            return self.choose_option(by, id, next, now);
        }
        self.pressable(by, id, &pad)?;
        if (pad.confirm || self.risky_pad(&pad)) && !self.confirm(by, id, now) {
            return Ok(Pressed::Confirm);
        }
        match pad.mode {
            Mode::Toggle => self.toggle_pad(by, id, &pad)?,
            Mode::Hold => {
                let pressed = self.engaged.iter_mut().find(|engaged| engaged.pad == id);
                if let Some(engaged) = pressed {
                    if !engaged.holders.contains(&by.actor) {
                        engaged.holders.push(by.actor);
                    }
                } else {
                    self.engage(by, id, &pad, true)?;
                }
            }
            Mode::Tap | Mode::Multi => self.run_actions(by, id, &pad.actions)?,
        }
        Ok(Pressed::Done)
    }

    /// 放開「按住」的按鈕；沒有按住時不做任何事。
    pub fn release_pad(&mut self, by: By, id: &str) -> Result<(), Error> {
        self.find_pad(id)?;
        self.let_go(by.actor, Some(id));
        Ok(())
    }

    pub fn choose_option(
        &mut self,
        by: By,
        id: &str,
        index: usize,
        now: u64,
    ) -> Result<Pressed, Error> {
        let pad = self.find_pad(id)?;
        let Some(option) = pad.options.get(index).filter(|_| pad.mode == Mode::Multi) else {
            return Err(Error::Invalid("沒有這個選項"));
        };
        self.pressable(by, id, &pad)?;
        let risky = option.actions.iter().any(
            |action| matches!(action, Action::Option { option, .. } if self.risky_option(option)),
        );
        if risky && !self.confirm(by, &format!("{id}#{index}"), now) {
            return Ok(Pressed::Confirm);
        }
        self.run_actions(by, id, &option.actions)?;
        self.chosen.insert(id.to_owned(), index);
        Ok(Pressed::Done)
    }

    pub fn apply_scene(&mut self, by: By, id: &str) -> Result<(), Error> {
        if !self.layout.scenes.contains_key(id) {
            return Err(Error::NotFound(id.to_owned()));
        }
        let hits = self.hits(&[Action::Scene {
            scene: id.to_owned(),
        }]);
        self.guard(by, &hits)?;
        self.apply_all(by, hits);
        Ok(())
    }

    pub fn set_option(
        &mut self,
        by: By,
        key: &Key,
        item: &str,
        now: u64,
    ) -> Result<Pressed, Error> {
        let option = self
            .catalog(&key.plugin)
            .and_then(|catalog| catalog.options.iter().find(|option| option.id == key.id))
            .ok_or_else(|| Error::NotFound(key.to_string()))?;
        if !option.items.iter().any(|entry| entry.id == item) {
            return Err(Error::NotFound(item.to_owned()));
        }
        let risky = option.risky;
        if risky && !by.local {
            return Err(Error::LocalOnly);
        }
        let prop = Prop::value(key);
        self.operable(&prop, by)?;
        if risky && !self.confirm(by, &format!("{key}#{item}"), now) {
            return Ok(Pressed::Confirm);
        }
        self.apply(&prop, &Shift::Value(Value::Choice(item.to_owned())));
        Ok(Pressed::Done)
    }

    pub fn set_switch(&mut self, by: By, key: &Key, on: bool) -> Result<(), Error> {
        self.catalog(&key.plugin)
            .and_then(|catalog| catalog.switches.iter().find(|switch| switch.id == key.id))
            .ok_or_else(|| Error::NotFound(key.to_string()))?;
        let prop = Prop::value(key);
        self.operable(&prop, by)?;
        self.apply(&prop, &Shift::Value(Value::Switch(on)));
        Ok(())
    }

    pub fn run_command(&mut self, by: By, key: &Key, now: u64) -> Result<Pressed, Error> {
        self.catalog(&key.plugin)
            .and_then(|catalog| catalog.commands.iter().find(|command| command.id == key.id))
            .ok_or_else(|| Error::NotFound(key.to_string()))?;
        let risky = self.risky_command(key);
        if risky && !by.local {
            return Err(Error::LocalOnly);
        }
        if self
            .plugins
            .get(&key.plugin)
            .is_none_or(|plugin| !plugin.connected())
        {
            return Err(Error::Offline(key.to_string()));
        }
        if risky && !self.confirm(by, &key.to_string(), now) {
            return Ok(Pressed::Confirm);
        }
        self.push_command(key, None);
        Ok(Pressed::Done)
    }

    /// 執行一個動作，格式和按鈕相同。
    ///
    /// 選項、開關、指令與場景走各自的操作，權限與再按一次確認才會相同。
    pub fn run_action(&mut self, by: By, action: &Action, now: u64) -> Result<Pressed, Error> {
        match action {
            Action::Scene { scene } => self.apply_scene(by, scene)?,
            Action::Option { option, item } => return self.set_option(by, option, item, now),
            Action::Switch { switch, value } => {
                let is_on = self.tuning(switch).value == Some(Value::Switch(true));
                self.set_switch(by, switch, value.resolve(is_on))?;
            }
            Action::Command { command } => return self.run_command(by, command, now),
            Action::Mute { .. } | Action::Volume { .. } | Action::Adjust { .. } => {
                if let Action::Adjust { by, .. } = action {
                    check_step(*by)?;
                }
                let hits = self.hits(std::slice::from_ref(action));
                let first = hits
                    .first()
                    .ok_or_else(|| Error::NotFound("找不到對象".to_owned()))?;
                self.guard(by, &hits)?;
                // 有一支可以操作就執行，其他的略過
                let is_operable = |hit: &Hit| self.operable(&hit.prop, by).is_ok();
                if !hits.iter().any(is_operable) {
                    self.operable(&first.prop, by)?;
                }
                for Hit { prop, shift } in hits {
                    if self.operable(&prop, by).is_ok() {
                        self.adjust(&prop, &shift);
                    }
                }
            }
        }
        Ok(Pressed::Done)
    }

    /// 連線結束：放開它按住的按鈕與拖曳中的推桿。
    pub fn release_actor(&mut self, actor: u64, now: u64) {
        self.let_go(actor, None);
        self.arms.retain(|arm| arm.actor != actor);
        let held: Vec<_> = self
            .held
            .iter()
            .filter(|(_, holder)| **holder == actor)
            .map(|(id, _)| id.clone())
            .collect();
        for id in held {
            self.held.remove(&id);
            self.settle_held(&id, now);
        }
    }

    /// 結束程式或停用插件前：解除獨奏與「按住」，恢復原本的靜音。沒指定插件就是全部。
    pub fn release_temporary(&mut self, plugin: Option<&str>) {
        let ours = |owner: Option<&str>| plugin.is_none() || owner == plugin;
        let mut solo = std::mem::take(&mut self.solo);
        solo.retain(|id| !ours(self.plugin_of(id)));
        self.solo = solo;
        let mut engaged = std::mem::take(&mut self.engaged);
        for entry in engaged.iter_mut().filter(|entry| entry.temporary) {
            entry.changes.retain(|change| {
                let key = Key::parse(&change.prop.id);
                !ours(match change.prop.kind {
                    PropKind::Value => key.as_ref().map(|key| key.plugin.as_str()),
                    _ => self.plugin_of(&change.prop.id),
                })
            });
        }
        engaged.retain(|entry| !entry.changes.is_empty());
        self.engaged = engaged;
    }

    fn find_strip(&self, id: &str) -> Result<(), Error> {
        let known = self.layout.faders.contains_key(id)
            || self
                .layout
                .groups
                .get(id)
                .is_some_and(|group| group.last.master.is_some());
        if known {
            Ok(())
        } else {
            Err(Error::NotFound(id.to_owned()))
        }
    }

    fn find_pad(&self, id: &str) -> Result<Pad, Error> {
        self.layout
            .pads
            .get(id)
            .cloned()
            .ok_or_else(|| Error::NotFound(id.to_owned()))
    }

    fn operable(&self, prop: &Prop, by: By) -> Result<(), Error> {
        if !self.ready_prop(prop) {
            return Err(Error::Offline(prop.id.clone()));
        }
        if self.held_by_other(prop, by) {
            return Err(Error::Held(prop.id.clone()));
        }
        Ok(())
    }

    pub(crate) fn held_by_other(&self, prop: &Prop, by: By) -> bool {
        prop.kind == PropKind::Volume
            && self
                .held
                .get(&prop.id)
                .is_some_and(|holder| *holder != by.actor)
    }

    fn pressable(&self, by: By, id: &str, pad: &Pad) -> Result<(), Error> {
        if self.risky_pad(pad) && !by.local {
            return Err(Error::LocalOnly);
        }
        if self.pad(id).is_some_and(|state| state.enabled) {
            Ok(())
        } else {
            Err(Error::Offline(id.to_owned()))
        }
    }

    /// 外部連線新建立的路由可能讓麥克風接到喇叭而嘯叫，只能在本機視窗解除靜音。
    fn guard(&self, by: By, hits: &[Hit]) -> Result<(), Error> {
        let guarded = |hit: &Hit| {
            hit.shift == Shift::Mute(false)
                && self
                    .layout
                    .faders
                    .get(&hit.prop.id)
                    .is_some_and(|fader| fader.guarded)
        };
        if !by.local && hits.iter().any(guarded) {
            Err(Error::LocalOnly)
        } else {
            Ok(())
        }
    }

    /// 同一個人在時限內第二次要求同一件事才算確認；別人的第一次不能代替。
    fn confirm(&mut self, by: By, what: &str, now: u64) -> bool {
        self.arms.retain(|arm| arm.until > now);
        let armed = self
            .arms
            .iter()
            .any(|arm| arm.actor == by.actor && arm.what == what);
        self.arms.retain(|arm| arm.actor != by.actor);
        if !armed {
            self.arms.push(Arm {
                actor: by.actor,
                what: what.to_owned(),
                until: now + CONFIRM_MS,
            });
        }
        armed
    }

    /// 依序執行，並合併對同一個對象的效果。指令另外處理。
    pub(crate) fn hits(&self, actions: &[Action]) -> Vec<Hit> {
        let mut hits: Vec<Hit> = Vec::new();
        for action in actions {
            match action {
                Action::Mute { target, value } => {
                    for id in self.target_strips(target) {
                        if self.can_mute(&id) {
                            let prop = Prop::mute(id);
                            let planned = hits.iter().find(|hit| hit.prop == prop);
                            let now = match planned.map(|hit| &hit.shift) {
                                Some(Shift::Mute(on)) => *on,
                                _ => self.mute(&prop.id, true).unwrap_or(false),
                            };
                            put(&mut hits, prop, Shift::Mute(value.resolve(now)));
                        }
                    }
                }
                Action::Volume { target, db } => {
                    for id in self.target_strips(target) {
                        if let Some(range) = self.range(&id) {
                            put(
                                &mut hits,
                                Prop::volume(id),
                                Shift::Level(from_user(*db, range)),
                            );
                        }
                    }
                }
                Action::Adjust { target, by } => {
                    for id in self.target_strips(target) {
                        let Some(range) = self.range(&id) else {
                            continue;
                        };
                        let prop = Prop::volume(id);
                        let planned = hits.iter().find(|hit| hit.prop == prop);
                        let shift = match planned.map(|hit| &hit.shift) {
                            Some(Shift::Level(db)) => {
                                Shift::Level(from_user(add(*db, Db(*by)), range))
                            }
                            Some(Shift::Adjust(before)) => Shift::Adjust(before + by),
                            _ => Shift::Adjust(*by),
                        };
                        put(&mut hits, prop, shift);
                    }
                }
                Action::Scene { scene } => {
                    let Some(scene) = self.layout.scenes.get(scene) else {
                        continue;
                    };
                    for (id, value) in &scene.values {
                        if let Some(db) = value.db
                            && self.range(id).is_some()
                        {
                            put(&mut hits, Prop::volume(id), Shift::Level(db));
                        }
                        if let Some(on) = value.mute
                            && self.can_mute(id)
                        {
                            put(&mut hits, Prop::mute(id), Shift::Mute(on));
                        }
                    }
                    for (option, item) in &scene.options {
                        // 項目可能已經不在，例如存檔後移除的裝置
                        if self.offers(option, item) && !self.risky_option(option) {
                            let value = Value::Choice(item.clone());
                            put(&mut hits, Prop::value(option), Shift::Value(value));
                        }
                    }
                }
                Action::Option { option, item } => {
                    let value = Value::Choice(item.clone());
                    put(&mut hits, Prop::value(option), Shift::Value(value));
                }
                Action::Switch { switch, value } => {
                    let prop = Prop::value(switch);
                    let planned = hits.iter().find(|hit| hit.prop == prop);
                    let now = match planned.map(|hit| &hit.shift) {
                        Some(Shift::Value(value)) => *value == Value::Switch(true),
                        _ => self.tuning(switch).value == Some(Value::Switch(true)),
                    };
                    let value = Value::Switch(value.resolve(now));
                    put(&mut hits, prop, Shift::Value(value));
                }
                Action::Command { .. } => {}
            }
        }
        hits
    }

    fn offers(&self, option: &Key, item: &str) -> bool {
        self.catalog(&option.plugin).is_some_and(|catalog| {
            catalog
                .options
                .iter()
                .any(|entry| entry.id == option.id && entry.items.iter().any(|it| it.id == item))
        })
    }

    /// 套用所有能操作的項目，其他人正在拖曳的除外。
    fn apply_all(&mut self, by: By, mut hits: Vec<Hit>) {
        hits.retain(|hit| {
            let is_free = !self.held_by_other(&hit.prop, by);
            if !is_free {
                self.skip(&hit.prop, Obstacle::Held);
            }
            is_free
        });
        let kept = self.levels_to_keep(&hits);
        for hit in hits {
            if self.ready_prop(&hit.prop) {
                self.apply(&hit.prop, &hit.shift);
            } else if !self.is_gone(&hit.prop) {
                self.skip(&hit.prop, Obstacle::Offline);
            }
        }
        self.kept.extend(kept);
    }

    /// 程式或裝置本來就不在。軟體離線時不算，因為還不知道在不在。
    fn is_gone(&self, prop: &Prop) -> bool {
        let plugin = self.plugin_of(&prop.id).and_then(|id| self.plugins.get(id));
        plugin.is_some_and(|plugin| plugin.listed)
            && self.availability(&prop.id) == Availability::Absent
    }

    /// 選項會移動推桿時，記住一起指定的音量與靜音。
    fn levels_to_keep(&self, hits: &[Hit]) -> Vec<Kept> {
        let changing: Vec<(Key, &Choice)> = hits
            .iter()
            .filter(|hit| !self.matches(&hit.prop, &hit.shift))
            .filter_map(|hit| self.moving_option(&hit.prop))
            .collect();
        hits.iter()
            .filter(|hit| matches!(hit.shift, Shift::Level(_) | Shift::Mute(_)))
            .filter(|hit| self.ready_prop(&hit.prop))
            .filter_map(|hit| {
                let fader = self.layout.faders.get(&hit.prop.id)?;
                let reaches = |(key, option): &&(Key, &Choice)| {
                    key.plugin == fader.plugin
                        && match &option.scope {
                            Scope::Plugin => true,
                            Scope::Group { id } => {
                                self.group_id(&key.plugin, id).as_ref() == Some(&fader.group)
                            }
                            Scope::Fader { .. } => self
                                .scope_strips(&key.plugin, &option.scope)
                                .contains(&hit.prop.id),
                        }
                };
                // 推桿自己的選項優先，例如指定了輸出裝置的程式不跟著預設裝置移動
                let is_own =
                    |(_, option): &&(Key, &Choice)| matches!(option.scope, Scope::Fader { .. });
                let (option, _) = changing.iter().filter(reaches).max_by_key(is_own)?;
                Some(Kept {
                    prop: hit.prop.clone(),
                    shift: hit.shift.clone(),
                    option: option.clone(),
                    moved: false,
                })
            })
            .collect()
    }

    /// 改變後推桿會換到另一組的選項。
    fn moving_option(&self, prop: &Prop) -> Option<(Key, &Choice)> {
        let key = Key::parse(&prop.id).filter(|_| prop.kind == PropKind::Value)?;
        let mut options = self.catalog(&key.plugin)?.options.iter();
        let option = options.find(|option| option.id == key.id && option.moves)?;
        Some((key, option))
    }

    /// 又指定過同一個音量，或又改了會移動它的選項，先前記住的就不算。
    pub(crate) fn forget_kept(&mut self, prop: &Prop) {
        if self.kept.is_empty() {
            return;
        }
        let moving = self.moving_option(prop);
        let moving =
            moving.map(|(key, option)| (self.scope_strips(&key.plugin, &option.scope), key));
        self.kept.retain(|kept| {
            kept.prop != *prop
                && moving.as_ref().is_none_or(|(strips, key)| {
                    kept.option != *key && !strips.contains(&kept.prop.id)
                })
        });
    }

    /// 使用者直接設定的值：成為新的基本值，並脫離所有按鈕。
    pub(crate) fn apply(&mut self, prop: &Prop, shift: &Shift) {
        self.forget_kept(prop);
        self.note_change(prop);
        match shift {
            Shift::Level(_) | Shift::Adjust(_) => {
                let Some(range) = self.range(&prop.id) else {
                    return;
                };
                let db = match shift {
                    Shift::Adjust(by) => match self.shown_volume(&prop.id) {
                        Some(db) => from_user(add(db, Db(*by)), range),
                        None => return,
                    },
                    Shift::Level(db) => *db,
                    _ => return,
                };
                if let Some(level) = self.level_mut(&prop.id) {
                    level.db = Some(db);
                }
            }
            Shift::Mute(on) => {
                if let Some(level) = self.level_mut(&prop.id) {
                    level.mute = Some(*on);
                    if !on {
                        level.muted.clear();
                    }
                }
                if !on && let Some(fader) = self.layout.faders.get_mut(&prop.id) {
                    fader.guarded = false;
                }
            }
            Shift::Value(value) => {
                let item = Key::parse(&prop.id)
                    .and_then(|key| self.plugins.get_mut(&key.plugin)?.items.get_mut(&key.id));
                if let Some(item) = item {
                    item.base = Some(value.clone());
                }
            }
        }
        self.detach(prop);
        let plugins = &self.plugins;
        self.restore.retain(|key, _| {
            plugins
                .get(&key.plugin)
                .and_then(|plugin| plugin.items.get(&key.id))
                .is_none_or(|item| !item.belongs(prop, &key.plugin, &key.id))
        });
        self.touched.push(prop.clone());
    }

    /// 由上到下執行；指令前的設定先排入，順序才不會顛倒。
    fn run_actions(&mut self, by: By, id: &str, actions: &[Action]) -> Result<(), Error> {
        self.guard(by, &self.hits(actions))?;
        self.cause = Some(Cause::Pad(id.to_owned()));
        let is_command = |action: &Action| matches!(action, Action::Command { .. });
        for part in actions.split_inclusive(is_command) {
            self.apply_all(by, self.hits(part));
            match part.last() {
                Some(Action::Command { command }) => self.push_command(command, Some(id)),
                _ => self.refresh(),
            }
        }
        self.cause = None;
        Ok(())
    }

    fn push_command(&mut self, key: &Key, pad: Option<&str>) {
        // 先前的操作要排在指令前面
        self.refresh();
        if let Some(plugin) = self.plugins.get_mut(&key.plugin)
            && plugin.connected()
            && plugin
                .catalog
                .commands
                .iter()
                .any(|command| command.id == key.id)
        {
            plugin.enqueue_command(key.id.clone(), pad.map(str::to_owned));
        }
    }

    fn toggle_pad(&mut self, by: By, id: &str, pad: &Pad) -> Result<(), Error> {
        use crate::compute::Lamp;
        let lamp = self.lamp(id, pad);
        let engaged = self.engaged.iter().any(|engaged| engaged.pad == id);
        let hits = self.hits(&pad.actions);
        // 因為其他按鈕才符合時照常疊加，兩顆都關閉才會恢復
        let by_others = self
            .engaged
            .iter()
            .flat_map(|engaged| &engaged.changes)
            .any(|change| !change.detached && hits.iter().any(|hit| hit.prop == change.prop));
        if engaged && lamp != Lamp::Off {
            self.disengage(id);
        } else if !engaged && lamp == Lamp::On && !by_others {
            self.reverse_unrecorded(by, id, hits)?;
        } else {
            self.engage(by, id, pad, false)?;
        }
        Ok(())
    }

    /// 按下沒有開啟過、卻因為狀態相同而亮著的「切換」按鈕：反轉靜音，其他的維持不變並說明原因。
    ///
    /// 不是由它開啟的，所以沒有原本的音量與選項可以恢復。
    fn reverse_unrecorded(&mut self, by: By, id: &str, hits: Vec<Hit>) -> Result<(), Error> {
        let mut reversed = Vec::new();
        let mut kept = Vec::new();
        for Hit { prop, shift } in hits.into_iter().filter(|hit| self.ready_prop(&hit.prop)) {
            match shift {
                Shift::Mute(on) => reversed.push(Hit {
                    prop,
                    shift: Shift::Mute(!on),
                }),
                _ => kept.push(prop),
            }
        }
        self.guard(by, &reversed)?;
        for hit in reversed {
            self.apply(&hit.prop, &hit.shift);
        }
        self.refresh_for(Cause::Pad(id.to_owned()));
        if !kept.is_empty() {
            self.effects.push(Effect::Event(Event::PadKept {
                pad: id.to_owned(),
                kept,
            }));
        }
        Ok(())
    }

    fn engage(&mut self, by: By, id: &str, pad: &Pad, temporary: bool) -> Result<(), Error> {
        let mut hits = self.hits(&pad.actions);
        self.guard(by, &hits)?;
        hits.retain(|hit| self.ready_prop(&hit.prop) && !self.held_by_other(&hit.prop, by));
        self.engaged.retain(|engaged| engaged.pad != id);
        if hits.is_empty() {
            return Ok(());
        }
        self.touched.extend(hits.iter().map(|hit| hit.prop.clone()));
        for hit in &hits {
            self.note_stacked(&hit.prop, id);
            self.forget_kept(&hit.prop);
        }
        self.engaged.push(Engaged {
            pad: id.to_owned(),
            temporary,
            holders: if temporary {
                vec![by.actor]
            } else {
                Vec::new()
            },
            changes: hits
                .into_iter()
                .map(|hit| Change {
                    prop: hit.prop,
                    shift: hit.shift,
                    detached: false,
                })
                .collect(),
        });
        self.refresh_stack(id);
        Ok(())
    }

    fn refresh_stack(&mut self, pad: &str) {
        self.stacking = true;
        self.refresh_for(Cause::Pad(pad.to_owned()));
        self.stacking = false;
    }

    /// 重試時把失敗的項目加回按鈕。
    pub(crate) fn attach(&mut self, id: &str, changes: Vec<(Prop, Shift)>) {
        if changes.is_empty() {
            return;
        }
        self.touched
            .extend(changes.iter().map(|(prop, _)| prop.clone()));
        for (prop, _) in &changes {
            self.note_stacked(prop, id);
        }
        let changes = changes.into_iter().map(|(prop, shift)| Change {
            prop,
            shift,
            detached: false,
        });
        match self.engaged.iter_mut().find(|engaged| engaged.pad == id) {
            Some(engaged) => {
                for change in changes {
                    engaged.changes.retain(|old| old.prop != change.prop);
                    engaged.changes.push(change);
                }
            }
            None => self.engaged.push(Engaged {
                pad: id.to_owned(),
                temporary: false,
                holders: Vec::new(),
                changes: changes.collect(),
            }),
        }
        self.refresh_stack(id);
    }

    /// 關閉按鈕並恢復原狀。離線的部分不能改，留到恢復連線後再關一次。
    pub(crate) fn disengage(&mut self, id: &str) {
        let Some(at) = self.engaged.iter().position(|engaged| engaged.pad == id) else {
            return;
        };
        let mut engaged = self.engaged.remove(at);
        let restored = engaged.changes.iter().filter(|change| !change.detached);
        let restored = restored.filter(|change| change.prop.kind == PropKind::Value);
        let restored: Vec<Prop> = restored.map(|change| change.prop.clone()).collect();
        for prop in &restored {
            self.forget_kept(prop);
        }
        self.touched.extend(restored);
        engaged.changes.retain(|change| {
            !change.detached && !engaged.temporary && !self.ready_prop(&change.prop)
        });
        if !engaged.changes.is_empty() {
            self.engaged.insert(at, engaged);
        }
        self.refresh_stack(id);
    }

    fn let_go(&mut self, actor: u64, pad: Option<&str>) {
        let mut released = Vec::new();
        for engaged in &mut self.engaged {
            if engaged.temporary && pad.is_none_or(|pad| engaged.pad == pad) {
                engaged.holders.retain(|holder| *holder != actor);
                if engaged.holders.is_empty() {
                    released.push(engaged.pad.clone());
                }
            }
        }
        for id in released {
            self.disengage(&id);
        }
    }
}

/// 後面的動作取代前面對同一個對象的效果。
fn put(hits: &mut Vec<Hit>, prop: Prop, shift: Shift) {
    match hits.iter_mut().find(|hit| hit.prop == prop) {
        Some(hit) => hit.shift = shift,
        None => hits.push(Hit { prop, shift }),
    }
}
