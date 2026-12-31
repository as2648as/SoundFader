//! 功能回報的狀態：亮不亮、做完了沒有、按下需要什麼，以及不能按的原因。

use sf_protocol::{Catalog, Label};

use crate::Key;
use crate::compute::props_of;
use crate::core::{Core, Engaged, Halt, Owner, Spot, Stop};
use crate::function::{Function, Item, Path, Until};
use crate::operate::{Hit, opposite};
use crate::pad::{Shift, Target};
use crate::press::Aim;

/// 燈號以實際狀態為準，不是只記有沒有按過。亮代表再按一次或放開會關掉。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lamp {
    /// 沒有東西可以關，所以不會亮
    None,
    Off,
    Half,
    On,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PadState {
    pub lamp: Lamp,
    /// 亮著的部分含有靜音
    pub mutes: bool,
    /// 開著的選單，或最外層的多選一目前是第幾個
    pub current: Option<usize>,
    /// 插件替指令回報的文字，以及是哪個插件
    pub label: Option<(String, Label)>,
    /// 正在等人選的多選一
    pub menu: Option<Path>,
    /// 等待再按一次確認的是哪裡；空的是整顆按鈕
    pub armed: Option<Path>,
    pub wait: Option<Countdown>,
    pub enabled: bool,
    pub needs: Needs,
    /// 按下會開啟選單時，不開選單而直接選每一項需要什麼
    pub picks: Vec<Pick>,
    pub problems: Vec<Problem>,
}

/// 選單的一項。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub at: Path,
    pub enabled: bool,
    pub needs: Needs,
}

/// 等待的時間；`ends` 和呼叫端傳入的時間相同。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Countdown {
    pub ends: u64,
    pub seconds: u32,
}

impl Reason {
    /// 畫面用來選擇說明文字。
    pub fn code(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Confirm => "confirm",
            Self::Hold => "hold",
            Self::Menu => "menu",
        }
    }
}

/// 這一次按下需要什麼。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    /// 只能由看得到畫面的人執行
    pub person: bool,
    /// 要收到放開才有意義
    pub hold: bool,
    /// 要再按一次
    pub confirm: bool,
    /// 會開啟選單
    pub menu: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub at: Path,
    /// 調整的第幾項
    pub item: Option<usize>,
    pub reason: Reason,
}

/// 按鈕或其中一步不能執行的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// 找不到對象
    Missing,
    /// 要有人看著畫面
    Confirm,
    /// 要按住
    Hold,
    /// 要有人從選單選
    Menu,
}

impl Core {
    pub fn pad(&self, id: &str) -> Option<PadState> {
        let function = &self.layout.pads.get(id)?.function;
        let owner = Owner::Pad(id.to_owned());
        let spot = Spot::of(owner.clone());
        let stop = self.run(&owner).and_then(|run| run.stop.as_ref());
        let menu = stop.filter(|stop| matches!(stop.reason, Halt::Menu { .. }));
        let menu = menu.map(|stop| stop.at.clone());
        let Aim { is_on, needs, .. } = self.aim(&owner, function, &[]);
        let problems = self.problems(function);
        let choose = menu.as_deref().unwrap_or_default();
        let commands = commands_of(function);
        let reports = commands
            .iter()
            .filter_map(|key| Some((*key, self.reported(key)?)));
        let mut texts = reports.clone();
        let label =
            texts.find_map(|(key, report)| Some((key.plugin.clone(), report.text.clone()?)));
        let wait = stop.and_then(|stop| match stop.reason {
            Halt::Wait(countdown) => Some(countdown),
            _ => None,
        });
        let mut arms = self.arms.iter();
        let armed = arms.find(|arm| arm.spot.owner == owner);
        Some(PadState {
            lamp: self.lamp(&spot, function),
            mutes: self.is_muting(&spot, function),
            current: function
                .at(choose)
                .and_then(|function| self.current_choice(&spot.at(choose), function)),
            label,
            menu,
            armed: armed.map(|arm| arm.spot.at.clone()),
            wait: wait.or_else(|| reports.clone().find_map(|(_, report)| report.wait)),
            enabled: is_on
                || !problems.iter().any(|it| it.reason != Reason::Missing)
                    && self.can_start(function),
            needs,
            picks: if needs.menu {
                self.picks(&owner, function)
            } else {
                Vec::new()
            },
            problems,
        })
    }

    fn picks(&self, owner: &Owner, root: &Function) -> Vec<Pick> {
        let mut functions = root.walk().into_iter();
        let choose = functions.find(|(_, it)| matches!(it, Function::Choose { .. }));
        let Some((choose, Function::Choose { choices, .. })) = choose else {
            return Vec::new();
        };
        let picks = (0..choices.len()).map(|index| {
            let at = [choose.as_slice(), &[index]].concat();
            let aim = self.aim(owner, root, &at);
            let function = root.at(&aim.spot.at).unwrap_or(root);
            Pick {
                enabled: aim.is_on || self.can_start(function),
                needs: aim.needs,
                at,
            }
        });
        picks.collect()
    }

    pub(crate) fn lamp(&self, spot: &Spot, function: &Function) -> Lamp {
        if self.is_stopped(spot) {
            return Lamp::On;
        }
        match function {
            Function::Set { until, items, .. } => {
                if let Some(engaged) = self.layer(spot) {
                    return self.layer_lamp(engaged);
                }
                if *until == Until::Stay || items.is_empty() {
                    return Lamp::None;
                }
                // 增減沒有固定的結果，還沒開始就無法判斷
                let is_on = *until == Until::Press && self.all_match(items);
                if is_on { Lamp::On } else { Lamp::Off }
            }
            Function::Wait { .. } => Lamp::None,
            Function::Command { command, .. } => {
                let (hold, stateful) = self.command_kind(command);
                if self.is_command_on(spot, command) {
                    Lamp::On
                } else if hold || stateful {
                    Lamp::Off
                } else {
                    Lamp::None
                }
            }
            Function::Choose { choices, .. } => {
                let mut inner = choices.iter().enumerate();
                let started =
                    inner.find(|(index, it)| self.is_started(&spot.child(*index), &it.function));
                match started {
                    Some((index, it)) => self.lamp(&spot.child(index), &it.function),
                    None if choices.iter().any(|it| self.can_light(&it.function)) => Lamp::Off,
                    None => Lamp::None,
                }
            }
            Function::Sequence { steps, .. } => {
                let steps = steps.iter().enumerate();
                let steps = steps.map(|(index, step)| self.lamp(&spot.child(index), step));
                let lamps: Vec<Lamp> = steps.filter(|lamp| *lamp != Lamp::None).collect();
                if lamps.is_empty() {
                    Lamp::None
                } else if lamps.iter().all(|lamp| *lamp == Lamp::On) {
                    Lamp::On
                } else if self.is_started(spot, function)
                    && lamps.iter().any(|lamp| *lamp != Lamp::Off)
                {
                    Lamp::Half
                } else {
                    Lamp::Off
                }
            }
        }
    }

    fn layer_lamp(&self, engaged: &Engaged) -> Lamp {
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
        match matched {
            0 => Lamp::Off,
            _ if matched == total => Lamp::On,
            _ => Lamp::Half,
        }
    }

    /// 開始中的調整對每個東西最後的效果，以及是不是已經脫離。
    fn stacked_hits(&self, engaged: &Engaged) -> Vec<(Hit, bool)> {
        let mut hits: Vec<(Hit, bool)> = Vec::new();
        for change in &engaged.changes {
            for prop in props_of(&self.layout, change) {
                let is_detached = change.detached.contains(&prop.id);
                match hits.iter_mut().find(|(hit, _)| hit.prop == prop) {
                    Some((hit, detached)) => {
                        let range = self.loudest_limit(&change.target);
                        hit.shift = change.shift.after(&hit.shift, range);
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

    fn can_light(&self, function: &Function) -> bool {
        match function {
            Function::Set { until, items, .. } => *until != Until::Stay && !items.is_empty(),
            Function::Wait { .. } => false,
            Function::Command { command, .. } => {
                let (hold, stateful) = self.command_kind(command);
                hold || stateful
            }
            _ => function.children().into_iter().any(|it| self.can_light(it)),
        }
    }

    fn is_muting(&self, spot: &Spot, function: &Function) -> bool {
        if let Function::Set { items, .. } = function {
            let is_mute = |item: &Item| {
                matches!(
                    item,
                    Item::Faders {
                        mute: Some(true),
                        ..
                    }
                )
            };
            return items.iter().any(is_mute)
                && matches!(self.lamp(spot, function), Lamp::Half | Lamp::On);
        }
        let mut children = function.children().into_iter().enumerate();
        children.any(|(index, child)| self.is_muting(&spot.child(index), child))
    }

    /// 還沒做完：正在等時間、等人從選單選，或等插件。
    fn is_stopped(&self, spot: &Spot) -> bool {
        let stop = self.run(&spot.owner).and_then(|run| run.stop.as_ref());
        stop.is_some_and(|Stop { at, .. }| at.starts_with(&spot.at))
    }

    fn layer(&self, spot: &Spot) -> Option<&Engaged> {
        self.engaged.iter().find(|engaged| engaged.spot == *spot)
    }

    /// 由這裡開始的還在進行，或還沒做完。
    pub(crate) fn is_started(&self, spot: &Spot, function: &Function) -> bool {
        if self.is_stopped(spot) {
            return true;
        }
        match function {
            Function::Set { .. } => self.layer(spot).is_some(),
            Function::Wait { .. } => false,
            Function::Command { command, .. } => self.is_command_on(spot, command),
            _ => {
                let mut children = function.children().into_iter().enumerate();
                children.any(|(index, child)| self.is_started(&spot.child(index), child))
            }
        }
    }

    /// 按下時是結束，不是開始。
    pub(crate) fn is_on(&self, spot: &Spot, function: &Function) -> bool {
        if self.is_started(spot, function) {
            return self.is_stopped(spot)
                || !matches!(self.lamp(spot, function), Lamp::None | Lamp::Off);
        }
        match function {
            // 因為其他按鈕才符合時照常疊加，兩顆都關閉才會恢復
            Function::Set { items, .. } => {
                self.lamp(spot, function) == Lamp::On
                    && !self
                        .hits(items)
                        .iter()
                        .any(|hit| self.is_stacked(&hit.prop))
            }
            Function::Sequence { steps, .. } => {
                let steps = steps.iter().enumerate();
                let mut steps = steps.filter(|(_, step)| self.can_light(step)).peekable();
                steps.peek().is_some()
                    && steps.all(|(index, step)| self.is_on(&spot.child(index), step))
            }
            _ => false,
        }
    }

    /// 多選一目前是哪一個：正在進行的，或內容相符的；有好幾個時用最後選的。
    pub(crate) fn current_choice(&self, spot: &Spot, function: &Function) -> Option<usize> {
        let Function::Choose { choices, .. } = function else {
            return None;
        };
        let fits = |index: &usize| {
            let function = &choices[*index].function;
            self.is_started(&spot.child(*index), function)
                || matches!(function, Function::Set { items, .. } if self.all_match(items))
        };
        self.chosen(spot)
            .filter(|index| *index < choices.len() && fits(index))
            .or_else(|| (0..choices.len()).find(fits))
    }

    fn all_match(&self, items: &[Item]) -> bool {
        let hits = self.hits(items).into_iter();
        let mut hits = hits.filter(|hit| self.ready_prop(&hit.prop)).peekable();
        hits.peek().is_some() && hits.all(|hit| self.matches(&hit.prop, &hit.shift))
    }

    /// 至少有一部分現在可以執行，或沒有內容。
    pub(crate) fn can_start(&self, function: &Function) -> bool {
        let mut any = false;
        for (_, function) in function.walk() {
            let is_ready = match function {
                Function::Set { items, .. } => {
                    let hits = self.hits(items);
                    any |= !hits.is_empty();
                    hits.iter().any(|hit| self.ready_prop(&hit.prop))
                }
                Function::Command { command, .. } => {
                    any = true;
                    let plugin = self.plugins.get(&command.plugin);
                    plugin.is_some_and(|plugin| plugin.connected())
                        && self.reported(command).is_none_or(|it| it.blocked.is_none())
                }
                _ => false,
            };
            if is_ready {
                return true;
            }
        }
        !any
    }

    /// 直接調整這些需要什麼。外部連線新建立的路由可能讓麥克風接到喇叭而嘯叫，要由看得到畫面的人解除靜音。
    pub(crate) fn needs_of(&self, hits: &[Hit]) -> Needs {
        let is_guarded = |hit: &Hit| {
            let fader = self.layout.faders.get(&hit.prop.id);
            hit.shift == Shift::Mute(false) && fader.is_some_and(|fader| fader.guarded)
        };
        Needs {
            person: hits.iter().any(is_guarded),
            ..Needs::default()
        }
    }

    /// 功能自己的性質，不含裡面的。
    pub fn own_needs(&self, function: &Function) -> Needs {
        let mut needs = Needs {
            confirm: function.confirm(),
            ..Needs::default()
        };
        match function {
            Function::Set { until, items, .. } => {
                needs.person = self.needs_of(&self.hits(items)).person;
                needs.hold = *until == Until::Release;
                needs.confirm |= items.iter().any(
                    |item| matches!(item, Item::Option { option, .. } if self.risky_option(option)),
                );
            }
            Function::Command { command, .. } => {
                needs.hold = self.command_kind(command).0;
                needs.confirm |= self.risky_command(command);
            }
            Function::Choose { next, .. } => needs.menu = !next,
            Function::Sequence { .. } | Function::Wait { .. } => {}
        }
        needs.person |= needs.confirm;
        needs
    }

    /// 這一次開始會執行到的內容需要什麼，以及會不會一路做完。`pick` 是已經指定的選項。
    pub(crate) fn needs_to_start(
        &self,
        spot: &Spot,
        function: &Function,
        pick: &[usize],
    ) -> (Needs, bool) {
        let mut needs = self.own_needs(function);
        let is_done = match function {
            Function::Set { .. } => true,
            Function::Wait { .. } => false,
            Function::Command { command, .. } => !self.command_kind(command).1,
            Function::Choose { next, choices, .. } => {
                let picked = pick.strip_prefix(spot.at.as_slice());
                let picked = picked.and_then(|rest| rest.first().copied());
                let index = picked.or_else(|| next.then(|| self.next_choice(spot, function)));
                match index.and_then(|index| Some((index, choices.get(index)?))) {
                    Some((index, choice)) => {
                        needs.menu = false;
                        let spot = spot.child(index);
                        let (inner, is_done) = self.needs_to_start(&spot, &choice.function, pick);
                        needs.add(inner);
                        is_done
                    }
                    None => false,
                }
            }
            Function::Sequence { steps, .. } => {
                let (inner, is_done) = self.needs_from(spot, steps, 0, pick);
                needs.add(inner);
                is_done
            }
        };
        (needs, is_done)
    }

    /// 從第幾步開始往下需要什麼。
    fn needs_from(
        &self,
        spot: &Spot,
        steps: &[Function],
        from: usize,
        pick: &[usize],
    ) -> (Needs, bool) {
        let mut needs = Needs::default();
        for (index, step) in steps.iter().enumerate().skip(from) {
            let (inner, is_done) = self.needs_to_start(&spot.child(index), step, pick);
            needs.add(inner);
            if !is_done {
                return (needs, false);
            }
        }
        (needs, true)
    }

    /// 這裡做完之後，接著會執行到的內容需要什麼。
    pub(crate) fn needs_after(&self, spot: &Spot, root: &Function) -> Needs {
        let mut needs = Needs::default();
        let mut at = spot.at.clone();
        while let Some(index) = at.pop() {
            if let Some(Function::Sequence { steps, .. }) = root.at(&at) {
                let spot = Spot {
                    owner: spot.owner.clone(),
                    at: at.clone(),
                };
                let (inner, is_done) = self.needs_from(&spot, steps, index + 1, &[]);
                needs.add(inner);
                if !is_done {
                    break;
                }
            }
        }
        needs
    }

    /// 恢復原狀沒有風險，但有兩個例外：把外部連線新建的路由解除靜音，以及放掉別人正按住的按鈕。
    pub(crate) fn needs_to_end(&self, spot: &Spot, function: &Function) -> Needs {
        let mut needs = Needs::default();
        if self.is_started(spot, function) {
            needs.hold = function.walk().into_iter().any(|(at, inner)| {
                self.own_needs(inner).hold && self.is_started(&spot.at(&at), inner)
            });
            return needs;
        }
        for (_, _, item) in function.items() {
            let mut hits = self.hits(std::slice::from_ref(item));
            hits.retain_mut(|hit| match opposite(&hit.shift) {
                Some(shift) => {
                    hit.shift = shift;
                    true
                }
                None => false,
            });
            needs.add(self.needs_of(&hits));
        }
        needs
    }

    /// 不能執行的地方。等待之後沒有人在場，也沒有人按著，所以先檢查整串，不會做到一半才發現。
    pub(crate) fn problems(&self, function: &Function) -> Vec<Problem> {
        let mut problems = Vec::new();
        self.find_problems(function, &mut Vec::new(), false, &mut problems);
        problems
    }

    /// 回傳之後的步驟是不是可能在等待之後才執行。
    fn find_problems(
        &self,
        function: &Function,
        at: &mut Path,
        is_later: bool,
        problems: &mut Vec<Problem>,
    ) -> bool {
        let mut add = |item: Option<usize>, reason: Reason| {
            problems.push(Problem {
                at: at.clone(),
                item,
                reason,
            });
        };
        if is_later {
            let needs = self.own_needs(function);
            if needs.person {
                add(None, Reason::Confirm);
            }
            if needs.hold {
                add(None, Reason::Hold);
            }
            if needs.menu {
                add(None, Reason::Menu);
            }
        }
        let mut waits = match function {
            Function::Set { items, .. } => {
                for (index, item) in items.iter().enumerate() {
                    if self.is_missing(item) {
                        add(Some(index), Reason::Missing);
                    }
                }
                is_later
            }
            Function::Wait { .. } => true,
            Function::Command { command, .. } => {
                if self.is_command_missing(command) {
                    add(None, Reason::Missing);
                }
                is_later || self.command_kind(command).1
            }
            Function::Sequence { .. } | Function::Choose { .. } => is_later,
        };
        let is_sequence = matches!(function, Function::Sequence { .. });
        for (index, child) in function.children().into_iter().enumerate() {
            at.push(index);
            let before = if is_sequence { waits } else { is_later };
            waits |= self.find_problems(child, at, before, problems);
            at.pop();
        }
        waits
    }

    /// 插件還沒連線過就不知道有哪些內容，不能說找不到。
    fn is_absent(&self, key: &Key, exists: impl Fn(&Catalog) -> bool) -> bool {
        self.plugins
            .get(&key.plugin)
            .is_none_or(|plugin| plugin.listed && !exists(&plugin.catalog))
    }

    fn is_command_missing(&self, key: &Key) -> bool {
        self.is_absent(key, |it| it.commands.iter().any(|it| it.id == key.id))
    }

    pub(crate) fn is_missing(&self, item: &Item) -> bool {
        match item {
            Item::Faders { target, .. } => match target {
                Target::Faders(ids) => {
                    ids.is_empty() || ids.iter().any(|id| self.plugin_of(id).is_none())
                }
                // 來源現在沒有推桿也有效，之後出現時才控制得到
                Target::Kind(kind) => {
                    *target != Target::masters() && !self.layout.sources.contains_key(kind)
                }
            },
            Item::Option { option, item } => self.is_absent(option, |catalog| {
                let mut options = catalog.options.iter();
                options.any(|it| it.id == option.id && it.items.iter().any(|it| it.id == *item))
            }),
            Item::Switch { switch, .. } => {
                self.is_absent(switch, |it| it.switches.iter().any(|it| it.id == switch.id))
            }
        }
    }

    /// 內容有沒有找不到對象的，不管在哪一層。
    pub(crate) fn missing_parts(&self, function: &Function) -> Vec<Problem> {
        let mut problems = self.problems(function);
        problems.retain(|problem| problem.reason == Reason::Missing);
        problems
    }

    fn risky_option(&self, key: &Key) -> bool {
        let options = self.catalog(&key.plugin).map(|it| &it.options);
        let mut options = options.into_iter().flatten();
        options.any(|option| option.id == key.id && option.risky)
    }

    fn risky_command(&self, key: &Key) -> bool {
        let commands = self.catalog(&key.plugin).map(|it| &it.commands);
        let mut commands = commands.into_iter().flatten();
        commands.any(|command| command.id == key.id && command.risky)
    }
}

impl Needs {
    fn add(&mut self, other: Self) {
        self.person |= other.person;
        self.hold |= other.hold;
        self.confirm |= other.confirm;
        self.menu |= other.menu;
    }

    pub(crate) fn with(mut self, other: Self) -> Self {
        self.add(other);
        self
    }
}

pub(crate) fn commands_of(function: &Function) -> Vec<&Key> {
    let functions = function.walk().into_iter();
    let commands = functions.filter_map(|(_, function)| match function {
        Function::Command { command, .. } => Some(command),
        _ => None,
    });
    commands.collect()
}
