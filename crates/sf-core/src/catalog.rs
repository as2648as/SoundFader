//! 把插件的清單併入版面，並決定要向插件查詢與回報哪些項目。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sf_protocol::{
    Availability, Catalog, Channel, ChannelPair, Db, Fader, Resolve, Resolved, Source, State, Text,
    Watch,
};

use crate::Key;
use crate::core::{Core, Effect, Event, ProbeResult};
use crate::layout::{FaderLayout, GroupLayout, Id, Layout, Level, Look, SourceLayout};
use crate::plugin::{Item, Kind};

/// 相鄰的兩個聲道算一對，通常是左右聲道。
const STEREO: usize = 2;
/// 沒有自訂顏色時依序使用。
const PALETTE: [&str; 6] = [
    "#35e0c2", "#58a6ff", "#ffb454", "#ff7ad9", "#a78bfa", "#8fd14f",
];

/// 一條「來源 → 群組」。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteRequest {
    pub group: Id,
    pub source: Key,
    /// 沒寫時用第一對聲道
    #[serde(default)]
    pub channels: Vec<ChannelPair>,
}

/// 等待插件回覆的 `resolve`。
#[derive(Clone, Debug)]
pub(crate) struct Resolving {
    pub plugin: String,
    pub purpose: Purpose,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Purpose {
    Fader { id: Id },
    Probe { ticket: u64, index: usize },
}

/// 新增的推桿裡，軟體還沒有的路由項目。
pub(crate) type Lacking = BTreeSet<String>;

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

    pub(crate) fn merge(&mut self, name: &str, catalog: Catalog) {
        self.remember_toggled(name);
        let Some(plugin) = self.plugins.get_mut(name) else {
            return;
        };
        plugin.listed = true;
        self.layout_changed = true;
        self.merge_groups(name, &catalog);
        self.merge_sources(name, &catalog);
        self.merge_faders(name, &catalog);
        self.drop_old_hidden_items(name, &catalog);
        if let Some(plugin) = self.plugins.get_mut(name) {
            plugin.catalog = catalog;
        }

        self.resolving.retain(|_, resolving| {
            resolving.plugin != name || !matches!(resolving.purpose, Purpose::Fader { .. })
        });
        let routed: Vec<Id> = self
            .layout
            .faders
            .iter()
            .filter(|(_, fader)| fader.plugin == name && fader.is_routed())
            .map(|(id, _)| id.clone())
            .collect();
        for id in &routed {
            self.resolve_fader(id);
        }
        if routed.is_empty() {
            self.rebind(name, true);
        }
    }

    fn merge_sources(&mut self, name: &str, catalog: &Catalog) {
        for source in &catalog.sources {
            let key = Key::new(name, &source.id);
            self.layout.sources.entry(key).or_default().last = source.clone();
        }
    }

    fn merge_groups(&mut self, name: &str, catalog: &Catalog) {
        let mut seen = BTreeSet::new();
        for group in &catalog.groups {
            let id = self.group_id(name, &group.id).unwrap_or_else(|| {
                let id = self.layout.new_id('g');
                self.layout.group_order.push(id.clone());
                let layout = GroupLayout {
                    plugin: name.to_owned(),
                    name: None,
                    shown: None,
                    folded: false,
                    layout_data: BTreeMap::new(),
                    order: vec![id.clone()],
                    look: Look::default(),
                    slot: None,
                    level: Level::default(),
                    last: group.clone(),
                    listed: true,
                };
                self.layout.groups.insert(id.clone(), layout);
                id
            });
            if let Some(layout) = self.layout.groups.get_mut(&id) {
                layout.last = group.clone();
                if layout.host_master() {
                    // 第一次使用時總推桿是 0 dB，不會改變任何音量
                    layout.level.db.get_or_insert(Db(0.0));
                    layout.level.mute.get_or_insert(false);
                }
            }
            seen.insert(id);
        }
        for (id, group) in &mut self.layout.groups {
            if group.plugin == name {
                group.listed = seen.contains(id);
            }
        }
    }

    fn merge_faders(&mut self, name: &str, catalog: &Catalog) {
        let present = self.present_strips(name);
        let mut seen = BTreeSet::new();
        for fader in &catalog.faders {
            // 群組不在清單裡的推桿沒有地方顯示
            let Some(group) = self.group_id(name, &fader.group) else {
                continue;
            };
            let mut faders = self.layout.faders.iter();
            let known = faders
                .find(|(_, layout)| layout.is(name, &group, &fader.source, &fader.channels))
                .map(|(id, _)| id.clone());
            let id = known.unwrap_or_else(|| {
                let id = self.layout.new_id('f');
                let layout = self.new_fader(name, &group, &fader.source, fader.channels.clone());
                self.layout.faders.insert(id.clone(), layout);
                id
            });
            if let Some(layout) = self.layout.faders.get_mut(&id) {
                layout.last = fader.clone();
            }
            self.join_group(&group, &id);
            seen.insert(id);
        }
        for (id, fader) in &mut self.layout.faders {
            if fader.plugin == name && !fader.is_routed() {
                fader.listed = seen.contains(id);
            }
        }
        self.release_absent(&present);
    }

    pub(crate) fn new_fader(
        &mut self,
        plugin: &str,
        group: &str,
        source: &str,
        channels: Vec<ChannelPair>,
    ) -> FaderLayout {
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
        // 同一個來源在每個群組用同一個顏色
        if own.tint.is_empty() {
            PALETTE[used % PALETTE.len()].clone_into(&mut own.tint);
        }
        FaderLayout {
            plugin: plugin.to_owned(),
            group: group.to_owned(),
            source: source.to_owned(),
            channels,
            look: Look::default(),
            shown: None,
            slot: None,
            guarded: false,
            level: Level::default(),
            last: Fader::default(),
            listed: true,
        }
    }

    /// 放進群組的順序；曾經在這裡時回到原位，新的排在總推桿前面。
    pub(crate) fn join_group(&mut self, group: &str, id: &Id) {
        if let Some(layout) = self.layout.groups.get_mut(group)
            && !layout.order.contains(id)
        {
            let end = layout.order.len();
            let master_last = layout.order.last().is_some_and(|last| last == group);
            layout
                .order
                .insert(end - usize::from(master_last), id.clone());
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

    /// 這個插件目前可以調整的推桿與總推桿。
    fn present_strips(&self, name: &str) -> BTreeSet<Id> {
        let faders = self.layout.faders.iter();
        let faders = faders.map(|(id, fader)| (id, &fader.plugin));
        let groups = self.layout.groups.iter();
        let strips = faders.chain(groups.map(|(id, group)| (id, &group.plugin)));
        strips
            .filter(|(id, plugin)| *plugin == name && self.availability(id).is_present())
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

    fn request_resolve(&mut self, plugin: &str, request: Resolve, purpose: Purpose) {
        let tag = self.number();
        self.resolving.insert(
            tag,
            Resolving {
                plugin: plugin.to_owned(),
                purpose,
            },
        );
        self.effects.push(Effect::Resolve {
            plugin: plugin.to_owned(),
            tag,
            request,
        });
    }

    /// 向插件要這支推桿的路由。
    pub(crate) fn resolve_fader(&mut self, id: &str) {
        let Some(fader) = self.layout.faders.get(id) else {
            return;
        };
        let Some(group) = self.layout.groups.get(&fader.group) else {
            return;
        };
        let plugin = fader.plugin.clone();
        let request = Resolve {
            source: fader.source.clone(),
            group: group.last.id.clone(),
            channels: fader.channels.clone(),
        };
        self.lacking.remove(id);
        let purpose = Purpose::Fader { id: id.to_owned() };
        self.request_resolve(&plugin, request, purpose);
    }

    pub(crate) fn resolved(&mut self, tag: u64, result: Result<Resolved, Option<Text>>) {
        let Some(resolving) = self.resolving.remove(&tag) else {
            return;
        };
        match resolving.purpose {
            Purpose::Probe { ticket, index } => {
                if let Some(results) = self.probes.get_mut(&ticket) {
                    // 裝置不在時軟體無法回答，不能當成已經接通
                    let found = result.ok().filter(|found| {
                        !found.missing.is_empty() || found.fader.availability.is_present()
                    });
                    results[index].exists = found.map(|found| found.missing.is_empty());
                }
                self.finish_probe(ticket);
            }
            Purpose::Fader { id } => {
                self.route_ready(&id, result);
                let busy = self.resolving.values().any(|other| {
                    other.plugin == resolving.plugin
                        && matches!(other.purpose, Purpose::Fader { .. })
                });
                if !busy {
                    self.rebind(&resolving.plugin, true);
                }
            }
        }
    }

    /// 新增的推桿建立路由，其餘的只看軟體裡還在不在。
    fn route_ready(&mut self, id: &str, result: Result<Resolved, Option<Text>>) {
        let created_by = self.fresh.remove(id);
        let was_present = self.availability(id).is_present();
        if let Some(plugin) = self.plugin_of(id).map(str::to_owned) {
            self.remember_toggled(&plugin);
        }
        let Some(fader) = self.layout.faders.get_mut(id) else {
            return;
        };
        match result {
            Ok(Resolved {
                fader: last,
                missing,
            }) => {
                fader.last = last;
                if missing.is_empty() {
                    // 已經接通，或裝置不在而查不到
                } else if let Some(external) = created_by {
                    // 新路由先保持靜音，使用者才不會突然聽到聲音
                    fader.level.db = Some(Db(0.0));
                    fader.level.mute = Some(true);
                    fader.guarded = external;
                    self.lacking
                        .insert(id.to_owned(), missing.into_iter().collect());
                } else {
                    fader.last.availability = Availability::Unlinked;
                }
            }
            Err(reason) => {
                fader.last.availability = Availability::Unlinked;
                if created_by.is_some() {
                    let plugin = fader.plugin.clone();
                    self.effects.push(Effect::Event(Event::FaderFailed {
                        fader: id.to_owned(),
                        plugin,
                        reason,
                    }));
                }
            }
        }
        if was_present && !self.availability(id).is_present() {
            self.release_strip(id);
        }
    }

    /// 重建項目與推桿的對應，並在需要時重新指定要回報的項目。
    pub(crate) fn rebind(&mut self, name: &str, watch: bool) {
        let Some(plugin) = self.plugins.get_mut(name) else {
            return;
        };
        let mut old = std::mem::take(&mut plugin.items);
        let mut items = BTreeMap::new();
        let mut keep = |id: &str, kind: Kind, strip: Option<&Id>| {
            if items.contains_key(id) {
                return;
            }
            let item = old
                .remove(id)
                .filter(|item| item.kind == kind && item.strip.as_ref() == strip)
                .unwrap_or_else(|| Item::new(kind, strip.cloned()));
            items.insert(id.to_owned(), item);
        };
        for (id, strip_plugin) in self
            .layout
            .faders
            .iter()
            .map(|(id, fader)| (id, &fader.plugin))
            .chain(
                self.layout
                    .groups
                    .iter()
                    .map(|(id, group)| (id, &group.plugin)),
            )
        {
            if strip_plugin == name && !self.fresh.contains_key(id) {
                for volume in self.volumes(id) {
                    keep(volume, Kind::Volume, Some(id));
                }
                for mute in self.mutes(id) {
                    keep(mute, Kind::Mute, Some(id));
                }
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
        for (strip, lacking) in std::mem::take(&mut self.lacking) {
            let is_ours = self.plugin_of(&strip) == Some(name);
            if !is_ours || self.fresh.contains_key(&strip) {
                self.lacking.insert(strip, lacking);
                continue;
            }
            for id in lacking {
                if let Some(item) = items.get_mut(&id)
                    && item.strip.as_ref() == Some(&strip)
                {
                    item.create = true;
                }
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

    /// 查詢路由是否已經存在，不改變軟體。結果用 [`Event::Probed`] 回報。
    pub fn probe(&mut self, ticket: u64, routes: &[RouteRequest]) {
        let results = routes
            .iter()
            .map(|route| ProbeResult {
                exists: None,
                used_by: self.route_user(route, None),
            })
            .collect();
        self.probes.insert(ticket, results);
        for (index, route) in routes.iter().enumerate() {
            let Some(group) = self.layout.groups.get(&route.group) else {
                continue;
            };
            if group.plugin != route.source.plugin
                || self
                    .plugins
                    .get(&group.plugin)
                    .is_none_or(|plugin| !plugin.connected())
            {
                continue;
            }
            let request = Resolve {
                source: route.source.id.clone(),
                group: group.last.id.clone(),
                channels: route.channels.clone(),
            };
            let plugin = group.plugin.clone();
            self.request_resolve(&plugin, request, Purpose::Probe { ticket, index });
        }
        self.finish_probe(ticket);
    }

    fn finish_probe(&mut self, ticket: u64) {
        let waiting = self.resolving.values().any(
            |other| matches!(other.purpose, Purpose::Probe { ticket: same, .. } if same == ticket),
        );
        if !waiting && let Some(results) = self.probes.remove(&ticket) {
            self.effects
                .push(Effect::Event(Event::Probed { ticket, results }));
        }
    }

    /// 已經使用這條路由的推桿；兩支推桿搶同一條路由會互相覆蓋。
    /// `own` 是正在變更來源的那一支，不算在內。
    pub(crate) fn route_user(&self, wanted: &RouteRequest, own: Option<&str>) -> Option<Id> {
        let channels = self.channels_of(wanted);
        let (source, group) = (&wanted.source, &wanted.group);
        let faders = self.layout.faders.iter();
        let mut others = faders.filter(|(id, _)| Some(id.as_str()) != own);
        let user = others.find(|(_, it)| overlaps(it, source, group, &channels));
        user.map(|(id, _)| id.clone())
    }

    /// 沒指定聲道時用第一對：單聲道接到左右兩邊，其他的左對左、右對右。
    pub(crate) fn channels_of(&self, wanted: &RouteRequest) -> Vec<ChannelPair> {
        if !wanted.channels.is_empty() {
            return wanted.channels.clone();
        }
        let source = self.layout.sources.get(&wanted.source);
        let group = self.layout.groups.get(&wanted.group);
        let Some((source, group)) = source.zip(group) else {
            return Vec::new();
        };
        let first = |channels: &[Channel]| -> Vec<String> {
            let first = channels.iter().take(STEREO);
            first.map(|channel| channel.id.clone()).collect()
        };
        let (from, to) = (first(&source.last.channels), first(&group.last.channels));
        let count = if to.is_empty() {
            0
        } else {
            from.len().max(to.len())
        };
        let pairs = (0..count).filter_map(|at| {
            Some(ChannelPair {
                from: from.get(at).or(from.first())?.clone(),
                to: to.get(at).or(to.first())?.clone(),
            })
        });
        pairs.collect()
    }

    /// 插件不在了，等待中的查詢不會有回覆。
    pub(crate) fn forget_requests(&mut self, name: &str) {
        let mut tickets = Vec::new();
        self.resolving.retain(|_, resolving| {
            if resolving.plugin != name {
                return true;
            }
            match &resolving.purpose {
                Purpose::Probe { ticket, .. } => tickets.push(*ticket),
                // 還沒取得路由就斷線：恢復後只查詢，不自動建立
                Purpose::Fader { id, .. } => {
                    self.fresh.remove(id);
                    self.lacking.remove(id);
                }
            }
            false
        });
        for ticket in tickets {
            self.finish_probe(ticket);
        }
    }
}

/// 這支推桿用到其中任何一條路由。
fn overlaps(fader: &FaderLayout, source: &Key, group: &str, channels: &[ChannelPair]) -> bool {
    fader.group == group
        && source.is(&fader.plugin, &fader.source)
        && fader.channels.iter().any(|pair| channels.contains(pair))
}

/// 放回一支推桿前檢查：它的路由已經被哪一支推桿使用。
pub(crate) fn route_taken<'a>(layout: &'a Layout, id: &str) -> Option<&'a Id> {
    let fader = layout.faders.get(id)?;
    let source = fader.source_key();
    let mut others = layout.faders.iter().filter(|(other, _)| *other != id);
    let user = others.find(|(_, it)| overlaps(it, &source, &fader.group, &fader.channels));
    user.map(|(user, _)| user)
}
