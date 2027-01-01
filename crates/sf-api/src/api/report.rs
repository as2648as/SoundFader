//! 把核心的事件與插件的狀況轉成訊息。

use std::collections::BTreeMap;

use sf_core::{
    Core, Event, Failed, Failure, Function, Id, Key, Phase, Prop, PropKind, Stopped, Until,
};
use sf_protocol::{Ability, Label, Scope, Text};

use super::{Api, PluginInfo, Time};
use crate::Say;
use crate::changes::{
    command_name, feature_name, group_name, item_name, option_name, pad_name, strip_name,
};
use crate::message::{
    Button, DETECTED, Jump, JumpKind, Message, MessageItem, MessageLevel, NOTICE,
};
use crate::module::ModuleProblem;

impl Api {
    /// 目前還成立的狀況，解除時訊息會自動移除。
    pub(super) fn conditions(&self) -> BTreeMap<String, Message> {
        let mut conditions: BTreeMap<_, _> = self
            .updates
            .message(&self.state.settings)
            .into_iter()
            .collect();
        if let Some(folder) = &self.unsaved {
            let mut message = Message::new("file.unsaved", Say::key("file.unsaved"));
            message.level = MessageLevel::Warning;
            message.attention = true;
            message.body = Some(Say::key("file.unsaved.body").with("folder", folder.as_str()));
            conditions.insert("file.unsaved".to_owned(), message);
        }
        for problem in [ModuleProblem::Stuck, ModuleProblem::Skipped] {
            conditions.extend(self.withheld_condition(problem));
        }
        for (id, info) in &self.plugins {
            if !self.enabled.contains(id) {
                continue;
            }
            conditions.extend(
                [
                    (Ability::Layouts, "layouts.failed"),
                    (Ability::Styles, "styles.failed"),
                    (Ability::Widgets, "widgets.failed"),
                ]
                .into_iter()
                .filter_map(|(ability, kind)| self.module_condition(id, info, ability, kind)),
            );
            if !info.has_device() {
                continue;
            }
            let core = &self.state.core;
            let name = info.say_name();
            let reason = core.reason(id).map(|reason| Say::plugin_text(id, reason));
            let kind = match core.phase(id) {
                Phase::Offline => Some("plugin.offline"),
                Phase::Failed => Some("plugin.failed"),
                Phase::Incompatible => Some("plugin.incompatible"),
                _ => None,
            };
            if let Some(kind) = kind {
                let title = Say::key(kind).with("plugin", name.clone());
                let mut message = Message::new(kind, title);
                message.level = MessageLevel::Warning;
                message.target = Some(Jump::new(JumpKind::Plugin, id));
                message.body = Some(
                    reason.unwrap_or_else(|| Say::key(format!("{kind}.body")).with("plugin", name)),
                );
                if kind == "plugin.failed" {
                    message.attention = true;
                    message = message.button("restart", true);
                }
                conditions.insert(format!("{kind}:{id}"), message);
            }
            for notice in core.notices(id) {
                let key = Key::new(id, &notice.id);
                conditions.insert(format!("{NOTICE}{key}"), self.notice(id, notice));
            }
        }
        conditions
    }

    /// 在畫面裡執行的檔案不能使用；同一個插件的其他能力照常運作。
    fn module_condition(
        &self,
        id: &str,
        info: &PluginInfo,
        ability: Ability,
        kind: &str,
    ) -> Option<(String, Message)> {
        let module = self.modules.get(&(id.to_owned(), ability))?;
        let reason = match module.problem? {
            ModuleProblem::Unreadable => "module.failed.unreadable",
            ModuleProblem::Invalid => "module.failed.invalid",
            // 不是檔案的問題，全部合成一則說明
            ModuleProblem::Stuck | ModuleProblem::Skipped => return None,
        };
        let title = Say::key(kind).with("plugin", info.say_name());
        let mut message = Message::new(kind, title).button("restart", true);
        message.level = MessageLevel::Warning;
        message.target = Some(Jump::new(JumpKind::Plugin, id));
        message.body = Some(Say::key(reason));
        Some((format!("{kind}:{id}"), message))
    }

    /// 先不載入哪些插件在畫面裡執行的檔案、為什麼，以及再試一次的按鈕。
    fn withheld_condition(&self, problem: ModuleProblem) -> Option<(String, Message)> {
        let items: Vec<_> = self
            .withheld_plugins(problem)
            .into_iter()
            .map(|(plugin, abilities)| MessageItem {
                title: self
                    .plugins
                    .get(plugin)
                    .map_or_else(|| plugin.into(), PluginInfo::say_name),
                body: abilities.into_iter().map(Say::key).collect(),
                target: None,
            })
            .collect();
        if items.is_empty() {
            return None;
        }
        let reason = match problem {
            ModuleProblem::Skipped => "views.withheld.skipped",
            _ => "views.withheld.stuck",
        };
        let mut message = Message::new("views.withheld", Say::key("views.withheld"));
        message.level = MessageLevel::Warning;
        message.attention = true;
        message.body = Some(Say::key(reason));
        message.items = items;
        Some((reason.to_owned(), message.button("tryViews", true)))
    }

    /// 因為這個原因先不載入的插件，以及先不載入的能力。
    pub(super) fn withheld_plugins(
        &self,
        problem: ModuleProblem,
    ) -> BTreeMap<&str, Vec<&'static str>> {
        let mut plugins: BTreeMap<&str, Vec<_>> = BTreeMap::new();
        for ((plugin, ability), module) in &self.modules {
            let ability = match ability {
                Ability::Layouts => "ability.layouts",
                Ability::Styles => "ability.styles",
                Ability::Widgets => "ability.widgets",
                Ability::Device => continue,
            };
            if module.problem == Some(problem) {
                plugins.entry(plugin).or_default().push(ability);
            }
        }
        plugins
    }

    pub(super) fn notice(&self, plugin: &str, notice: &sf_protocol::Notice) -> Message {
        let say = |text: &Text| Say::plugin_text(plugin, text);
        let mut message = Message::new("plugin.notice", say(&notice.title));
        if notice.level == sf_protocol::Level::Warning {
            message.level = MessageLevel::Warning;
        }
        message.body = notice.body.as_ref().map(say);
        message.items = notice
            .items
            .iter()
            .map(|item| MessageItem {
                title: say(&item.title),
                body: item.body.iter().map(say).collect(),
                target: item
                    .target
                    .as_ref()
                    .and_then(|scope| self.jump(plugin, scope)),
            })
            .collect();
        message.target = self.jump(plugin, &notice.scope);
        message.buttons = notice
            .buttons
            .iter()
            .enumerate()
            .map(|(index, button)| Button {
                id: index.to_string(),
                label: say(&button.label),
                primary: button.primary,
            })
            .collect();
        message
    }

    pub(super) fn jump(&self, plugin: &str, scope: &Scope) -> Option<Jump> {
        let kind = match scope {
            Scope::Plugin => return Some(Jump::new(JumpKind::Plugin, plugin)),
            Scope::Fader { .. } | Scope::Source { .. } => JumpKind::Fader,
            Scope::Group { .. } => JumpKind::Group,
        };
        let strips = self.state.core.scope_strips(plugin, scope);
        strips.into_iter().next().map(|id| Jump::new(kind, id))
    }

    pub(super) fn event(&mut self, event: Event, time: Time) {
        let core = &self.state.core;
        let failed = |kind: &str, arg: &str, name: Say, reason: Say| {
            let mut message = Message::new(kind, Say::key(kind).with(arg, name));
            message.level = MessageLevel::Warning;
            message.attention = true;
            message.body = Some(reason);
            message
        };
        let explain =
            |plugin: Option<&str>, reason: Option<&Text>, fallback: &str| match (plugin, reason) {
                (Some(plugin), Some(reason)) => Say::plugin_text(plugin, reason),
                _ => Say::key(fallback),
            };
        match event {
            Event::Settled {
                ticket,
                unapplied,
                has_effect,
            } => self.settled(ticket, unapplied, has_effect),
            Event::PadFailed { pad, failures } => {
                let Some(settings) = core.layout().pads.get(&pad) else {
                    return;
                };
                let title = Say::key("pad.failed").with("pad", pad_name(settings));
                let mut message = Message::new("pad.failed", title);
                message.level = MessageLevel::Warning;
                message.attention = true;
                message.target = Some(Jump::new(JumpKind::Pad, &pad));
                message.items = failures
                    .iter()
                    .map(|failure| failed_item(core, failure))
                    .collect();
                let retry = failures.iter().any(|failure| {
                    // 放開就恢復的已經放開，再按一次就好
                    let is_held = matches!(
                        settings.function.at(&failure.at),
                        Some(Function::Set {
                            until: Until::Release,
                            ..
                        })
                    );
                    !is_held && matches!(failure.what, Failed::Change(..))
                });
                let hidden: Vec<_> = failures.iter().filter_map(hidden_item).collect();
                if !hidden.is_empty() {
                    message = message.button("show", false);
                }
                if retry {
                    message = message.button("retry", true);
                }
                self.retire_failures(&pad);
                let id = self.messages.post(message, time.utc);
                if !hidden.is_empty() {
                    self.hidden_items.insert(id.clone(), hidden);
                }
                if retry {
                    self.failures.insert(id, (pad, failures));
                }
            }
            Event::PadStopped { pad, reason } => {
                let Some(settings) = core.layout().pads.get(&pad) else {
                    return;
                };
                let title = Say::key("pad.stopped").with("pad", pad_name(settings));
                let mut message = Message::new("pad.stopped", title);
                message.attention = true;
                message.target = Some(Jump::new(JumpKind::Pad, &pad));
                message.body = Some(Say::key(match reason {
                    Stopped::Late => "pad.stopped.late",
                    Stopped::Quit => "pad.stopped.quit",
                    Stopped::NeedsPerson => "pad.stopped.needs",
                    Stopped::Offline => "pad.stopped.offline",
                }));
                self.messages.renew(message, time.utc);
            }
            Event::PadKept { pad, kept } => {
                let Some(settings) = core.layout().pads.get(&pad) else {
                    return;
                };
                let title = Say::key("pad.kept").with("pad", pad_name(settings));
                let mut message = Message::new("pad.kept", title);
                message.attention = true;
                message.target = Some(Jump::new(JumpKind::Pad, &pad));
                message.body = Some(Say::key("pad.kept.body"));
                message.items = kept.iter().map(|prop| kept_item(core, prop)).collect();
                self.messages.renew(message, time.utc);
            }
            Event::OptionFailed {
                option,
                reason,
                hidden,
            } => {
                let reason = explain(Some(&option.plugin), reason.as_ref(), "reason.notApplied");
                let name = option_name(core, &option);
                let mut message = failed("option.failed", "option", name, reason);
                if let Some(item) = &hidden {
                    message.items.push(MessageItem {
                        title: say_hidden(core, &option, item),
                        body: Vec::new(),
                        target: None,
                    });
                    message = message.button("show", false);
                }
                let id = self.messages.post(message, time.utc);
                if let Some(item) = hidden {
                    self.hidden_items.insert(id, vec![(option, item)]);
                }
            }
            Event::CommandFailed { command, reason } => {
                let reason = explain(Some(&command.plugin), reason.as_ref(), "reason.noReply");
                let name = command_name(core, &command);
                let message = failed("command.failed", "command", name, reason);
                self.messages.post(message, time.utc);
            }
            Event::FaderFailed {
                fader,
                plugin,
                reason,
            } => {
                // 插件的提醒已經說明同一個原因，例如軟體限制了增益
                let is_noticed =
                    |reason: &Text| core.notices(&plugin).any(|it| it.title == *reason);
                if reason.as_ref().is_some_and(is_noticed) {
                    return;
                }
                let reason = explain(Some(&plugin), reason.as_ref(), "reason.notApplied");
                let name = strip_name(core, &fader);
                let mut message = failed("fader.failed", "fader", name, reason);
                let layout = core.layout();
                if layout.faders.contains_key(&fader) || layout.groups.contains_key(&fader) {
                    message.target = Some(Jump::new(JumpKind::Fader, &fader));
                }
                self.messages.renew(message, time.utc);
            }
            Event::LeftOver { plugin, found } => self.post_left_over(&plugin, &found, time),
        }
    }

    /// 更新前就接通、但沒有顯示的推桿與群組，已經先隱藏。
    pub(super) fn post_left_over(&mut self, plugin: &str, found: &[Id], time: Time) {
        let core = &self.state.core;
        let mut message = Message::new("converted.hidden", Say::key("converted.hidden"));
        let name = self.plugins.get(plugin).map(PluginInfo::say_name);
        let name = name.unwrap_or_else(|| plugin.into());
        message.body = Some(Say::key("converted.hidden.body").with("plugin", name));
        message.items = found
            .iter()
            .map(|id| {
                let layout = core.layout();
                let group = layout.groups.get(id);
                let group = group.filter(|_| !layout.faders.contains_key(id));
                let (title, kind) = match group {
                    Some(group) => (group_name(group), JumpKind::Group),
                    None => (strip_name(core, id), JumpKind::Fader),
                };
                MessageItem {
                    title,
                    body: Vec::new(),
                    target: Some(Jump::new(kind, id)),
                }
            })
            .collect();
        message.target = Some(Jump::new(JumpKind::Plugin, plugin));
        self.messages.post(message, time.utc);
    }

    pub(super) fn post_converted(&mut self, joined: &[Label], has_lost_undo: bool, time: Time) {
        let mut items = Vec::new();
        if !joined.is_empty() {
            items.push(MessageItem {
                title: Say::key("converted.joined"),
                body: joined.iter().map(|name| Say::label("", name)).collect(),
                target: None,
            });
        }
        if has_lost_undo {
            items.push(MessageItem {
                title: Say::key("converted.undo"),
                body: Vec::new(),
                target: None,
            });
        }
        if items.is_empty() {
            return;
        }
        let mut message = Message::new("converted", Say::key("converted"));
        message.attention = true;
        message.items = items;
        self.messages.post(message, time.utc);
    }

    pub(super) fn post_damaged(&mut self, file: &str, restored: bool, time: Time) {
        let title = Say::key("file.damaged").with("file", file);
        let mut message = Message::new("file.damaged", title);
        message.level = MessageLevel::Warning;
        message.attention = true;
        message.body = Some(Say::key(if restored {
            "file.damaged.restored"
        } else {
            "file.damaged.reset"
        }));
        self.messages.post(message, time.utc);
    }

    /// 舊版沒有按鈕使用的場景放到哪裡了。
    pub(super) fn explain_scenes(&mut self, placed: Option<Id>, time: Time) {
        let layout = self.state.core.layout();
        let message = if let Some((id, pad)) =
            placed.and_then(|id| Some((id.clone(), layout.pads.get(&id)?)))
        {
            let title = Say::key("scenes.converted").with("pad", pad_name(pad));
            let mut message = Message::new("scenes.converted", title);
            message.body = Some(Say::key("scenes.converted.body"));
            message.target = Some(Jump::new(JumpKind::Pad, &id));
            message
        } else if layout.unplaced.is_empty() {
            return;
        } else {
            let mut message = Message::new("scenes.unplaced", Say::key("scenes.unplaced"));
            message.body = Some(Say::key("scenes.unplaced.body"));
            let scenes = layout.unplaced.iter().map(|scene| MessageItem {
                title: scene.name.clone().into(),
                body: Vec::new(),
                target: None,
            });
            message.items = scenes.collect();
            message
        };
        self.messages.renew(message, time.utc);
    }

    pub(super) fn post_changed(&mut self, plugin: &str, time: Time) {
        let info = self.plugins.get(plugin);
        let name = info.map_or_else(|| plugin.into(), PluginInfo::say_name);
        let title = Say::key("plugin.changed").with("plugin", name);
        let mut message = Message::new("plugin.changed", title);
        message.level = MessageLevel::Warning;
        message.attention = true;
        message.body = Some(Say::key("plugin.changed.body"));
        message.target = Some(Jump::new(JumpKind::Plugin, plugin));
        self.messages.post(message, time.utc);
    }

    /// 復原後沒有恢復的快捷鍵：按鍵已經有別的用途，所以留空。
    pub(super) fn post_lost_shortcuts(&mut self, time: Time) {
        let lost = std::mem::take(&mut self.state.lost_shortcuts);
        if lost.is_empty() {
            return;
        }
        let pads = &self.state.core.layout().pads;
        let items = lost.iter().map(|id| {
            let pad = pads.get(id);
            MessageItem {
                title: pad.map_or_else(|| feature_name(id), pad_name),
                body: Vec::new(),
                target: pad.map(|_| Jump::new(JumpKind::Pad, id)),
            }
        });
        let mut message = Message::new("shortcut.lost", Say::key("shortcut.lost"));
        message.attention = true;
        message.body = Some(Say::key("shortcut.lost.body"));
        message.items = items.collect();
        self.messages.post(message, time.utc);
    }

    /// 還沒用過的插件控制的軟體正在執行，問使用者要不要加入。
    pub(super) fn post_detected(&mut self, plugin: &str, time: Time) {
        let Some(info) = self.plugins.get(plugin) else {
            return;
        };
        let say = |key: &str| Say::key(key).with("plugin", info.say_name());
        let mut message = Message::new(DETECTED, say("plugin.detected"))
            .button("skipPlugin", false)
            .button("addPlugin", true);
        for button in &mut message.buttons {
            button.label = say(&format!("button.{}", button.id));
        }
        message.attention = true;
        message.body = Some(say("plugin.detected.body"));
        message.target = Some(Jump::new(JumpKind::Plugin, plugin));
        self.messages.post(message, time.utc);
    }

    /// 已經啟用，不必再問。
    pub(super) fn close_detected(&mut self, plugin: &str) {
        let target = Jump::new(JumpKind::Plugin, plugin);
        self.messages.withdraw(DETECTED, &target);
    }

    pub(super) fn retire_failures(&mut self, pad: &str) {
        let target = Jump::new(JumpKind::Pad, pad);
        for id in self.messages.retire("pad.failed", &target) {
            self.failures.remove(&id);
            self.hidden_items.remove(&id);
        }
    }
}

/// 插件說明的原因；沒有說明時用 SoundFader 的文字。
fn explain(plugin: Option<&str>, reason: Option<&Text>, fallback: &str) -> Say {
    match (plugin, reason) {
        (Some(plugin), Some(reason)) => Say::plugin_text(plugin, reason),
        _ => Say::key(fallback),
    }
}

fn say_hidden(core: &Core, option: &Key, item: &str) -> Say {
    Say::key("option.item.hidden").with("item", item_name(core, option, item))
}

fn hidden_item(failure: &Failure) -> Option<(Key, String)> {
    let Failed::Change(prop, _) = &failure.what else {
        return None;
    };
    Some((Key::parse(&prop.id)?, failure.hidden.clone()?))
}

fn kept_item(core: &Core, prop: &Prop) -> MessageItem {
    if let Some(key) = Key::parse(&prop.id).filter(|_| prop.kind == PropKind::Value) {
        return MessageItem {
            title: option_name(core, &key),
            body: Vec::new(),
            target: None,
        };
    }
    MessageItem {
        title: strip_name(core, &prop.id),
        body: vec![Say::key("pad.kept.volume")],
        target: Some(Jump::new(JumpKind::Fader, &prop.id)),
    }
}

fn failed_item(core: &Core, failure: &Failure) -> MessageItem {
    let reason = failure.reason.as_ref();
    match &failure.what {
        Failed::Command(key) => MessageItem {
            title: command_name(core, key),
            body: vec![explain(Some(&key.plugin), reason, "reason.noReply")],
            target: None,
        },
        Failed::Change(Prop { id, .. }, _) => {
            if let Some(key) = Key::parse(id) {
                let reason = explain(Some(&key.plugin), reason, "reason.notApplied");
                let hidden = failure.hidden.as_ref();
                let hidden = hidden.map(|item| say_hidden(core, &key, item));
                return MessageItem {
                    title: option_name(core, &key),
                    body: [reason].into_iter().chain(hidden).collect(),
                    target: None,
                };
            }
            let layout = core.layout();
            let plugin = layout.faders.get(id).map(|fader| fader.plugin.as_str());
            MessageItem {
                title: strip_name(core, id),
                body: vec![explain(plugin, reason, "reason.notApplied")],
                target: Some(Jump::new(JumpKind::Fader, id)),
            }
        }
    }
}
