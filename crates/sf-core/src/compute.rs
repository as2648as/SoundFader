//! 由基本值、按鈕效果、總推桿與獨奏算出每個項目的目標值，以及畫面要顯示的狀態。

use sf_protocol::{Availability, Db, Label, Range, Scope, Value};

use crate::Key;
use crate::core::{Core, Engaged};
use crate::layout::{FaderLayout, Id, Layout, Level, Screen, is_shown};
use crate::level::{DEFAULT_MAX_DB, HIGHEST_MAX_DB, add, clamp, from_user, same, same_value};
use crate::pad::{Change, Prop, PropKind, Shift, Subject, Target};
use crate::plugin::{Item, Kind};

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
    pub listed: bool,
    /// 有幾個聲道的電平
    pub channels: usize,
    /// 正在拖曳的連線
    pub held_by: Option<u64>,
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

    /// 軟體接受的範圍；由 SoundFader 計算的總音量沒有軟體的上限。沒有音量時是 `None`。
    fn software_range(&self, strip: &str) -> Option<Range> {
        if self.is_computed(strip, PropKind::Volume) {
            return Some(Range {
                min: Db::SILENCE,
                max: Db(HIGHEST_MAX_DB),
            });
        }
        let last = &self.layout.faders.get(strip)?.last;
        (!last.volumes.is_empty()).then_some(last.range)
    }

    /// 軟體自己的上限；由 SoundFader 計算的總音量沒有。
    pub fn software_max(&self, strip: &str) -> Option<Db> {
        let range = self.software_range(strip)?;
        (!self.is_computed(strip, PropKind::Volume)).then_some(range.max)
    }

    /// 從 SoundFader 調整時的範圍：使用者設定的最大音量與軟體的上限中較低的。沒有音量時是 `None`。
    pub(crate) fn range(&self, strip: &str) -> Option<Range> {
        let range = self.software_range(strip)?;
        let limit = self.layout.faders.get(strip)?.limit();
        Some(Range {
            max: Db(range.max.0.min(limit.0)),
            ..range
        })
    }

    /// 對象裡最高的最大音量。同一個效果可能有好幾支，各自的上限在計算時才套用。
    pub(crate) fn loudest_limit(&self, target: &Subject) -> Range {
        let faders = self.layout.faders.iter();
        let limits = faders
            .filter(|(id, _)| match target {
                Subject::Fader(own) => own == *id,
                Subject::Kind(kind) => is_kind(&self.layout, id, kind),
                Subject::Value(_) => false,
            })
            .map(|(_, fader)| fader.limit().0);
        Range {
            min: Db::SILENCE,
            max: Db(limits.reduce(f64::max).unwrap_or(DEFAULT_MAX_DB)),
        }
    }

    /// 送給軟體的上限：最大音量。維持軟體裡原本的音量時不壓低它，等使用者調整才降下來。
    fn ceiling(&self, strip: &str, temporary: bool) -> Option<Range> {
        let range = self.range(strip)?;
        let original = self.level(strip)?.db.filter(|db| db.0 > range.max.0);
        let Some(original) = original else {
            return Some(range);
        };
        let is_plain = |id: &str| self.shifts(temporary, || Prop::volume(id)).is_empty();
        let is_original = is_plain(strip)
            && self
                .computed_master(strip, PropKind::Volume)
                .is_none_or(|master| {
                    is_plain(master) && same(self.host_volume(strip, temporary), Db(0.0))
                });
        let software = self.software_range(strip)?;
        Some(Range {
            max: if is_original {
                Db(original.0.min(software.max.0))
            } else {
                range.max
            },
            ..range
        })
    }

    /// 使用者調整總推桿時，在軟體裡調得比最大音量高的推桿也降下來。
    pub(crate) fn rein_in(&mut self, master: &Prop) {
        if master.kind != PropKind::Volume || !self.is_computed(&master.id, master.kind) {
            return;
        }
        let ids: Vec<Id> = self.layout.faders.keys().cloned().collect();
        for id in ids {
            let is_follower = self.computed_master(&id, PropKind::Volume) == Some(&master.id);
            let Some(range) = self.range(&id).filter(|_| is_follower) else {
                continue;
            };
            let is_over = |level: &Level| level.db.is_some_and(|db| db.0 > range.max.0);
            if self.level(&id).is_some_and(is_over)
                && let Some(level) = self.level_mut(&id)
            {
                level.db = Some(range.max);
            }
        }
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
                    PropKind::Value | PropKind::Solo => false,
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
                Shift::Level(value) => db = Some(clamp(*value, range)),
                Shift::Adjust(by) => {
                    db = db.map(|db| from_user(add(clamp(db, range), Db(*by)), range));
                }
                _ => {}
            }
        }
        db
    }

    /// 畫面上推桿的位置。在軟體裡調得比最大音量高時照實顯示。
    pub(crate) fn shown_volume(&self, strip: &str) -> Option<Db> {
        Some(clamp(
            self.volume(strip, true)?,
            self.software_range(strip)?,
        ))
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
            .and_then(|master| {
                let range = self.software_range(master)?;
                Some(clamp(self.volume(master, temporary)?, range))
            })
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
        // 每次重算每個項目都會呼叫，平常沒有獨奏
        if !self.engaged.iter().any(Engaged::is_solo) || self.is_master(strip) {
            return false;
        }
        let group = |id: &str| self.layout.faders.get(id).map(|fader| &fader.group);
        let own = group(strip);
        own.is_some() && !self.is_soloed(strip) && self.soloed().any(|other| group(other) == own)
    }

    /// 獨奏中的推桿。
    fn soloed(&self) -> impl Iterator<Item = &Id> {
        let layers = self.engaged.iter().flat_map(|engaged| &engaged.changes);
        layers.filter_map(|change| match (&change.shift, &change.target) {
            (Shift::Solo, Subject::Fader(id)) => Some(id),
            _ => None,
        })
    }

    pub(crate) fn is_soloed(&self, strip: &str) -> bool {
        self.soloed().any(|id| id == strip)
    }

    /// 因為總靜音或別的推桿獨奏而不出聲，和推桿自己的靜音無關。
    fn is_silenced(&self, strip: &str, temporary: bool) -> bool {
        self.host_mute(strip, temporary) || temporary && self.excluded(strip)
    }

    /// 因為別的推桿獨奏而不出聲的項目，沒有獨奏時應該是什麼值；其他的沒有。
    ///
    /// 只有獨奏造成的靜音，使用者在軟體裡解除後不會搶回來。
    pub(crate) fn without_solo(&self, item: &Item, id: &str) -> Option<Value> {
        let strip = item.strip.as_ref().filter(|strip| self.excluded(strip))?;
        self.strip_target(strip, id, item.kind, true, self.host_mute(strip, true))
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
            (Kind::Volume | Kind::Mute, Some(strip)) => {
                let is_silenced = self.is_silenced(strip, temporary);
                self.strip_target(strip, id, item.kind, temporary, is_silenced)
            }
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

    fn strip_target(
        &self,
        strip: &str,
        id: &str,
        kind: Kind,
        temporary: bool,
        is_silenced: bool,
    ) -> Option<Value> {
        if kind == Kind::Mute {
            let own = self.item_mute(strip, id, temporary)?;
            return Some(Value::Switch(own || is_silenced));
        }
        let range = self.range(strip)?;
        // 不能靜音的推桿，不出聲時把音量降到最低
        if !self.can_mute(strip) && is_silenced {
            return Some(Value::Level(clamp(Db::SILENCE, range)));
        }
        let own = add(self.volume(strip, temporary)?, self.offset(strip, id));
        let sum = add(own, self.host_volume(strip, temporary));
        Some(Value::Level(clamp(sum, self.ceiling(strip, temporary)?)))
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
            PropKind::Solo => self.ready(&prop.id),
        }
    }

    /// 推桿在這個畫面是不是隱藏，不含整個群組隱藏的情況。正在讓別支沒有聲音的一定顯示。
    pub fn hidden(&self, strip: &str, screen: Screen) -> bool {
        self.layout.faders.get(strip).is_some_and(|fader| {
            let is_silencing = fader.is_master() && self.mute(strip, true) == Some(true);
            let in_use = self.is_soloed(strip) || is_silencing;
            !is_shown(in_use, fader.seen[screen].shown, !fader.last.hidden)
        })
    }

    /// 舊存檔轉換來的總推桿和群組代號相同，所以要分開查。裡面有獨奏時一定顯示，才找得到怎麼解除。
    pub fn is_group_hidden(&self, group: &str, screen: Screen) -> bool {
        let has_solo = self.soloed().any(|id| {
            let fader = self.layout.faders.get(id);
            fader.is_some_and(|fader| fader.group == group)
        });
        let group = self.layout.groups.get(group);
        group.is_some_and(|it| !is_shown(has_solo, it.seen[screen].shown, !it.last.hidden))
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
            solo: self.is_soloed(strip),
            // 由我們計算的總靜音已經反映在每支推桿讀回的靜音
            silent: self.silent(strip)
                || fader.is_some_and(|fader| {
                    let master = self.layout.master_of(&fader.group);
                    master.is_some_and(|it| !self.mutes(it).is_empty() && self.silent(it))
                }),
            ready: self.ready(strip),
            availability: self.availability(strip),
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
    pub fn strip_order(&self, group: &str, screen: Screen) -> Vec<Id> {
        let (shown, hidden) = self.split_order(group, screen);
        shown.into_iter().chain(hidden).cloned().collect()
    }

    pub(crate) fn split_order(&self, group: &str, screen: Screen) -> (Vec<&Id>, Vec<&Id>) {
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
            .partition(|id| self.hidden(id, screen));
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
    pub fn can_fold(&self, group: &str, screen: Screen, with_hidden: bool) -> bool {
        let (shown, hidden) = self.split_order(group, screen);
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
            Shift::Adjust(_) | Shift::Solo => false,
        }
    }

    pub(crate) fn prop_exists(&self, prop: &Prop) -> bool {
        match prop.kind {
            PropKind::Volume | PropKind::Mute | PropKind::Solo => {
                self.plugin_of(&prop.id).is_some()
            }
            PropKind::Value => Key::parse(&prop.id).is_some_and(|key| self.item(&key).is_some()),
        }
    }
}
