//! 由基本值、按鈕效果、總推桿與獨奏算出每個項目的目標值，以及畫面要顯示的狀態。

use sf_protocol::{Availability, Db, Label, Master, Range, Scope, Value, WhenAbsent};

use crate::core::Core;
use crate::layout::{FaderLayout, GroupLayout, Id, Level, Origin};
use crate::level::{add, clamp, from_user, same, same_value};
use crate::operate::Hit;
use crate::pad::{Action, Mode, Pad, Prop, PropKind, Shift, Target};
use crate::plugin::{Item, Kind};
use crate::{Key, MAX_DB};

/// 推桿或總推桿目前的樣子。
#[derive(Clone, Debug, PartialEq)]
pub struct StripState {
    pub db: Option<Db>,
    /// 軟體自己怎麼顯示這個音量
    pub display: Option<Label>,
    pub range: Option<Range>,
    /// 靜音按鈕；沒有靜音能力時是 `None`
    pub mute: Option<bool>,
    pub solo: bool,
    /// 實際上沒有聲音
    pub silent: bool,
    pub ready: bool,
    pub availability: Availability,
    pub hidden: bool,
    pub listed: bool,
    pub bound: bool,
    /// 有幾個聲道的電平
    pub channels: usize,
    /// 正在拖曳的連線
    pub held_by: Option<u64>,
}

/// 燈號以實際狀態為準，不是只記有沒有按過。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lamp {
    None,
    Off,
    Half,
    On,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PadState {
    pub lamp: Lamp,
    /// 多選項目前符合第幾個
    pub current: Option<usize>,
    pub armed: bool,
    pub enabled: bool,
    pub risky: bool,
    /// 找不到目標的動作：第幾個選項、第幾個動作
    pub broken: Vec<(Option<usize>, usize)>,
}

/// 選項或開關目前的值。
#[derive(Clone, Debug, PartialEq)]
pub struct Tuning {
    pub value: Option<Value>,
    pub pending: bool,
    pub ready: bool,
}

/// 多個來源中有一個的裝置不在時，其餘的仍可操作。
fn present(fader: &FaderLayout) -> impl Iterator<Item = &sf_protocol::Fader> {
    fader
        .origin
        .parts()
        .filter(|part| part.availability != Availability::Absent)
}

impl Core {
    pub fn plugin_of(&self, strip: &str) -> Option<&str> {
        self.layout
            .faders
            .get(strip)
            .map(|fader| fader.plugin.as_str())
            .or_else(|| Some(self.layout.groups.get(strip)?.plugin.as_str()))
    }

    pub(crate) fn level(&self, strip: &str) -> Option<&Level> {
        self.layout
            .faders
            .get(strip)
            .map(|fader| &fader.level)
            .or_else(|| Some(&self.layout.groups.get(strip)?.level))
    }

    pub(crate) fn level_mut(&mut self, strip: &str) -> Option<&mut Level> {
        self.layout_changed = true;
        match self.layout.faders.get_mut(strip) {
            Some(fader) => Some(&mut fader.level),
            None => Some(&mut self.layout.groups.get_mut(strip)?.level),
        }
    }

    /// 目前能用的音量項目；裝置不在時沒有。
    pub(crate) fn volumes(&self, strip: &str) -> Vec<&str> {
        if self.missing.contains(strip) {
            Vec::new()
        } else if let Some(fader) = self.layout.faders.get(strip) {
            present(fader)
                .flat_map(|part| &part.volumes)
                .map(String::as_str)
                .collect()
        } else if let Some(Some(Master::Plugin { volume, .. })) = self
            .layout
            .groups
            .get(strip)
            .map(|group| &group.last.master)
        {
            vec![volume]
        } else {
            Vec::new()
        }
    }

    pub(crate) fn mutes(&self, strip: &str) -> Vec<&str> {
        if self.missing.contains(strip) {
            Vec::new()
        } else if let Some(fader) = self.layout.faders.get(strip) {
            present(fader)
                .flat_map(|part| &part.mutes)
                .map(String::as_str)
                .collect()
        } else if let Some(Some(Master::Plugin {
            mute: Some(mute), ..
        })) = self
            .layout
            .groups
            .get(strip)
            .map(|group| &group.last.master)
        {
            vec![mute]
        } else {
            Vec::new()
        }
    }

    /// 每個聲道的電平代號；一支推桿有多個來源時，同一聲道會有多個。
    pub fn meters(&self, strip: &str) -> Vec<Vec<&str>> {
        let mut channels: Vec<Vec<&str>> = Vec::new();
        if let Some(fader) = self.layout.faders.get(strip) {
            for part in fader.origin.parts() {
                for (index, meter) in part.meters.iter().enumerate() {
                    match channels.get_mut(index) {
                        Some(channel) => channel.push(meter),
                        None => channels.push(vec![meter]),
                    }
                }
            }
        } else if let Some(group) = self.layout.groups.get(strip) {
            channels.extend(group.last.meters.iter().map(|meter| vec![meter.as_str()]));
        }
        channels
    }

    /// 可用範圍；沒有音量時是 `None`。
    pub(crate) fn range(&self, strip: &str) -> Option<Range> {
        let range = if let Some(fader) = self.layout.faders.get(strip) {
            fader
                .origin
                .parts()
                .filter(|part| !part.volumes.is_empty())
                .map(|part| part.range)
                .reduce(|a, b| Range {
                    min: if a.min > b.min { a.min } else { b.min },
                    max: if a.max < b.max { a.max } else { b.max },
                })?
        } else {
            match self.layout.groups.get(strip)?.last.master.as_ref()? {
                Master::Host => Range {
                    min: Db::SILENCE,
                    max: Db(MAX_DB),
                },
                Master::Plugin { range, .. } => *range,
            }
        };
        Some(Range {
            max: Db(range.max.0.min(MAX_DB)),
            ..range
        })
    }

    pub(crate) fn can_mute(&self, strip: &str) -> bool {
        if let Some(fader) = self.layout.faders.get(strip) {
            fader.origin.parts().any(|part| !part.mutes.is_empty())
        } else {
            self.host_master(strip) || !self.mutes(strip).is_empty()
        }
    }

    pub(crate) fn host_master(&self, strip: &str) -> bool {
        self.layout
            .groups
            .get(strip)
            .is_some_and(GroupLayout::host_master)
    }

    /// 仍有效的按鈕效果，由先按的到後按的。`temporary` 是 false 時略過「按住」。
    fn shifts(
        &self,
        temporary: bool,
        belongs: impl Fn(&Prop) -> bool,
    ) -> impl Iterator<Item = &Shift> {
        self.engaged
            .iter()
            .filter(move |engaged| temporary || !engaged.temporary)
            .flat_map(|engaged| &engaged.changes)
            .filter(move |change| !change.detached && belongs(&change.prop))
            .map(|change| &change.shift)
    }

    /// 推桿的音量，不含總推桿。
    pub(crate) fn volume(&self, strip: &str, temporary: bool) -> Option<Db> {
        let range = self.range(strip)?;
        let mut db = self.level(strip)?.db;
        for shift in self.shifts(temporary, |prop| {
            prop.kind == PropKind::Volume && prop.id == strip
        }) {
            match shift {
                Shift::Level(value) => db = Some(*value),
                Shift::Adjust(by) => {
                    db = db.map(|db| from_user(add(clamp(db, range), Db(*by)), range));
                }
                _ => {}
            }
        }
        db
    }

    /// 畫面上推桿的位置。
    pub(crate) fn shown_volume(&self, strip: &str) -> Option<Db> {
        Some(clamp(self.volume(strip, true)?, self.range(strip)?))
    }

    /// 音量還在等軟體確認時沒有，否則會是上一個音量的文字。
    fn display(&self, strip: &str) -> Option<Label> {
        let plugin = self.plugins.get(self.plugin_of(strip)?)?;
        let volumes = self.volumes(strip).into_iter();
        volumes
            .filter_map(|id| plugin.items.get(id))
            .filter(|item| item.pending.is_none())
            .find_map(|item| item.display.clone())
    }

    fn mute_shift(&self, strip: &str, temporary: bool) -> Option<bool> {
        self.shifts(temporary, |prop| {
            prop.kind == PropKind::Mute && prop.id == strip
        })
        .filter_map(|shift| match shift {
            Shift::Mute(on) => Some(*on),
            _ => None,
        })
        .last()
    }

    /// 推桿自己的靜音，不含總靜音與獨奏。
    pub(crate) fn mute(&self, strip: &str, temporary: bool) -> Option<bool> {
        self.mute_shift(strip, temporary)
            .or_else(|| self.level(strip)?.mute)
    }

    pub(crate) fn item_mute(&self, strip: &str, item: &str, temporary: bool) -> Option<bool> {
        if let Some(on) = self.mute_shift(strip, temporary) {
            return Some(on);
        }
        let level = self.level(strip)?;
        Some(level.mute? || level.muted.contains(item))
    }

    pub(crate) fn offset(&self, strip: &str, item: &str) -> Db {
        self.level(strip)
            .and_then(|level| level.offsets.get(item).copied())
            .unwrap_or(Db(0.0))
    }

    /// 由 SoundFader 計算的總音量；軟體自己有總音量時不必加上去。
    pub(crate) fn host_volume(&self, strip: &str, temporary: bool) -> Db {
        self.host_group(strip)
            .and_then(|group| Some(clamp(self.volume(group, temporary)?, self.range(group)?)))
            .unwrap_or(Db(0.0))
    }

    pub(crate) fn host_mute(&self, strip: &str, temporary: bool) -> bool {
        self.host_group(strip)
            .and_then(|group| self.mute(group, temporary))
            .unwrap_or(false)
    }

    fn host_group(&self, strip: &str) -> Option<&str> {
        let group = &self.layout.faders.get(strip)?.group;
        self.host_master(group).then_some(group)
    }

    /// 同一群組有其他推桿獨奏，所以這支不出聲。
    pub(crate) fn excluded(&self, strip: &str) -> bool {
        let group = |id: &str| self.layout.faders.get(id).map(|fader| &fader.group);
        !self.solo.is_empty()
            && !self.solo.contains(strip)
            && group(strip).is_some_and(|own| self.solo.iter().any(|id| group(id) == Some(own)))
    }

    /// 因為總靜音或別的推桿獨奏而不出聲，和推桿自己的靜音無關。
    fn is_silenced(&self, strip: &str, temporary: bool) -> bool {
        self.host_mute(strip, temporary) || temporary && self.excluded(strip)
    }

    /// 這個項目應該是什麼值。`temporary` 是 false 時不含獨奏與「按住」，也就是解除後的樣子。
    pub(crate) fn target(
        &self,
        plugin: &str,
        id: &str,
        item: &Item,
        temporary: bool,
    ) -> Option<Value> {
        match (item.kind, &item.strip) {
            (Kind::Volume, Some(strip)) => {
                let range = self.range(strip)?;
                // 不能靜音的推桿，不出聲時把音量降到最低
                if !self.can_mute(strip) && self.is_silenced(strip, temporary) {
                    return Some(Value::Level(clamp(Db::SILENCE, range)));
                }
                let own = add(self.volume(strip, temporary)?, self.offset(strip, id));
                let sum = add(own, self.host_volume(strip, temporary));
                Some(Value::Level(clamp(sum, range)))
            }
            (Kind::Mute, Some(strip)) => Some(Value::Switch(
                self.item_mute(strip, id, temporary)? || self.is_silenced(strip, temporary),
            )),
            (Kind::Free, None) => self
                .shifts(temporary, |prop| prop.is_value(plugin, id))
                .filter_map(|shift| match shift {
                    Shift::Value(value) => Some(value),
                    _ => None,
                })
                .last()
                .or(item.base.as_ref())
                .cloned(),
            _ => None,
        }
    }

    pub(crate) fn item(&self, key: &Key) -> Option<&Item> {
        self.plugins.get(&key.plugin)?.items.get(&key.id)
    }

    pub fn tuning(&self, key: &Key) -> Tuning {
        let connected = self
            .plugins
            .get(&key.plugin)
            .is_some_and(|plugin| plugin.connected());
        let item = self.item(key);
        Tuning {
            value: item.and_then(|item| {
                let pending = item.pending.as_ref().map(|pending| &pending.value);
                pending.or(item.actual.as_ref()).cloned()
            }),
            pending: item.is_some_and(|item| item.pending.is_some()),
            ready: connected && item.is_some_and(|item| item.actual.is_some()),
        }
    }

    pub fn availability(&self, strip: &str) -> Availability {
        if self.missing.contains(strip) {
            return Availability::Absent;
        }
        if let Some(fader) = self.layout.faders.get(strip) {
            // 多個來源時，有任何一個在使用就算使用中
            fader
                .origin
                .parts()
                .map(|part| part.availability)
                .min_by_key(|availability| *availability as u8)
                .unwrap_or_default()
        } else {
            self.layout
                .groups
                .get(strip)
                .map_or(Availability::Absent, |group| group.last.availability)
        }
    }

    /// 現在能不能操作：已連線、存在，而且讀到所有項目目前的值。
    pub fn ready(&self, strip: &str) -> bool {
        let Some(plugin) = self.plugin_of(strip).and_then(|id| self.plugins.get(id)) else {
            return false;
        };
        if self.availability(strip) == Availability::Absent {
            return false;
        }
        // 離線時會清掉清單與讀到的值，所以下面兩種情況都不成立
        if self.host_master(strip) {
            return plugin.listed;
        }
        let mut items = self
            .volumes(strip)
            .into_iter()
            .chain(self.mutes(strip))
            .peekable();
        items.peek().is_some()
            && items.all(|id| {
                plugin
                    .items
                    .get(id)
                    .is_some_and(|item| item.actual.is_some())
            })
    }

    pub(crate) fn ready_prop(&self, prop: &Prop) -> bool {
        match prop.kind {
            PropKind::Volume => self.range(&prop.id).is_some() && self.ready(&prop.id),
            PropKind::Mute => self.can_mute(&prop.id) && self.ready(&prop.id),
            PropKind::Value => Key::parse(&prop.id).is_some_and(|key| self.tuning(&key).ready),
        }
    }

    pub fn hidden(&self, strip: &str) -> bool {
        if let Some(fader) = self.layout.faders.get(strip) {
            fader
                .identity()
                .map_or(fader.hidden, |key| self.layout.hidden.get(&key).copied())
                .unwrap_or_else(|| fader.origin.parts().any(|part| part.hidden))
        } else {
            self.layout
                .groups
                .get(strip)
                .is_some_and(|group| group.hidden.unwrap_or(group.last.hidden))
        }
    }

    /// 不存在而且插件指定不列出時是 false，主畫面與編輯版面都不顯示。
    pub fn listed(&self, strip: &str) -> bool {
        let unlisted = if let Some(fader) = self.layout.faders.get(strip) {
            fader
                .origin
                .parts()
                .any(|part| part.when_absent == WhenAbsent::Unlisted)
        } else {
            self.layout
                .groups
                .get(strip)
                .is_none_or(|group| group.last.when_absent == WhenAbsent::Unlisted)
        };
        !(unlisted && self.availability(strip) == Availability::Absent)
    }

    pub fn strip(&self, strip: &str) -> StripState {
        let fader = self.layout.faders.get(strip);
        StripState {
            db: self.shown_volume(strip),
            // 音量降到最低只是為了不出聲，不是推桿的音量
            display: self
                .display(strip)
                .filter(|_| self.can_mute(strip) || !self.is_silenced(strip, true)),
            range: self.range(strip),
            mute: if self.can_mute(strip) {
                self.mute(strip, true)
            } else {
                None
            },
            solo: self.solo.contains(strip),
            // 由我們計算的總靜音已經反映在每支推桿讀回的靜音
            silent: self.silent(strip)
                || fader.is_some_and(|fader| {
                    !self.host_master(&fader.group) && self.silent(&fader.group)
                }),
            ready: self.ready(strip),
            availability: self.availability(strip),
            hidden: self.hidden(strip),
            listed: self.listed(strip),
            bound: fader.is_none_or(|fader| match &fader.origin {
                Origin::Listed { .. } => true,
                Origin::Routes { routes } => {
                    !routes.is_empty() && routes.iter().all(|route| route.fader.is_some())
                }
            }),
            channels: self.meters(strip).len(),
            held_by: self.held.get(strip).copied(),
        }
    }

    /// 以讀回的靜音為準；還沒讀到時用計算的結果。
    fn silent(&self, strip: &str) -> bool {
        if self.host_master(strip) {
            return self.mute(strip, true).unwrap_or(false);
        }
        let Some(plugin) = self.plugin_of(strip).and_then(|id| self.plugins.get(id)) else {
            return false;
        };
        let is_silent = |id: &&str, expected: Option<Value>, silence: &Value| {
            let read = plugin.items.get(*id).and_then(|item| {
                let pending = item.pending.as_ref().map(|pending| &pending.value);
                pending.or(item.actual.as_ref())
            });
            read.or(expected.as_ref()) == Some(silence)
        };
        let mutes = self.mutes(strip);
        if !mutes.is_empty() {
            return mutes.iter().all(|id| {
                let expected = self.item_mute(strip, id, true).map(Value::Switch);
                is_silent(id, expected, &Value::Switch(true))
            });
        }
        let Some(range) = self.range(strip).filter(|_| self.is_silenced(strip, true)) else {
            return false;
        };
        let silence = Value::Level(clamp(Db::SILENCE, range));
        let volumes = self.volumes(strip);
        volumes
            .iter()
            .all(|id| is_silent(id, Some(silence.clone()), &silence))
    }

    /// 群組內推桿的顯示順序：先套用鎖定位置，隱藏的排在最後。
    pub fn strip_order(&self, group: &str) -> Vec<Id> {
        let (shown, hidden) = self.split_order(group);
        shown.into_iter().chain(hidden).cloned().collect()
    }

    pub(crate) fn split_order(&self, group: &str) -> (Vec<&Id>, Vec<&Id>) {
        let Some(layout) = self.layout.groups.get(group) else {
            return Default::default();
        };
        let locked_at = |id: &Id| {
            if id == group {
                layout.slot
            } else {
                self.layout.faders.get(id).and_then(|fader| fader.slot)
            }
        };
        let (hidden, shown): (Vec<_>, Vec<_>) = layout
            .order
            .iter()
            .filter(|id| {
                if *id == group {
                    layout.last.master.is_some()
                } else {
                    self.layout
                        .faders
                        .get(*id)
                        .is_some_and(|fader| fader.group == group)
                        && self.listed(id)
                }
            })
            .partition(|id| *id != group && self.hidden(id));
        let (mut locked, mut order): (Vec<_>, Vec<_>) =
            shown.into_iter().partition(|id| locked_at(id).is_some());
        locked.sort_by_key(|id| locked_at(id));
        for id in locked {
            let at = locked_at(id).unwrap_or_default().min(order.len());
            order.insert(at, id);
        }
        (order, hidden)
    }

    /// 除了總輸出，還看得到其他推桿的群組才能折疊。`with_hidden` 是編輯版面時，隱藏的也看得到。
    pub fn can_fold(&self, group: &str, with_hidden: bool) -> bool {
        let (shown, hidden) = self.split_order(group);
        shown.into_iter().any(|id| id != group) || (with_hidden && !hidden.is_empty())
    }

    /// 選項屬於這個插件的哪些推桿或群組。
    pub fn scope_strips(&self, plugin: &str, scope: &Scope) -> Vec<Id> {
        match scope {
            Scope::Plugin => Vec::new(),
            Scope::Group { id } => self.group_id(plugin, id).into_iter().collect(),
            Scope::Fader { id } => self.strips_with_part(plugin, id),
        }
    }

    /// 綁定到插件某支推桿的推桿。
    pub fn strips_with_part(&self, plugin: &str, id: &str) -> Vec<Id> {
        self.layout
            .faders
            .iter()
            .filter(|(_, fader)| {
                fader.plugin == plugin && fader.origin.parts().any(|part| part.id == id)
            })
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// 動作的對象，只包含仍存在的。
    pub(crate) fn target_strips(&self, target: &Target) -> Vec<Id> {
        let faders = |matches: &dyn Fn(&FaderLayout) -> bool| {
            self.layout
                .faders
                .iter()
                .filter(|(_, fader)| matches(fader))
                .map(|(id, _)| id.clone())
                .collect()
        };
        match target {
            Target::Faders { ids } => ids
                .iter()
                .filter(|id| self.plugin_of(id).is_some())
                .cloned()
                .collect(),
            Target::Source { id } => faders(&|fader| {
                fader
                    .routes()
                    .iter()
                    .any(|route| id.is(&fader.plugin, &route.source))
            }),
            Target::Identity { id } => faders(&|fader| fader.identity().as_ref() == Some(id)),
            Target::Masters => self
                .layout
                .groups
                .iter()
                .filter(|(_, group)| group.last.master.is_some())
                .map(|(id, _)| id.clone())
                .collect(),
        }
    }

    pub(crate) fn action_broken(&self, action: &Action) -> bool {
        // 插件還沒連線過就不知道有哪些選項，不能說找不到
        let missing = |key: &Key, exists: &dyn Fn(&sf_protocol::Catalog) -> bool| {
            self.plugins
                .get(&key.plugin)
                .is_none_or(|plugin| plugin.listed && !exists(&plugin.catalog))
        };
        match action {
            Action::Mute { target, .. }
            | Action::Volume { target, .. }
            | Action::Adjust { target, .. } => match target {
                Target::Faders { ids } => {
                    ids.is_empty() || ids.iter().any(|id| self.plugin_of(id).is_none())
                }
                Target::Masters => false,
                _ => self.target_strips(target).is_empty(),
            },
            Action::Scene { scene } => !self.layout.scenes.contains_key(scene),
            Action::Option { option, item } => missing(option, &|catalog| {
                catalog.options.iter().any(|choice| {
                    choice.id == option.id && choice.items.iter().any(|entry| entry.id == *item)
                })
            }),
            Action::Switch { switch, .. } => missing(switch, &|catalog| {
                catalog.switches.iter().any(|entry| entry.id == switch.id)
            }),
            Action::Command { command } => missing(command, &|catalog| {
                catalog.commands.iter().any(|entry| entry.id == command.id)
            }),
        }
    }

    pub(crate) fn risky_option(&self, key: &Key) -> bool {
        self.plugins.get(&key.plugin).is_some_and(|plugin| {
            let options = &plugin.catalog.options;
            options
                .iter()
                .any(|option| option.id == key.id && option.risky)
        })
    }

    pub(crate) fn risky_command(&self, key: &Key) -> bool {
        self.plugins.get(&key.plugin).is_some_and(|plugin| {
            let commands = &plugin.catalog.commands;
            commands
                .iter()
                .any(|command| command.id == key.id && command.risky)
        })
    }

    pub(crate) fn risky_pad(&self, pad: &Pad) -> bool {
        pad.action_lists()
            .flat_map(|(_, actions)| actions)
            .any(|action| match action {
                Action::Option { option, .. } => self.risky_option(option),
                Action::Command { command } => self.risky_command(command),
                _ => false,
            })
    }

    pub fn pad(&self, id: &str) -> Option<PadState> {
        let pad = self.layout.pads.get(id)?;
        let mut broken = Vec::new();
        let mut any = false;
        let mut enabled = false;
        for (option, actions) in pad.action_lists() {
            for (index, action) in actions.iter().enumerate() {
                if self.action_broken(action) {
                    broken.push((option, index));
                }
                if let Action::Command { command } = action {
                    any = true;
                    enabled |= self
                        .plugins
                        .get(&command.plugin)
                        .is_some_and(|plugin| plugin.connected());
                }
            }
            for Hit { prop, .. } in self.hits(actions) {
                any = true;
                enabled |= self.ready_prop(&prop);
            }
        }
        Some(PadState {
            lamp: self.lamp(id, pad),
            current: (pad.mode == Mode::Multi)
                .then(|| self.current_option(id, pad))
                .flatten(),
            armed: self
                .arms
                .iter()
                .any(|arm| arm.what.split('#').next() == Some(id)),
            enabled: enabled || !any,
            risky: self.risky_pad(pad),
            broken,
        })
    }

    pub(crate) fn lamp(&self, id: &str, pad: &Pad) -> Lamp {
        if matches!(pad.mode, Mode::Tap | Mode::Multi) {
            return Lamp::None;
        }
        if let Some(engaged) = self.engaged.iter().find(|engaged| engaged.pad == id) {
            let mut total = 0;
            let mut matched = 0;
            for change in &engaged.changes {
                if self.prop_exists(&change.prop) {
                    total += 1;
                    matched += usize::from(match change.shift {
                        Shift::Adjust(_) => !change.detached,
                        _ => self.matches(&change.prop, &change.shift),
                    });
                }
            }
            return match matched {
                0 => Lamp::Off,
                _ if matched == total => Lamp::On,
                _ => Lamp::Half,
            };
        }
        // 增減音量沒有固定的結果，沒按下就無法判斷
        let adjusts = |action: &Action| matches!(action, Action::Adjust { .. });
        if pad.mode == Mode::Hold || pad.actions.iter().any(adjusts) {
            return Lamp::Off;
        }
        if self.all_match(&pad.actions) {
            Lamp::On
        } else {
            Lamp::Off
        }
    }

    pub(crate) fn current_option(&self, id: &str, pad: &Pad) -> Option<usize> {
        let matches = |index: &usize| self.all_match(&pad.options[*index].actions);
        // 有兩個選項的內容相同時，優先顯示剛選的那個
        self.chosen
            .get(id)
            .copied()
            .filter(|index| *index < pad.options.len() && matches(index))
            .or_else(|| (0..pad.options.len()).find(matches))
    }

    fn all_match(&self, actions: &[Action]) -> bool {
        let mut hits = self
            .hits(actions)
            .into_iter()
            .filter(|hit| self.ready_prop(&hit.prop))
            .peekable();
        hits.peek().is_some() && hits.all(|hit| self.matches(&hit.prop, &hit.shift))
    }

    pub(crate) fn matches(&self, prop: &Prop, shift: &Shift) -> bool {
        match shift {
            Shift::Level(db) => self
                .shown_volume(&prop.id)
                .zip(self.range(&prop.id))
                .is_some_and(|(shown, range)| same(shown, clamp(*db, range))),
            Shift::Mute(on) => self.mute(&prop.id, true) == Some(*on),
            Shift::Value(value) => Key::parse(&prop.id)
                .and_then(|key| self.tuning(&key).value)
                .is_some_and(|now| same_value(&now, value)),
            Shift::Adjust(_) => false,
        }
    }

    fn prop_exists(&self, prop: &Prop) -> bool {
        match prop.kind {
            PropKind::Volume | PropKind::Mute => self.plugin_of(&prop.id).is_some(),
            PropKind::Value => Key::parse(&prop.id).is_some_and(|key| self.item(&key).is_some()),
        }
    }
}
