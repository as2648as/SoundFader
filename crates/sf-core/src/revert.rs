//! 沒有送到的調整要退回，不能一直顯示成新的值，也不能在插件恢復後突然生效。

use std::collections::BTreeSet;
use std::mem;

use sf_protocol::Value;

use crate::Key;
use crate::core::Core;
use crate::layout::{Id, Level};
use crate::level::same_value;
use crate::pad::{Prop, PropKind, Shift};
use crate::plugin::{Item, Kind, News, NewsFrom};

/// 剛調整，還沒有任何項目確認。
#[derive(Clone, Debug)]
pub(crate) struct Unproven {
    prop: Prop,
    /// 直接調整前的樣子
    before: Option<Before>,
    /// 疊加在總推桿上的按鈕，拿掉它們的效果就會恢復
    pads: Vec<Id>,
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
    pub(crate) fn note_stacked(&mut self, prop: &Prop, pad: &str) {
        if self.host_master(&prop.id) {
            self.unproven(prop).pads.push(pad.to_owned());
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
                pads: Vec::new(),
            });
            self.unproven.len() - 1
        });
        &mut self.unproven[at]
    }

    /// 調整這個對象時，項目的值會不會跟著改變。
    fn affects(&self, prop: &Prop, name: &str, id: &str, item: &Item) -> bool {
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
        let fader = self.layout.faders.get(strip);
        is_followed
            && fader.is_some_and(|fader| fader.group == master.id)
            && self.host_master(&master.id)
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
            let is_ours = self.host_master(&prop.id) && self.plugin_of(&prop.id) == Some(name);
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
            self.compare(name, |core, item| {
                let mut masters = reverted.iter();
                masters.any(|(master, _)| core.follows(item, master))
            });
        }
        reverted
    }

    fn put_back(&mut self, change: Unproven) {
        let Unproven { prop, before, pads } = change;
        for pad in pads {
            let mut engaged = self.engaged.iter();
            if engaged.any(|engaged| engaged.pad == pad && self.is_affected(engaged, &prop)) {
                self.drop_shift(Some(&pad), &prop);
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

    /// 沒有在等的項目和實際的值比較，不同的才要算到推桿上。
    fn compare(&mut self, name: &str, includes: impl Fn(&Self, &Item) -> bool) {
        let Some(mut plugin) = self.plugins.remove(name) else {
            return;
        };
        for (id, item) in &mut plugin.items {
            let is_known = item.pending.is_none() && item.actual.is_some() && !item.is_rounded;
            if !is_known || !includes(self, item) {
                continue;
            }
            let target = self.target(name, id, item, true);
            let is_same = target
                .as_ref()
                .zip(item.actual.as_ref())
                .is_some_and(|(target, actual)| same_value(target, actual));
            item.news = item.actual.clone().filter(|_| !is_same).map(|value| News {
                value,
                from: NewsFrom::Outside,
            });
            item.target = target;
        }
        self.plugins.insert(name.to_owned(), plugin);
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
        self.compare(name, |_, _| true);
        for prop in self.changed_props(name) {
            self.adopt(name, &prop);
        }
        // 總靜音退回後，獨奏的靜音又成為唯一的原因，要有紀錄才能還原
        self.update_restore();
    }
}
