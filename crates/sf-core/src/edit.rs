//! 編輯版面：推桿、群組與按鈕。

use std::collections::BTreeSet;

use serde::{Deserialize, Deserializer, Serialize};
use sf_protocol::{Availability, Fader, Value};

use crate::arrange::is_item_id;
use crate::catalog::route_taken;
use crate::core::{Core, Owner};
use crate::function::{Amount, Function, Item, Until};
use crate::lamp::{Problem, commands_of};
use crate::layout::{
    FaderLayout, FaderSeen, Id, Layout, Level, Look, Screen, Screens, ShownLevel, Title,
};
use crate::level::{FLOOR_DB, HIGHEST_MAX_DB, same, same_value};
use crate::operate::By;
use crate::pad::{
    COLUMNS, Pad, PadStyle, Prop, ROWS, Shift, Subject, Target, check_color, check_name,
};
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
    /// 從 SoundFader 最高能調到幾 dB
    #[serde(rename = "maxDb", deserialize_with = "written")]
    pub max_db: Option<Option<f64>>,
    /// 在哪一個畫面隱藏；其他欄位每個畫面共用
    pub screen: Screen,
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
        let mut fader = self.new_fader(&new.source.plugin, &new.group, Some(&new.source.id));
        fader.look = look;
        self.layout.faders.insert(id.clone(), fader);
        self.layout.join(&new.group, &id);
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
            .filter(|plugin| plugin.connected() && self.group_availability(group_id).is_present())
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

    /// 外觀只改這一支。
    pub fn update_fader(&mut self, by: By, id: &str, patch: FaderPatch) -> Result<(), Error> {
        let fader = self.layout.faders.get(id);
        let fader = fader.ok_or_else(|| Error::NotFound(id.to_owned()))?;
        let mut look = fader.look.clone();
        let looks = SourcePatch {
            name: patch.name,
            color: patch.color,
            icon: patch.icon,
            title: patch.title,
            style: patch.style,
        };
        looks.apply(&mut look)?;
        let is_limit = |max: &f64| (FLOOR_DB..=HIGHEST_MAX_DB).contains(max);
        if patch.max_db.flatten().is_some_and(|max| !is_limit(&max)) {
            return Err(Error::Invalid("最大音量要在 -60 到 48 dB 之間"));
        }

        if fader.is_master() && patch.source.is_some() {
            return Err(Error::Unsupported("總推桿沒有來源"));
        }
        // 已經接通而且來源相同時，沒有要改的
        let source = patch
            .source
            .filter(|source| fader.is_unlinked() || Some(source) != fader.source_key().as_ref());
        if let Some(source) = &source {
            self.check_route(&fader.group, source, Some(id))?;
        }
        if let Some(hidden) = patch.hidden
            && let Some(fader) = self.layout.faders.get_mut(id)
        {
            fader.seen[patch.screen].shown = Some(!hidden);
        }
        if let Some(source) = source {
            self.reroute(id, &source, by);
        }
        if let Some(locked) = patch.locked {
            self.lock(id, locked);
        }
        if let Some(fader) = self.layout.faders.get_mut(id) {
            fader.look = look;
            if let Some(max) = patch.max_db {
                fader.max_db = max.map(|max| (max * 10.0).round() / 10.0);
                let plugin = fader.plugin.clone();
                self.keep_sound(&plugin);
            }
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
        let new = self.new_fader(&source.plugin, &group, Some(&source.id));
        if let Some(fader) = self.layout.faders.get_mut(id) {
            fader.source = new.source;
            fader.level = Level::default();
            fader.last = Fader::default();
            fader.guarded = false;
        }
        self.start_route(id, by);
    }

    fn lock(&mut self, id: &str, locked: bool) {
        let Some(fader) = self.layout.faders.get(id) else {
            return;
        };
        let group = fader.group.clone();
        // 先把畫面上的順序存下來，鎖定後其他推桿才不會移動
        let shown: Vec<Id> = self
            .split_order(&group, Screen::Main)
            .0
            .into_iter()
            .cloned()
            .collect();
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

    /// 名稱共用，隱藏與折疊只改這個畫面。
    pub fn update_group(
        &mut self,
        screen: Screen,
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
            group.seen[screen].shown = Some(!hidden);
        }
        if let Some(folded) = folded {
            group.seen[screen].folded = folded;
        }
        self.layout_changed = true;
        Ok(())
    }

    pub fn add_pad(&mut self, mut pad: Pad) -> Result<Id, Error> {
        self.capture_marked(&mut pad);
        self.check_pad(&pad, None)?;
        let id = self.layout.new_id('p');
        self.layout.pads.insert(id.clone(), pad);
        self.layout_changed = true;
        Ok(id)
    }

    /// 功能改變時先結束並恢復原狀，否則會留下無法恢復的效果。
    pub fn update_pad(&mut self, id: &str, mut pad: Pad) -> Result<(), Error> {
        self.capture_marked(&mut pad);
        let old = self
            .layout
            .pads
            .get(id)
            .ok_or_else(|| Error::NotFound(id.to_owned()))?;
        self.check_pad(&pad, Some((id, old)))?;
        if old.function != pad.function {
            self.clear_pad(id);
        }
        self.layout.pads.insert(id.to_owned(), pad);
        self.layout_changed = true;
        Ok(())
    }

    /// 把舊版沒有按鈕使用的場景放到第一個放得下的位置：好幾個放進同一顆多選一，只有一個就是那個場景的按鈕。
    ///
    /// 回傳新的按鈕；沒有場景要放，或按鈕區已滿時是 `None`。
    pub fn place_scenes(&mut self, title: &str) -> Option<Id> {
        if self.layout.unplaced.is_empty() {
            return None;
        }
        let mut pad = [2, 1].into_iter().find_map(|w| {
            let places = (0..ROWS).flat_map(|y| (0..=COLUMNS - w).map(move |x| (x, y)));
            let mut pads = places.map(|(x, y)| Pad {
                x,
                y,
                w,
                h: 1,
                text: String::new(),
                style: PadStyle::default(),
                function: Function::default(),
            });
            pads.find(|pad| !self.layout.pads.values().any(|other| pad.overlaps(other)))
        })?;
        let mut choices = std::mem::take(&mut self.layout.unplaced);
        if choices.len() == 1 {
            let choice = choices.remove(0);
            pad.text = choice.name;
            pad.function = choice.function;
        } else {
            title.clone_into(&mut pad.text);
            pad.function = Function::Choose {
                next: false,
                choices,
                confirm: false,
            };
        }
        let id = self.layout.new_id('p');
        self.layout.pads.insert(id.clone(), pad);
        self.layout_changed = true;
        Some(id)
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
        self.clear_pad(id);
        self.layout.pads.remove(id);
        self.layout.shortcuts.remove(id);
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
        // 原本就找不到對象的可以留著，只檢查這次新增的
        let part = |function: &Function, problem: &Problem| {
            let mut inner = function.at(&problem.at)?.clone();
            inner.set_confirm(false);
            Some(match (inner, problem.item) {
                (Function::Set { items, .. }, Some(index)) => {
                    Function::set(Until::Stay, vec![items.get(index)?.clone()])
                }
                (inner, _) => inner,
            })
        };
        let missing = |function: &Function| -> Vec<Function> {
            let problems = self.missing_parts(function);
            let parts = problems.iter().filter_map(|it| part(function, it));
            parts.collect()
        };
        let kept = old.map_or_else(Vec::new, |(_, old)| missing(&old.function));
        if missing(&pad.function).iter().any(|it| !kept.contains(it)) {
            return Err(Error::Invalid("找不到要調整的對象"));
        }
        let is_assignable = |key: &Key| {
            let commands = self.catalog(&key.plugin).map(|it| &it.commands);
            let mut commands = commands.into_iter().flatten();
            commands.all(|command| command.id != key.id || command.assignable)
        };
        if !commands_of(&pad.function).into_iter().all(is_assignable) {
            return Err(Error::Unsupported("這個指令不能放到按鈕"));
        }
        Ok(())
    }

    /// 標示要記下目前狀態的調整，換成現在的音量、靜音與選項。
    fn capture_marked(&self, pad: &mut Pad) {
        pad.function.sets_mut(&mut |capture, items| {
            if std::mem::take(capture) {
                *items = self.capture(items);
            }
        });
    }

    /// 離線的推桿與選項讀不到目前的值，保留 `before` 裡原本的。
    fn capture(&self, before: &[Item]) -> Vec<Item> {
        let mut items: Vec<Item> = Vec::new();
        for item in before {
            let is_unread = match item {
                Item::Faders { target, .. } => {
                    let strips = self.target_strips(target);
                    !strips.is_empty() && !strips.iter().any(|id| self.ready(id))
                }
                Item::Option { option: key, .. } | Item::Switch { switch: key, .. } => {
                    !self.tuning(key).ready
                }
            };
            if is_unread {
                items.push(item.clone());
            }
        }
        for id in self.layout.faders.keys().filter(|id| self.ready(id)) {
            let level = self.shown_volume(id).map(Amount::To);
            let mute = self.mute(id, true).filter(|_| self.can_mute(id));
            if level.is_some() || mute.is_some() {
                items.push(Item::Faders {
                    target: Target::Faders(vec![id.clone()]),
                    level,
                    mute,
                });
            }
        }
        for (name, plugin) in &self.plugins {
            // 有風險的選項要再按一次確認，記下來的話整顆按鈕都要確認
            for option in plugin.catalog.options.iter().filter(|option| !option.risky) {
                let key = Key::new(name, &option.id);
                let tuning = self.tuning(&key);
                if tuning.ready
                    && let Some(Value::Choice(item)) = tuning.value
                {
                    items.push(Item::Option { option: key, item });
                }
            }
        }
        items
    }

    /// 復原用：換成另一份版面。沒有變的推桿保留目前的音量。
    ///
    /// 回傳快捷鍵已經有別的用途，所以沒有恢復的功能與按鈕。
    pub fn replace_layout(&mut self, mut layout: Layout) -> Result<Vec<Id>, Error> {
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
                    .is_none_or(|new| new.function != old.function)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in pads {
            self.clear_pad(&id);
        }
        let lost = layout.yield_shortcuts(&self.layout);
        let rebound = self.layout.pads.keys();
        let rebound = rebound.filter(|id| layout.keys_of(id) != self.layout.keys_of(id));
        for id in rebound.cloned().collect::<Vec<_>>() {
            self.drop_holds(Some(&id));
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
        let faders = self.layout.faders.iter();
        let relimited: BTreeSet<String> = faders
            .filter(|(id, old)| {
                layout
                    .faders
                    .get(*id)
                    .is_some_and(|new| new.limit() != old.limit())
            })
            .map(|(_, fader)| fader.plugin.clone())
            .collect();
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
        layout.item_states.clone_from(&self.layout.item_states);
        layout.next_id = layout.next_id.max(self.layout.next_id);
        self.layout = layout;
        for plugin in relimited {
            self.keep_sound(&plugin);
        }
        self.layout_changed = true;
        let faders = &self.layout.faders;
        self.engaged.retain(|engaged| match &engaged.spot.owner {
            Owner::Solo(id) => faders.contains_key(id),
            _ => true,
        });
        for plugin in plugins {
            self.rebind(&plugin, false);
            // 只查詢，不重新建立
            self.request_list(&plugin);
        }
        Ok(lost)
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
                    && [&fader.seen.main, &fader.seen.flyout]
                        .iter()
                        .all(|it| it.shown != Some(true))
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
            if layout.groups.contains_key(&fader.group) {
                let hidden = FaderLayout {
                    seen: Screens::same(FaderSeen { shown: Some(false) }),
                    ..fader.clone()
                };
                layout.faders.insert(id.clone(), hidden);
                layout.join(&fader.group, id);
            }
        }
    }

    /// 使用者看到的音量與靜音，用於整批操作的復原。
    pub fn shown(&self, id: &str) -> ShownLevel {
        ShownLevel {
            db: self.shown_volume(id),
            mute: self.mute(id, true),
        }
    }

    /// 復原音量與靜音；之後又改過的部分不動。
    pub fn revert_level(&mut self, by: By, id: &str, before: ShownLevel, after: ShownLevel) {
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
            self.put_back_to(prop, shift);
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
