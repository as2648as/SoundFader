//! 狀態快照：畫面、AI 與遠端看到的內容。

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value as Json, json};
use sf_core::{
    Core, FEATURES, FaderLayout, Id, Key, KeyProblem, Keys, Lamp, Layout, Look, Needs, Pad, Path,
    Phase, Problem, Screen, Title,
};
use sf_protocol::{
    Ability, Availability, Catalog, Db, ItemState, Label, Scope, SettingValues, Text, Usability,
    Value,
};

use crate::api::PluginInfo;
use crate::changes::feature_name;
use crate::hotkey::HotkeyProblem;
use crate::message::Message;
use crate::module::{ModuleState, ModuleView};
use crate::page::PageView;
use crate::remembered::Remembered;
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
    /// 主畫面的主要輸出；沒有可以當主要輸出的是 `None`
    pub main: Option<MainView>,
    /// 主畫面上各種排法存的共用內容
    pub layout_shared: BTreeMap<String, Json>,
    pub flyout: FlyoutView,
    pub sources: Vec<SourceView>,
    pub settings: Settings,
    pub remembered: Remembered,
    pub access: BTreeMap<String, AccessLevel>,
    pub update: UpdateView,
    /// 編輯版面的修改還可以復原幾步；離開編輯後仍保留到程式關閉
    pub undo_steps: usize,
    /// 可以用快捷鍵執行的功能，依設定頁的順序
    pub features: Vec<FeatureView>,
}

/// 系統匣小面板自己的一份；圖示的滾輪與提示也用它的主要輸出。
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlyoutView {
    pub group_order: Vec<Id>,
    pub main: Option<MainView>,
    pub layout_shared: BTreeMap<String, Json>,
}

/// 主要輸出；一定有總輸出，而且在那個畫面沒有隱藏。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MainView {
    pub group: Id,
    /// 用來換成別的輸出的選項；沒有插件標示時是 `None`
    pub option: Option<String>,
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

/// 系統匣小面板上的群組，其他內容和主畫面相同。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GroupOnFlyout {
    pub hidden: bool,
    pub folded: bool,
    pub faders: Vec<Id>,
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
    /// 使用者可以把來源接到這裡
    pub routable: bool,
    pub flyout: GroupOnFlyout,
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
    /// 有只屬於這一支的外觀，沒有時全部跟著來源
    pub own_look: bool,
    pub db: Option<Db>,
    pub display: Option<Say>,
    pub range: Option<RangeView>,
    /// 使用者設定的最大音量；`None` 是預設
    pub max_db: Option<f64>,
    pub mute: Option<bool>,
    pub solo: bool,
    pub silent: bool,
    pub enabled: bool,
    pub availability: Availability,
    pub hidden: bool,
    pub listed: bool,
    pub slot: Option<usize>,
    /// 總推桿沒有來源
    pub source: Option<String>,
    /// 屬於哪幾類，也就是動作的 `kind`：來源的代號，或 `soundfader/master`
    pub kinds: Vec<String>,
    /// 軟體裡沒有這條路由，所以可以刪除
    pub removable: bool,
    pub channels: usize,
    pub held_by: Option<String>,
    pub guarded: bool,
    /// VST 完成前固定是直通
    pub path: &'static str,
    pub effects: [Json; 0],
    pub flyout: FaderOnFlyout,
}

/// 系統匣小面板上的推桿，其他內容和主畫面相同。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FaderOnFlyout {
    pub hidden: bool,
}

/// 總推桿沒有來源，沒有自訂顏色時使用。
const MASTER_COLOR: &str = "#dfe6f2";

/// 協定的 `Range` 在負無限大時會省略 `min`，介面需要固定有兩個值。
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct RangeView {
    pub min: Db,
    /// 最大音量與軟體的上限中較低的
    pub max: Db,
    /// 軟體自己的上限；沒有時是 `None`
    pub software: Option<Db>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PadView {
    pub id: Id,
    #[serde(flatten)]
    pub pad: Pad,
    pub lamp: LampView,
    /// 亮著的部分含有靜音
    pub mutes: bool,
    /// 開著的選單，或最外層的多選一目前是第幾個
    pub current: Option<usize>,
    /// 插件替指令回報的文字
    pub label: Option<Say>,
    /// 正在等人選的多選一
    pub menu: Option<Path>,
    /// 等再按一次確認的是哪裡；空的是整顆按鈕
    pub armed: Option<Path>,
    pub wait: Option<WaitView>,
    pub enabled: bool,
    pub needs: NeedsView,
    /// 不開選單而直接選的每一項；按下不會開啟選單時不列出
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub picks: Vec<PickView>,
    pub problems: Vec<ProblemView>,
    pub shortcut: Option<ShortcutView>,
}

/// 按鈕的快捷鍵；沒有設定時整個是 `None`。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShortcutView {
    pub keys: String,
    #[serde(flatten)]
    pub reach: Reach,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Reach {
    /// 在其他程式中也有效
    pub global: bool,
    /// 用目前的按鍵時，不能在其他程式中也有效的原因
    pub blocked: Option<&'static str>,
    /// 向 Windows 登記時沒有成功的原因
    pub problem: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FeatureView {
    pub id: &'static str,
    pub name: Say,
    pub keys: Option<String>,
    /// 預設的按鍵
    pub default: Option<String>,
    pub fixed: bool,
    #[serde(flatten)]
    pub reach: Reach,
}

/// 選單的一項，見 [`sf_core::Pick`]。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PickView {
    pub at: Path,
    pub enabled: bool,
    pub needs: NeedsView,
}

/// 倒數；`ends` 和快照的 `ticks` 是同一個時鐘，單位是毫秒。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct WaitView {
    pub ends: u64,
    pub seconds: u32,
}

/// 這一次按下需要什麼，見 [`sf_core::Needs`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct NeedsView {
    pub person: bool,
    pub hold: bool,
    pub confirm: bool,
    pub menu: bool,
}

impl From<Needs> for NeedsView {
    fn from(needs: Needs) -> Self {
        Self {
            person: needs.person,
            hold: needs.hold,
            confirm: needs.confirm,
            menu: needs.menu,
        }
    }
}

/// 不能執行的地方。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProblemView {
    pub at: Path,
    /// 調整的第幾項
    pub item: Option<usize>,
    pub reason: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LampView {
    None,
    Off,
    Half,
    On,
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
    /// 屬於 `targets`，只顯示在那裡；沒有擁有者的才顯示在項目的 `group`
    pub owned: bool,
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
    pub state: Usability,
    /// 插件對目前狀態的說明，例如需要授權；仍可選擇
    pub mark: Option<ItemMarkView>,
    /// 這一項代表的群組；那個群組會直接顯示這一項
    pub group: Option<Id>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ItemMarkView {
    pub label: Option<Say>,
    pub note: Option<Say>,
    /// 用 `function.run` 執行的指令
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
    /// 使用者能不能放到按鈕
    pub assignable: bool,
    pub hold: bool,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SourceView {
    pub id: String,
    pub plugin: String,
    pub name: Say,
    pub availability: Availability,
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
    pub messages: &'a BTreeMap<String, Message>,
    pub settings: &'a Settings,
    pub remembered: &'a Remembered,
    pub access: &'a BTreeMap<String, AccessLevel>,
    pub update: UpdateView,
    pub undo_steps: usize,
    /// 在其他程式中沒有生效的快捷鍵，以及當時的按鍵
    pub hotkey_problems: &'a BTreeMap<Id, (Keys, HotkeyProblem)>,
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
            remembered: from.remembered.clone(),
            access: from.access.clone(),
            update: from.update.clone(),
            undo_steps: from.undo_steps,
            features: features(from),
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
                searching: core.is_listed(id)
                    && core.catalog(id).is_some_and(|catalog| catalog.searching),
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
            // 群組和它的總推桿用同一個圖示
            let master = layout.master_of(id).and_then(|id| layout.faders.get(id));
            let icon = builtin_icon(master.and_then(|master| master.look.icon.as_ref()))
                .or_else(|| plugin_icon(&group.plugin, group.last.icon.as_ref()));
            let view = GroupView {
                id: id.clone(),
                plugin: group.plugin.clone(),
                name: group.name.clone(),
                default_name: Say::label(&group.plugin, &group.last.name),
                icon,
                hidden: core.is_group_hidden(id, Screen::Main),
                folded: group.seen.main.folded,
                layout_data: group.layout_data.clone(),
                listed: group.listed,
                availability: core.group_availability(id),
                online: online(&group.plugin),
                faders: core.strip_order(id, Screen::Main),
                routable: group.last.routable,
                flyout: GroupOnFlyout {
                    hidden: core.is_group_hidden(id, Screen::Flyout),
                    folded: group.seen.flyout.folded,
                    faders: core.strip_order(id, Screen::Flyout),
                },
            };
            snapshot.groups.insert(id.clone(), view);
        }
        // 隱藏的排在最後
        let order = |is_hidden: fn(&GroupView) -> bool| -> Vec<Id> {
            let (hidden, order): (Vec<_>, Vec<_>) = layout
                .group_order
                .iter()
                .filter(|id| snapshot.groups.get(*id).is_some_and(|group| group.listed))
                .cloned()
                .partition(|id| is_hidden(&snapshot.groups[id]));
            order.into_iter().chain(hidden).collect()
        };
        let orders = [order(|it| it.hidden), order(|it| it.flyout.hidden)];
        [snapshot.group_order, snapshot.flyout.group_order] = orders;
        snapshot.layout_shared = layout.saved.main.layout_shared.clone();
        snapshot.flyout.layout_shared = layout.saved.flyout.layout_shared.clone();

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
                mutes: state.mutes,
                current: state.current,
                label: state
                    .label
                    .map(|(plugin, label)| Say::label(&plugin, &label)),
                menu: state.menu,
                armed: state.armed,
                wait: state.wait.map(|wait| WaitView {
                    ends: wait.ends,
                    seconds: wait.seconds,
                }),
                enabled: state.enabled,
                needs: state.needs.into(),
                picks: state
                    .picks
                    .into_iter()
                    .map(|pick| PickView {
                        at: pick.at,
                        enabled: pick.enabled,
                        needs: pick.needs.into(),
                    })
                    .collect(),
                problems: state.problems.into_iter().map(problem_view).collect(),
                shortcut: layout.keys_of(id).map(|keys| ShortcutView {
                    keys: keys.to_string(),
                    reach: reach(from, id),
                }),
            };
            snapshot.pads.insert(id.clone(), view);
        }

        // 插件標示的主要輸出，以及標示它的選項
        let mut mains = BTreeMap::new();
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
                            let state = core.item_state(&key, &item.id);
                            OptionItemView {
                                id: item.id.clone(),
                                name: say(&item.name),
                                short_name: item.short_name.as_ref().map(say),
                                off: item.off,
                                hidden: core.is_item_hidden(&key, &item.id),
                                listed: core.is_item_listed(&key, &item.id),
                                note: item.note.as_ref().map(say),
                                state: state.map(|state| state.state).unwrap_or_default(),
                                mark: state.and_then(|state| mark_view(plugin, catalog, state)),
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
                        .filter(|id| snapshot.faders.contains_key(id) && core.listed(id))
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
                    owned: option.scope != Scope::Plugin,
                    risky: option.risky,
                    enabled: tuning.ready,
                };
                if option.main && option.scope == Scope::Plugin {
                    let current = view
                        .items
                        .iter()
                        .find(|item| Some(&item.id) == view.value.as_ref());
                    if let Some(group) = current.and_then(|item| item.group.clone()) {
                        mains.entry(group).or_insert_with(|| id.clone());
                    }
                }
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
                    assignable: command.assignable,
                    hold: command.hold,
                    enabled: online(plugin),
                };
                snapshot.commands.insert(id, view);
            }
            for source in catalog.sources.iter().filter(|source| source.routable) {
                let key = Key::new(plugin, &source.id);
                let own = layout.sources.get(&key);
                // 使用者改過名稱時，每個地方都用同一個名稱
                let name = own.and_then(|own| own.look.name.as_deref()).map(Say::from);
                snapshot.sources.push(SourceView {
                    id: key.to_string(),
                    plugin: plugin.to_owned(),
                    name: name.unwrap_or_else(|| Say::label(plugin, &source.name)),
                    availability: own.map_or(source, |own| &own.last).availability,
                    meters: source.meters.len(),
                });
            }
        }
        let main = |order: &[Id], is_hidden: fn(&GroupView) -> bool| {
            let usable = || {
                let order = order.iter();
                order.filter(|id| {
                    !is_hidden(&snapshot.groups[*id]) && layout.master_of(id).is_some()
                })
            };
            let marked = usable().find(|id| mains.contains_key(*id));
            marked.or_else(|| usable().next()).map(|id| MainView {
                group: id.clone(),
                option: mains.get(id).cloned(),
            })
        };
        let on_flyout = main(&snapshot.flyout.group_order, |it| it.flyout.hidden);
        snapshot.main = main(&snapshot.group_order, |it| it.hidden);
        snapshot.flyout.main = on_flyout;
        snapshot
    }

    /// `ticks` 是現在的時間，畫面用它換算倒數。
    pub(crate) fn json(&self, rev: u64, ticks: u64) -> Result<Json, ApiError> {
        let mut json = serde_json::to_value(self).map_err(ApiError::invalid)?;
        json["rev"] = rev.into();
        json["ticks"] = ticks.into();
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
        whole(&mut state, "main", &old.main, &self.main)?;
        whole(
            &mut state,
            "layoutShared",
            &old.layout_shared,
            &self.layout_shared,
        )?;
        whole(&mut state, "flyout", &old.flyout, &self.flyout)?;
        whole(&mut state, "sources", &old.sources, &self.sources)?;
        whole(&mut state, "settings", &old.settings, &self.settings)?;
        whole(&mut state, "remembered", &old.remembered, &self.remembered)?;
        whole(&mut state, "access", &old.access, &self.access)?;
        whole(&mut state, "update", &old.update, &self.update)?;
        whole(&mut state, "undoSteps", &old.undo_steps, &self.undo_steps)?;
        whole(&mut state, "features", &old.features, &self.features)?;
        Ok((!state.is_empty()).then(|| json!(state)))
    }
}

fn problem_view(problem: Problem) -> ProblemView {
    ProblemView {
        at: problem.at,
        item: problem.item,
        reason: problem.reason.code(),
    }
}

/// 只有狀態、沒有任何說明時是 `None`。
fn mark_view(plugin: &str, catalog: &Catalog, state: &ItemState) -> Option<ItemMarkView> {
    let mut commands = catalog.commands.iter();
    let command = commands.find(|command| Some(&command.id) == state.command.as_ref());
    let say = |label: &Label| Say::label(plugin, label);
    let mark = ItemMarkView {
        label: state.label.as_ref().map(say),
        note: state.note.as_ref().map(say),
        command: command.map(|command| MarkCommandView {
            id: Key::new(plugin, &command.id).to_string(),
            name: say(&command.name),
        }),
    };
    (mark.label.is_some() || mark.note.is_some() || mark.command.is_some()).then_some(mark)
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

/// 能不能、有沒有在其他程式中也有效。
fn reach(from: &Inputs, id: &str) -> Reach {
    let keys = from.core.layout().keys_of(id);
    let blocked = from.core.global_problem(id);
    let global = from.core.layout().is_global(id);
    let refused = from.hotkey_problems.get(id);
    let refused = refused.filter(|(refused, _)| Some(*refused) == keys);
    Reach {
        global,
        blocked: blocked.map(KeyProblem::code),
        problem: refused
            .filter(|_| global && blocked.is_none())
            .map(|(_, problem)| problem.code()),
    }
}

fn features(from: &Inputs) -> Vec<FeatureView> {
    let layout = from.core.layout();
    let features = FEATURES.iter().map(|feature| FeatureView {
        id: feature.id,
        name: feature_name(feature.id),
        keys: layout.keys_of(feature.id).map(|keys| keys.to_string()),
        default: feature.default_keys().map(|keys| keys.to_string()),
        fixed: feature.fixed,
        reach: reach(from, feature.id),
    });
    features.collect()
}

/// 沒有自訂名稱時使用；總推桿沒有來源，由介面顯示。
pub(crate) fn default_name(layout: &Layout, fader: &FaderLayout) -> Option<Say> {
    let key = fader.source_key()?;
    let source = layout.sources.get(&key);
    Some(source.map_or_else(
        || key.id.clone().into(),
        |source| Say::label(&fader.plugin, &source.last.name),
    ))
}

fn fader_view(from: &Inputs, id: &str, fader: &FaderLayout) -> FaderView {
    let layout = from.core.layout();
    let state = from.core.strip(id);
    let source_key = fader.source_key();
    let source = source_key.as_ref().and_then(|key| layout.sources.get(key));
    let look = source.map_or_else(|| fader.look.clone(), |source| fader.look.or(&source.look));
    let offered = if fader.is_master() {
        let group = layout.groups.get(&fader.group);
        group.and_then(|group| group.last.icon.as_ref())
    } else {
        source.and_then(|source| source.last.icon.as_ref())
    };
    let tint = source.map_or(MASTER_COLOR, |source| &source.tint);
    FaderView {
        id: id.to_owned(),
        group: fader.group.clone(),
        plugin: fader.plugin.clone(),
        master: fader.is_master(),
        name: look.name,
        default_names: default_name(layout, fader).into_iter().collect(),
        color: look.color.unwrap_or_else(|| tint.to_owned()),
        icon: builtin_icon(look.icon.as_ref()).or_else(|| plugin_icon(&fader.plugin, offered)),
        title: look.title,
        style: look.style,
        own_look: fader.look != Look::default(),
        db: state.db,
        display: state.display.map(|text| Say::label(&fader.plugin, &text)),
        range: state.range.map(|range| RangeView {
            min: range.min,
            max: range.max,
            software: from.core.software_max(id),
        }),
        max_db: fader.max_db,
        mute: state.mute,
        solo: state.solo,
        silent: state.silent,
        enabled: state.ready,
        availability: state.availability,
        hidden: from.core.hidden(id, Screen::Main),
        listed: state.listed,
        slot: fader.slot,
        kinds: vec![fader.kind().to_string()],
        source: source_key.map(|key| key.to_string()),
        removable: fader.is_unlinked(),
        channels: state.channels,
        held_by: state.held_by.and_then(from.clients),
        guarded: fader.guarded,
        path: "direct",
        effects: [],
        flyout: FaderOnFlyout {
            hidden: from.core.hidden(id, Screen::Flyout),
        },
    }
}
