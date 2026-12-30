//! 沒有送到的調整要退回，不能一直顯示成新的值，也不能在插件恢復後突然生效。

use std::collections::BTreeSet;
use std::mem;

use sf_protocol::{Db, Value};

use crate::Key;
use crate::core::{Core, Spot};
use crate::layout::{Id, Level};
use crate::level::{clamp, same_value};
use crate::pad::{Prop, PropKind, Shift};
use crate::plugin::{Item, Kind, News, NewsFrom, Plugin};

/// 剛調整，還沒有任何項目確認。
#[derive(Clone, Debug)]
pub(crate) struct Unproven {
    prop: Prop,
    /// 直接調整前的樣子
    before: Option<Before>,
    /// 疊加在總推桿上的按鈕，拿掉它們的效果就會恢復
    spots: Vec<Spot>,
}

#[derive(Clone, Debug)]
enum Before {
    Level(Level),
    Value(Option<Value>),
}

impl Core {
    /// 直接調整之前，記下原本的樣子。
    pub(crate) fn note_change(&mut self, prop: &Prop) {
        let mut noted = self.unproven.iter();
        if noted.any(|change| change.prop == *prop && change.before.is_some()) {
            return;
        }
        let before = match prop.kind {
            PropKind::Value => {
                let base = Key::parse(&prop.id).and_then(|key| self.item(&key)?.base.clone());
                Some(Before::Value(base))
            }
            _ => self.level(&prop.id).cloned().map(Before::Level),
        };
        self.unproven(prop).before = before;
    }

    /// 按鈕疊加在推桿上時，推桿自己的項目在等就知道還沒送到；由 SoundFader 計算的總推桿沒有項目，要記下來。
    pub(crate) fn note_stacked(&mut self, prop: &Prop, spot: &Spot) {
        if self.is_computed(&prop.id, prop.kind) {
            self.unproven(prop).spots.push(spot.clone());
        }
    }

    /// 軟體接受了等待中的值。
    pub(crate) fn prove(&mut self, name: &str, id: &str, item: &Item) {
        let mut unproven = mem::take(&mut self.unproven);
        unproven.retain(|change| !self.affects(&change.prop, name, id, item));
        self.unproven = unproven;
    }

    fn unproven(&mut self, prop: &Prop) -> &mut Unproven {
        let at = self.unproven.iter().position(|it| it.prop == *prop);
        let at = at.unwrap_or_else(|| {
            self.unproven.push(Unproven {
                prop: prop.clone(),
                before: None,
                spots: Vec::new(),
            });
            self.unproven.len() - 1
        });
        &mut self.unproven[at]
    }

    /// 調整這個對象時，項目的值會不會跟著改變。
    pub(crate) fn affects(&self, prop: &Prop, name: &str, id: &str, item: &Item) -> bool {
        item.belongs(prop, name, id) || self.follows(item, prop)
    }

    /// 項目的值受這個由 SoundFader 計算的總推桿影響。
    fn follows(&self, item: &Item, master: &Prop) -> bool {
        let Some(strip) = &item.strip else {
            return false;
        };
        let is_followed = match (item.kind, master.kind) {
            (Kind::Volume, PropKind::Volume) | (Kind::Mute, PropKind::Mute) => true,
            // 不能靜音的推桿，總靜音時降低音量
            (Kind::Volume, PropKind::Mute) => !self.can_mute(strip),
            _ => false,
        };
        let group = |id: &str| self.layout.faders.get(id).map(|fader| &fader.group);
        is_followed
            && *strip != master.id
            && self.is_computed(&master.id, master.kind)
            && group(strip) == group(&master.id)
    }

    fn owner(&self, prop: &Prop) -> Option<String> {
        match prop.kind {
            PropKind::Value => Key::parse(&prop.id).map(|key| key.plugin),
            _ => self.plugin_of(&prop.id).map(str::to_owned),
        }
    }

    fn is_waited(&self, prop: &Prop) -> bool {
        let owner = self.owner(prop);
        let Some((name, plugin)) = owner.and_then(|name| self.plugins.get_key_value(&name)) else {
            return false;
        };
        let mut items = plugin.items.iter();
        items.any(|(id, item)| item.pending.is_some() && self.affects(prop, name, id, item))
    }

    /// 沒有項目要跟著改變時，調整直接生效，不必等。
    pub(crate) fn forget_proven(&mut self) {
        let mut unproven = mem::take(&mut self.unproven);
        unproven.retain(|change| self.is_waited(&change.prop));
        self.unproven = unproven;
    }

    /// 沒有任何推桿跟著改變的總推桿退回原本的值，回傳退回的總推桿與原本要改成的值。
    ///
    /// 不退回的話，讀回的值會算到推桿上：推桿反過來調高，下次拉回總推桿時突然變大聲。
    pub(crate) fn revert_masters(&mut self, name: &str) -> Vec<(Prop, Shift)> {
        let mut reverted = Vec::new();
        for change in mem::take(&mut self.unproven) {
            let prop = change.prop.clone();
            let is_ours =
                self.is_computed(&prop.id, prop.kind) && self.plugin_of(&prop.id) == Some(name);
            if !is_ours || self.is_waited(&prop) {
                self.unproven.push(change);
                continue;
            }
            let tried = match prop.kind {
                PropKind::Volume => self.shown_volume(&prop.id).map(Shift::Level),
                _ => self.mute(&prop.id, true).map(Shift::Mute),
            };
            self.put_back(change);
            reverted.extend(tried.map(|tried| (prop, tried)));
        }
        if !reverted.is_empty() {
            self.compare(name, false, |core, item| {
                let mut masters = reverted.iter();
                masters.any(|(master, _)| core.follows(item, master))
            });
        }
        reverted
    }

    fn put_back(&mut self, change: Unproven) {
        let Unproven {
            prop,
            before,
            spots,
        } = change;
        for spot in spots {
            let mut engaged = self.engaged.iter();
            if engaged.any(|engaged| engaged.spot == spot && self.is_affected(engaged, &prop)) {
                self.drop_shift(Some(&spot), &prop);
            }
        }
        match before {
            Some(Before::Value(value)) => {
                let item = Key::parse(&prop.id)
                    .and_then(|key| self.plugins.get_mut(&key.plugin)?.items.get_mut(&key.id));
                if let Some(item) = item {
                    item.base = value;
                }
            }
            Some(Before::Level(before)) => {
                let Some(level) = self.level_mut(&prop.id) else {
                    return;
                };
                if prop.kind == PropKind::Volume {
                    level.db = before.db;
                    level.offsets = before.offsets;
                } else {
                    level.mute = before.mute;
                    level.muted = before.muted;
                }
            }
            None => {}
        }
    }

    /// 項目和目前的值比較，不同的才要算到推桿上。`with_pending` 是還沒確認的也算已經改變，否則不比較。
    fn compare(&mut self, name: &str, with_pending: bool, includes: impl Fn(&Self, &Item) -> bool) {
        let Some(mut plugin) = self.plugins.remove(name) else {
            return;
        };
        for (id, item) in &mut plugin.items {
            let from = item
                .news
                .as_ref()
                .map_or(NewsFrom::Outside, |news| news.from);
            // 要還原的、照抄的與新增的項目有自己的處理方式
            let is_plain = !matches!(
                from,
                NewsFrom::Recovered | NewsFrom::Copied | NewsFrom::Added
            );
            let current = match &item.pending {
                Some(pending) if with_pending => Some(&pending.value),
                Some(_) => None,
                None => item.actual.as_ref(),
            };
            let Some(current) = current.filter(|_| is_plain && !item.is_rounded).cloned() else {
                continue;
            };
            if !includes(self, item) {
                continue;
            }
            let target = self.target(name, id, item, true);
            let is_same = target
                .as_ref()
                .is_some_and(|target| same_value(target, &current));
            item.news = (!is_same).then_some(News {
                value: current,
                from,
            });
            item.target = target;
        }
        self.plugins.insert(name.to_owned(), plugin);
    }

    /// 在軟體裡一次靜音整個群組、總靜音時解除，或總推桿在最底時調高：改變的是總推桿。
    ///
    /// 回傳有沒有改變；改變後其他推桿的值要重新比較。
    pub(crate) fn follow_software(&mut self, name: &str) -> bool {
        let Some(plugin) = self.plugins.get(name) else {
            return false;
        };
        let faders = self.layout.faders.iter();
        let masters = faders.filter(|(_, fader)| fader.is_master() && fader.plugin == name);
        let changes: Vec<(Prop, Shift)> = masters
            .flat_map(|(id, _)| {
                [
                    self.outside_mute(id, name, plugin),
                    self.outside_raise(id, name, plugin),
                ]
            })
            .flatten()
            .collect();
        for (prop, shift) in &changes {
            if let Some(level) = self.level_mut(&prop.id) {
                match shift {
                    Shift::Mute(on) => level.mute = Some(*on),
                    Shift::Level(db) => level.db = Some(*db),
                    _ => {}
                }
            }
            self.detach(prop);
        }
        if changes.is_empty() {
            return false;
        }
        self.compare(name, true, |core, item| {
            let mut masters = changes.iter();
            masters.any(|(master, _)| core.follows(item, master))
        });
        true
    }

    fn outside_mute(&self, id: &str, name: &str, plugin: &Plugin) -> Option<(Prop, Shift)> {
        let master = Prop::mute(id);
        if !self.is_computed(id, master.kind) {
            return None;
        }
        if self.mute(id, true) == Some(true) {
            let is_open = self.is_opened(&master, name, plugin);
            return is_open.then_some((master, Shift::Mute(false)));
        }
        let mut muted = 0;
        for strip in self.members(id) {
            if !self.is_silenced_outside(strip, plugin)? {
                return None;
            }
            let mutes = self.mutes(strip).iter();
            let mut news = mutes.filter_map(|it| plugin.items.get(it)?.news.as_ref());
            let is_muted = |news: &News| is_outside(news) && news.value == Value::Switch(true);
            muted += usize::from(news.any(is_muted));
        }
        // 只有一支改變時，看不出是要靜音整個群組
        (muted > 1).then_some((master, Shift::Mute(true)))
    }

    fn outside_raise(&self, id: &str, name: &str, plugin: &Plugin) -> Option<(Prop, Shift)> {
        let master = Prop::volume(id);
        let is_lowest =
            self.is_computed(id, master.kind) && self.shown_volume(id) == Some(Db::SILENCE);
        let is_open = is_lowest && self.is_opened(&master, name, plugin);
        is_open.then_some((master, Shift::Level(Db(0.0))))
    }

    /// 這個總推桿讓整個群組沒有聲音時，在軟體裡讓其中一個出聲。
    fn is_opened(&self, master: &Prop, name: &str, plugin: &Plugin) -> bool {
        // 剛出現的推桿與項目還沒有按鈕的效果，之後會加上；只看使用者自己設定的總推桿
        let is_own = self
            .level(&master.id)
            .is_some_and(|level| match master.kind {
                PropKind::Mute => level.mute == Some(true),
                _ => level.db == Some(Db::SILENCE),
            });
        plugin.items.iter().any(|(id, item)| {
            let Some(news) = item.news.as_ref().filter(|_| self.follows(item, master)) else {
                return false;
            };
            let is_new = news.from == NewsFrom::Added
                || item
                    .prop(name, id)
                    .is_some_and(|prop| self.is_unread(&prop));
            (is_outside(news) || is_new)
                && (is_own || !is_new)
                && self.is_audible(item, &news.value)
        })
    }

    fn is_audible(&self, item: &Item, value: &Value) -> bool {
        let range = item.strip.as_ref().and_then(|strip| self.range(strip));
        match value {
            Value::Switch(is_muted) => !is_muted,
            Value::Level(db) => range.is_some_and(|range| *db > clamp(Db::SILENCE, range)),
            Value::Choice(_) => false,
        }
    }

    /// 和這支總推桿同一個群組，而且可以調整的推桿。
    fn members(&self, master: &str) -> impl Iterator<Item = &Id> {
        let group = self.layout.faders.get(master).map(|fader| &fader.group);
        let faders = self.layout.faders.iter();
        faders
            .filter(move |(_, fader)| !fader.is_master() && Some(&fader.group) == group)
            .map(|(id, _)| id)
            .filter(|id| self.availability(id).is_present())
    }

    /// 推桿在軟體裡是靜音的，包含已經送出、還沒確認的；還沒讀完時不知道。沒有靜音的看音量是不是在最底。
    fn is_silenced_outside(&self, strip: &str, plugin: &Plugin) -> Option<bool> {
        let mutes = self.mutes(strip);
        let items = if mutes.is_empty() {
            self.volumes(strip)
        } else {
            mutes
        };
        let mut is_silent = true;
        for id in items {
            let item = plugin.items.get(id)?;
            let pending = item.pending.as_ref().map(|pending| &pending.value);
            is_silent &= !self.is_audible(item, pending.or(item.actual.as_ref())?);
        }
        Some(is_silent)
    }

    /// 有讀回值要算到推桿上的對象。
    pub(crate) fn changed_props(&self, name: &str) -> Vec<Prop> {
        let items = self.plugins.get(name).into_iter().flat_map(|it| &it.items);
        let news = items.filter(|(_, item)| item.news.is_some());
        let changed: BTreeSet<Prop> = news.filter_map(|(id, item)| item.prop(name, id)).collect();
        changed.into_iter().collect()
    }

    /// 不再等插件確認，沒有送到的調整全部退回。
    pub fn abandon(&mut self) {
        let mut waiting: Vec<String> = self.plugins.keys().cloned().collect();
        waiting.retain(|name| !self.is_settled(name));
        for name in waiting {
            self.withdraw_unconfirmed(&name);
        }
    }

    /// 還沒確認就中斷：直接調整的部分退回原本的樣子，不會一直顯示沒有送到的設定，恢復後也不會補送。
    ///
    /// 獨奏與按鈕疊加在推桿上的留著，恢復連線後依還原紀錄處理。
    pub(crate) fn withdraw_unconfirmed(&mut self, name: &str) {
        for change in mem::take(&mut self.unproven) {
            if self.owner(&change.prop).as_deref() == Some(name) {
                self.put_back(change);
            } else {
                self.unproven.push(change);
            }
        }
        let Some(plugin) = self.plugins.get_mut(name) else {
            return;
        };
        for (id, item) in &mut plugin.items {
            let is_direct = !self.restore.contains_key(&Key::new(name, id));
            if is_direct && item.actual.is_some() && item.pending.take().is_some() {
                item.actual = item.latest.take().or(item.actual.take());
            }
        }
        // 可能送到了一部分，以最後讀到的值為準
        self.compare(name, false, |_, _| true);
        for prop in self.changed_props(name) {
            self.adopt(name, &prop);
        }
        // 總靜音退回後，獨奏的靜音又成為唯一的原因，要有紀錄才能還原
        self.update_restore();
    }
}

/// 使用者在軟體裡改的，或第一次讀到就和記住的不同。
fn is_outside(news: &News) -> bool {
    matches!(news.from, NewsFrom::Outside | NewsFrom::First)
}
