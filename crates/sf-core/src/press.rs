//! 按下與放開：開始、結束、組合與等待。
//!
//! 亮著或還沒做完時，按下就是結束，否則是開始；結束只恢復它自己改過的內容。

use std::collections::BTreeSet;
use std::mem;

use sf_protocol::RunEvent;

use crate::compute::props_of;
use crate::core::{Arm, Core, Effect, Event, Halt, Owner, Run, Spot, Stop, Stopped};
use crate::function::{Function, Item, Path, Until};
use crate::lamp::{Countdown, Lamp, Needs, Reason};
use crate::operate::By;
use crate::pad::PropKind;
use crate::plugin::{Reported, SentCommand};
use crate::{Error, Key};

/// 再按一次確認的時限。
const CONFIRM_MS: u64 = 3_000;
/// 時間到之後，超過這麼久才輪到執行就不繼續，例如電腦剛從睡眠醒來。
const LATE_MS: u64 = 60_000;

/// 時間到自己執行：沒有人看著，也沒有人按著。
const NOBODY: By = By {
    actor: 0,
    local: false,
    can_hold: false,
};

/// 從其他程式用快捷鍵按：看不到畫面，但收得到放開。沒有連線使用這個編號，斷線時才不會放開別人按的。
pub const ELSEWHERE: By = By {
    actor: 0,
    local: false,
    can_hold: true,
};

impl By {
    /// 這個來源做不到的事；都做得到時是 `None`。
    pub(crate) fn lacks(self, needs: Needs) -> Option<Reason> {
        if needs.person && !self.local {
            Some(Reason::Confirm)
        } else if needs.hold && !self.can_hold {
            Some(Reason::Hold)
        } else if needs.menu && !self.local {
            Some(Reason::Menu)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    Done,
    /// 還沒執行，等待在時限內再按一次
    Confirm,
    /// 等人從選單選
    Menu,
}

/// 一次按下的內容。
struct Press<'a> {
    by: By,
    owner: &'a Owner,
    root: &'a Function,
    /// 已經指定的選項
    pick: &'a [usize],
    now: u64,
}

impl Press<'_> {
    fn spot(&self, at: &Path) -> Spot {
        Spot {
            owner: self.owner.clone(),
            at: at.clone(),
        }
    }
}

/// 一次按下的目標，見 [`Core::aim`]。
pub(crate) struct Aim {
    pub spot: Spot,
    /// 按下是結束，不是開始
    pub is_on: bool,
    pub needs: Needs,
}

impl Core {
    /// 按下按鈕。`pick` 是選單的哪一項，空的是按鈕本身。
    pub fn press_pad(
        &mut self,
        by: By,
        id: &str,
        pick: &[usize],
        now: u64,
    ) -> Result<Pressed, Error> {
        let function = self.function_of(id)?;
        self.press(by, &Owner::Pad(id.to_owned()), &function, pick, now)
    }

    /// 放開按鈕；沒有按住時不做任何事。
    pub fn release_pad(&mut self, by: By, id: &str) -> Result<(), Error> {
        self.function_of(id)?;
        self.let_go(by.actor, Some(&Owner::Pad(id.to_owned())));
        Ok(())
    }

    /// 選單關掉而沒有選，等於再按一次；沒有開著時不做任何事。
    pub fn close_pad(&mut self, id: &str) -> Result<(), Error> {
        let function = self.function_of(id)?;
        let owner = Owner::Pad(id.to_owned());
        if self.menu_of(&owner).is_some() {
            self.end(&Spot::of(owner), &function);
        }
        Ok(())
    }

    /// 等於按一顆沒有畫面的按鈕，然後馬上放開。內容相同就是同一顆，所以再執行一次就是再按一次。
    pub fn run_function(&mut self, by: By, function: Function, now: u64) -> Result<Pressed, Error> {
        function.check()?;
        let by = By {
            can_hold: false,
            ..by
        };
        let owner = Owner::Function(Box::new(function.clone()));
        let spot = Spot::of(owner.clone());
        if !self.is_on(&spot, &function) {
            if self.needs_to_start(&spot, &function, &[]).0.menu {
                return Err(Error::Invalid("沒有按鈕可以開啟選單"));
            }
            self.check_reachable(by, &function)?;
        }
        self.press(by, &owner, &function, &[], now)
    }

    fn function_of(&self, pad: &str) -> Result<Function, Error> {
        let pad = self.layout.pads.get(pad);
        let pad = pad.ok_or_else(|| Error::NotFound("找不到按鈕".to_owned()))?;
        Ok(pad.function.clone())
    }

    /// 說明為什麼一個都不能執行。
    fn check_reachable(&self, by: By, function: &Function) -> Result<(), Error> {
        let items: Vec<Item> = function.items().map(|(_, _, item)| item.clone()).collect();
        let hits = self.hits(&items);
        let mut functions = function.walk().into_iter().map(|(_, function)| function);
        let command = functions.find_map(|function| match function {
            Function::Command { command, .. } => Some(command),
            _ => None,
        });
        let missing = self.missing_parts(function);
        if hits.is_empty() && !missing.is_empty() {
            let id = command.map_or_else(|| "對象".to_owned(), ToString::to_string);
            return Err(Error::NotFound(id));
        }
        if !self.can_start(function) {
            let id = hits.first().map(|hit| hit.prop.id.clone());
            let id = id.or_else(|| command.map(ToString::to_string));
            return Err(Error::Offline(id.unwrap_or_default()));
        }
        // 有一支可以操作就執行，其他的略過
        let is_free = |prop| self.operable(prop, by).is_ok();
        if command.is_none()
            && let Some(first) = hits.first()
            && !hits.iter().any(|hit| is_free(&hit.prop))
        {
            self.operable(&first.prop, by)?;
        }
        Ok(())
    }

    fn press(
        &mut self,
        by: By,
        owner: &Owner,
        root: &Function,
        pick: &[usize],
        now: u64,
    ) -> Result<Pressed, Error> {
        let choose = &pick[..pick.len().saturating_sub(1)];
        if !pick.is_empty()
            && !(matches!(root.at(choose), Some(Function::Choose { .. }))
                && root.at(pick).is_some())
        {
            return Err(Error::Invalid("沒有這個選項"));
        }
        let Aim { spot, is_on, needs } = self.aim(owner, root, pick);
        let at = spot.at.as_slice();
        if !is_on {
            let problems = self.problems(root);
            if problems.iter().any(|it| it.reason != Reason::Missing) {
                return Err(Error::Unsupported("等待之後有不能執行的步驟"));
            }
            if !self.can_start(root.at(at).unwrap_or(root)) {
                return Err(Error::Offline(match owner {
                    Owner::Pad(id) | Owner::Solo(id) => id.clone(),
                    Owner::Function(_) => String::new(),
                }));
            }
        }
        self.check(by, needs)?;
        if needs.confirm && !self.confirm(by, &spot, now) {
            return Ok(Pressed::Confirm);
        }
        self.arms.retain(|arm| arm.actor != by.actor);
        let press = Press {
            by,
            owner,
            root,
            pick,
            now,
        };
        let mut at = at.to_vec();
        if at.is_empty() && is_on {
            self.end(&spot, root);
            return Ok(Pressed::Done);
        }
        if by.can_hold {
            self.run_mut(owner).holder = Some(by.actor);
        }
        let is_done = match at.pop() {
            Some(index) => {
                self.run_mut(owner).stop = None;
                self.choose(&press, &mut at, index)
            }
            None => self.start(&press, &mut at),
        };
        if is_done {
            self.resume(&press, at);
        }
        self.forget_idle();
        Ok(if self.menu_of(owner).is_some() {
            Pressed::Menu
        } else {
            Pressed::Done
        })
    }

    /// 按下或選了其中一項時，會從哪裡開始或結束，以及需要什麼。
    pub(crate) fn aim(&self, owner: &Owner, root: &Function, pick: &[usize]) -> Aim {
        let choose = &pick[..pick.len().saturating_sub(1)];
        let from_menu = !pick.is_empty() && self.menu_of(owner).is_some_and(|at| at == choose);
        // 直接選最外層的一項時，不必先結束另一項；在裡面的要從頭開始
        let at = if from_menu || choose.is_empty() {
            pick
        } else {
            &[]
        };
        let spot = Spot {
            owner: owner.clone(),
            at: at.to_vec(),
        };
        let function = root.at(at).unwrap_or(root);
        let is_on = self.is_on(&spot, function);
        let needs = if is_on {
            self.needs_to_end(&spot, function)
        } else {
            let (mut needs, is_done) = self.needs_to_start(&spot, function, pick);
            if is_done {
                needs = needs.with(self.needs_after(&spot, root));
            }
            if !at.is_empty() && !from_menu && root.confirm() {
                needs = needs.with(Needs {
                    person: true,
                    confirm: true,
                    ..Needs::default()
                });
            }
            needs
        };
        Aim { spot, is_on, needs }
    }

    /// 唯一的檢查：這個來源能不能執行。推桿的靜音也用它。
    pub(crate) fn check(&self, by: By, needs: Needs) -> Result<(), Error> {
        match by.lacks(needs) {
            Some(Reason::Confirm) => Err(Error::LocalOnly),
            Some(Reason::Hold) => Err(Error::Unsupported(
                "要按住才有作用，請在 SoundFader 視窗按住按鈕",
            )),
            Some(Reason::Menu) => Err(Error::Unsupported("要用 at 指定選哪一項")),
            None | Some(Reason::Missing) => Ok(()),
        }
    }

    /// 同一個人在時限內第二次要求同一件事才算確認；別人的第一次不能代替。
    fn confirm(&mut self, by: By, spot: &Spot, now: u64) -> bool {
        self.arms.retain(|arm| arm.until > now);
        let armed = self
            .arms
            .iter()
            .any(|arm| arm.actor == by.actor && arm.spot == *spot);
        self.arms.retain(|arm| arm.actor != by.actor);
        if !armed {
            self.arms.push(Arm {
                actor: by.actor,
                spot: spot.clone(),
                until: now + CONFIRM_MS,
            });
        }
        armed
    }

    // ---- 開始 ----

    /// 回傳是不是做完了；還沒做完時記下停在哪裡。
    fn start(&mut self, press: &Press, at: &mut Path) -> bool {
        let Some(function) = press.root.at(at) else {
            return true;
        };
        let spot = press.spot(at);
        match function {
            Function::Set { until, items, .. } => {
                if *until == Until::Stay {
                    self.apply_items(press.by, &spot, items);
                } else {
                    let is_temporary = *until == Until::Release;
                    self.engage(press.by, &spot, items, is_temporary);
                }
                true
            }
            Function::Sequence { .. } => self.steps(press, at, 0),
            Function::Choose { next, .. } => {
                let picked = press.pick.strip_prefix(at.as_slice());
                let picked = picked.and_then(|rest| rest.first().copied());
                let index = picked.or_else(|| next.then(|| self.next_choice(&spot, function)));
                if let Some(index) = index {
                    return self.choose(press, at, index);
                }
                let actor = press.by.actor;
                self.stop_at(&spot, Halt::Menu { actor });
                false
            }
            Function::Wait { seconds, .. } => {
                let countdown = Countdown {
                    ends: press.now + u64::from(*seconds) * 1_000,
                    seconds: *seconds,
                };
                self.stop_at(&spot, Halt::Wait(countdown));
                false
            }
            Function::Command { command, .. } => {
                let (hold, stateful) = self.command_kind(command);
                if hold {
                    self.run_mut(press.owner).commands.push(spot.clone());
                }
                if !self.push_command(command, Some(&spot), RunEvent::Start) || !stateful {
                    return true;
                }
                let command = command.clone();
                self.stop_at(
                    &spot,
                    Halt::Command {
                        command,
                        is_answered: false,
                    },
                );
                false
            }
        }
    }

    /// 由上到下，遇到還沒做完的就停住。
    fn steps(&mut self, press: &Press, at: &mut Path, from: usize) -> bool {
        let count = press.root.at(at).map_or(0, |it| it.children().len());
        for index in from..count {
            at.push(index);
            let is_done = self.start(press, at);
            at.pop();
            if !is_done {
                return false;
            }
        }
        true
    }

    /// 換到多選一的另一個；先結束正在進行的那一個。
    fn choose(&mut self, press: &Press, at: &mut Path, index: usize) -> bool {
        let spot = press.spot(at);
        let choices = press.root.at(at).map(Function::children);
        let choices = choices.unwrap_or_default();
        for (other, function) in choices.iter().enumerate() {
            let other_spot = spot.child(other);
            if other != index && self.is_started(&other_spot, function) {
                self.end(&other_spot, function);
            }
        }
        self.choices.retain(|(other, _)| *other != spot);
        self.choices.push((spot.clone(), index));
        let own = spot.child(index);
        if let Some(function) = choices.get(index)
            && self.is_on(&own, function)
        {
            self.end(&own, function);
            return true;
        }
        at.push(index);
        let is_done = self.start(press, at);
        at.pop();
        is_done
    }

    pub(crate) fn chosen(&self, spot: &Spot) -> Option<usize> {
        let mut choices = self.choices.iter();
        choices.find(|(it, _)| it == spot).map(|(_, index)| *index)
    }

    pub(crate) fn next_choice(&self, spot: &Spot, function: &Function) -> usize {
        let count = function.children().len().max(1);
        let current = self.current_choice(spot, function);
        let current = current.or_else(|| self.chosen(spot));
        current.map_or(0, |current| (current + 1) % count)
    }

    /// `at` 的功能做完了，接著執行外層剩下的步驟。
    fn resume(&mut self, press: &Press, mut at: Path) {
        while let Some(index) = at.pop() {
            if matches!(press.root.at(&at), Some(Function::Sequence { .. }))
                && !self.steps(press, &mut at, index + 1)
            {
                return;
            }
        }
    }

    // ---- 放開與結束 ----

    /// 放開由這個連線按住的；沒有指定時全部放開。
    pub(crate) fn let_go(&mut self, actor: u64, owner: Option<&Owner>) {
        let held = self.runs.iter().filter(|run| {
            run.holder == Some(actor) && owner.is_none_or(|owner| run.owner == *owner)
        });
        for owner in held.map(|run| run.owner.clone()).collect::<Vec<_>>() {
            self.release(&owner);
        }
    }

    /// 放開按鈕，不論由誰按著；沒有指定時全部放開。電腦鎖定或睡眠後收不到放開，所以那時也要呼叫。
    pub fn drop_holds(&mut self, pad: Option<&str>) {
        let held = self.runs.iter().filter(|run| {
            let is_own = |pad| matches!(&run.owner, Owner::Pad(id) if id == pad);
            run.holder.is_some() && pad.is_none_or(is_own)
        });
        for owner in held.map(|run| run.owner.clone()).collect::<Vec<_>>() {
            self.release(&owner);
        }
    }

    fn release(&mut self, owner: &Owner) {
        let run = self.run_mut(owner);
        run.holder = None;
        let commands = mem::take(&mut run.commands);
        self.forget_idle();
        for spot in commands.iter().rev() {
            self.tell(spot, RunEvent::Release);
        }
        let layers = self.engaged.iter().rev();
        let layers = layers.filter(|it| it.temporary && it.spot.owner == *owner);
        for spot in layers.map(|it| it.spot.clone()).collect::<Vec<_>>() {
            self.disengage(&spot);
        }
    }

    /// 通知插件它的指令放開或結束了。
    fn tell(&mut self, spot: &Spot, event: RunEvent) {
        let function = match &spot.owner {
            Owner::Pad(id) => self.layout.pads.get(id).map(|pad| &pad.function),
            Owner::Function(function) => Some(&**function),
            Owner::Solo(_) => None,
        };
        if let Some(Function::Command { command, .. }) =
            function.and_then(|function| function.at(&spot.at))
        {
            let command = command.clone();
            self.push_command(&command, Some(spot), event);
        }
    }

    /// 由下到上結束還在進行的，後面還沒開始的不再執行。
    fn end(&mut self, spot: &Spot, function: &Function) {
        let was_started = self.is_started(spot, function);
        if spot.at.is_empty()
            && let Some(run) = self.runs.iter_mut().find(|run| run.owner == spot.owner)
        {
            run.holder = None;
        }
        self.finish(spot, function, was_started);
        for run in self.runs.iter_mut().filter(|run| run.owner == spot.owner) {
            run.stop.take_if(|stop| stop.at.starts_with(&spot.at));
        }
        self.forget_idle();
    }

    fn finish(&mut self, spot: &Spot, function: &Function, was_started: bool) {
        match function {
            Function::Set { items, .. } => {
                if self.engaged.iter().any(|engaged| engaged.spot == *spot) {
                    self.disengage(spot);
                } else if !was_started {
                    self.reverse_unrecorded(spot, items);
                }
            }
            Function::Command { command, .. } => {
                if let Some(run) = self.runs.iter_mut().find(|run| run.owner == spot.owner) {
                    run.commands.retain(|other| other != spot);
                }
                self.push_command(command, Some(spot), RunEvent::End);
            }
            Function::Wait { .. } => {}
            Function::Sequence { .. } | Function::Choose { .. } => {
                for (index, child) in function.children().into_iter().enumerate().rev() {
                    let spot = spot.child(index);
                    let is_on = if was_started {
                        self.is_started(&spot, child)
                    } else {
                        self.lamp(&spot, child) == Lamp::On
                    };
                    if is_on {
                        self.finish(&spot, child, was_started);
                    }
                }
            }
        }
    }

    /// 按鈕要修改或刪除：放開並恢復原狀，不必等連線恢復。
    pub(crate) fn clear_pad(&mut self, id: &str) {
        let owner = Owner::Pad(id.to_owned());
        self.release(&owner);
        let mut spots = Vec::new();
        if let Some(pad) = self.layout.pads.get(id) {
            for (at, function) in pad.function.walk() {
                let spot = Spot {
                    owner: owner.clone(),
                    at,
                };
                if matches!(function, Function::Command { .. }) && self.is_started(&spot, function)
                {
                    spots.push(spot);
                }
            }
        }
        for spot in spots.iter().rev() {
            self.tell(spot, RunEvent::End);
        }
        let layers = self.engaged.iter().rev();
        let layers = layers.filter(|it| it.spot.owner == owner);
        for spot in layers.map(|it| it.spot.clone()).collect::<Vec<_>>() {
            self.disengage(&spot);
        }
        self.engaged.retain(|it| it.spot.owner != owner);
        self.runs.retain(|run| run.owner != owner);
        self.choices.retain(|(spot, _)| spot.owner != owner);
        self.arms.retain(|arm| arm.spot.owner != owner);
    }

    /// 結束程式或停用插件前：放開按住的並解除獨奏，恢復原本的靜音。沒指定插件就是全部，也不再等待。
    pub fn release_temporary(&mut self, plugin: Option<&str>) {
        let ours = |owner: Option<&str>| plugin.is_none() || owner == plugin;
        let mut released = Vec::new();
        let mut runs = mem::take(&mut self.runs);
        for run in &mut runs {
            released.extend(run.commands.extract_if(.., |spot| {
                let command = self.command_at(spot);
                ours(command.map(|key| key.plugin.as_str()))
            }));
        }
        self.runs = runs;
        for spot in released {
            self.tell(&spot, RunEvent::Release);
        }
        let owned: BTreeSet<String> = self
            .engaged
            .iter()
            .filter(|engaged| engaged.temporary)
            .flat_map(|engaged| &engaged.changes)
            .flat_map(|change| props_of(&self.layout, change))
            .filter(|prop| {
                let key = Key::parse(&prop.id);
                ours(match prop.kind {
                    PropKind::Value => key.as_ref().map(|key| key.plugin.as_str()),
                    _ => self.plugin_of(&prop.id),
                })
            })
            .map(|prop| prop.id)
            .collect();
        self.drop_temporary(|prop| owned.contains(&prop.id));
        if plugin.is_none() {
            let waits = |run: &Run| {
                let stop = run.stop.as_ref();
                stop.is_some_and(|stop| !matches!(stop.reason, Halt::Menu { .. }))
            };
            let waiting = self.runs.iter().filter(|run| waits(run));
            for owner in waiting.map(|run| run.owner.clone()).collect::<Vec<_>>() {
                self.give_up_steps(&owner, Stopped::Quit);
            }
            self.runs.clear();
        }
    }

    fn command_at<'a>(&'a self, spot: &'a Spot) -> Option<&'a Key> {
        let function = match &spot.owner {
            Owner::Pad(id) => &self.layout.pads.get(id)?.function,
            Owner::Function(function) => function,
            Owner::Solo(_) => return None,
        };
        match function.at(&spot.at)? {
            Function::Command { command, .. } => Some(command),
            _ => None,
        }
    }

    // ---- 還沒做完的 ----

    pub(crate) fn run(&self, owner: &Owner) -> Option<&Run> {
        self.runs.iter().find(|run| run.owner == *owner)
    }

    fn run_mut(&mut self, owner: &Owner) -> &mut Run {
        let at = self.runs.iter().position(|run| run.owner == *owner);
        let at = at.unwrap_or_else(|| {
            self.runs.push(Run::new(owner.clone()));
            self.runs.len() - 1
        });
        &mut self.runs[at]
    }

    fn stop_at(&mut self, spot: &Spot, reason: Halt) {
        self.run_mut(&spot.owner).stop = Some(Stop {
            at: spot.at.clone(),
            reason,
        });
    }

    fn forget_idle(&mut self) {
        self.runs
            .retain(|run| run.holder.is_some() || run.stop.is_some() || !run.commands.is_empty());
    }

    fn menu_of(&self, owner: &Owner) -> Option<&Path> {
        let stop = self.run(owner)?.stop.as_ref()?;
        matches!(stop.reason, Halt::Menu { .. }).then_some(&stop.at)
    }

    /// 連線結束：它開著的選單沒有人可以選了。
    pub(crate) fn close_menus(&mut self, actor: u64) {
        let opened = self.runs.iter().filter(|run| {
            let stop = run.stop.as_ref();
            stop.is_some_and(|it| matches!(it.reason, Halt::Menu { actor: by } if by == actor))
        });
        for owner in opened.map(|run| run.owner.clone()).collect::<Vec<_>>() {
            if let Some(function) = self.root_of(&owner) {
                self.end(&Spot::of(owner), &function);
            }
        }
    }

    fn root_of(&self, owner: &Owner) -> Option<Function> {
        match owner {
            Owner::Pad(id) => Some(self.layout.pads.get(id)?.function.clone()),
            Owner::Function(function) => Some((**function).clone()),
            Owner::Solo(_) => None,
        }
    }

    /// 不再執行後面的步驟；已經做的維持不變。
    fn give_up_steps(&mut self, owner: &Owner, reason: Stopped) {
        self.run_mut(owner).stop = None;
        self.forget_idle();
        if let Owner::Pad(pad) = owner {
            self.effects.push(Effect::Event(Event::PadStopped {
                pad: pad.clone(),
                reason,
            }));
        }
    }

    /// 等待的時間到了，或插件的指令做完了：繼續後面的步驟。
    pub(crate) fn continue_steps(&mut self, now: u64) {
        let mut ready = Vec::new();
        for run in &self.runs {
            let Some(Stop { at, reason }) = &run.stop else {
                continue;
            };
            let is_late = match reason {
                Halt::Menu { .. } => continue,
                Halt::Wait(countdown) if countdown.ends > now => continue,
                Halt::Wait(countdown) => now - countdown.ends > LATE_MS,
                Halt::Command {
                    command,
                    is_answered,
                } => {
                    if !is_answered || self.reported(command).is_some_and(|it| it.busy) {
                        continue;
                    }
                    false
                }
            };
            ready.push((run.owner.clone(), at.clone(), is_late));
        }
        for (owner, at, is_late) in ready {
            if is_late {
                self.give_up_steps(&owner, Stopped::Late);
                continue;
            }
            let Some(root) = self.root_of(&owner) else {
                continue;
            };
            let spot = Spot {
                owner: owner.clone(),
                at: at.clone(),
            };
            // 等待期間推桿可能改變，執行前再查一次
            if self.check(NOBODY, self.needs_after(&spot, &root)).is_err() {
                self.give_up_steps(&owner, Stopped::NeedsPerson);
                continue;
            }
            self.run_mut(&owner).stop = None;
            let press = Press {
                by: NOBODY,
                owner: &owner,
                root: &root,
                pick: &[],
                now,
            };
            self.resume(&press, at);
            self.forget_idle();
        }
    }

    /// 還有按鈕在等時間或等插件。
    pub fn is_waiting(&self) -> bool {
        self.runs.iter().any(|run| run.stop.is_some())
    }

    // ---- 插件的指令 ----

    /// 需不需要按住，以及會不會回報狀態。
    pub(crate) fn command_kind(&self, key: &Key) -> (bool, bool) {
        let commands = self.catalog(&key.plugin).map(|it| &it.commands);
        let mut commands = commands.into_iter().flatten();
        let command = commands.find(|command| command.id == key.id);
        command.map_or((false, false), |it| (it.hold, it.stateful))
    }

    /// 插件最後一次回報的狀態。
    pub(crate) fn reported(&self, key: &Key) -> Option<&Reported> {
        let plugin = self.plugins.get(&key.plugin)?;
        plugin.reports.get(&key.id).filter(|_| plugin.connected())
    }

    pub(crate) fn is_command_on(&self, spot: &Spot, key: &Key) -> bool {
        let is_reported = self.reported(key).is_some_and(|it| it.lit || it.busy);
        is_reported
            || self
                .run(&spot.owner)
                .is_some_and(|run| run.commands.contains(spot))
    }

    /// 排在先前的操作後面；軟體離線時不送，回傳有沒有排入。
    fn push_command(&mut self, key: &Key, spot: Option<&Spot>, event: RunEvent) -> bool {
        self.refresh();
        if let Some(plugin) = self.plugins.get_mut(&key.plugin)
            && plugin.connected()
            && plugin
                .catalog
                .commands
                .iter()
                .any(|command| command.id == key.id)
        {
            plugin.enqueue_command(SentCommand {
                id: key.id.clone(),
                event,
                spot: spot.cloned(),
            });
            return true;
        }
        false
    }

    pub(crate) fn note_answered(&mut self, spot: &Spot) {
        let mut runs = self.runs.iter_mut();
        let run = runs.find(|run| run.owner == spot.owner);
        if let Some(Stop {
            at,
            reason: Halt::Command { is_answered, .. },
        }) = run.and_then(|run| run.stop.as_mut())
            && *at == spot.at
        {
            *is_answered = true;
        }
    }

    /// 插件中斷：它的指令視為已經結束，等它的按鈕不再繼續。
    pub(crate) fn lose_commands(&mut self, name: &str) {
        let waiting = self.runs.iter().filter(|run| {
            let stop = run.stop.as_ref();
            stop.is_some_and(
                |it| matches!(&it.reason, Halt::Command { command, .. } if command.plugin == name),
            )
        });
        for owner in waiting.map(|run| run.owner.clone()).collect::<Vec<_>>() {
            self.give_up_steps(&owner, Stopped::Offline);
        }
        let mut runs = mem::take(&mut self.runs);
        for run in &mut runs {
            run.commands
                .retain(|spot| self.command_at(spot).is_some_and(|it| it.plugin != name));
        }
        self.runs = runs;
        self.forget_idle();
    }
}
