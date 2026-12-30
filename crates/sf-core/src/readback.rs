//! 處理插件送來的事件，以及把讀回的值算到推桿上。

use std::collections::BTreeMap;

use sf_protocol::{
    CommandState, Connection, Db, Form, Info, Label, State, Status, Text, UnusableItem, Value,
};

use crate::Key;
use crate::compute::affects;
use crate::core::{ANSWER_MS, Core, Effect, Event, Failed, Failure, Kept, Owner, Spot};
use crate::function::{Function, Until};
use crate::items::is_shared;
use crate::lamp::Countdown;
use crate::layout::Id;
use crate::level::{add, same, same_value, subtract};
use crate::operate::By;
use crate::pad::{Prop, PropKind, Shift};
use crate::plugin::{Cause, Item, Kind, News, NewsFrom, Phase, PluginEvent, Reported};

/// 插件回報的一個項目。
#[derive(Default)]
struct Reading {
    id: String,
    value: Option<Value>,
    display: Option<Label>,
    reason: Option<Text>,
    /// 回答哪一次設定；沒有時是外部的改變
    batch: Option<u64>,
    /// 照抄了哪一個靜音項目
    copied_from: Option<String>,
    /// 沒有等到回答，或整批被拒絕：以最後讀到的值為準
    is_lost: bool,
}

struct Missed {
    cause: Option<Cause>,
    change: Option<(Prop, Shift)>,
    /// 建立新路由時失敗
    creating: Option<Id>,
    option: Option<Key>,
    reason: Option<Text>,
    hidden: Option<String>,
}

impl Core {
    /// 登記已安裝的插件；沒有登記的插件送來的事件會被忽略。
    pub fn add_plugin(&mut self, id: &str) {
        self.plugins.entry(id.to_owned()).or_default();
    }

    /// 移除插件；版面仍保留，重新加入時恢復。
    pub fn remove_plugin(&mut self, id: &str) {
        self.lose(id);
        self.plugins.remove(id);
    }

    pub fn phase(&self, plugin: &str) -> Phase {
        self.plugins
            .get(plugin)
            .map(|plugin| plugin.phase)
            .unwrap_or_default()
    }

    /// 離線的原因。
    pub fn reason(&self, plugin: &str) -> Option<&Text> {
        self.plugins.get(plugin)?.reason.as_ref()
    }

    /// 設定頁的資訊與設定。插件沒有執行時是空的。
    pub fn page(&self, plugin: &str) -> Option<(&Info, &Form)> {
        let plugin = self.plugins.get(plugin)?;
        Some((&plugin.info, &plugin.form))
    }

    pub fn notices(&self, plugin: &str) -> impl Iterator<Item = &sf_protocol::Notice> {
        self.plugins
            .get(plugin)
            .into_iter()
            .flat_map(|plugin| plugin.notices.values())
    }

    pub fn plugin_event(&mut self, name: &str, event: PluginEvent, now: u64) {
        let Some(plugin) = self.plugins.get_mut(name) else {
            return;
        };
        match event {
            PluginEvent::Starting => self.enter(name, Phase::Starting),
            PluginEvent::Restarting => self.enter(name, Phase::Restarting),
            PluginEvent::Stopped(phase) => self.enter(name, phase),
            PluginEvent::Status(status) => self.connection(name, status),
            PluginEvent::Info(info) => plugin.info = info,
            PluginEvent::Form(form) => plugin.form = form,
            PluginEvent::Running | PluginEvent::Answered { .. } => {}
            PluginEvent::Changed => {
                self.request_list(name);
            }
            PluginEvent::Notice(notice) => {
                plugin.notices.insert(notice.id.clone(), notice);
            }
            PluginEvent::Withdraw(withdraw) => {
                plugin.notices.remove(&withdraw.id);
            }
            PluginEvent::State(state) => self.state(name, state, now),
            PluginEvent::Listed { tag, catalog } => self.listed_reply(name, tag, catalog),
            PluginEvent::SetDone { batch, result } => self.set_done(name, batch, result, now),
            PluginEvent::RunDone { batch, result } => self.run_done(name, batch, result),
        }
        self.continue_steps(now);
    }

    fn set_phase(&mut self, name: &str, phase: Phase) {
        if let Some(plugin) = self.plugins.get_mut(name) {
            plugin.phase = phase;
            plugin.reason = None;
        }
    }

    /// 插件程序的狀態改變：先前的狀態與提醒都失效。
    fn enter(&mut self, name: &str, phase: Phase) {
        self.lose(name);
        self.set_phase(name, phase);
        if let Some(plugin) = self.plugins.get_mut(name) {
            plugin.notices.clear();
            plugin.info = Info::default();
            plugin.form = Form::default();
        }
    }

    fn connection(&mut self, name: &str, status: Status) {
        let phase = match status.connection {
            Connection::Connected => Phase::Connected,
            Connection::Offline => Phase::Offline,
            Connection::Restarting => Phase::Restarting,
        };
        let Some(plugin) = self.plugins.get(name) else {
            return;
        };
        if matches!(
            plugin.phase,
            Phase::Disabled | Phase::Failed | Phase::Incompatible
        ) {
            return;
        }
        let connecting = phase == Phase::Connected && !plugin.connected();
        if phase != Phase::Connected {
            self.lose(name);
        }
        if let Some(plugin) = self.plugins.get_mut(name) {
            plugin.phase = phase;
            plugin.reason = status.reason;
        }
        if connecting {
            self.request_list(name);
        }
    }

    /// 失去連線：丟掉還沒送出的操作，不會在恢復後補送。
    ///
    /// 獨奏與「按住」一併解除，用還原紀錄在恢復連線後還原。
    fn lose(&mut self, name: &str) {
        self.withdraw_unconfirmed(name);
        self.drop_unconfirmed(name);
        let strips: Vec<Id> = self
            .layout
            .faders
            .iter()
            .filter(|(_, fader)| fader.plugin == name)
            .map(|(id, _)| id)
            .chain(
                self.layout
                    .groups
                    .iter()
                    .filter(|(_, group)| group.plugin == name)
                    .map(|(id, _)| id),
            )
            .cloned()
            .collect();
        for strip in &strips {
            self.release_strip(strip);
        }
        self.kept.retain(|kept| kept.option.plugin != name);
        self.drop_temporary(|prop| match prop.kind {
            PropKind::Value => Key::parse(&prop.id).is_some_and(|key| key.plugin == name),
            _ => strips.contains(&prop.id),
        });
        self.forget_requests(name);
        self.lose_commands(name);
        let Some(plugin) = self.plugins.get_mut(name) else {
            return;
        };
        plugin.reports.clear();
        plugin.queue.clear();
        plugin.in_flight = None;
        plugin.listed = false;
        plugin.watch = None;
        plugin.items.retain(|_, item| {
            item.forget();
            item.kind == Kind::Free || item.strip.is_some()
        });
        // 按鈕開啟期間的選項，恢復連線後仍要知道原本的值
        for (id, item) in &mut plugin.items {
            if let Some(base) = item.base.take() {
                self.saved_values.insert(Key::new(name, id), base);
            }
        }
    }

    /// 「切換」按鈕剛按下、還沒確認就斷線：當作沒按，恢復連線後才不會突然生效。
    fn drop_unconfirmed(&mut self, name: &str) {
        let Some(plugin) = self.plugins.remove(name) else {
            return;
        };
        let mut items = plugin.items.iter();
        if items.any(|(_, item)| item.pending.is_some()) {
            let waiting = |prop: &Prop| {
                let mut items = plugin.items.iter();
                items.any(|(id, item)| item.pending.is_some() && item.belongs(prop, name, id))
            };
            self.detach_where(|_| true, waiting);
        }
        for (id, item) in &plugin.items {
            if item.pending.is_some()
                && let Some(original) = self.target(name, id, item, false)
                && let Some(written) = self.restore.get_mut(&Key::new(name, id))
            {
                written.original = original;
            }
        }
        self.plugins.insert(name.to_owned(), plugin);
    }

    fn state(&mut self, name: &str, mut state: State, now: u64) {
        self.set_reports(name, std::mem::take(&mut state.commands), now);
        self.set_availability(name, &state);
        self.read(
            name,
            state.items.into_iter().map(|item| Reading {
                id: item.id,
                value: item.value,
                display: item.display,
                reason: item.reason,
                batch: item.batch,
                copied_from: item.copied_from,
                is_lost: false,
            }),
            &state.unusable,
        );
        self.set_marks(name, state.marks);
        for UnusableItem { option, item } in state.unusable {
            let option = Key::new(name, &option);
            // 已經改選別的才失敗時，剛才的讀取沒有回報，另外通知
            if self.hide_unusable(&option, &item) {
                self.push_once(Event::OptionFailed {
                    option,
                    reason: None,
                    hidden: Some(item),
                });
            }
        }
    }

    fn set_reports(&mut self, name: &str, states: Vec<CommandState>, now: u64) {
        let Some(plugin) = self.plugins.get_mut(name) else {
            return;
        };
        for state in states {
            let wait = state.left_ms.map(|left| Countdown {
                ends: now.saturating_add(left),
                seconds: u32::try_from(left.div_ceil(1_000)).unwrap_or(u32::MAX),
            });
            let report = Reported {
                lit: state.lit,
                busy: state.busy,
                text: state.text,
                wait,
                blocked: state.blocked,
            };
            plugin.reports.insert(state.id, report);
        }
    }

    /// 不能用的項目從清單隱藏；使用中的一律顯示。回傳是不是剛隱藏的。
    fn hide_unusable(&mut self, option: &Key, item: &str) -> bool {
        let in_use = self.item(option).and_then(|state| {
            let value = state.latest.as_ref().or(state.actual.as_ref())?;
            Some(*value == Value::Choice(item.to_owned()))
        });
        if in_use != Some(false)
            || !self.has_item(option, item)
            || !self.is_item_listed(option, item)
        {
            return false;
        }
        let catalog = self.catalog(&option.plugin);
        let is_shared = catalog.is_some_and(|catalog| is_shared(catalog, &option.id));
        self.set_unusable(option, item, is_shared);
        true
    }

    /// 插件一直沒有回答，視為沒有成功。
    pub(crate) fn give_up(&mut self, name: &str, ids: Vec<String>) {
        let lost = ids.into_iter().map(|id| Reading {
            id,
            is_lost: true,
            ..Reading::default()
        });
        self.read(name, lost, &[]);
    }

    fn read(
        &mut self,
        name: &str,
        readings: impl Iterator<Item = Reading>,
        unusable: &[UnusableItem],
    ) {
        let Some(mut plugin) = self.plugins.remove(name) else {
            return;
        };
        let mut changed: Vec<Prop> = Vec::new();
        let mut missed = Vec::new();
        let mut undone: Vec<(Option<Spot>, Prop)> = Vec::new();
        let mut seen: Vec<Prop> = Vec::new();
        for reading in readings {
            let Some(item) = plugin.items.get_mut(&reading.id) else {
                continue;
            };
            let id = reading.id.clone();
            // 拖曳中斷，沒有經過放開：結果已經收到了
            let reading = match &item.pending {
                Some(pending) if reading.is_lost && pending.is_answered => Reading {
                    value: item.latest.take(),
                    reason: item.latest_reason.take(),
                    batch: pending.batch,
                    ..Reading::default()
                },
                _ => reading,
            };
            if reading
                .value
                .as_ref()
                .is_some_and(|value| !item.accepts(value))
            {
                continue;
            }
            if reading.value.is_some() {
                item.display = reading.display;
                if !self.kept.is_empty() {
                    seen.extend(item.prop(name, &id));
                }
            }
            if let Some(Value::Choice(choice)) = &reading.value {
                self.show_item(&Key::new(name, &id), choice);
            }
            // 只有回答目前這次設定的才算結果；更早的設定或外部的改變先記著，
            // 剛好相同也不算完成，否則最後會停在前一個設定
            let is_answer = reading.is_lost
                || item.pending.as_ref().is_some_and(|pending| {
                    pending.batch.is_some() && pending.batch == reading.batch
                });
            if item.pending.is_some() && !is_answer {
                item.latest = reading.value.or(item.latest.take());
                continue;
            }
            let arrived = |other: Option<&Value>| {
                other
                    .zip(reading.value.as_ref())
                    .is_some_and(|(a, b)| same_value(a, b))
            };
            if self.is_held(item) && item.actual.is_some() && !reading.is_lost {
                if arrived(item.target.as_ref()) {
                    if item.pending.take().is_some() {
                        self.note_applied(name, &id, item);
                    }
                    item.actual = reading.value;
                    item.latest = None;
                    item.latest_reason = None;
                    if let Some(strip) = &item.strip {
                        self.held_failures.remove(strip);
                    }
                } else {
                    // 以手的位置為準，放開後才採用
                    item.latest = reading.value.or(item.latest.take());
                    item.latest_reason = reading.reason;
                    if let Some(pending) = &mut item.pending {
                        pending.is_answered = true;
                    }
                }
                continue;
            }
            let was_pending = item.pending.is_some();
            if let Some(pending) = &item.pending {
                if arrived(Some(&pending.value)) {
                    item.pending = None;
                    item.latest = None;
                    item.create = false;
                    item.actual = reading.value;
                    self.note_applied(name, &id, item);
                    continue;
                }
                let hidden = unusable.iter().find(|other| {
                    other.option == id && pending.value == Value::Choice(other.item.clone())
                });
                let hidden = hidden
                    .map(|other| other.item.clone())
                    .filter(|_| item.kind == Kind::Free);
                if let Some(choice) = &hidden {
                    let is_shared = is_shared(&plugin.catalog, &id);
                    self.set_unusable(&Key::new(name, &id), choice, is_shared);
                }
                let shift = self.intended(item, &pending.value);
                let prop = item.prop(name, &id);
                let stacked = prop.clone().filter(|prop| self.is_stacked(prop));
                let cause = pending.cause.clone();
                let spot = cause.as_ref().and_then(Cause::spot).cloned();
                // 沒有說明原因的不同，是軟體的刻度比較粗，採用它停在的值
                let has_failed =
                    reading.is_lost || reading.reason.is_some() || reading.value.is_none();
                if has_failed {
                    self.note_refused(name, &id, reading.reason.as_ref());
                    missed.push(Missed {
                        cause,
                        change: prop.zip(shift),
                        creating: item.create.then(|| item.strip.clone()).flatten(),
                        option: (item.kind == Kind::Free).then(|| Key::new(name, &id)),
                        reason: reading.reason,
                        hidden,
                    });
                } else {
                    self.note_applied(name, &id, item);
                }
                item.pending = None;
                item.create = false;
                if stacked.is_some() && !has_failed && item.kind == Kind::Volume {
                    // 按鈕仍有效，只是停在接近的值；使用者設定的值不變
                    item.actual = reading.value;
                    item.latest = None;
                    item.is_rounded = true;
                    continue;
                }
                if let Some(prop) = stacked {
                    // 使用者設定的值不變，重算後會送出沒有這個效果的值
                    item.actual = reading.value.or(item.latest.take()).or(item.actual.take());
                    item.target = None;
                    if !undone.iter().any(|(_, other)| *other == prop) {
                        undone.push((spot, prop));
                    }
                    continue;
                }
            }
            let latest = item.latest.take();
            item.latest_reason = None;
            let Some(value) = reading.value.or(latest).or_else(|| item.actual.clone()) else {
                item.target = None;
                continue;
            };
            if item.is_rounded
                && item
                    .actual
                    .as_ref()
                    .is_some_and(|it| same_value(it, &value))
            {
                continue;
            }
            item.is_rounded = false;
            let first = item.actual.is_none();
            let is_added = std::mem::take(&mut item.is_added);
            item.actual = Some(value.clone());
            if item.kind != Kind::Free && item.strip.is_none() {
                continue;
            }
            let copied = reading.copied_from.filter(|_| value == Value::Switch(true));
            let news = if let Some(own) = copied.and_then(|from| self.own_mute(name, &from)) {
                // 插件為了安全先靜音的，改成照抄對象自己的靜音，之後再加上目前的效果
                News {
                    value: Value::Switch(own),
                    from: NewsFrom::Copied,
                }
            } else if first {
                let restore = self
                    .restore
                    .remove(&Key::new(name, &id))
                    .filter(|written| written.includes(&value));
                // 還沒讀過的一定要先記下它自己的值，不能因為剛好符合按鈕的效果就略過
                let is_unread = is_added
                    || item
                        .prop(name, &id)
                        .is_some_and(|prop| self.is_unread(&prop));
                let permanent = self.target(name, &id, item, false);
                let matches = |value: &Value| {
                    permanent
                        .as_ref()
                        .is_some_and(|permanent| same_value(permanent, value))
                };
                if let Some(written) = restore {
                    let original = written.original.clone();
                    // 推桿自己本來就是這個值時，照它目前該有的樣子送出，仍開啟的按鈕才不會失效
                    let known = !is_unread
                        && (matches(&original)
                            || self
                                .without_pads(|core| core.target(name, &id, item, false))
                                .is_some_and(|own| same_value(&own, &original)));
                    // 確認還原前先留著，中途又結束時才能再試一次
                    self.restore.insert(Key::new(name, &id), written);
                    if known {
                        item.target = None;
                        continue;
                    }
                    News {
                        value: original,
                        from: NewsFrom::Recovered,
                    }
                } else if !is_unread && matches(&value) {
                    item.target = permanent;
                    continue;
                } else {
                    News {
                        value,
                        from: if is_added {
                            NewsFrom::Added
                        } else {
                            NewsFrom::First
                        },
                    }
                }
            } else {
                let target = self.target(name, &id, item, true);
                if target
                    .as_ref()
                    .is_some_and(|target| same_value(target, &value))
                {
                    item.target = target;
                    continue;
                }
                News {
                    value,
                    from: if was_pending {
                        NewsFrom::Answered
                    } else {
                        NewsFrom::Outside
                    },
                }
            };
            item.news = Some(news);
            if let Some(prop) = item.prop(name, &id)
                && !changed.contains(&prop)
            {
                changed.push(prop);
            }
        }
        self.plugins.insert(name.to_owned(), plugin);
        for (spot, prop) in undone {
            self.drop_shift(spot.as_ref(), &prop);
        }
        let reverted = self.revert_masters(name);
        if !reverted.is_empty() {
            changed = self.changed_props(name);
            // 失敗的是總推桿，重試時也要重試它
            for (own, tried) in missed.iter_mut().filter_map(|it| it.change.as_mut()) {
                let group = |id: &str| self.layout.faders.get(id).map(|fader| &fader.group);
                let mut masters = reverted.iter();
                let master = masters.find(|(master, _)| {
                    master.kind == own.kind && group(&master.id) == group(&own.id)
                });
                if let Some((prop, shift)) = master {
                    own.clone_from(prop);
                    tried.clone_from(shift);
                }
            }
        }
        if self.follow_software(name) {
            changed = self.changed_props(name);
        }
        for prop in changed {
            self.adopt(name, &prop);
            // 還沒換到另一組就在別處改過時，以改過的為準；剛換過去第一次讀到的不算
            let layout = &self.layout;
            if !self
                .kept
                .iter()
                .any(|it| affects(layout, &it.change, &prop))
            {
                self.forget_kept(&prop);
            }
        }
        self.restore_moved(&seen);
        self.report(name, missed);
    }

    /// 推桿換到另一組，而且讀到那裡的值了：補上一起指定的音量與靜音。只補一次，之後以軟體的值為準。
    fn restore_moved(&mut self, seen: &[Prop]) {
        let mut kept = std::mem::take(&mut self.kept);
        let mut arrived: Vec<(Prop, Shift)> = Vec::new();
        kept.retain(|Kept { change, .. }| {
            let is_there = |prop: &&Prop| affects(&self.layout, change, prop);
            let found = seen.iter().filter(is_there);
            let mut found = found.filter(|prop| self.ready_prop(prop)).peekable();
            let is_waiting = found.peek().is_none();
            arrived.extend(found.map(|prop| (prop.clone(), change.shift.clone())));
            is_waiting
        });
        self.kept = kept;
        for (prop, shift) in arrived {
            if !self.matches(&prop, &shift) {
                self.apply(&prop, &shift);
            }
        }
    }

    /// 把和預期不同的值算到推桿上，總推桿不動。
    pub(crate) fn adopt(&mut self, name: &str, prop: &Prop) {
        let Some(mut plugin) = self.plugins.remove(name) else {
            return;
        };
        // 第一次讀到的推桿或項目：軟體裡的是它自己的值，還沒有按鈕的效果，所以先不算按鈕，之後才加上
        let is_new = self.is_unread(prop)
            || plugin.items.iter().any(|(id, item)| {
                let news = item.news.as_ref();
                item.belongs(prop, name, id)
                    && news.is_some_and(|it| matches!(it.from, NewsFrom::Copied | NewsFrom::Added))
            });
        let is_grown = plugin.items.iter().any(|(id, item)| {
            let news = item.news.as_ref();
            item.belongs(prop, name, id) && news.is_some_and(|it| it.from == NewsFrom::Added)
        });
        let pads = is_new.then(|| self.set_pads_aside());
        match prop.kind {
            PropKind::Volume => self.adopt_volume(&prop.id, &plugin.items),
            PropKind::Mute => self.adopt_mute(&prop.id, &plugin.items),
            PropKind::Value => {
                for item in plugin.items.values_mut() {
                    if item.kind == Kind::Free
                        && let Some(news) = &item.news
                    {
                        item.base = Some(news.value.clone());
                    }
                }
            }
            PropKind::Solo => {}
        }
        if !is_new {
            self.detach(prop);
        }
        for (id, item) in &mut plugin.items {
            if !item.belongs(prop, name, id) {
                continue;
            }
            let from = item.news.take().map(|news| news.from);
            if is_grown && from.is_none() {
                // 按鈕開啟期間，原本的項目可能要跟著新的差距調整
                continue;
            }
            item.target = match from {
                // 還原：和實際值不同，接著會送出
                Some(NewsFrom::Recovered | NewsFrom::Copied) => None,
                // 只補上獨奏等暫時效果；總靜音等設定不會在啟動時送出
                Some(NewsFrom::First | NewsFrom::Added) => self.target(name, id, item, false),
                _ if item.actual.is_none() => None,
                _ => self.target(name, id, item, true),
            };
        }
        if let Some(pads) = pads {
            self.put_pads_back(pads);
        }
        self.plugins.insert(name.to_owned(), plugin);
    }

    /// 從來沒讀過這支推桿的音量或靜音。
    pub(crate) fn is_unread(&self, prop: &Prop) -> bool {
        let level = self.level(&prop.id);
        level.is_some_and(|level| match prop.kind {
            PropKind::Volume => level.db.is_none(),
            PropKind::Mute => level.mute.is_none(),
            PropKind::Value | PropKind::Solo => false,
        })
    }

    fn adopt_volume(&mut self, strip: &str, items: &BTreeMap<String, Item>) {
        let host = self.host_volume(strip, true);
        let current = self.volume(strip, true);
        let mut own = Vec::new();
        for id in self.volumes(strip) {
            let news = items.get(id).and_then(|item| item.news.as_ref());
            let db = match news.map(|news| &news.value) {
                Some(Value::Level(db)) => match subtract(*db, host) {
                    Some(db) => db,
                    // 總推桿在最底時算不出推桿的位置，只顯示原本的設定
                    None => return,
                },
                // 沒變的項目沿用自己的設定，不從被上限截掉的值倒推
                _ => match current {
                    Some(current) => add(current, self.offset(strip, id)),
                    None => continue,
                },
            };
            own.push((id.to_owned(), db));
        }
        let Some(loudest) = own
            .iter()
            .map(|(_, db)| *db)
            .reduce(|a, b| if a.0 >= b.0 { a } else { b })
        else {
            return;
        };
        let Some(level) = self.level_mut(strip) else {
            return;
        };
        level.db = Some(loudest);
        if loudest == Db::SILENCE {
            // 看不出差距，保留原本的；只有單邊沒聲音的差距不留，否則拉回後那一邊會一直沒聲音
            level.offsets.retain(|_, db| *db != Db::SILENCE);
        } else {
            level.offsets = own
                .into_iter()
                .filter(|(_, db)| !same(*db, loudest))
                .map(|(id, db)| (id, Db(db.0 - loudest.0)))
                .collect();
        }
    }

    fn adopt_mute(&mut self, strip: &str, items: &BTreeMap<String, Item>) {
        let mut muted = Vec::new();
        let mut all = true;
        for id in self.mutes(strip) {
            let news = items.get(id).and_then(|item| item.news.as_ref());
            let on = match news.map(|news| &news.value) {
                Some(Value::Switch(on)) => *on,
                // 沒變的項目沿用自己的設定，獨奏與總靜音造成的靜音不算
                _ => match self.item_mute(strip, id, true) {
                    Some(on) => on,
                    None => continue,
                },
            };
            all &= on;
            if on {
                muted.push(id.to_owned());
            }
        }
        if let Some(level) = self.level_mut(strip) {
            level.mute = Some(all);
            level.muted = if all {
                Default::default()
            } else {
                muted.into_iter().collect()
            };
        }
        if !all && let Some(fader) = self.layout.faders.get_mut(strip) {
            fader.guarded = false;
        }
    }

    fn report(&mut self, name: &str, missed: Vec<Missed>) {
        for missed in missed {
            if let Some(fader) = missed.creating {
                let event = Event::FaderFailed {
                    fader,
                    plugin: name.to_owned(),
                    reason: missed.reason,
                };
                self.push_once(event);
                // 可能只建立了一部分，由插件說明目前的狀態
                self.request_list(name);
            } else if let Some(Cause::Function(Spot {
                owner: Owner::Pad(pad),
                at,
            })) = missed.cause
            {
                if let Some((prop, shift)) = missed.change {
                    let failure = Failure {
                        at,
                        what: Failed::Change(prop, shift),
                        reason: missed.reason,
                        hidden: missed.hidden,
                    };
                    self.pad_failed(pad, failure);
                }
            } else if let Some(option) = missed.option {
                self.push_once(Event::OptionFailed {
                    option,
                    reason: missed.reason,
                    hidden: missed.hidden,
                });
            } else if let Some(Cause::Strip(fader)) = missed.cause {
                let event = Event::FaderFailed {
                    fader: fader.clone(),
                    plugin: name.to_owned(),
                    reason: missed.reason,
                };
                // 拖曳中每一次都可能失敗，放開後才說明一次
                if self.held.contains_key(&fader) {
                    self.held_failures.insert(fader, event);
                } else {
                    self.push_once(event);
                }
            }
        }
    }

    fn push_once(&mut self, event: Event) {
        let effect = Effect::Event(event);
        if !self.effects.contains(&effect) {
            self.effects.push(effect);
        }
    }

    /// 同一次的失敗合併成一則，左右聲道也只算一項。
    fn pad_failed(&mut self, pad: Id, failure: Failure) {
        for effect in &mut self.effects {
            if let Effect::Event(Event::PadFailed {
                pad: same,
                failures,
            }) = effect
                && *same == pad
            {
                if !failures.iter().any(|other| other.what == failure.what) {
                    failures.push(failure);
                }
                return;
            }
        }
        self.effects.push(Effect::Event(Event::PadFailed {
            pad,
            failures: vec![failure],
        }));
    }

    fn set_done(&mut self, name: &str, batch: u64, result: Result<(), Option<Text>>, now: u64) {
        let Some(plugin) = self.plugins.get_mut(name) else {
            return;
        };
        if plugin
            .in_flight
            .as_ref()
            .is_none_or(|sent| sent.batch != batch)
        {
            return;
        }
        plugin.in_flight = None;
        let mut failed = Vec::new();
        for (id, item) in &mut plugin.items {
            let Some(pending) = &mut item.pending else {
                continue;
            };
            if pending.batch != Some(batch) {
                continue;
            }
            match &result {
                Ok(()) => pending.deadline = Some(now + ANSWER_MS),
                Err(reason) => failed.push(Reading {
                    id: id.clone(),
                    reason: reason.clone(),
                    is_lost: true,
                    ..Reading::default()
                }),
            }
        }
        self.read(name, failed.into_iter(), &[]);
    }

    fn run_done(&mut self, name: &str, batch: u64, result: Result<(), Option<Text>>) {
        let Some(plugin) = self.plugins.get_mut(name) else {
            return;
        };
        let Some(sent) = plugin.in_flight.take_if(|sent| sent.batch == batch) else {
            return;
        };
        let Some(command) = sent.command else {
            return;
        };
        if let Some(spot) = &command.spot {
            self.note_answered(spot);
        }
        let Err(reason) = result else {
            return;
        };
        let key = Key::new(name, &command.id);
        match command.spot {
            Some(Spot {
                owner: Owner::Pad(pad),
                at,
            }) => {
                let failure = Failure {
                    at,
                    what: Failed::Command(key),
                    reason,
                    hidden: None,
                };
                self.pad_failed(pad, failure);
            }
            _ => self.effects.push(Effect::Event(Event::CommandFailed {
                command: key,
                reason,
            })),
        }
    }

    /// 重試按鈕失敗的項目：維持到再按一次的重新疊加，結束時仍能恢復；維持這樣的直接套用。
    ///
    /// 放開就恢復的已經放開，不能重試，否則會變成一直生效；再按一次就好。
    pub fn retry_pad(&mut self, by: By, pad: &str, failures: &[Failure]) {
        let Some(function) = self.layout.pads.get(pad).map(|pad| pad.function.clone()) else {
            return;
        };
        let mut failures: Vec<&Failure> = failures.iter().collect();
        failures.sort_by(|a, b| a.at.cmp(&b.at));
        for same in failures.chunk_by(|a, b| a.at == b.at) {
            let at = &same[0].at;
            let Some(Function::Set { until, .. }) = function.at(at) else {
                continue;
            };
            let changes = same.iter().filter_map(|failure| match &failure.what {
                Failed::Change(prop, shift) => Some((prop.clone(), shift.clone())),
                Failed::Command(_) => None,
            });
            let changes: Vec<(Prop, Shift)> = changes
                .filter(|(prop, _)| self.ready_prop(prop) && !self.held_by_other(prop, by))
                .collect();
            let spot = Spot {
                owner: Owner::Pad(pad.to_owned()),
                at: at.clone(),
            };
            match until {
                Until::Press => self.attach(&spot, changes),
                Until::Stay => {
                    for (prop, shift) in changes {
                        self.apply(&prop, &shift);
                    }
                    self.refresh_for(Cause::Function(spot));
                }
                Until::Release => {}
            }
        }
    }

    /// 放開拖曳後，恢復接受讀回值，並說明最後一次失敗。
    pub(crate) fn settle_held(&mut self, strip: &str, now: u64) {
        if let Some(event) = self.held_failures.remove(strip) {
            self.push_once(event);
        }
        let Some(name) = self.plugin_of(strip).map(str::to_owned) else {
            return;
        };
        let Some(plugin) = self.plugins.get_mut(&name) else {
            return;
        };
        let mut settled = Vec::new();
        for (id, item) in &mut plugin.items {
            if item.kind != Kind::Volume || item.strip.as_deref() != Some(strip) {
                continue;
            }
            let batch = match &mut item.pending {
                Some(pending) if !pending.is_answered => {
                    if let Some(deadline) = &mut pending.deadline {
                        *deadline = now + ANSWER_MS;
                    }
                    continue;
                }
                Some(pending) => pending.batch,
                None if item.latest.is_none() => continue,
                None => None,
            };
            settled.push(Reading {
                id: id.clone(),
                value: item.latest.take(),
                display: item.display.clone(),
                reason: item.latest_reason.take(),
                batch,
                ..Reading::default()
            });
        }
        self.read(&name, settled.into_iter(), &[]);
    }
}
