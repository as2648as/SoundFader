//! 狀態快照：畫面、AI 與遠端看到的內容。

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value as Json, json};
use sf_core::{Core, FaderLayout, Id, Key, Lamp, Layout, Pad, Phase, SourceLayout, Title};
use sf_protocol::{
    Ability, Availability, Catalog, ChannelPair, Db, ItemMark, Label, Range, SettingValues, Text,
    Value,
};

use crate::api::PluginInfo;
use crate::message::Message;
use crate::module::{ModuleState, ModuleView};
use crate::page::PageView;
use crate::settings::{AccessLevel, Settings};
use crate::update::UpdateView;
use crate::{ApiError, ConnectionId, Say};

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub plugins: BTreeMap<String, PluginView>,
    pub groups: BTreeMap<Id, GroupView>,
    pub faders: BTreeMap<Id, FaderView>,
    pub pads: BTreeMap<Id, PadView>,
    pub options: BTreeMap<String, OptionView>,
    pub switches: BTreeMap<String, SwitchView>,
    pub commands: BTreeMap<String, CommandView>,
    pub messages: BTreeMap<String, Message>,
    pub group_order: Vec<Id>,
    /// 總覽的各種排法存的共用內容
    pub layout_shared: BTreeMap<String, Json>,
    pub scenes: Vec<SceneView>,
    pub sources: Vec<SourceView>,
    pub settings: Settings,
    pub access: BTreeMap<String, AccessLevel>,
    pub update: UpdateView,
    /// 編輯版面的修改還可以復原幾步；離開編輯後仍保留到程式關閉
    pub undo_steps: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginView {
    pub id: String,
    pub name: Say,
    pub version: String,
    pub builtin: bool,
    pub order: usize,
    pub enabled: bool,
    pub provides: Vec<Ability>,
    pub state: PluginState,
    pub reason: Option<Say>,
    pub warning: bool,
    /// 這次連線已經收過清單；之前還不知道有哪些輸出與來源
    pub listed: bool,
    /// 正在尋找已經接通的路由
    pub searching: bool,
    /// 提供的排法、推桿樣式與小工具；沒有這種能力時是 `None`
    pub layouts: Option<ModuleView>,
    pub styles: Option<ModuleView>,
    pub widgets: Option<ModuleView>,
    #[serde(flatten)]
    pub page: PageView,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PluginState {
    Disabled,
    /// 使用中，而且沒有要連線的軟體，例如只有排法的插件。這種插件只有停用、使用中與失敗
    Active,
    Starting,
    Connected,
    Offline,
    Restarting,
    Failed,
    Incompatible,
}

impl From<Phase> for PluginState {
    fn from(phase: Phase) -> Self {
        match phase {
            Phase::Disabled => Self::Disabled,
            Phase::Starting => Self::Starting,
            Phase::Connected => Self::Connected,
            Phase::Offline => Self::Offline,
            Phase::Restarting => Self::Restarting,
            Phase::Failed => Self::Failed,
            Phase::Incompatible => Self::Incompatible,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupView {
    pub id: Id,
    pub plugin: String,
    pub name: Option<String>,
    pub default_name: Say,
    pub icon: Option<IconView>,
    pub hidden: bool,
    pub folded: bool,
    /// 總覽的各種排法替這個群組存的內容
    pub layout_data: BTreeMap<String, Json>,
    pub listed: bool,
    pub availability: Availability,
    pub online: bool,
    pub faders: Vec<Id>,
    pub channels: Vec<ChannelView>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ChannelView {
    pub id: String,
    pub name: Say,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum IconView {
    Builtin { builtin: String },
    Plugin { plugin: String, id: String },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FaderView {
    pub id: Id,
    pub group: Id,
    pub plugin: String,
    pub master: bool,
    pub name: Option<String>,
    pub default_names: Vec<Say>,
    pub color: String,
    pub icon: Option<IconView>,
    pub title: Option<Title>,
    /// 單獨指定的樣式；`None` 是跟著全部推桿
    pub style: Option<String>,
    pub db: Option<Db>,
    pub display: Option<Say>,
    pub range: Option<RangeView>,
    pub mute: Option<bool>,
    pub solo: bool,
    pub silent: bool,
    pub enabled: bool,
    pub availability: Availability,
    pub hidden: bool,
    pub listed: bool,
    pub slot: Option<usize>,
    pub identity: Option<String>,
    pub removable: bool,
    pub routes: Vec<RouteView>,
    pub bound: bool,
    pub channels: usize,
    pub held_by: Option<String>,
    pub guarded: bool,
    /// VST 完成前固定是直通
    pub path: &'static str,
    pub effects: [Json; 0],
}

/// 協定的 `Range` 在負無限大時會省略 `min`，介面需要固定有兩個值。
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct RangeView {
    pub min: Db,
    pub max: Db,
}

impl From<Range> for RangeView {
    fn from(range: Range) -> Self {
        Self {
            min: range.min,
            max: range.max,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RouteView {
    pub source: String,
    pub channels: Vec<ChannelPair>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PadView {
    pub id: Id,
    #[serde(flatten)]
    pub pad: Pad,
    pub lamp: LampView,
    pub current: Option<usize>,
    pub armed: bool,
    pub enabled: bool,
    pub risky: bool,
    pub broken: Vec<BrokenView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LampView {
    None,
    Off,
    Half,
    On,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BrokenView {
    pub option: Option<usize>,
    pub action: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionView {
    pub id: String,
    pub plugin: String,
    pub name: Say,
    pub items: Vec<OptionItemView>,
    pub value: Option<String>,
    pub pending: bool,
    pub targets: Vec<Id>,
    pub in_title: bool,
    pub short_name: Option<Say>,
    pub icon: Option<IconView>,
    pub accent: bool,
    pub display_set: Option<DisplaySetView>,
    pub moves: bool,
    pub risky: bool,
    pub enabled: bool,
}

/// `id` 相同的選項共用一份「要顯示哪些項目」。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DisplaySetView {
    pub id: String,
    pub label: Say,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionItemView {
    pub id: String,
    pub name: Say,
    pub short_name: Option<Say>,
    pub off: bool,
    /// 不列在選單；使用中的一律是 `false`
    pub hidden: bool,
    /// 設定成列在選單；使用中的即使是 `false` 也會顯示
    pub listed: bool,
    pub note: Option<Say>,
    /// 目前的狀態標示，例如需要授權；仍可選擇
    pub mark: Option<ItemMarkView>,
    /// 這一項代表的群組；那個群組會直接顯示這一項
    pub group: Option<Id>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ItemMarkView {
    pub label: Say,
    pub body: Option<Say>,
    /// 用 `command.run` 執行的指令
    pub command: Option<MarkCommandView>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MarkCommandView {
    pub id: String,
    pub name: Say,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SwitchView {
    pub id: String,
    pub plugin: String,
    pub name: Say,
    pub on: Option<bool>,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CommandView {
    pub id: String,
    pub plugin: String,
    pub name: Say,
    pub risky: bool,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SceneView {
    pub id: Id,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SourceView {
    pub id: String,
    pub plugin: String,
    pub name: Say,
    pub channels: Vec<ChannelView>,
    pub meters: usize,
}

pub(crate) struct Inputs<'a> {
    pub core: &'a Core,
    pub plugins: &'a BTreeMap<String, PluginInfo>,
    pub enabled: &'a BTreeSet<String>,
    pub modules: &'a BTreeMap<(String, Ability), ModuleView>,
    pub configured: &'a BTreeMap<String, SettingValues>,
    /// 啟動時不接受設定的插件，以及它說明的原因
    pub refused: &'a BTreeMap<String, Option<Text>>,
    pub searching: &'a BTreeSet<String>,
    pub messages: &'a BTreeMap<String, Message>,
    pub settings: &'a Settings,
    pub access: &'a BTreeMap<String, AccessLevel>,
    pub update: UpdateView,
    pub undo_steps: usize,
    /// 連線的名稱，用來顯示誰正在拖曳
    pub clients: &'a dyn Fn(ConnectionId) -> Option<String>,
}

impl Snapshot {
    pub(crate) fn build(from: &Inputs) -> Self {
        let core = from.core;
        let layout = core.layout();
        let online = |plugin: &str| core.phase(plugin) == Phase::Connected;
        // 停用的插件不顯示；版面仍保留，重新啟用時恢復
        let shown = |plugin: &str| from.enabled.contains(plugin);
        let mut snapshot = Self {
            messages: from.messages.clone(),
            settings: from.settings.clone(),
            access: from.access.clone(),
            update: from.update.clone(),
            undo_steps: from.undo_steps,
            ..Self::default()
        };

        for (id, info) in from.plugins {
            let enabled = shown(id);
            let module = |ability: Ability| {
                let view = from.modules.get(&(id.clone(), ability)).cloned();
                let provides = info.provides.contains(&ability);
                provides.then(|| view.unwrap_or_default())
            };
            let [layouts, styles, widgets] =
                [Ability::Layouts, Ability::Styles, Ability::Widgets].map(module);
            let is_failed = [&layouts, &styles, &widgets]
                .into_iter()
                .flatten()
                .any(|module| module.state == ModuleState::Failed);
            let view = PluginView {
                id: id.clone(),
                name: info.say_name(),
                version: info.version.clone(),
                builtin: info.builtin,
                order: info.order,
                enabled,
                provides: info.provides.clone(),
                state: match (enabled, info.has_device()) {
                    (false, _) => PluginState::Disabled,
                    (true, true) => core.phase(id).into(),
                    (true, false) if is_failed => PluginState::Failed,
                    (true, false) => PluginState::Active,
                },
                reason: core.reason(id).map(|reason| Say::plugin_text(id, reason)),
                warning: core
                    .notices(id)
                    .any(|notice| notice.level == sf_protocol::Level::Warning),
                listed: core.is_listed(id),
                searching: from.searching.contains(id),
                layouts,
                styles,
                widgets,
                page: core
                    .page(id)
                    .map(|(info, form)| {
                        PageView::new(
                            id,
                            info,
                            form,
                            from.configured.get(id),
                            from.refused.get(id),
                        )
                    })
                    .unwrap_or_default(),
            };
            snapshot.plugins.insert(id.clone(), view);
        }

        for (id, group) in layout
            .groups
            .iter()
            .filter(|(_, group)| shown(&group.plugin))
        {
            let state = core.strip(id);
            let icon = builtin_icon(group.look.icon.as_ref())
                .or_else(|| plugin_icon(&group.plugin, group.last.icon.as_ref()));
            let view = GroupView {
                id: id.clone(),
                plugin: group.plugin.clone(),
                name: group.name.clone(),
                default_name: Say::label(&group.plugin, &group.last.name),
                icon: icon.clone(),
                hidden: state.hidden,
                folded: group.folded,
                layout_data: group.layout_data.clone(),
                listed: state.listed,
                availability: state.availability,
                online: online(&group.plugin),
                faders: core.strip_order(id),
                channels: channels(&group.plugin, &group.last.channels),
            };
            if group.last.master.is_some() {
                let master = FaderView {
                    master: true,
                    name: group.look.name.clone(),
                    color: group
                        .look
                        .color
                        .clone()
                        .unwrap_or_else(|| "#dfe6f2".to_owned()),
                    icon,
                    title: group.look.title,
                    style: group.look.style.clone(),
                    slot: group.slot,
                    ..strip_view(from, id, id, &group.plugin)
                };
                snapshot.faders.insert(id.clone(), master);
            }
            snapshot.groups.insert(id.clone(), view);
        }
        let (hidden, order): (Vec<_>, Vec<_>) = layout
            .group_order
            .iter()
            .filter(|id| snapshot.groups.get(*id).is_some_and(|group| group.listed))
            .cloned()
            .partition(|id| snapshot.groups[id].hidden);
        snapshot.group_order = order.into_iter().chain(hidden).collect();
        snapshot.layout_shared = layout.layout_shared.clone();

        for (id, fader) in layout
            .faders
            .iter()
            .filter(|(_, fader)| shown(&fader.plugin))
        {
            snapshot
                .faders
                .insert(id.clone(), fader_view(from, id, fader));
        }

        for (id, pad) in &layout.pads {
            let Some(state) = core.pad(id) else { continue };
            let view = PadView {
                id: id.clone(),
                pad: pad.clone(),
                lamp: match state.lamp {
                    Lamp::None => LampView::None,
                    Lamp::Off => LampView::Off,
                    Lamp::Half => LampView::Half,
                    Lamp::On => LampView::On,
                },
                current: state.current,
                armed: state.armed,
                enabled: state.enabled,
                risky: state.risky,
                broken: state
                    .broken
                    .into_iter()
                    .map(|(option, action)| BrokenView { option, action })
                    .collect(),
            };
            snapshot.pads.insert(id.clone(), view);
        }

        snapshot.scenes = layout
            .scene_order
            .iter()
            .filter_map(|id| {
                Some(SceneView {
                    id: id.clone(),
                    name: layout.scenes.get(id)?.name.clone(),
                })
            })
            .collect();

        for (plugin, catalog) in core.catalogs().filter(|(plugin, _)| shown(plugin)) {
            for option in &catalog.options {
                let key = Key::new(plugin, &option.id);
                let tuning = core.tuning(&key);
                let id = key.to_string();
                let view = OptionView {
                    id: id.clone(),
                    plugin: plugin.to_owned(),
                    name: Say::label(plugin, &option.name),
                    items: option
                        .items
                        .iter()
                        .map(|item| {
                            let say = |label: &Label| Say::label(plugin, label);
                            let listed = core.is_item_listed(&key, &item.id);
                            let in_use = matches!(&tuning.value, Some(Value::Choice(value)) if *value == item.id);
                            let mark = item.mark.as_ref();
                            OptionItemView {
                                id: item.id.clone(),
                                name: say(&item.name),
                                short_name: item.short_name.as_ref().map(say),
                                off: item.off,
                                hidden: !listed && !in_use,
                                listed,
                                note: item.note.as_ref().map(say),
                                mark: mark
                                    .filter(|_| core.is_item_marked(plugin, option, item))
                                    .map(|mark| mark_view(plugin, catalog, mark)),
                                group: item
                                    .group
                                    .as_ref()
                                    .and_then(|group| core.group_id(plugin, group))
                                    .filter(|group| snapshot.groups.contains_key(group)),
                            }
                        })
                        .collect(),
                    value: match tuning.value {
                        Some(Value::Choice(item)) => Some(item),
                        _ => None,
                    },
                    pending: tuning.pending,
                    targets: core
                        .scope_strips(plugin, &option.scope)
                        .into_iter()
                        .filter(|id| {
                            let is_shown = snapshot.faders.contains_key(id)
                                || snapshot.groups.contains_key(id);
                            is_shown && core.listed(id)
                        })
                        .collect(),
                    in_title: option.in_title,
                    short_name: option
                        .short_name
                        .as_ref()
                        .map(|name| Say::label(plugin, name)),
                    icon: plugin_icon(plugin, option.icon.as_ref()),
                    accent: option.accent,
                    display_set: option.display_set.as_ref().map(|set| DisplaySetView {
                        id: Key::new(plugin, &set.id).to_string(),
                        label: Say::label(plugin, &set.label),
                    }),
                    moves: option.moves,
                    risky: option.risky,
                    enabled: tuning.ready,
                };
                snapshot.options.insert(id, view);
            }
            for switch in &catalog.switches {
                let key = Key::new(plugin, &switch.id);
                let tuning = core.tuning(&key);
                let id = key.to_string();
                let view = SwitchView {
                    id: id.clone(),
                    plugin: plugin.to_owned(),
                    name: Say::label(plugin, &switch.name),
                    on: match tuning.value {
                        Some(Value::Switch(on)) => Some(on),
                        _ => None,
                    },
                    enabled: tuning.ready,
                };
                snapshot.switches.insert(id, view);
            }
            for command in &catalog.commands {
                let id = Key::new(plugin, &command.id).to_string();
                let view = CommandView {
                    id: id.clone(),
                    plugin: plugin.to_owned(),
                    name: Say::label(plugin, &command.name),
                    risky: command.risky,
                    enabled: online(plugin),
                };
                snapshot.commands.insert(id, view);
            }
            snapshot
                .sources
                .extend(routable(catalog).map(|source| SourceView {
                    id: Key::new(plugin, &source.id).to_string(),
                    plugin: plugin.to_owned(),
                    name: Say::label(plugin, &source.name),
                    channels: channels(plugin, &source.channels),
                    meters: source.meters.len(),
                }));
        }
        snapshot
    }

    pub(crate) fn json(&self, rev: u64) -> Result<Json, ApiError> {
        let mut json = serde_json::to_value(self).map_err(ApiError::invalid)?;
        json["rev"] = rev.into();
        Ok(json)
    }

    /// 只列出有變的部分；沒有變化時是 `None`。
    pub(crate) fn changes(&self, old: &Self) -> Result<Option<Json>, serde_json::Error> {
        fn entries<T: PartialEq + Serialize>(
            state: &mut Map<String, Json>,
            name: &str,
            old: &BTreeMap<String, T>,
            new: &BTreeMap<String, T>,
        ) -> Result<(), serde_json::Error> {
            let mut changed = Map::new();
            for (id, value) in new {
                if old.get(id) != Some(value) {
                    changed.insert(id.clone(), serde_json::to_value(value)?);
                }
            }
            for id in old.keys().filter(|id| !new.contains_key(*id)) {
                changed.insert(id.clone(), Json::Null);
            }
            if !changed.is_empty() {
                state.insert(name.to_owned(), Json::Object(changed));
            }
            Ok(())
        }
        fn whole<T: PartialEq + Serialize>(
            state: &mut Map<String, Json>,
            name: &str,
            old: &T,
            new: &T,
        ) -> Result<(), serde_json::Error> {
            if old != new {
                state.insert(name.to_owned(), serde_json::to_value(new)?);
            }
            Ok(())
        }
        let mut state = Map::new();
        entries(&mut state, "plugins", &old.plugins, &self.plugins)?;
        entries(&mut state, "groups", &old.groups, &self.groups)?;
        entries(&mut state, "faders", &old.faders, &self.faders)?;
        entries(&mut state, "pads", &old.pads, &self.pads)?;
        entries(&mut state, "options", &old.options, &self.options)?;
        entries(&mut state, "switches", &old.switches, &self.switches)?;
        entries(&mut state, "commands", &old.commands, &self.commands)?;
        entries(&mut state, "messages", &old.messages, &self.messages)?;
        whole(
            &mut state,
            "groupOrder",
            &old.group_order,
            &self.group_order,
        )?;
        whole(
            &mut state,
            "layoutShared",
            &old.layout_shared,
            &self.layout_shared,
        )?;
        whole(&mut state, "scenes", &old.scenes, &self.scenes)?;
        whole(&mut state, "sources", &old.sources, &self.sources)?;
        whole(&mut state, "settings", &old.settings, &self.settings)?;
        whole(&mut state, "access", &old.access, &self.access)?;
        whole(&mut state, "update", &old.update, &self.update)?;
        whole(&mut state, "undoSteps", &old.undo_steps, &self.undo_steps)?;
        Ok((!state.is_empty()).then(|| json!(state)))
    }
}

fn mark_view(plugin: &str, catalog: &Catalog, mark: &ItemMark) -> ItemMarkView {
    let mut commands = catalog.commands.iter();
    let command = commands.find(|command| Some(&command.id) == mark.command.as_ref());
    ItemMarkView {
        label: Say::label(plugin, &mark.label),
        body: mark.body.as_ref().map(|body| Say::label(plugin, body)),
        command: command.map(|command| MarkCommandView {
            id: Key::new(plugin, &command.id).to_string(),
            name: Say::label(plugin, &command.name),
        }),
    }
}

/// 使用者可以接到群組的來源；其他的由插件決定出現在哪裡。
fn routable(catalog: &Catalog) -> impl Iterator<Item = &sf_protocol::Source> {
    let sources = catalog.sources.iter();
    sources.filter(|source| !source.channels.is_empty())
}

fn channels(plugin: &str, channels: &[sf_protocol::Channel]) -> Vec<ChannelView> {
    channels
        .iter()
        .map(|channel| ChannelView {
            id: channel.id.clone(),
            name: Say::label(plugin, &channel.name),
        })
        .collect()
}

fn builtin_icon(icon: Option<&String>) -> Option<IconView> {
    icon.map(|icon| IconView::Builtin {
        builtin: icon.clone(),
    })
}

fn plugin_icon(plugin: &str, icon: Option<&String>) -> Option<IconView> {
    icon.map(|icon| IconView::Plugin {
        plugin: plugin.to_owned(),
        id: icon.clone(),
    })
}

/// 沒有自訂名稱時使用。
pub(crate) fn default_name(layout: &Layout, fader: &FaderLayout) -> Say {
    let Some(source) = layout.sources.get(&fader.source_key()) else {
        return fader.source.clone().into();
    };
    let name = Say::label(&fader.plugin, &source.last.name);
    match channel_suffix(&channel_numbers(source, fader)) {
        Some(channels) => Say::key("name.channels")
            .with("source", name)
            .with("channels", channels),
        None => name,
    }
}

/// 用到來源的第幾個聲道，由 1 開始。
fn channel_numbers(source: &SourceLayout, fader: &FaderLayout) -> Vec<usize> {
    let channels = source.last.channels.iter().enumerate();
    let used = channels.filter(|(_, it)| fader.channels.iter().any(|pair| pair.from == it.id));
    used.map(|(at, _)| at + 1).collect()
}

/// 只用第 1、2 聲道時不必標示。例如 `3+4`，連續三個以上寫成 `1–8`。
/// `ui/layout/routes.ts` 的 `channelSuffix` 要跟著改。
fn channel_suffix(numbers: &[usize]) -> Option<String> {
    if numbers.iter().all(|number| *number <= 2) {
        return None;
    }
    let runs = numbers
        .chunk_by(|a, b| a + 1 == *b)
        .flat_map(|run| match run {
            [first, .., last] if run.len() > 2 => vec![format!("{first}–{last}")],
            _ => run.iter().map(usize::to_string).collect(),
        });
    Some(runs.collect::<Vec<_>>().join("+"))
}

fn strip_view(from: &Inputs, id: &str, group: &str, plugin: &str) -> FaderView {
    let state = from.core.strip(id);
    FaderView {
        id: id.to_owned(),
        group: group.to_owned(),
        plugin: plugin.to_owned(),
        master: false,
        name: None,
        default_names: Vec::new(),
        color: String::new(),
        icon: None,
        title: None,
        style: None,
        db: state.db,
        display: state.display.map(|text| Say::label(plugin, &text)),
        range: state.range.map(Into::into),
        mute: state.mute,
        solo: state.solo,
        silent: state.silent,
        enabled: state.ready,
        // 畫面還分不出沒有接通與裝置不在，兩者都顯示虛線框
        availability: state.availability.min(Availability::Absent),
        hidden: state.hidden,
        listed: state.listed,
        slot: None,
        identity: None,
        removable: false,
        routes: Vec::new(),
        bound: state.bound,
        channels: state.channels,
        held_by: state.held_by.and_then(from.clients),
        guarded: false,
        path: "direct",
        effects: [],
    }
}

fn fader_view(from: &Inputs, id: &str, fader: &FaderLayout) -> FaderView {
    let layout = from.core.layout();
    let source_key = fader.source_key();
    let source = layout.sources.get(&source_key);
    let look = source.map_or_else(|| fader.look.clone(), |source| fader.look.or(&source.look));
    let offered = source.and_then(|source| source.last.icon.as_ref());
    let tint = source.map(|source| source.tint.clone());
    FaderView {
        name: look.name,
        default_names: vec![default_name(layout, fader)],
        color: look.color.or(tint).unwrap_or_default(),
        icon: builtin_icon(look.icon.as_ref()).or_else(|| plugin_icon(&fader.plugin, offered)),
        title: look.title,
        style: look.style,
        slot: fader.slot,
        identity: (!fader.is_routed()).then(|| source_key.to_string()),
        removable: fader.is_routed(),
        routes: if fader.is_routed() {
            vec![RouteView {
                source: source_key.to_string(),
                channels: fader.channels.clone(),
            }]
        } else {
            Vec::new()
        },
        guarded: fader.guarded,
        ..strip_view(from, id, &fader.group, &fader.plugin)
    }
}
