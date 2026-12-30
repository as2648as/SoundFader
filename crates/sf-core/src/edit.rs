//! 編輯版面：推桿、群組、按鈕與場景。

use std::collections::BTreeSet;

use serde::{Deserialize, Deserializer, Serialize};
use sf_protocol::{Availability, Fader, Value};

use crate::arrange::is_item_id;
use crate::catalog::route_taken;
use crate::core::Core;
use crate::layout::{FaderLayout, Id, Layout, Level, Look, Scene, SceneValue, Title};
use crate::level::{same, same_value};
use crate::operate::By;
use crate::pad::{Action, Mode, Pad, Prop, Shift, Subject, check_color, check_name};
use crate::plugin::Pending;
use crate::receipt::Obstacle;
use crate::{Error, Key};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewFader {
    pub group: Id,
    pub source: Key,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
}

/// 沒寫的欄位不變，寫 `null` 恢復預設。
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FaderPatch {
    #[serde(deserialize_with = "written")]
    pub name: Option<Option<String>>,
    #[serde(deserialize_with = "written")]
    pub color: Option<Option<String>>,
    #[serde(deserialize_with = "written")]
    pub icon: Option<Option<String>>,
    #[serde(deserialize_with = "written")]
    pub title: Option<Option<Title>>,
    #[serde(deserialize_with = "written")]
    pub style: Option<Option<String>>,
    pub hidden: Option<bool>,
    pub locked: Option<bool>,
    /// 和目前相同時，軟體裡沒有這條路由就重新接通
    pub source: Option<Key>,
}

/// 來源的外觀，沒有自己設定的每一支推桿都跟著變。沒寫的欄位不變，寫 `null` 恢復預設。
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SourcePatch {
    #[serde(deserialize_with = "written")]
    pub name: Option<Option<String>>,
    #[serde(deserialize_with = "written")]
    pub color: Option<Option<String>>,
    #[serde(deserialize_with = "written")]
    pub icon: Option<Option<String>>,
    #[serde(deserialize_with = "written")]
    pub title: Option<Option<Title>>,
    #[serde(deserialize_with = "written")]
    pub style: Option<Option<String>>,
}

impl SourcePatch {
    fn apply(self, look: &mut Look) -> Result<(), Error> {
        if let Some(name) = self.name {
            look.name = tidy(name)?;
        }
        if let Some(color) = self.color {
            look.color = color;
        }
        if let Some(icon) = self.icon {
            look.icon = icon;
        }
        if let Some(title) = self.title {
            look.title = title;
        }
        if let Some(style) = self.style {
            if style.as_ref().is_some_and(|style| !is_item_id(style)) {
                return Err(Error::Invalid("樣式要寫成 插件識別碼/代號"));
            }
            look.style = style;
        }
        check_look(look)
    }
}

/// 分辨「沒寫」和「寫了 null」。
fn written<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(deserializer).map(Some)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PadPlace {
    pub id: Id,
    pub x: u8,
    pub y: u8,
    #[serde(default)]
    pub w: Option<u8>,
    #[serde(default)]
    pub h: Option<u8>,
}

impl Core {
    pub fn add_fader(&mut self, by: By, new: NewFader) -> Result<Id, Error> {
        let look = Look {
            name: tidy(new.name)?,
            color: new.color,
            icon: new.icon,
            title: None,
            style: None,
        };
        check_look(&look)?;
        self.check_route(&new.group, &new.source, None)?;
        let id = self.layout.new_id('f');
        let mut fader = self.new_fader(&new.source.plugin, &new.group, &new.source.id);
        fader.look = look;
        self.layout.faders.insert(id.clone(), fader);
        if let Some(group) = self.layout.groups.get_mut(&new.group) {
            group.add(&new.group, &id);
        }
        self.layout_changed = true;
        self.start_route(&id, by);
        Ok(id)
    }

    /// 請插件查軟體裡有沒有這條路由；沒有時才建立。
    fn start_route(&mut self, id: &str, by: By) {
        self.fresh.insert(id.to_owned(), !by.local);
        if let Some(plugin) = self.plugin_of(id).map(str::to_owned) {
            self.request_list(&plugin);
        }
    }

    /// 確認可以接，而且還沒有推桿。
    fn check_route(&self, group_id: &str, source: &Key, own: Option<&str>) -> Result<(), Error> {
        let groups = &self.layout.groups;
        let group = groups
            .get(group_id)
            .ok_or_else(|| Error::NotFound(group_id.to_owned()))?;
        let plugin = self
            .plugins
            .get(&group.plugin)
            .filter(|plugin| plugin.connected() && self.availability(group_id).is_present())
            .ok_or_else(|| Error::Offline(group_id.to_owned()))?;
        if !group.last.routable {
            return Err(Error::Unsupported("這個群組不能新增推桿"));
        }
        let mut sources = plugin.catalog.sources.iter();
        let found = sources
            .find(|it| source.is(&group.plugin, &it.id))
            .ok_or_else(|| Error::NotFound(source.to_string()))?;
        if !found.routable {
            return Err(Error::Unsupported("這個來源不能接到群組"));
        }
        let state = self.layout.sources.get(source);
        if state.is_some_and(|source| !source.last.availability.is_present()) {
            return Err(Error::Offline(source.to_string()));
        }
        match self.route_user(group_id, source, own) {
            Some(user) => Err(Error::Conflict(user)),
            None => Ok(()),
        }
    }

    /// 修改來源的外觀。
    pub fn update_source(&mut self, key: &Key, patch: SourcePatch) -> Result<(), Error> {
        let source = self.layout.sources.get(key);
        let mut look = source
            .ok_or_else(|| Error::NotFound(key.to_string()))?
            .look
            .clone();
        patch.apply(&mut look)?;
        if let Some(source) = self.layout.sources.get_mut(key) {
            source.look = look;
        }
        self.layout_changed = true;
        Ok(())
    }

    /// 外觀只改這一支。`id` 是群組時修改總推桿。
    pub fn update_fader(&mut self, by: By, id: &str, patch: FaderPatch) -> Result<(), Error> {
        let mut look = match (self.layout.faders.get(id), self.layout.groups.get(id)) {
            (Some(fader), _) => &fader.look,
            (None, Some(group)) if group.last.master.is_some() => &group.look,
            _ => return Err(Error::NotFound(id.to_owned())),
        }
        .clone();
        let looks = SourcePatch {
            name: patch.name,
            color: patch.color,
            icon: patch.icon,
            title: patch.title,
            style: patch.style,
        };
        looks.apply(&mut look)?;

        if let Some(fader) = self.layout.faders.get(id) {
            // 已經接通而且來源相同時，沒有要改的
            let source = patch.source;
            let source = source.filter(|it| fader.is_unlinked() || *it != fader.source_key());
            if let Some(source) = &source {
                self.check_route(&fader.group, source, Some(id))?;
            }
            if let Some(hidden) = patch.hidden {
                self.hide_fader(id, hidden);
            }
            if let Some(source) = source {
                self.reroute(id, &source, by);
            }
        } else if patch.hidden.is_some() || patch.source.is_some() {
            return Err(Error::Unsupported("總推桿不能隱藏，也沒有來源"));
        }

        if let Some(locked) = patch.locked {
            self.lock(id, locked);
        }
        if let Some(fader) = self.layout.faders.get_mut(id) {
            fader.look = look;
        } else if let Some(group) = self.layout.groups.get_mut(id) {
            group.look = look;
        }
        self.layout_changed = true;
        Ok(())
    }

    fn reroute(&mut self, id: &str, source: &Key, by: By) {
        self.unbind(id);
        let Some(old) = self.layout.faders.get(id) else {
            return;
        };
        let group = old.group.clone();
        // 讓新的來源有顏色
        let new = self.new_fader(&source.plugin, &group, &source.id);
        if let Some(fader) = self.layout.faders.get_mut(id) {
            fader.source = new.source;
            fader.level = Level::default();
            fader.last = Fader::default();
            fader.guarded = false;
        }
        self.start_route(id, by);
    }

    /// 隱藏只影響畫面；先解除獨奏，避免找不到聲音消失的原因。
    fn hide_fader(&mut self, id: &str, hidden: bool) {
        if let Some(fader) = self.layout.faders.get_mut(id) {
            fader.shown = Some(!hidden);
        }
        if hidden {
            self.solo.remove(id);
        }
    }

    fn lock(&mut self, id: &str, locked: bool) {
        let group = self
            .layout
            .faders
            .get(id)
            .map_or(id, |fader| fader.group.as_str())
            .to_owned();
        // 先把畫面上的順序存下來，鎖定後其他推桿才不會移動
        let shown: Vec<Id> = self.split_order(&group).0.into_iter().cloned().collect();
        let slot = shown.iter().position(|other| other == id);
        if locked && slot.is_none() {
            return;
        }
        if let Some(layout) = self.layout.groups.get_mut(&group) {
            rearrange(&mut layout.order, &shown);
        }
        let slot = slot.filter(|_| locked);
        if let Some(fader) = self.layout.faders.get_mut(id) {
            fader.slot = slot;
        } else if let Some(layout) = self.layout.groups.get_mut(id) {
            layout.slot = slot;
        }
    }

    pub fn remove_fader(&mut self, id: &str) -> Result<(), Error> {
        match self.layout.faders.get(id) {
            None => Err(Error::NotFound(id.to_owned())),
            Some(fader) if !fader.is_unlinked() => {
                Err(Error::Unsupported("軟體裡還有的推桿只能隱藏"))
            }
            Some(_) => {
                self.discard_fader(id);
                Ok(())
            }
        }
    }

    pub(crate) fn discard_fader(&mut self, id: &str) {
        self.unbind(id);
        if let Some(fader) = self.layout.faders.remove(id) {
            for group in self.layout.groups.values_mut() {
                group.order.retain(|other| other != id);
            }
            self.rebind(&fader.plugin, false);
        }
        self.layout_changed = true;
    }

    /// 不再控制這支推桿：先恢復被獨奏與按鈕改掉的部分，否則路由會一直沒有聲音。
    fn unbind(&mut self, id: &str) {
        self.fresh.remove(id);
        self.release_strip(id);
        let is_own = |target: &Subject| matches!(target, Subject::Fader(fader) if fader == id);
        for engaged in &mut self.engaged {
            engaged.changes.retain(|change| !is_own(&change.target));
        }
        self.detach_where(|_| true, |prop| prop.id == id);

        let Some(name) = self.plugin_of(id).map(str::to_owned) else {
            return;
        };
        let Some(mut plugin) = self.plugins.remove(&name) else {
            return;
        };
        let mut queue = Vec::new();
        for (item_id, item) in &mut plugin.items {
            if item.strip.as_deref() != Some(id) {
                continue;
            }
            let value = self.target(&name, item_id, item, false);
            item.strip = None;
            let Some(value) = value.filter(|_| item.actual.is_some()) else {
                continue;
            };
            // 使用者在軟體裡另外改過的不動
            if let Some(target) = &item.target
                && !same_value(target, &value)
            {
                self.remember(Key::new(&name, item_id), item, &value);
                item.pending = Some(Pending::new(value.clone(), None));
                item.is_rounded = false;
                item.latest = None;
                item.target = Some(value);
                queue.push(item_id.clone());
            }
        }
        for item in queue {
            plugin.enqueue(&item);
        }
        self.plugins.insert(name, plugin);
    }

    /// 只列出畫面上的推桿，沒列出的留在原位。
    pub fn order_faders(&mut self, group: &str, ids: &[Id]) -> Result<(), Error> {
        let layout = self
            .layout
            .groups
            .get_mut(group)
            .ok_or_else(|| Error::NotFound(group.to_owned()))?;
        check_order(&layout.order, ids)?;
        rearrange(&mut layout.order, ids);
        self.layout_changed = true;
        Ok(())
    }

    pub fn order_groups(&mut self, ids: &[Id]) -> Result<(), Error> {
        check_order(&self.layout.group_order, ids)?;
        rearrange(&mut self.layout.group_order, ids);
        self.layout_changed = true;
        Ok(())
    }

    pub fn update_group(
        &mut self,
        id: &str,
        name: Option<Option<String>>,
        hidden: Option<bool>,
        folded: Option<bool>,
    ) -> Result<(), Error> {
        let name = name.map(tidy).transpose()?;
        let group = self
            .layout
            .groups
            .get_mut(id)
            .ok_or_else(|| Error::NotFound(id.to_owned()))?;
        if let Some(name) = name {
            group.name = name;
        }
        if let Some(hidden) = hidden {
            group.shown = Some(!hidden);
            if hidden {
                let faders = &self.layout.faders;
                self.solo
                    .retain(|solo| faders.get(solo).is_none_or(|fader| fader.group != id));
            }
        }
        if let Some(folded) = folded {
            group.folded = folded;
        }
        self.layout_changed = true;
        Ok(())
    }

    pub fn add_pad(&mut self, pad: Pad) -> Result<Id, Error> {
        self.check_pad(&pad, None)?;
        let id = self.layout.new_id('p');
        self.layout.pads.insert(id.clone(), pad);
        self.layout_changed = true;
        Ok(id)
    }

    /// 動作改變時先關閉按鈕並恢復原狀，否則會留下無法恢復的效果。
    pub fn update_pad(&mut self, id: &str, pad: Pad) -> Result<(), Error> {
        let old = self
            .layout
            .pads
            .get(id)
            .ok_or_else(|| Error::NotFound(id.to_owned()))?;
        self.check_pad(&pad, Some((id, old)))?;
        if (old.mode, &old.actions) != (pad.mode, &pad.actions) {
            self.disengage(id);
        }
        self.layout.pads.insert(id.to_owned(), pad);
        self.layout_changed = true;
        Ok(())
    }

    /// 一次換好所有位置，才能對調兩顆按鈕。
    pub fn place_pads(&mut self, places: &[PadPlace]) -> Result<(), Error> {
        let mut pads = self.layout.pads.clone();
        for place in places {
            let pad = pads
                .get_mut(&place.id)
                .ok_or_else(|| Error::NotFound(place.id.clone()))?;
            pad.x = place.x;
            pad.y = place.y;
            pad.w = place.w.unwrap_or(pad.w);
            pad.h = place.h.unwrap_or(pad.h);
            pad.check()?;
        }
        check_overlaps(pads.iter())?;
        self.layout.pads = pads;
        self.layout_changed = true;
        Ok(())
    }

    pub fn remove_pad(&mut self, id: &str) -> Result<(), Error> {
        if !self.layout.pads.contains_key(id) {
            return Err(Error::NotFound(id.to_owned()));
        }
        self.discard_pad(id);
        Ok(())
    }

    fn discard_pad(&mut self, id: &str) {
        self.disengage(id);
        self.engaged.retain(|engaged| engaged.pad != id);
        self.chosen.remove(id);
        self.layout.pads.remove(id);
        self.layout_changed = true;
    }

    fn check_pad(&self, pad: &Pad, old: Option<(&str, &Pad)>) -> Result<(), Error> {
        pad.check()?;
        let others = self
            .layout
            .pads
            .iter()
            .filter(|(id, _)| old.is_none_or(|(own, _)| own != *id));
        for (id, other) in others {
            if pad.overlaps(other) {
                return Err(Error::Conflict(id.clone()));
            }
        }
        // 原本就找不到目標的動作可以留著，只檢查這次新增的
        let kept = |action: &Action| {
            old.is_some_and(|(_, old)| {
                old.action_lists()
                    .any(|(_, actions)| actions.contains(action))
            })
        };
        for action in pad.action_lists().flat_map(|(_, actions)| actions) {
            if self.action_broken(action) && !kept(action) {
                return Err(Error::Invalid("找不到動作的對象"));
            }
        }
        let holds_risky = pad.actions.iter().any(
            |action| matches!(action, Action::Option { option, .. } if self.risky_option(option)),
        );
        if pad.mode == Mode::Hold && holds_risky {
            return Err(Error::Invalid(
                "有風險的選項要再按一次確認，不能放在「按住」",
            ));
        }
        Ok(())
    }

    /// 存下目前的音量、靜音與選項。
    pub fn add_scene(&mut self, name: String) -> Result<Id, Error> {
        check_name(&name)?;
        let id = self.layout.new_id('s');
        let mut scene = Scene {
            name: name.trim().to_owned(),
            ..Scene::default()
        };
        self.capture(&mut scene);
        self.layout.scenes.insert(id.clone(), scene);
        self.layout.scene_order.push(id.clone());
        self.layout_changed = true;
        Ok(id)
    }

    pub fn update_scene(
        &mut self,
        id: &str,
        name: Option<String>,
        capture: bool,
    ) -> Result<(), Error> {
        let mut scene = self
            .layout
            .scenes
            .get(id)
            .cloned()
            .ok_or_else(|| Error::NotFound(id.to_owned()))?;
        if let Some(name) = name {
            check_name(&name)?;
            name.trim().clone_into(&mut scene.name);
        }
        if capture {
            self.capture(&mut scene);
        }
        self.layout.scenes.insert(id.to_owned(), scene);
        self.layout_changed = true;
        Ok(())
    }

    pub fn remove_scene(&mut self, id: &str) -> Result<(), Error> {
        if self.layout.scenes.remove(id).is_none() {
            return Err(Error::NotFound(id.to_owned()));
        }
        self.layout.scene_order.retain(|other| other != id);
        self.layout_changed = true;
        Ok(())
    }

    /// 離線的推桿讀不到目前的值，保留場景裡原本的。
    fn capture(&self, scene: &mut Scene) {
        let strips = self.layout.faders.keys().chain(self.layout.groups.keys());
        for id in strips.filter(|id| self.ready(id)) {
            let value = SceneValue {
                db: self.shown_volume(id),
                mute: self.mute(id, true).filter(|_| self.can_mute(id)),
            };
            scene.values.insert(id.clone(), value);
        }
        for (name, plugin) in &self.plugins {
            // 有風險的選項要再按一次確認，不能跟著場景改變
            for option in plugin.catalog.options.iter().filter(|option| !option.risky) {
                let key = Key::new(name, &option.id);
                let tuning = self.tuning(&key);
                if tuning.ready
                    && let Some(Value::Choice(item)) = tuning.value
                {
                    scene.options.insert(key, item);
                }
            }
        }
    }

    /// 復原用：換成另一份版面。沒有變的推桿保留目前的音量。
    pub fn replace_layout(&mut self, mut layout: Layout) -> Result<(), Error> {
        for pad in layout.pads.values() {
            pad.check()?;
        }
        check_overlaps(layout.pads.iter())?;
        self.make_room(&mut layout)?;
        self.keep_linked(&mut layout);

        let pads: Vec<Id> = self
            .layout
            .pads
            .iter()
            .filter(|(id, old)| {
                layout
                    .pads
                    .get(*id)
                    .is_none_or(|new| (new.mode, &new.actions) != (old.mode, &old.actions))
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in pads {
            self.disengage(&id);
            self.engaged.retain(|engaged| engaged.pad != id);
        }
        let changed: Vec<Id> = self
            .layout
            .faders
            .iter()
            .filter(|(id, old)| layout.faders.get(*id).is_none_or(|new| !old.is_same(new)))
            .map(|(id, _)| id.clone())
            .collect();
        for id in &changed {
            self.unbind(id);
        }
        let mut plugins = BTreeSet::new();
        for (id, fader) in &mut layout.faders {
            match self.layout.faders.get(id) {
                Some(current) if current.is_same(fader) => {
                    fader.level.clone_from(&current.level);
                    fader.guarded = current.guarded;
                    fader.last.clone_from(&current.last);
                    fader.listed = current.listed;
                }
                _ => {
                    plugins.insert(fader.plugin.clone());
                    // 還不知道軟體裡有沒有，由接著要的清單決定
                    fader.last.availability = Availability::Unlinked;
                    fader.listed = true;
                }
            }
        }
        for (id, group) in &mut layout.groups {
            if let Some(current) = self.layout.groups.get(id) {
                group.level.clone_from(&current.level);
                group.last.clone_from(&current.last);
                group.listed = current.listed;
            }
        }
        for (key, source) in &mut layout.sources {
            if let Some(current) = self.layout.sources.get(key) {
                source.last.clone_from(&current.last);
            }
        }
        for id in changed {
            if let Some(old) = self.layout.faders.get(&id) {
                plugins.insert(old.plugin.clone());
            }
        }
        layout.next_id = layout.next_id.max(self.layout.next_id);
        self.layout = layout;
        self.layout_changed = true;
        let hidden: Vec<Id> = self
            .solo
            .iter()
            .filter(|id| {
                self.hidden(id)
                    || self
                        .layout
                        .faders
                        .get(*id)
                        .is_none_or(|fader| self.hidden(&fader.group))
            })
            .cloned()
            .collect();
        for id in hidden {
            self.solo.remove(&id);
        }
        for plugin in plugins {
            self.rebind(&plugin, false);
            // 只查詢，不重新建立
            self.request_list(&plugin);
        }
        Ok(())
    }

    /// 放回的推桿和目前的重複時：對方是後來自動列出、使用者沒有改過外觀的，就讓出位置；否則不能復原。
    fn make_room(&self, layout: &mut Layout) -> Result<(), Error> {
        let is_restored = |id: &Id, fader: &FaderLayout| {
            let current = self.layout.faders.get(id);
            !current.is_some_and(|current| current.is_same(fader))
        };
        let restored = layout.faders.iter().filter(|(id, it)| is_restored(id, it));
        let taken: Vec<Id> = restored
            .filter_map(|(id, _)| route_taken(layout, id).cloned())
            .collect();
        for id in taken {
            let is_untouched = layout.faders.get(&id).is_some_and(|fader| {
                !is_restored(&id, fader)
                    && fader.look == Look::default()
                    && fader.shown != Some(true)
                    && fader.slot.is_none()
            });
            if !is_untouched {
                return Err(Error::Conflict(id));
            }
            layout.faders.remove(&id);
            for group in layout.groups.values_mut() {
                group.order.retain(|other| *other != id);
            }
        }
        Ok(())
    }

    /// 復原新增的推桿時，軟體裡還有的只能隱藏：刪掉的話，插件會再列出來。
    fn keep_linked(&self, layout: &mut Layout) {
        for (id, fader) in &self.layout.faders {
            let is_gone = !layout.faders.contains_key(id)
                && !fader.is_unlinked()
                && !self.fresh.contains_key(id)
                && !layout.faders.values().any(|other| other.is_same(fader));
            if !is_gone {
                continue;
            }
            if let Some(group) = layout.groups.get_mut(&fader.group) {
                group.add(&fader.group, id);
                let shown = Some(false);
                let fader = fader.clone();
                layout
                    .faders
                    .insert(id.clone(), FaderLayout { shown, ..fader });
            }
        }
    }

    /// 使用者看到的音量與靜音，用於整批操作的復原。
    pub fn shown(&self, id: &str) -> SceneValue {
        SceneValue {
            db: self.shown_volume(id),
            mute: self.mute(id, true),
        }
    }

    /// 復原音量與靜音；之後又改過的部分不動。
    pub fn revert_level(&mut self, by: By, id: &str, before: SceneValue, after: SceneValue) {
        let now = self.shown(id);
        let volume = Prop::volume(id);
        if let (Some(before), Some(after), Some(now)) = (before.db, after.db, now.db)
            && same(now, after)
        {
            self.revert_prop(by, &volume, &Shift::Level(before), !same(before, after));
        }
        let mute = Prop::mute(id);
        if let Some(before) = before.mute
            && now.mute == after.mute
            // 先前靜音的推桿可能已經換成外部連線新建的路由
            && (before || by.local || !self.layout.faders.get(id).is_some_and(|f| f.guarded))
        {
            let is_changed = after.mute != Some(before);
            self.revert_prop(by, &mute, &Shift::Mute(before), is_changed);
        }
    }

    fn revert_prop(&mut self, by: By, prop: &Prop, shift: &Shift, is_changed: bool) {
        let obstacle = if !self.ready_prop(prop) {
            Obstacle::Offline
        } else if self.held_by_other(prop, by) {
            Obstacle::Held
        } else {
            self.apply(prop, shift);
            return;
        };
        if is_changed {
            self.skip(prop, obstacle);
        }
    }

    /// 復原選項；之後又改過的不動。
    pub fn revert_option(&mut self, key: &Key, before: &Value, after: &Value) {
        let prop = Prop::value(key);
        if !self.ready_prop(&prop) {
            self.skip(&prop, Obstacle::Offline);
        } else if self.option_value(key).as_ref() == Some(after) {
            self.apply(&prop, &Shift::Value(before.clone()));
        }
    }

    /// 選項或開關使用者設定的值。
    pub fn option_value(&self, key: &Key) -> Option<Value> {
        self.item(key)?.base.clone()
    }
}

/// 空白的名稱等於恢復預設。
fn tidy(name: Option<String>) -> Result<Option<String>, Error> {
    let name = name
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty());
    if let Some(name) = &name {
        check_name(name)?;
    }
    Ok(name)
}

fn check_look(look: &Look) -> Result<(), Error> {
    if let Some(color) = &look.color {
        check_color(color)?;
    }
    if let Some(icon) = &look.icon
        && (icon.len() > 40
            || !icon
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'))
    {
        return Err(Error::Invalid("圖示名稱只能用小寫英文、數字與 -"));
    }
    Ok(())
}

fn check_overlaps<'a>(pads: impl Iterator<Item = (&'a Id, &'a Pad)> + Clone) -> Result<(), Error> {
    for (id, pad) in pads.clone() {
        let hit = pads
            .clone()
            .find(|(other, place)| *other > id && pad.overlaps(place));
        if let Some((other, _)) = hit {
            return Err(Error::Conflict(other.clone()));
        }
    }
    Ok(())
}

pub(crate) fn check_order(order: &[Id], ids: &[Id]) -> Result<(), Error> {
    if let Some(id) = ids.iter().find(|id| !order.contains(id)) {
        return Err(Error::NotFound(id.clone()));
    }
    if ids.iter().collect::<BTreeSet<_>>().len() == ids.len() {
        Ok(())
    } else {
        Err(Error::Invalid("順序裡有重複的項目"))
    }
}

/// 把 `ids` 依序放回它們原本占用的位置，其他項目不動。
pub(crate) fn rearrange(order: &mut [Id], ids: &[Id]) {
    let mut next = ids.iter();
    for slot in order.iter_mut().filter(|slot| ids.contains(slot)) {
        if let Some(id) = next.next() {
            slot.clone_from(id);
        }
    }
}
