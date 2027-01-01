//! 把插件的清單併入版面，並決定要向插件查詢與回報哪些項目。

use std::collections::{BTreeMap, BTreeSet};

use sf_protocol::{Availability, Catalog, Db, Fader, KnownRoute, Source, State, Watch};

use crate::Key;
use crate::core::{Core, Effect, Event};
use crate::layout::{
    FaderLayout, FaderSeen, GroupLayout, GroupSeen, Id, Layout, Level, Look, Screens, SourceLayout,
};
use crate::plugin::{Item, Kind, Listing};

/// 沒有自訂顏色時依序使用。
const PALETTE: [&str; 6] = [
    "#35e0c2", "#58a6ff", "#ffb454", "#ff7ad9", "#a78bfa", "#8fd14f",
];

impl Core {
    pub fn catalog(&self, plugin: &str) -> Option<&Catalog> {
        self.plugins.get(plugin).map(|plugin| &plugin.catalog)
    }

    /// 這次連線已經收過清單。
    pub fn is_listed(&self, plugin: &str) -> bool {
        self.plugins.get(plugin).is_some_and(|plugin| plugin.listed)
    }

    pub fn catalogs(&self) -> impl Iterator<Item = (&str, &Catalog)> {
        self.plugins
            .iter()
            .map(|(id, plugin)| (id.as_str(), &plugin.catalog))
    }

    /// 向插件要清單。同時只等一個，等待期間又需要時，收到回覆後再要一次。
    pub(crate) fn request_list(&mut self, name: &str) {
        let known: Vec<KnownRoute> = self
            .layout
            .faders
            .values()
            .filter(|fader| fader.plugin == name)
            .filter_map(|fader| {
                let group = self.layout.groups.get(&fader.group)?;
                let is_asked = group.listed && group.last.routable;
                Some(KnownRoute {
                    group: group.last.id.clone(),
                    source: fader.source.clone().filter(|_| is_asked)?,
                })
            })
            .collect();
        let tag = self.number();
        let Some(plugin) = self.plugins.get_mut(name).filter(|it| it.connected()) else {
            return;
        };
        if let Some(listing) = &mut plugin.listing {
            listing.again = true;
            return;
        }
        plugin.listing = Some(Listing {
            tag,
            known: known.clone(),
            again: false,
        });
        self.effects.push(Effect::List {
            plugin: name.to_owned(),
            tag,
            known,
        });
    }

    pub(crate) fn listed_reply(&mut self, name: &str, tag: u64, catalog: Catalog) {
        let Some(plugin) = self.plugins.get_mut(name) else {
            return;
        };
        let Some(listing) = plugin.listing.take_if(|listing| listing.tag == tag) else {
            return;
        };
        self.merge(name, catalog, &listing.known);
        if listing.again {
            self.request_list(name);
        }
    }

    /// `known` 是要這份清單時附上的推桿。
    fn merge(&mut self, name: &str, catalog: Catalog, known: &[KnownRoute]) {
        self.remember_toggled(name);
        let Some(plugin) = self.plugins.get_mut(name) else {
            return;
        };
        plugin.listed = true;
        self.layout_changed = true;
        self.merge_groups(name, &catalog);
        self.merge_sources(name, &catalog);
        let created = self.merge_faders(name, &catalog, known);
        self.finish_conversion(name, &catalog);
        if let Some(plugin) = self.plugins.get_mut(name) {
            plugin.catalog = catalog;
        }
        self.rebind(name, true);
        let items = self.plugins.get_mut(name).map(|plugin| &mut plugin.items);
        for item in items.into_iter().flat_map(BTreeMap::values_mut) {
            item.create |= item.strip.as_ref().is_some_and(|id| created.contains(id));
        }
    }

    fn merge_sources(&mut self, name: &str, catalog: &Catalog) {
        for source in &catalog.sources {
            let key = Key::new(name, &source.id);
            self.layout.sources.entry(key).or_default().last = source.clone();
        }
    }

    fn merge_groups(&mut self, name: &str, catalog: &Catalog) {
        // 舊版一定列出全部的輸出，所以這時多出來的是由同一個裝置分出來的
        let is_converting = catalog.groups.iter().any(|group| {
            let id = self.group_id(name, &group.id);
            let waiting = id.and_then(|id| self.layout.unconverted.get(&id));
            waiting == Some(&None) && group.availability.is_present()
        });
        let mut seen = BTreeSet::new();
        for group in &catalog.groups {
            let id = self.group_id(name, &group.id).unwrap_or_else(|| {
                let id = self.layout.new_id('g');
                self.layout.group_order.push(id.clone());
                let is_left_over = is_converting && group.routable;
                if is_left_over {
                    self.left_over.insert(id.clone());
                }
                let layout = GroupLayout {
                    plugin: name.to_owned(),
                    name: None,
                    seen: Screens::same(GroupSeen {
                        shown: is_left_over.then_some(false),
                        folded: false,
                    }),
                    layout_data: BTreeMap::new(),
                    order: Vec::new(),
                    last: group.clone(),
                    listed: true,
                };
                self.layout.groups.insert(id.clone(), layout);
                id
            });
            if let Some(layout) = self.layout.groups.get_mut(&id) {
                layout.last = group.clone();
            }
            seen.insert(id);
        }
        for (id, group) in &mut self.layout.groups {
            if group.plugin == name {
                group.listed = seen.contains(id);
            }
        }
    }

    /// 回傳要在軟體裡建立的推桿。
    fn merge_faders(
        &mut self,
        name: &str,
        catalog: &Catalog,
        known: &[KnownRoute],
    ) -> BTreeSet<Id> {
        let present = self.present_strips(name);
        let creating: BTreeSet<Id> = self
            .plugins
            .get(name)
            .into_iter()
            .flat_map(|plugin| plugin.items.values())
            .filter(|item| item.create)
            .filter_map(|item| item.strip.clone())
            .collect();
        let mut seen = BTreeSet::new();
        let mut created = BTreeSet::new();
        for fader in &catalog.faders {
            // 群組不在清單裡的推桿沒有地方顯示
            let Some(group) = self.group_id(name, &fader.group) else {
                continue;
            };
            let mut faders = self.layout.faders.iter();
            let own = faders
                .find(|(_, it)| it.plugin == name && it.group == group && it.source == fader.source)
                .map(|(id, _)| id.clone());
            let id = own.unwrap_or_else(|| {
                let id = self.layout.new_id('f');
                let mut layout = self.new_fader(name, &group, fader.source.as_deref());
                if self.layout.is_left_over(&group, fader.source.as_deref()) {
                    layout.seen = Screens::same(FaderSeen { shown: Some(false) });
                    self.left_over.insert(id.clone());
                }
                self.layout.faders.insert(id.clone(), layout);
                id
            });
            let is_known = known.iter().any(|route| {
                route.group == fader.group && fader.source.as_ref() == Some(&route.source)
            });
            // 剛新增的要等插件專程查過，之前的回覆可能是舊的
            if self.fresh.contains_key(&id) && !is_known {
                continue;
            }
            let created_by = self.fresh.remove(&id);
            if let Some(layout) = self.layout.faders.get_mut(&id) {
                layout.last = fader.clone();
                if fader.availability.is_present() {
                    layout.level.keep_only(&fader.volumes, &fader.mutes);
                    // 由 SoundFader 計算的總音量從 0 dB 開始，不會改變任何音量
                    if fader.source.is_none() && fader.volumes.is_empty() {
                        layout.level.db.get_or_insert(Db(0.0));
                    }
                    if fader.source.is_none() && fader.mutes.is_empty() {
                        layout.level.mute.get_or_insert(false);
                    }
                } else if let (Availability::Unlinked, Some(external)) =
                    (fader.availability, created_by)
                {
                    // 新路由先保持靜音，使用者才不會突然聽到聲音
                    layout.level = Level {
                        db: Some(Db(0.0)),
                        mute: Some(true),
                        ..Level::default()
                    };
                    layout.guarded = external;
                    created.insert(id.clone());
                }
                // 正在建立，還沒有結果
                if created.contains(&id) || creating.contains(&id) {
                    layout.last.availability = Availability::Active;
                }
            }
            self.layout.join(&group, &id);
            seen.insert(id);
        }
        let mut failed = Vec::new();
        for (id, fader) in &mut self.layout.faders {
            if fader.plugin != name {
                continue;
            }
            if seen.contains(id) || !self.fresh.contains_key(id) {
                fader.listed = seen.contains(id);
                continue;
            }
            // 專程查過卻沒有列出，或群組不在了
            let group = self.layout.groups.get(&fader.group);
            let is_waiting = group.is_some_and(|group| {
                let mut known = known.iter();
                group.listed
                    && known.all(|it| {
                        it.group != group.last.id || Some(&it.source) != fader.source.as_ref()
                    })
            });
            if !is_waiting {
                fader.last.availability = Availability::Unlinked;
                failed.push(id.clone());
            }
        }
        for fader in failed {
            self.fresh.remove(&fader);
            self.effects.push(Effect::Event(Event::FaderFailed {
                fader,
                plugin: name.to_owned(),
                reason: None,
            }));
        }
        self.release_absent(&present);
        created
    }

    /// 找完接通的路由後，之後才出現的就照常顯示。當時不在的來源等它回來再處理一次。
    fn finish_conversion(&mut self, name: &str, catalog: &Catalog) {
        if catalog.searching {
            return;
        }
        let groups = &self.layout.groups;
        let is_found = |group: &Id| {
            let group = groups.get(group).filter(|group| group.plugin == name);
            group.is_some_and(|group| group.listed && group.last.availability.is_present())
        };
        let mut has_finished = false;
        self.layout.unconverted.retain(|group, waiting| {
            if !is_found(group) {
                return true;
            }
            has_finished = true;
            let mut sources = catalog.sources.iter();
            let absent = sources.by_ref().filter(|source| {
                let is_waiting = waiting.as_ref().is_none_or(|it| it.contains(&source.id));
                is_waiting && !source.availability.is_present()
            });
            let absent: BTreeSet<String> = absent.map(|source| source.id.clone()).collect();
            let is_done = absent.is_empty();
            *waiting = Some(absent);
            !is_done
        });
        let Layout { faders, groups, .. } = &self.layout;
        let own = |id: &Id| {
            let fader = faders.get(id).map(|fader| &fader.plugin);
            let plugin = fader.or_else(|| groups.get(id).map(|group| &group.plugin));
            plugin.is_none_or(|plugin| plugin == name)
        };
        let found: Vec<Id> = if has_finished {
            self.left_over.extract_if(.., |id| own(id)).collect()
        } else {
            Vec::new()
        };
        if !found.is_empty() {
            self.effects.push(Effect::Event(Event::LeftOver {
                plugin: name.to_owned(),
                found,
            }));
        }
    }

    pub(crate) fn new_fader(
        &mut self,
        plugin: &str,
        group: &str,
        source: Option<&str>,
    ) -> FaderLayout {
        if let Some(source) = source {
            self.choose_tint(plugin, source);
        }
        FaderLayout {
            plugin: plugin.to_owned(),
            group: group.to_owned(),
            source: source.map(str::to_owned),
            look: Look::default(),
            seen: Screens::default(),
            slot: None,
            guarded: false,
            level: Level::default(),
            max_db: None,
            last: Fader::default(),
            listed: true,
        }
    }

    /// 同一個來源在每個群組用同一個顏色，第一次有推桿時決定。
    fn choose_tint(&mut self, plugin: &str, source: &str) {
        let colors = self.layout.sources.values();
        let used = colors.filter(|source| !source.tint.is_empty()).count();
        let own = self.layout.sources.entry(Key::new(plugin, source));
        // 清單沒有這個來源時，至少要能顯示代號
        let own = own.or_insert_with(|| SourceLayout {
            last: Source {
                id: source.to_owned(),
                name: source.into(),
                ..Source::default()
            },
            ..SourceLayout::default()
        });
        if own.tint.is_empty() {
            PALETTE[used % PALETTE.len()].clone_into(&mut own.tint);
        }
    }

    /// 插件的群組代號對應到版面的哪一個。
    pub fn group_id(&self, plugin: &str, id: &str) -> Option<Id> {
        self.layout
            .groups
            .iter()
            .find(|(_, group)| group.plugin == plugin && group.last.id == id)
            .map(|(id, _)| id.clone())
    }

    /// 這個插件目前可以調整的推桿。
    fn present_strips(&self, name: &str) -> BTreeSet<Id> {
        let faders = self.layout.faders.iter();
        faders
            .filter(|(id, fader)| fader.plugin == name && self.availability(id).is_present())
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// 推桿剛消失時解除它的獨奏、「按住」與拖曳。`present` 是改變前還在的。
    ///
    /// 再次出現時一律採用軟體目前的值，不套用記住的音量與靜音。
    fn release_absent(&mut self, present: &BTreeSet<Id>) {
        for id in present {
            if !self.availability(id).is_present() {
                self.release_strip(id);
            }
        }
    }

    /// 只更新狀態，不必重新取得清單。
    pub(crate) fn set_availability(&mut self, name: &str, state: &State) {
        if state.groups.is_empty() && state.sources.is_empty() && state.faders.is_empty() {
            return;
        }
        self.layout_changed = true;
        self.remember_toggled(name);
        let before = self.present_strips(name);
        for item in &state.groups {
            let mut groups = self.layout.groups.values_mut();
            if let Some(group) = groups.find(|it| it.plugin == name && it.last.id == item.id) {
                group.last.availability = item.availability;
            }
        }
        for item in &state.sources {
            let source = self.layout.sources.get_mut(&Key::new(name, &item.id));
            if let Some(source) = source {
                source.last.availability = item.availability;
            }
        }
        for item in &state.faders {
            let id = self.fader_id(name, &item.id);
            if let Some(fader) = id.and_then(|id| self.layout.faders.get_mut(&id)) {
                fader.last.availability = item.availability;
            }
        }
        self.release_absent(&before);
        if self.present_strips(name) != before {
            self.rebind(name, false);
        }
    }

    /// 重建項目與推桿的對應，並在需要時重新指定要回報的項目。
    pub(crate) fn rebind(&mut self, name: &str, watch: bool) {
        let Some(plugin) = self.plugins.get_mut(name) else {
            return;
        };
        let mut old = std::mem::take(&mut plugin.items);
        let read: BTreeSet<(Id, Kind)> = old
            .values()
            .filter(|item| item.actual.is_some())
            .filter_map(|item| Some((item.strip.clone()?, item.kind)))
            .collect();
        let mut items = BTreeMap::new();
        let mut keep = |id: &str, kind: Kind, strip: Option<&Id>| {
            if items.contains_key(id) {
                return;
            }
            let item = old
                .remove(id)
                .filter(|item| item.kind == kind && item.strip.as_ref() == strip)
                .unwrap_or_else(|| Item {
                    is_added: strip.is_some_and(|strip| read.contains(&(strip.clone(), kind))),
                    ..Item::new(kind, strip.cloned())
                });
            items.insert(id.to_owned(), item);
        };
        let faders = self.layout.faders.iter();
        let faders = faders.filter(|(_, fader)| fader.plugin == name);
        let faders = faders.map(|(id, _)| id);
        for id in faders.filter(|id| !self.fresh.contains_key(*id)) {
            for volume in self.volumes(id) {
                keep(volume, Kind::Volume, Some(id));
            }
            for mute in self.mutes(id) {
                keep(mute, Kind::Mute, Some(id));
            }
        }
        if let Some(plugin) = self.plugins.get(name) {
            for option in &plugin.catalog.options {
                keep(&option.id, Kind::Free, None);
            }
            for switch in &plugin.catalog.switches {
                keep(&switch.id, Kind::Free, None);
            }
        }
        // 推桿剛刪除，但恢復靜音的指令還沒確認
        for (id, mut item) in old {
            if item.kind != Kind::Free && item.pending.is_some() && !items.contains_key(&id) {
                item.strip = None;
                items.insert(id, item);
            }
        }
        for (id, item) in &mut items {
            if item.kind == Kind::Free && item.base.is_none() {
                item.base = self.saved_values.remove(&Key::new(name, id));
            }
        }
        if let Some(plugin) = self.plugins.get_mut(name) {
            plugin.items = items;
        }
        self.update_watch(name, watch);
    }

    /// 只查詢用到的項目，以及有人訂閱的電平。
    pub fn watch_meters(&mut self, meters: BTreeSet<Key>) {
        if self.meters == meters {
            return;
        }
        self.meters = meters;
        let names: Vec<String> = self.plugins.keys().cloned().collect();
        for name in names {
            self.update_watch(&name, false);
        }
    }

    fn update_watch(&mut self, name: &str, force: bool) {
        let Some(plugin) = self.plugins.get_mut(name) else {
            return;
        };
        if !plugin.connected() || !plugin.listed || plugin.watch.is_none() && !force {
            return;
        }
        let watch = Watch {
            items: plugin
                .items
                .iter()
                .filter(|(_, item)| item.kind == Kind::Free || item.strip.is_some())
                .map(|(id, _)| id.clone())
                .collect(),
            meters: self
                .meters
                .iter()
                .filter(|key| key.plugin == name)
                .map(|key| key.id.clone())
                .collect(),
        };
        if force || plugin.watch.as_ref() != Some(&watch) {
            plugin.watch = Some(watch.clone());
            self.effects.push(Effect::Watch {
                plugin: name.to_owned(),
                request: watch,
            });
        }
    }

    /// 使用這條路由的推桿；`own` 是正在變更來源的那一支，不算在內。
    pub(crate) fn route_user(&self, group: &str, source: &Key, own: Option<&str>) -> Option<Id> {
        let faders = self.layout.faders.iter();
        let mut others = faders.filter(|(id, _)| Some(id.as_str()) != own);
        let user =
            others.find(|(_, it)| it.group == group && it.source_key().as_ref() == Some(source));
        user.map(|(id, _)| id.clone())
    }

    /// 還沒取得路由就斷線：恢復後只查詢，不自動建立。
    pub(crate) fn forget_requests(&mut self, name: &str) {
        let faders = &self.layout.faders;
        self.fresh
            .retain(|id, _| faders.get(id).is_some_and(|fader| fader.plugin != name));
        if let Some(plugin) = self.plugins.get_mut(name) {
            plugin.listing = None;
        }
    }
}

/// 放回一支推桿前檢查：同一條路由是不是已經有推桿。
pub(crate) fn route_taken<'a>(layout: &'a Layout, id: &str) -> Option<&'a Id> {
    let fader = layout.faders.get(id)?;
    let mut others = layout.faders.iter().filter(|(other, _)| *other != id);
    let user = others.find(|(_, it)| it.is_same(fader));
    user.map(|(user, _)| user)
}
