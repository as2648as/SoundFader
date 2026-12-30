//! 把插件的清單併入版面，並決定要向插件查詢與回報哪些項目。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sf_protocol::{
    Availability, AvailabilityItem, Catalog, ChannelPair, Db, Fader, Resolve, Resolved, Text, Watch,
};

use crate::Key;
use crate::core::{Core, Effect, Event, ProbeResult};
use crate::layout::{FaderLayout, GroupLayout, Id, Layout, Level, Look, Origin};
use crate::plugin::{Item, Kind};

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
    Fader { id: Id, index: usize },
    Probe { ticket: u64, index: usize },
}

/// 軟體裡還沒有的路由項目。
#[derive(Clone, Debug, Default)]
pub(crate) struct Lacking {
    items: BTreeSet<String>,
    /// 插件無法回答
    failed: bool,
}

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
        self.merge_faders(name, &catalog);
        self.number_routes(name, &catalog);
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
            .filter(|(_, fader)| fader.plugin == name && !fader.routes().is_empty())
            .map(|(id, _)| id.clone())
            .collect();
        for id in &routed {
            self.resolve_fader(id);
        }
        if routed.is_empty() {
            self.rebind(name, true);
        }
    }

    /// 舊的存檔沒有記錄聲道的編號；來源的聲道改變時也要更新。
    fn number_routes(&mut self, name: &str, catalog: &Catalog) {
        for fader in self.layout.faders.values_mut() {
            if let Origin::Routes { routes } = &mut fader.origin
                && fader.plugin == name
            {
                for route in routes {
                    let mut sources = catalog.sources.iter();
                    if let Some(source) = sources.find(|source| source.id == route.source) {
                        route.number_channels(source);
                    }
                }
            }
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
                    hidden: None,
                    folded: false,
                    layout_data: BTreeMap::new(),
                    order: vec![id.clone()],
                    look: Look::default(),
                    slot: None,
                    level: Level::default(),
                    last: group.clone(),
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
        for (id, group) in &self.layout.groups {
            if group.plugin == name {
                if seen.contains(id) {
                    self.missing.remove(id);
                } else {
                    self.missing.insert(id.clone());
                }
            }
        }
    }

    fn merge_faders(&mut self, name: &str, catalog: &Catalog) {
        let mut seen = BTreeSet::new();
        for fader in &catalog.faders {
            // 群組不在清單裡的推桿沒有地方顯示
            let Some(group) = self.group_id(name, &fader.group) else {
                continue;
            };
            let known = self
                .layout
                .faders
                .iter()
                .find(|(_, layout)| {
                    layout.plugin == name
                        && matches!(&layout.origin, Origin::Listed { fader: old } if old.id == fader.id)
                })
                .map(|(id, _)| id.clone());
            let id = if let Some(id) = known {
                let gone = self.availability(&id) == Availability::Absent;
                if self
                    .layout
                    .faders
                    .get(&id)
                    .is_some_and(|old| old.group != group)
                {
                    // 換到別的群組時，獨奏不能帶過去，否則那一組會突然沒有聲音
                    self.release_strip(&id);
                    for kept in self.kept.iter_mut().filter(|kept| kept.prop.id == id) {
                        kept.moved = true;
                    }
                }
                self.missing.remove(&id);
                if let Some(layout) = self.layout.faders.get_mut(&id) {
                    layout.group.clone_from(&group);
                    layout.origin = Origin::Listed {
                        fader: Box::new(fader.clone()),
                    };
                }
                self.release_absent(&id, gone);
                id
            } else {
                let id = self.layout.new_id('f');
                let origin = Origin::Listed {
                    fader: Box::new(fader.clone()),
                };
                let layout = self.new_fader(name, &group, origin);
                self.layout.faders.insert(id.clone(), layout);
                id
            };
            self.join_group(&group, &id);
            seen.insert(id);
        }
        let gone: Vec<Id> = self
            .layout
            .faders
            .iter()
            .filter(|(id, fader)| {
                fader.plugin == name
                    && matches!(fader.origin, Origin::Listed { .. })
                    && !seen.contains(*id)
                    && !self.missing.contains(*id)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in gone {
            self.release_strip(&id);
            self.kept.retain(|kept| kept.prop.id != id);
            self.missing.insert(id);
        }
    }

    pub(crate) fn new_fader(&self, plugin: &str, group: &str, origin: Origin) -> FaderLayout {
        let mut fader = FaderLayout {
            plugin: plugin.to_owned(),
            group: group.to_owned(),
            origin,
            look: Look::default(),
            tint: String::new(),
            hidden: None,
            slot: None,
            guarded: false,
            level: Level::default(),
        };
        fader.tint = self.tint(&fader);
        fader
    }

    /// 同一個來源或程式在每個群組用同一個顏色。
    fn tint(&self, fader: &FaderLayout) -> String {
        fn origin(fader: &FaderLayout) -> Option<(&str, &str)> {
            let id = match &fader.origin {
                Origin::Listed { fader } => fader.identity.as_ref().unwrap_or(&fader.id),
                Origin::Routes { routes } => &routes.first()?.source,
            };
            Some((&fader.plugin, id))
        }
        let own = origin(fader);
        let mut others = BTreeSet::new();
        for other in self.layout.faders.values() {
            if origin(other) == own {
                return other.tint.clone();
            }
            others.insert(origin(other));
        }
        PALETTE[others.len() % PALETTE.len()].to_owned()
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

    /// 推桿剛消失時解除它的獨奏、「按住」與拖曳。`gone` 是之前就不在。
    ///
    /// 再次出現時一律採用軟體目前的值，不套用記住的音量與靜音。
    fn release_absent(&mut self, id: &str, gone: bool) {
        if !gone && self.availability(id) == Availability::Absent {
            self.release_strip(id);
        }
    }

    /// 回傳是否有變。
    pub(crate) fn set_availability(&mut self, name: &str, item: &AvailabilityItem) -> bool {
        let mut changed = false;
        for id in self.strips_with_part(name, &item.id) {
            let before = self.availability(&id);
            let Some(fader) = self.layout.faders.get_mut(&id) else {
                continue;
            };
            for part in fader.origin.parts_mut().filter(|part| part.id == item.id) {
                changed |= part.availability != item.availability;
                part.availability = item.availability;
            }
            self.release_absent(&id, before == Availability::Absent);
        }
        self.layout_changed |= changed;
        changed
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

    /// 向插件要這支推桿的每一條路由。
    pub(crate) fn resolve_fader(&mut self, id: &str) {
        let Some(fader) = self.layout.faders.get(id) else {
            return;
        };
        let Some(group) = self.layout.groups.get(&fader.group) else {
            return;
        };
        let plugin = fader.plugin.clone();
        let requests: Vec<Resolve> = fader
            .routes()
            .iter()
            .map(|route| Resolve {
                source: route.source.clone(),
                group: group.last.id.clone(),
                channels: route.channels.clone(),
            })
            .collect();
        self.lacking.remove(id);
        for (index, request) in requests.into_iter().enumerate() {
            let purpose = Purpose::Fader {
                id: id.to_owned(),
                index,
            };
            self.request_resolve(&plugin, request, purpose);
        }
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
                        !found.missing.is_empty()
                            || found.fader.availability != Availability::Absent
                    });
                    results[index].exists = found.map(|found| found.missing.is_empty());
                }
                self.finish_probe(ticket);
            }
            Purpose::Fader { id, index } => {
                self.store_route(&id, index, result);
                let waiting = self.resolving.values().any(|other| {
                    matches!(&other.purpose, Purpose::Fader { id: same, .. } if *same == id)
                });
                if !waiting {
                    self.route_ready(&id);
                }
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

    fn store_route(&mut self, id: &str, index: usize, result: Result<Resolved, Option<Text>>) {
        let Some(fader) = self.layout.faders.get_mut(id) else {
            return;
        };
        let plugin = fader.plugin.clone();
        let Origin::Routes { routes } = &mut fader.origin else {
            return;
        };
        let Some(route) = routes.get_mut(index) else {
            return;
        };
        let lacking = self.lacking.entry(id.to_owned()).or_default();
        match result {
            Ok(found) => {
                route.fader = Some(found.fader);
                lacking.items.extend(found.missing);
            }
            Err(reason) => {
                lacking.failed = true;
                if self.fresh.contains_key(id) {
                    self.effects.push(Effect::Event(Event::FaderFailed {
                        fader: id.to_owned(),
                        plugin,
                        reason,
                    }));
                }
            }
        }
    }

    /// 所有路由都有回覆：新增的推桿建立路由，其餘的只看軟體裡還在不在。
    fn route_ready(&mut self, id: &str) {
        let lacking = self.lacking.remove(id).unwrap_or_default();
        let Some(external) = self.fresh.remove(id) else {
            if lacking.items.is_empty() && !lacking.failed {
                self.missing.remove(id);
            } else if self.missing.insert(id.to_owned()) {
                self.release_strip(id);
            }
            return;
        };
        if lacking.failed {
            self.missing.insert(id.to_owned());
            return;
        }
        if shared_with(&self.layout, id).is_some() {
            let plugin = self.plugin_of(id).unwrap_or_default().to_owned();
            self.discard_fader(id);
            self.effects.push(Effect::Event(Event::FaderFailed {
                fader: id.to_owned(),
                plugin,
                reason: None,
            }));
            return;
        }
        self.missing.remove(id);
        if !lacking.items.is_empty()
            && let Some(fader) = self.layout.faders.get_mut(id)
        {
            // 新路由先保持靜音，使用者才不會突然聽到聲音
            fader.level.db = Some(Db(0.0));
            fader.level.mute = Some(true);
            fader.guarded = external;
            self.lacking.insert(id.to_owned(), lacking);
        }
    }

    /// 重建項目與推桿的對應，並在需要時重新指定要回報的項目。
    pub(crate) fn rebind(&mut self, name: &str, watch: bool) {
        let Some(plugin) = self.plugins.get_mut(name) else {
            return;
        };
        let copied = if watch {
            std::mem::take(&mut plugin.copied_mutes)
        } else {
            BTreeSet::new()
        };
        let known: BTreeSet<String> = if copied.is_empty() {
            BTreeSet::new()
        } else {
            plugin.items.keys().cloned().collect()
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
            for id in lacking.items {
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
        if !copied.is_empty() {
            let added = items.iter().filter(|(id, _)| !known.contains(*id));
            self.undo_copied_mutes(name, &copied, added);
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
                used_by: self.route_user(route, false),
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

    /// 已經使用這條路由的推桿。`strict` 只算確定重疊的；沒指定聲道時要等插件回覆才知道。
    pub(crate) fn route_user(&self, wanted: &RouteRequest, strict: bool) -> Option<Id> {
        user_of(&self.layout, wanted, strict).next().cloned()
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

/// 使用這條路由的推桿。
fn user_of<'a>(
    layout: &'a Layout,
    wanted: &'a RouteRequest,
    strict: bool,
) -> impl Iterator<Item = &'a Id> {
    let uses = move |fader: &FaderLayout| {
        fader.group == wanted.group
            && fader.routes().iter().any(|route| {
                wanted.source.is(&fader.plugin, &route.source)
                    && match (route.channels.is_empty(), wanted.channels.is_empty()) {
                        (true, true) => true,
                        (false, false) => route
                            .channels
                            .iter()
                            .any(|pair| wanted.channels.contains(pair)),
                        _ => !strict,
                    }
            })
    };
    let users = layout.faders.iter().filter(move |(_, fader)| uses(fader));
    users.map(|(id, _)| id)
}

/// 和這支推桿用到同一個項目的推桿；兩支推桿搶同一條路由會互相覆蓋。
fn shared_with<'a>(layout: &'a Layout, id: &str) -> Option<&'a Id> {
    fn items(fader: &FaderLayout) -> impl Iterator<Item = &String> {
        fader
            .origin
            .parts()
            .flat_map(|part: &Fader| part.volumes.iter().chain(&part.mutes))
    }
    let own = layout.faders.get(id)?;
    let mut others = layout.faders.iter().filter(|(other, _)| *other != id);
    others
        .find(|(_, fader)| {
            fader.plugin == own.plugin && items(fader).any(|item| items(own).any(|own| own == item))
        })
        .map(|(other, _)| other)
}

/// 放回一支推桿前檢查：它的路由已經被哪一支推桿使用。
pub(crate) fn route_taken<'a>(layout: &'a Layout, id: &str) -> Option<&'a Id> {
    let fader = layout.faders.get(id)?;
    let same_route = fader.routes().iter().find_map(|route| {
        let wanted = RouteRequest {
            group: fader.group.clone(),
            source: Key::new(&fader.plugin, &route.source),
            channels: route.channels.clone(),
        };
        let user = user_of(layout, &wanted, true).find(|user| *user != id)?;
        layout.faders.get_key_value(user).map(|(user, _)| user)
    });
    same_route.or_else(|| shared_with(layout, id))
}
