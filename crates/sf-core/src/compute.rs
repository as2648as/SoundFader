//! 由基本值、按鈕效果、總推桿與獨奏算出每個項目的目標值，以及畫面要顯示的狀態。

use sf_protocol::{Availability, Db, Label, Range, Scope, Value};

use crate::core::{Core, Engaged};
use crate::layout::{FaderLayout, Id, Layout, Level, is_shown};
use crate::level::{FULL, add, clamp, from_user, same, same_value};
use crate::operate::Hit;
use crate::pad::{Action, Change, Mode, Pad, Prop, PropKind, Shift, Subject, Target};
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

/// 推桿或總推桿屬於這一類。
fn is_kind(layout: &Layout, strip: &str, kind: &Key) -> bool {
    layout.faders.get(strip).is_some_and(|fader| {
        let (master, id) = Target::MASTER;
        match &fader.source {
            Some(source) => kind.is(&fader.plugin, source),
            None => kind.is(master, id),
        }
    })
}

/// 效果有沒有套用到這個東西，不管是否已經脫離。
pub(crate) fn aims(layout: &Layout, change: &Change, prop: &Prop) -> bool {
    change.shift.kind() == prop.kind
        && match &change.target {
            Subject::Fader(id) => *id == prop.id,
            Subject::Kind(kind) => is_kind(layout, &prop.id, kind),
            Subject::Value(key) => prop.is_value(&key.plugin, &key.id),
        }
}

pub(crate) fn affects(layout: &Layout, change: &Change, prop: &Prop) -> bool {
    !change.detached.contains(&prop.id) && aims(layout, change, prop)
}

/// 對象目前的每一個，包含已經脫離的。
pub(crate) fn props_of(layout: &Layout, change: &Change) -> Vec<Prop> {
    let kind = change.shift.kind();
    let prop = |id: &Id| Prop {
        kind,
        id: id.clone(),
    };
    match &change.target {
        Subject::Fader(id) => vec![prop(id)],
        Subject::Kind(key) => strips_of(layout, key).map(prop).collect(),
        Subject::Value(key) => vec![Prop::value(key)],
    }
}

fn strips_of<'a>(layout: &'a Layout, kind: &'a Key) -> impl Iterator<Item = &'a Id> {
    layout
        .faders
        .keys()
        .filter(move |id| is_kind(layout, id, kind))
}

impl Core {
    pub fn plugin_of(&self, strip: &str) -> Option<&str> {
        Some(&self.layout.faders.get(strip)?.plugin)
    }

    pub(crate) fn level(&self, strip: &str) -> Option<&Level> {
        Some(&self.layout.faders.get(strip)?.level)
    }

    pub(crate) fn level_mut(&mut self, strip: &str) -> Option<&mut Level> {
        self.layout_changed = true;
        Some(&mut self.layout.faders.get_mut(strip)?.level)
    }

    /// 目前能用的音量項目；裝置不在時沒有。
    pub(crate) fn volumes(&self, strip: &str) -> &[String] {
        let fader = self.present(strip);
        fader.map_or(&[], |fader| &fader.last.volumes)
    }

    pub(crate) fn mutes(&self, strip: &str) -> &[String] {
        self.present(strip).map_or(&[], |fader| &fader.last.mutes)
    }

    fn present(&self, strip: &str) -> Option<&FaderLayout> {
        let fader = self.layout.faders.get(strip)?;
        self.availability(strip).is_present().then_some(fader)
    }

    /// 每個聲道的電平代號。
    pub fn meters(&self, strip: &str) -> &[String] {
        let fader = self.layout.faders.get(strip);
        fader.map_or(&[], |fader| &fader.last.meters)
    }

    /// 可用範圍；沒有音量時是 `None`。
    pub(crate) fn range(&self, strip: &str) -> Option<Range> {
        let range = if self.is_computed(strip, PropKind::Volume) {
            FULL
        } else {
            let last = &self.layout.faders.get(strip)?.last;
            (!last.volumes.is_empty()).then_some(last.range)?
        };
        Some(Range {
            max: Db(range.max.0.min(MAX_DB)),
            ..range
        })
    }

    pub(crate) fn can_mute(&self, strip: &str) -> bool {
        let fader = self.layout.faders.get(strip);
        fader.is_some_and(|fader| fader.is_master() || !fader.last.mutes.is_empty())
    }

    /// 軟體沒有這個總音量或總靜音，由 SoundFader 計算後加到同一個群組的其他推桿。
    pub(crate) fn is_computed(&self, strip: &str, kind: PropKind) -> bool {
        let fader = self.layout.faders.get(strip);
        fader.is_some_and(|fader| {
            fader.is_master()
                && match kind {
                    PropKind::Volume => fader.last.volumes.is_empty(),
                    PropKind::Mute => fader.last.mutes.is_empty(),
                    PropKind::Value => false,
                }
        })
    }

    pub(crate) fn is_master(&self, strip: &str) -> bool {
        let fader = self.layout.faders.get(strip);
        fader.is_some_and(FaderLayout::is_master)
    }

    /// 仍有效的按鈕效果，由先按的到後按的。`temporary` 是 false 時略過「按住」。
    fn shifts(&self, temporary: bool, prop: impl FnOnce() -> Prop) -> Vec<&Shift> {
        // 每次重算每個項目都會呼叫，平常沒有按鈕開啟，不必組出字串
        if self.engaged.is_empty() {
            return Vec::new();
        }
        let prop = prop();
        let engaged = self.engaged.iter();
        engaged
            .filter(|engaged| temporary || !engaged.temporary)
            .flat_map(|engaged| &engaged.changes)
            .filter(|change| affects(&self.layout, change, &prop))
            .map(|change| &change.shift)
            .collect()
    }

    pub(crate) fn is_affected(&self, engaged: &Engaged, prop: &Prop) -> bool {
        let mut changes = engaged.changes.iter();
        changes.any(|change| affects(&self.layout, change, prop))
    }

    /// 推桿的音量，不含總推桿。
    pub(crate) fn volume(&self, strip: &str, temporary: bool) -> Option<Db> {
        let range = self.range(strip)?;
        let mut db = self.level(strip)?.db;
        for shift in self.shifts(temporary, || Prop::volume(strip)) {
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
        let volumes = self.volumes(strip).iter();
        volumes
            .filter_map(|id| plugin.items.get(id))
            .filter(|item| item.pending.is_none())
            .find_map(|item| item.display.clone())
    }

    fn mute_shift(&self, strip: &str, temporary: bool) -> Option<bool> {
        self.shifts(temporary, || Prop::mute(strip))
            .into_iter()
            .filter_map(|shift| match shift {
                Shift::Mute(on) => Some(*on),
                _ => None,
            })
            .next_back()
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
        self.computed_master(strip, PropKind::Volume)
            .and_then(|master| Some(clamp(self.volume(master, temporary)?, self.range(master)?)))
            .unwrap_or(Db(0.0))
    }

    pub(crate) fn host_mute(&self, strip: &str, temporary: bool) -> bool {
        self.computed_master(strip, PropKind::Mute)
            .and_then(|master| self.mute(master, temporary))
            .unwrap_or(false)
    }

    /// 要加到這支推桿的總推桿。
    fn computed_master(&self, strip: &str, kind: PropKind) -> Option<&Id> {
        let fader = self.layout.faders.get(strip)?;
        let master = self.layout.master_of(&fader.group)?;
        (!fader.is_master() && self.is_computed(master, kind)).then_some(master)
    }

    /// 同一群組有其他推桿獨奏，所以這支不出聲。
    pub(crate) fn excluded(&self, strip: &str) -> bool {
        let group = |id: &str| self.layout.faders.get(id).map(|fader| &fader.group);
        !self.solo.is_empty()
            && !self.solo.contains(strip)
            && !self.is_master(strip)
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
                .shifts(temporary, || Prop::value(&Key::new(plugin, id)))
                .into_iter()
                .filter_map(|shift| match shift {
                    Shift::Value(value) => Some(value),
                    _ => None,
                })
                .next_back()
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

    /// 推桿取自己、來源與群組中最差的；沒有列出的就是不在。
    pub fn availability(&self, strip: &str) -> Availability {
        let fader = self.layout.faders.get(strip);
        let Some(fader) = fader.filter(|fader| fader.listed) else {
            return Availability::Absent;
        };
        let source = fader.source_key();
        let source = source.and_then(|key| self.layout.sources.get(&key));
        let source = source.map_or(Availability::Active, |source| source.last.availability);
        let own = fader.last.availability;
        own.max(source).max(self.group_availability(&fader.group))
    }

    pub fn group_availability(&self, id: &str) -> Availability {
        let group = self.layout.groups.get(id).filter(|group| group.listed);
        group.map_or(Availability::Absent, |group| group.last.availability)
    }

    /// 現在能不能操作：已連線、存在，而且讀到所有項目目前的值。
    pub fn ready(&self, strip: &str) -> bool {
        let Some(plugin) = self.plugin_of(strip).and_then(|id| self.plugins.get(id)) else {
            return false;
        };
        if !self.availability(strip).is_present() {
            return false;
        }
        // 離線時會清掉清單與讀到的值，所以下面的條件都不成立
        let (volumes, mutes) = (self.volumes(strip), self.mutes(strip));
        let has_items = !volumes.is_empty() || !mutes.is_empty() || self.is_master(strip);
        plugin.listed
            && has_items
            && volumes.iter().chain(mutes).all(|id| {
                let item = plugin.items.get(id);
                item.is_some_and(|item| item.actual.is_some())
            })
    }

    pub(crate) fn ready_prop(&self, prop: &Prop) -> bool {
        match prop.kind {
            PropKind::Volume => self.range(&prop.id).is_some() && self.ready(&prop.id),
            PropKind::Mute => self.can_mute(&prop.id) && self.ready(&prop.id),
            PropKind::Value => Key::parse(&prop.id).is_some_and(|key| self.tuning(&key).ready),
        }
    }

    /// 推桿是不是隱藏，不含整個群組隱藏的情況。正在讓別支沒有聲音的一定顯示。
    pub fn hidden(&self, strip: &str) -> bool {
        self.layout.faders.get(strip).is_some_and(|fader| {
            let is_silencing = fader.is_master() && self.mute(strip, true) == Some(true);
            let in_use = self.solo.contains(strip) || is_silencing;
            !is_shown(in_use, fader.shown, !fader.last.hidden)
        })
    }

    /// 舊存檔轉換來的總推桿和群組代號相同，所以要分開查。裡面有獨奏時一定顯示，才找得到怎麼解除。
    pub fn is_group_hidden(&self, group: &str) -> bool {
        let has_solo = self.solo.iter().any(|id| {
            let fader = self.layout.faders.get(id);
            fader.is_some_and(|fader| fader.group == group)
        });
        let group = self.layout.groups.get(group);
        group.is_some_and(|it| !is_shown(has_solo, it.shown, !it.last.hidden))
    }

    /// 插件有沒有列出這支推桿；沒有時主畫面與編輯版面都不顯示。
    pub fn listed(&self, strip: &str) -> bool {
        let fader = self.layout.faders.get(strip);
        fader.is_some_and(|fader| fader.listed)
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
                    let master = self.layout.master_of(&fader.group);
                    master.is_some_and(|it| !self.mutes(it).is_empty() && self.silent(it))
                }),
            ready: self.ready(strip),
            availability: self.availability(strip),
            hidden: self.hidden(strip),
            listed: self.listed(strip),
            channels: self.meters(strip).len(),
            held_by: self.held.get(strip).copied(),
        }
    }

    /// 以讀回的靜音為準；還沒讀到時用計算的結果。
    fn silent(&self, strip: &str) -> bool {
        if self.is_computed(strip, PropKind::Mute) {
            return self.mute(strip, true).unwrap_or(false);
        }
        let Some(plugin) = self.plugin_of(strip).and_then(|id| self.plugins.get(id)) else {
            return false;
        };
        let is_silent = |id: &String, expected: Option<Value>, silence: &Value| {
            let read = plugin.items.get(id).and_then(|item| {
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
        let locked_at = |id: &Id| self.layout.faders.get(id).and_then(|fader| fader.slot);
        let (hidden, shown): (Vec<_>, Vec<_>) = layout
            .order
            .iter()
            .filter(|id| {
                let fader = self.layout.faders.get(*id);
                fader.is_some_and(|fader| fader.group == group && fader.listed)
            })
            .partition(|id| self.hidden(id));
        let (mut locked, mut order): (Vec<_>, Vec<_>) =
            shown.into_iter().partition(|id| locked_at(id).is_some());
        locked.sort_by_key(|id| locked_at(id));
        for id in locked {
            let at = locked_at(id).unwrap_or_default().min(order.len());
            order.insert(at, id);
        }
        (order, hidden)
    }

    /// 除了總推桿，還看得到其他推桿的群組才能折疊。`with_hidden` 是編輯版面時，隱藏的也看得到。
    pub fn can_fold(&self, group: &str, with_hidden: bool) -> bool {
        let (shown, hidden) = self.split_order(group);
        let hidden = hidden.into_iter().filter(|_| with_hidden);
        shown
            .into_iter()
            .chain(hidden)
            .any(|id| !self.is_master(id))
    }

    /// 選項屬於這個插件的哪些推桿；屬於群組的在總推桿上。
    pub fn scope_strips(&self, plugin: &str, scope: &Scope) -> Vec<Id> {
        match scope {
            Scope::Plugin => Vec::new(),
            Scope::Group { id } => {
                let group = self.group_id(plugin, id);
                let master = group.and_then(|group| self.layout.master_of(&group).cloned());
                master.into_iter().collect()
            }
            Scope::Fader { id } => self.fader_id(plugin, id).into_iter().collect(),
            Scope::Source { id } => strips_of(&self.layout, &Key::new(plugin, id))
                .cloned()
                .collect(),
        }
    }

    /// 插件的推桿代號對應到版面的哪一支。
    pub(crate) fn fader_id(&self, plugin: &str, id: &str) -> Option<Id> {
        let mut faders = self.layout.faders.iter();
        let found = faders.find(|(_, it)| it.listed && it.plugin == plugin && it.last.id == id);
        found.map(|(id, _)| id.clone())
    }

    /// 動作的對象，只包含仍存在的。
    pub(crate) fn target_strips(&self, target: &Target) -> Vec<Id> {
        match target {
            Target::Faders(ids) => {
                let known = ids.iter().filter(|id| self.plugin_of(id).is_some());
                known.cloned().collect()
            }
            Target::Kind(kind) => strips_of(&self.layout, kind).cloned().collect(),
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
                Target::Faders(ids) => {
                    ids.is_empty() || ids.iter().any(|id| self.plugin_of(id).is_none())
                }
                // 來源現在沒有推桿也有效，之後出現時才控制得到
                kind => *kind != Target::masters() && !self.knows_kind(kind),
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

    fn knows_kind(&self, target: &Target) -> bool {
        matches!(target, Target::Kind(kind) if self.layout.sources.contains_key(kind))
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
            for (Hit { prop, shift }, is_detached) in self.stacked_hits(engaged) {
                // 按下時離線的，恢復連線前不算
                if !self.prop_exists(&prop) || is_detached && !self.ready_prop(&prop) {
                    continue;
                }
                total += 1;
                matched += usize::from(match shift {
                    Shift::Adjust(_) => !is_detached,
                    _ => self.matches(&prop, &shift),
                });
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

    /// 開啟中的按鈕對每個東西最後的效果，以及是不是已經脫離。
    fn stacked_hits(&self, engaged: &Engaged) -> Vec<(Hit, bool)> {
        let mut hits: Vec<(Hit, bool)> = Vec::new();
        for change in &engaged.changes {
            for prop in props_of(&self.layout, change) {
                let is_detached = change.detached.contains(&prop.id);
                match hits.iter_mut().find(|(hit, _)| hit.prop == prop) {
                    Some((hit, detached)) => {
                        hit.shift = change.shift.after(&hit.shift);
                        *detached = is_detached;
                    }
                    None => hits.push((
                        Hit {
                            prop,
                            shift: change.shift.clone(),
                        },
                        is_detached,
                    )),
                }
            }
        }
        hits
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
