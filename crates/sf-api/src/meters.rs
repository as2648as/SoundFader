//! 即時音量：不經過狀態快照，另外送一排數字，順序由對照表決定。

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use sf_core::{Core, Id, Key};
use sf_protocol::{Db, Meter};

use crate::ConnectionId;
use crate::view::source_meters;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MeterFormat {
    #[default]
    Json,
    Binary,
}

/// 每個數字屬於誰。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeterTable {
    pub version: u32,
    pub columns: Vec<Column>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Column {
    /// 推桿、群組或來源
    pub id: String,
    pub channel: usize,
}

#[derive(Clone, Debug)]
struct Subscription {
    faders: Vec<Id>,
    sources: Vec<Key>,
    format: MeterFormat,
    table: MeterTable,
    /// 每一欄用到的電平；一支推桿有多個來源時取最大值
    slots: Vec<Vec<usize>>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Meters {
    subscriptions: BTreeMap<ConnectionId, Subscription>,
    /// 插件與電平代號對應到 `levels` 的位置
    slots: HashMap<String, HashMap<String, usize>>,
    levels: Vec<f32>,
}

impl Meters {
    pub fn subscribe(
        &mut self,
        core: &mut Core,
        connection: ConnectionId,
        faders: Vec<Id>,
        sources: Vec<Key>,
        format: MeterFormat,
    ) -> MeterTable {
        // 版本繼續往上加，才不會把上一次訂閱的數字當成新的
        let version = self
            .subscriptions
            .get(&connection)
            .map_or(0, |old| old.table.version);
        let subscription = Subscription {
            faders,
            sources,
            format,
            table: MeterTable {
                version,
                columns: Vec::new(),
            },
            slots: Vec::new(),
        };
        self.subscriptions.insert(connection, subscription);
        self.rebuild(core);
        let Some(subscription) = self.subscriptions.get_mut(&connection) else {
            return MeterTable::default();
        };
        if subscription.table.version == version {
            subscription.table.version += 1;
        }
        subscription.table.clone()
    }

    pub fn unsubscribe(&mut self, core: &mut Core, connection: ConnectionId) {
        if self.subscriptions.remove(&connection).is_some() {
            self.rebuild(core);
        }
    }

    /// 推桿或路由有變時重建對照表，回傳有變的連線。
    pub fn rebuild(&mut self, core: &mut Core) -> Vec<(ConnectionId, MeterTable)> {
        if self.subscriptions.is_empty() && self.levels.is_empty() {
            return Vec::new();
        }
        let old_levels = std::mem::take(&mut self.levels);
        let old_slots = std::mem::take(&mut self.slots);
        let mut watched = BTreeSet::new();
        let mut changed = Vec::new();
        for (connection, subscription) in &mut self.subscriptions {
            let mut columns = Vec::new();
            let mut slots = Vec::new();
            let mut add = |id: &str, plugin: &str, channels: Vec<Vec<&str>>| {
                for (channel, meters) in channels.into_iter().enumerate() {
                    columns.push(Column {
                        id: id.to_owned(),
                        channel,
                    });
                    let mut column = Vec::with_capacity(meters.len());
                    for meter in meters {
                        watched.insert(Key::new(plugin, meter));
                        let known = self.slots.get(plugin).and_then(|slots| slots.get(meter));
                        let slot = known.copied().unwrap_or_else(|| {
                            let level = old_slots
                                .get(plugin)
                                .and_then(|slots| slots.get(meter))
                                .map_or(f32::NEG_INFINITY, |slot| old_levels[*slot]);
                            self.levels.push(level);
                            let slot = self.levels.len() - 1;
                            self.slots
                                .entry(plugin.to_owned())
                                .or_default()
                                .insert(meter.to_owned(), slot);
                            slot
                        });
                        column.push(slot);
                    }
                    slots.push(column);
                }
            };
            let layout = core.layout();
            for id in &subscription.faders {
                let plugin = layout
                    .faders
                    .get(id)
                    .map(|fader| &fader.plugin)
                    .or_else(|| layout.groups.get(id).map(|group| &group.plugin));
                if let Some(plugin) = plugin {
                    add(id, plugin, core.meters(id));
                }
            }
            for key in &subscription.sources {
                let source = core
                    .catalog(&key.plugin)
                    .and_then(|catalog| catalog.sources.iter().find(|source| source.id == key.id));
                if let Some(source) = source {
                    let channels = source_meters(source)
                        .iter()
                        .map(|meter| vec![meter.as_str()])
                        .collect();
                    add(&key.to_string(), &key.plugin, channels);
                }
            }
            subscription.slots = slots;
            if subscription.table.columns != columns {
                subscription.table.columns = columns;
                subscription.table.version += 1;
                changed.push((*connection, subscription.table.clone()));
            }
        }
        core.watch_meters(watched);
        changed
    }

    pub fn update(&mut self, plugin: &str, meter: &Meter) {
        let Some(slots) = self.slots.get(plugin) else {
            return;
        };
        for item in &meter.items {
            if let Some(slot) = slots.get(&item.id) {
                self.levels[*slot] = item.value.0 as f32;
            }
        }
    }

    /// 插件離線後不會再送電平，要自己歸零，音量表才不會停在最後的位置。
    pub fn silence(&mut self, plugin: &str) {
        for slot in self.slots.get(plugin).into_iter().flat_map(HashMap::values) {
            self.levels[*slot] = f32::NEG_INFINITY;
        }
    }

    pub fn subscribers(&self) -> impl Iterator<Item = (ConnectionId, MeterFormat)> {
        self.subscriptions
            .iter()
            .map(|(connection, subscription)| (*connection, subscription.format))
    }

    fn columns(&self, subscription: &Subscription) -> impl Iterator<Item = f32> {
        subscription.slots.iter().map(|slots| {
            slots
                .iter()
                .map(|slot| self.levels[*slot])
                .fold(f32::NEG_INFINITY, f32::max)
        })
    }

    /// 4 bytes 版本，後面每個聲道一個 f32，全部 little-endian。`frame` 會先清空，可以重複使用。
    pub fn binary(&self, connection: ConnectionId, frame: &mut Vec<u8>) -> bool {
        frame.clear();
        let Some(subscription) = self.subscriptions.get(&connection) else {
            return false;
        };
        frame.extend(subscription.table.version.to_le_bytes());
        for level in self.columns(subscription) {
            frame.extend(level.to_le_bytes());
        }
        true
    }

    pub fn levels(&self, connection: ConnectionId) -> Option<(u32, Vec<Db>)> {
        let subscription = self.subscriptions.get(&connection)?;
        let levels = self
            .columns(subscription)
            .map(|level| Db((f64::from(level) * 10.0).round() / 10.0))
            .collect();
        Some((subscription.table.version, levels))
    }
}
