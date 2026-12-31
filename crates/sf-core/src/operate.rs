//! 直接的操作：推桿、靜音與獨奏，以及把調整的內容套用到推桿與選項。

use std::collections::BTreeSet;

use sf_protocol::{Choice, Db, Scope, Value};

use crate::compute::{affects, aims, props_of};
use crate::core::{Core, Effect, Engaged, Event, Kept, Owner, Spot, is_live};
use crate::function::{Amount, Item};
use crate::layout::FaderLayout;
use crate::level::{add, from_user};
use crate::pad::{Change, Prop, PropKind, Shift, Subject, Target};
use crate::plugin::Cause;
use crate::receipt::Obstacle;
use crate::{Error, Key};

/// 誰在操作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct By {
    /// 連線的編號
    pub actor: u64,
    /// 看得到畫面，也就是本機的 SoundFader 視窗
    pub local: bool,
    /// 能按住，會送出放開
    pub can_hold: bool,
}

/// 對一個對象的效果。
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
        self.check(by, self.needs_of(std::slice::from_ref(&hit)))?;
        self.adjust(&hit.prop, &hit.shift);
        Ok(())
    }

    /// 直接調整一支推桿；失敗時說明的是它，總推桿連帶改變的推桿不另外說明。
    pub(crate) fn adjust(&mut self, prop: &Prop, shift: &Shift) {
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
        if self.is_master(id) {
            return Err(Error::Unsupported("總推桿沒有獨奏"));
        }
        if !on {
            self.drop_solo(id);
        } else if !self.ready(id) {
            return Err(Error::Offline(id.to_owned()));
        } else if !self.is_soloed(id) {
            self.engaged.push(Engaged {
                spot: Spot::of(Owner::Solo(id.to_owned())),
                temporary: true,
                changes: vec![Change {
                    target: Subject::Fader(id.to_owned()),
                    shift: Shift::Solo,
                    detached: BTreeSet::new(),
                }],
            });
        }
        Ok(())
    }

    pub(crate) fn drop_solo(&mut self, id: &str) {
        self.engaged
            .retain(|it| !matches!(&it.spot.owner, Owner::Solo(own) if own == id));
    }

    pub fn clear_solos(&mut self) {
        self.engaged.retain(|it| !it.is_solo());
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

    /// 連線結束：放開它按住的按鈕與拖曳中的推桿。
    pub fn release_actor(&mut self, actor: u64, now: u64) {
        self.let_go(actor, None);
        self.close_menus(actor);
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

    fn find_strip(&self, id: &str) -> Result<(), Error> {
        if self.layout.faders.contains_key(id) {
            Ok(())
        } else {
            Err(Error::NotFound(id.to_owned()))
        }
    }

    pub(crate) fn operable(&self, prop: &Prop, by: By) -> Result<(), Error> {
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

    /// 依序套用，並合併對同一個對象的效果。
    pub(crate) fn hits(&self, items: &[Item]) -> Vec<Hit> {
        let mut hits: Vec<Hit> = Vec::new();
        for item in items {
            match item {
                Item::Faders {
                    target,
                    level,
                    mute,
                } => {
                    for id in self.target_strips(target) {
                        if let Some(level) = level
                            && let Some(range) = self.range(&id)
                        {
                            let prop = Prop::volume(&id);
                            let planned = hits.iter().find(|hit| hit.prop == prop);
                            let shift = match (level, planned.map(|hit| &hit.shift)) {
                                (Amount::To(db), _) => Shift::Level(from_user(*db, range)),
                                (Amount::By(by), Some(Shift::Level(db))) => {
                                    Shift::Level(from_user(add(*db, Db(*by)), range))
                                }
                                (Amount::By(by), Some(Shift::Adjust(before))) => {
                                    Shift::Adjust(before + by)
                                }
                                (Amount::By(by), _) => Shift::Adjust(*by),
                            };
                            put(&mut hits, prop, shift);
                        }
                        if let Some(on) = mute
                            && self.can_mute(&id)
                        {
                            put(&mut hits, Prop::mute(id), Shift::Mute(*on));
                        }
                    }
                }
                // 項目可能已經不在，例如記下之後移除的裝置
                Item::Option { option, item } => {
                    if self.offers(option, item) {
                        let value = Value::Choice(item.clone());
                        put(&mut hits, Prop::value(option), Shift::Value(value));
                    }
                }
                Item::Switch { switch, on } => {
                    let value = Shift::Value(Value::Switch(*on));
                    put(&mut hits, Prop::value(switch), value);
                }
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

    /// 直接改變所有能操作的項目，其他人正在拖曳的除外。
    pub(crate) fn apply_items(&mut self, by: By, spot: &Spot, items: &[Item]) {
        let mut hits = self.hits(items);
        hits.retain(|hit| {
            let is_free = !self.held_by_other(&hit.prop, by);
            if !is_free {
                self.skip(&hit.prop, Obstacle::Held);
            }
            is_free
        });
        let kept = self.levels_to_keep(items, &hits);
        let is_pad = matches!(spot.owner, Owner::Pad(_));
        for hit in hits {
            if self.ready_prop(&hit.prop) {
                // 沒有按鈕可以說明時，失敗的是那支推桿或選項
                if is_pad || hit.prop.kind == PropKind::Value {
                    self.apply(&hit.prop, &hit.shift);
                } else {
                    self.adjust(&hit.prop, &hit.shift);
                }
            } else if !self.is_gone(&hit.prop) {
                self.skip(&hit.prop, Obstacle::Offline);
            }
        }
        self.kept.extend(kept);
        if is_pad {
            self.refresh_for(Cause::Function(spot.clone()));
        } else {
            self.refresh();
        }
    }

    /// 程式或裝置本來就不在。軟體離線時不算，因為還不知道在不在。
    pub(crate) fn is_gone(&self, prop: &Prop) -> bool {
        let plugin = self.plugin_of(&prop.id).and_then(|id| self.plugins.get(id));
        plugin.is_some_and(|plugin| plugin.listed) && !self.availability(&prop.id).is_present()
    }

    /// 選項會移動推桿時，記住一起指定、但還沒有推桿可以設定的音量與靜音。
    fn levels_to_keep(&self, items: &[Item], hits: &[Hit]) -> Vec<Kept> {
        let moving = hits
            .iter()
            .filter(|hit| hit.prop.kind == PropKind::Value && !self.matches(&hit.prop, &hit.shift));
        let moving: Vec<(Key, &Choice)> = moving
            .filter_map(|hit| self.moving_option(&hit.prop))
            .collect();
        if moving.is_empty() {
            return Vec::new();
        }
        let mut kept = Vec::new();
        for mut change in self.stack(items) {
            if !matches!(change.shift, Shift::Level(_) | Shift::Mute(_)) {
                continue;
            }
            // 來源自己的選項優先，例如指定了輸出裝置的程式不跟著預設裝置移動
            let is_own = |(_, option): &&(Key, &Choice)| option.scope != Scope::Plugin;
            let reaching = moving
                .iter()
                .filter(|(key, option)| self.reaches(key, option, &change.target));
            let Some((option, _)) = reaching.max_by_key(is_own) else {
                continue;
            };
            // 已經有的推桿現在就設定了，只等之後才出現的
            let ready = props_of(&self.layout, &change).into_iter();
            let ready = ready.filter(|prop| self.ready_prop(prop));
            change.detached = ready.map(|prop| prop.id).collect();
            let is_done =
                matches!(&change.target, Subject::Fader(id) if change.detached.contains(id));
            if !is_done {
                kept.push(Kept {
                    change,
                    option: option.clone(),
                });
            }
        }
        kept
    }

    /// 這個選項會不會移動對象。
    fn reaches(&self, key: &Key, option: &Choice, target: &Subject) -> bool {
        let source = match target {
            Subject::Fader(id) => {
                let fader = self.layout.faders.get(id);
                let Some(source) = fader.and_then(FaderLayout::source_key) else {
                    return false;
                };
                source
            }
            Subject::Kind(kind) => kind.clone(),
            Subject::Value(_) => return false,
        };
        source.plugin == key.plugin
            && match &option.scope {
                Scope::Plugin => true,
                Scope::Source { id } => source.id == *id,
                Scope::Fader { .. } | Scope::Group { .. } => {
                    let strips = self.scope_strips(&key.plugin, &option.scope);
                    matches!(target, Subject::Fader(id) if strips.contains(id))
                }
            }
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
        let kept = std::mem::take(&mut self.kept);
        let moving = self.moving_option(prop);
        let stays = |kept: &Kept| {
            !aims(&self.layout, &kept.change, prop)
                && moving.as_ref().is_none_or(|(key, option)| {
                    kept.option != *key && !self.reaches(key, option, &kept.change.target)
                })
        };
        self.kept = kept.into_iter().filter(stays).collect();
    }

    /// 使用者直接設定的值：成為新的基本值，並脫離所有按鈕。
    pub(crate) fn apply(&mut self, prop: &Prop, shift: &Shift) {
        self.rein_in(prop);
        self.put_back_to(prop, shift);
    }

    /// 和 [`Self::apply`] 相同，但用來恢復原本的值，所以不受最大音量影響。
    pub(crate) fn put_back_to(&mut self, prop: &Prop, shift: &Shift) {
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
            Shift::Solo => return,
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

    /// 結束不是由它開始、卻因為狀態相同而亮著的調整：反轉靜音與開關，其他的維持不變並說明原因。
    ///
    /// 不是由它開始的，所以沒有原本的音量與選項可以恢復。
    pub(crate) fn reverse_unrecorded(&mut self, spot: &Spot, items: &[Item]) {
        let mut hits = self.hits(items);
        hits.retain(|hit| self.ready_prop(&hit.prop));
        let mut kept = Vec::new();
        for Hit { prop, shift } in hits {
            match opposite(&shift) {
                Some(shift) => self.apply(&prop, &shift),
                None => kept.push(prop),
            }
        }
        let Owner::Pad(pad) = &spot.owner else {
            self.refresh();
            return;
        };
        let pad = pad.clone();
        self.refresh_for(Cause::Function(spot.clone()));
        if !kept.is_empty() {
            self.effects
                .push(Effect::Event(Event::PadKept { pad, kept }));
        }
    }

    /// 每個對象的效果，後面的取代前面對同一個對象的。
    fn stack(&self, items: &[Item]) -> Vec<Change> {
        let mut changes: Vec<Change> = Vec::new();
        let mut put = |target: Subject, shift: Shift| {
            let same = changes
                .iter_mut()
                .find(|it| it.target == target && it.shift.kind() == shift.kind());
            match same {
                Some(change) => {
                    let range = self.loudest_limit(&change.target);
                    change.shift = shift.after(&change.shift, range);
                }
                None => changes.push(Change {
                    target,
                    shift,
                    detached: BTreeSet::new(),
                }),
            }
        };
        for item in items {
            match item {
                Item::Faders {
                    target,
                    level,
                    mute,
                } => {
                    let subjects: Vec<Subject> = match target {
                        Target::Faders(ids) => ids.iter().cloned().map(Subject::Fader).collect(),
                        Target::Kind(kind) => vec![Subject::Kind(kind.clone())],
                    };
                    for subject in subjects {
                        match level {
                            Some(Amount::To(db)) => {
                                let range = self.loudest_limit(&subject);
                                put(subject.clone(), Shift::Level(from_user(*db, range)));
                            }
                            Some(Amount::By(by)) => put(subject.clone(), Shift::Adjust(*by)),
                            None => {}
                        }
                        if let Some(on) = mute {
                            put(subject, Shift::Mute(*on));
                        }
                    }
                }
                Item::Option { option, item } => {
                    if self.offers(option, item) {
                        let value = Value::Choice(item.clone());
                        put(Subject::Value(option.clone()), Shift::Value(value));
                    }
                }
                Item::Switch { switch, on } => {
                    let value = Shift::Value(Value::Switch(*on));
                    put(Subject::Value(switch.clone()), value);
                }
            }
        }
        changes
    }

    /// 疊上一層，結束時拿掉就恢復原狀。
    pub(crate) fn engage(&mut self, by: By, spot: &Spot, items: &[Item], temporary: bool) {
        let mut hits = self.hits(items);
        hits.retain(|hit| self.ready_prop(&hit.prop) && !self.held_by_other(&hit.prop, by));
        self.engaged.retain(|engaged| engaged.spot != *spot);
        if hits.is_empty() {
            return;
        }
        let mut changes = self.stack(items);
        for change in &mut changes {
            // 軟體離線或別人正在拖曳的不算在內，恢復後才不會突然生效。
            // 程式只是還沒有在那個裝置播放的要算，它一出現就要有效果
            let is_later = matches!(change.target, Subject::Kind(_));
            let props = props_of(&self.layout, change).into_iter();
            let left_out = props.filter(|prop| {
                let is_ready = self.ready_prop(prop) && !self.held_by_other(prop, by);
                !is_ready && !(is_later && self.is_gone(prop))
            });
            change.detached = left_out.map(|prop| prop.id).collect();
        }
        changes.retain(|change| is_live(&self.layout, change));
        self.forget_absent(&changes);
        self.touched.extend(hits.iter().map(|hit| hit.prop.clone()));
        for hit in &hits {
            self.note_stacked(&hit.prop, spot);
            self.forget_kept(&hit.prop);
        }
        self.engaged.push(Engaged {
            spot: spot.clone(),
            temporary,
            changes,
        });
        self.refresh_stack(spot);
    }

    /// 現在不在的推桿忘記以前的值：回來時以軟體的為準，再加上這顆按鈕的效果。
    fn forget_absent(&mut self, changes: &[Change]) {
        let affected = changes.iter().flat_map(|change| {
            let mut props = props_of(&self.layout, change);
            props.retain(|prop| !change.detached.contains(&prop.id) && self.is_gone(prop));
            props
        });
        for prop in affected.collect::<Vec<_>>() {
            let Some(level) = self.level_mut(&prop.id) else {
                continue;
            };
            match prop.kind {
                PropKind::Volume => {
                    level.db = None;
                    level.offsets.clear();
                }
                PropKind::Mute => {
                    level.mute = None;
                    level.muted.clear();
                }
                PropKind::Value | PropKind::Solo => {}
            }
        }
    }

    fn refresh_stack(&mut self, spot: &Spot) {
        self.stacking = true;
        self.refresh_for(Cause::Function(spot.clone()));
        self.stacking = false;
    }

    /// 重試時把失敗的項目加回按鈕。
    pub(crate) fn attach(&mut self, spot: &Spot, changes: Vec<(Prop, Shift)>) {
        if changes.is_empty() {
            return;
        }
        self.touched
            .extend(changes.iter().map(|(prop, _)| prop.clone()));
        for (prop, _) in &changes {
            self.note_stacked(prop, spot);
        }
        let at = self
            .engaged
            .iter()
            .position(|engaged| engaged.spot == *spot);
        let at = at.unwrap_or_else(|| {
            self.engaged.push(Engaged {
                spot: spot.clone(),
                temporary: false,
                changes: Vec::new(),
            });
            self.engaged.len() - 1
        });
        let layout = &self.layout;
        let own = &mut self.engaged[at].changes;
        for (prop, shift) in changes {
            // 原本就有的效果重新套用，沒有的才加上
            if let Some(change) = own.iter_mut().find(|change| aims(layout, change, &prop)) {
                change.detached.remove(&prop.id);
                continue;
            }
            let target = match Key::parse(&prop.id) {
                Some(key) if prop.kind == PropKind::Value => Subject::Value(key),
                _ => Subject::Fader(prop.id),
            };
            own.push(Change {
                target,
                shift,
                detached: BTreeSet::new(),
            });
        }
        self.refresh_stack(spot);
    }

    /// 拿掉這一層並恢復原狀。離線的部分不能改，留到恢復連線後再關一次。
    pub(crate) fn disengage(&mut self, spot: &Spot) {
        let Some(at) = self
            .engaged
            .iter()
            .position(|engaged| engaged.spot == *spot)
        else {
            return;
        };
        let mut engaged = self.engaged.remove(at);
        let mut restored = Vec::new();
        for change in &mut engaged.changes {
            for prop in props_of(&self.layout, change) {
                if !affects(&self.layout, change, &prop) {
                    continue;
                }
                // 不在清單裡的有還原紀錄，回來時會恢復
                if engaged.temporary || self.ready_prop(&prop) || self.is_gone(&prop) {
                    change.detached.insert(prop.id.clone());
                }
                if prop.kind == PropKind::Value {
                    restored.push(prop);
                }
            }
        }
        for prop in &restored {
            self.forget_kept(prop);
        }
        self.touched.extend(restored);
        engaged
            .changes
            .retain(|change| is_live(&self.layout, change));
        if !engaged.changes.is_empty() {
            self.engaged.insert(at, engaged);
        }
        self.refresh_stack(spot);
    }
}

/// 有相反的值才能反轉。
pub(crate) fn opposite(shift: &Shift) -> Option<Shift> {
    match shift {
        Shift::Mute(on) => Some(Shift::Mute(!on)),
        Shift::Value(Value::Switch(on)) => Some(Shift::Value(Value::Switch(!on))),
        _ => None,
    }
}

/// 後面的取代前面對同一個對象的效果。
fn put(hits: &mut Vec<Hit>, prop: Prop, shift: Shift) {
    match hits.iter_mut().find(|hit| hit.prop == prop) {
        Some(hit) => hit.shift = shift,
        None => hits.push(Hit { prop, shift }),
    }
}
