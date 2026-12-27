//! 提案、使用者同意、復原，以及訊息上的按鈕。

use serde_json::json;
use sf_core::{By, Key};
use sf_protocol::NoticeAction;

use super::{Answer, Api, AppAction, Caller, Client, MAX_UNDO, Output, Proposal, Time};
use crate::changes::{self, describe};
use crate::execute::{State, press_result};
use crate::message::{Jump, JumpKind, Message, Outcome};
use crate::operation::Op;
use crate::undo::UndoRecord;
use crate::{ApiError, ConnectionId, Say};

impl Api {
    /// 版面與設定的改動一律由使用者在視窗按同意，沒有自動套用。
    pub(super) fn propose(
        &mut self,
        connection: ConnectionId,
        client: &Client,
        ops: Vec<Op>,
        time: Time,
    ) -> Result<String, ApiError> {
        let by = By {
            actor: connection,
            local: false,
        };
        let mut next = self.state.clone();
        changes::run(&mut next, by, &ops, time)?;
        let title = Say::key("change.proposal").with("client", Client::say(client.name()));
        let mut message = Message::new("change.proposal", title)
            .button("reject", false)
            .button("accept", true);
        message.attention = true;
        message.items = describe(&self.state, &next);
        for item in &mut message.items {
            // 還沒套用，新增的東西沒有地方可以跳
            item.target = item.target.take().filter(|target| self.exists(target));
        }
        let id = self.messages.post(message, time.utc);
        self.proposals.insert(
            id.clone(),
            Proposal {
                connection,
                client: client.name().to_owned(),
                ops,
            },
        );
        Ok(id)
    }

    pub(super) fn exists(&self, target: &Jump) -> bool {
        let layout = self.state.core.layout();
        match target.kind {
            JumpKind::Fader => {
                layout.faders.contains_key(&target.id) || layout.groups.contains_key(&target.id)
            }
            JumpKind::Group => layout.groups.contains_key(&target.id),
            JumpKind::Pad => layout.pads.contains_key(&target.id),
            JumpKind::Scene => layout.scenes.contains_key(&target.id),
            JumpKind::Settings | JumpKind::Plugin => true,
        }
    }

    /// 在副本上全部成功才換過來；回傳復原用的識別碼。
    pub(super) fn apply_batch(
        &mut self,
        client: &str,
        by: By,
        ops: &[Op],
        message: Option<String>,
        time: Time,
    ) -> Result<String, ApiError> {
        let mut next = self.state.clone();
        changes::run(&mut next, by, ops, time)?;
        let before = std::mem::replace(&mut self.state, next);
        self.settings_changed |= before.settings != self.state.settings;
        self.remember_undo(client, &before, message)
    }

    pub(super) fn remember_undo(
        &mut self,
        client: &str,
        before: &State,
        message: Option<String>,
    ) -> Result<String, ApiError> {
        self.last_number += 1;
        let id = format!("u{}", self.last_number);
        let mut record = UndoRecord::compare(
            id.clone(),
            client.to_owned(),
            (&before.core, &before.settings),
            (&self.state.core, &self.state.settings),
        )?;
        // 先存檔再套用，重開後仍可復原
        self.undo_changed |= message.is_some();
        record.message = message;
        self.undos.push(record);
        if self.undos.len() > MAX_UNDO
            && let Some(oldest) = self.undos.iter().position(|undo| undo.message.is_none())
        {
            self.undos.remove(oldest);
        }
        Ok(id)
    }

    pub(super) fn undo(
        &mut self,
        client: &Client,
        by: By,
        id: Option<&str>,
    ) -> Result<(), ApiError> {
        let found = self.undos.iter().rposition(|undo| {
            let own = *client == Client::Window || undo.client == client.name();
            own && match id {
                Some(id) => undo.id == id,
                None => undo.client == client.name(),
            }
        });
        let Some(index) = found else {
            return Err(ApiError::not_found(id.unwrap_or("undo")));
        };
        let record = &self.undos[index];
        let mut next = self.state.clone();
        let layout = record.layout.revert(next.core.layout(), true)?;
        next.core.replace_layout(layout)?;
        next.settings = record.settings.revert(&next.settings, false)?;
        for change in &record.levels {
            next.core
                .revert_level(by, &change.strip, change.before, change.after);
        }
        for change in &record.options {
            next.core
                .revert_option(&change.option, &change.before, &change.after);
        }
        let record = self.undos.remove(index);
        self.settings_changed |= next.settings != self.state.settings;
        self.state = next;
        if let Some(message) = record.message {
            self.undo_changed = true;
            self.messages.finish(&message, Outcome::Undone);
        }
        Ok(())
    }

    pub(super) fn keep(&mut self, message: &str) {
        let before = self.undos.len();
        self.undos
            .retain(|undo| undo.message.as_deref() != Some(message));
        if self.undos.len() != before {
            self.undo_changed = true;
            self.messages.finish(message, Outcome::Kept);
        }
    }

    pub(super) fn keep_all(&mut self) {
        let undecided: Vec<String> = self
            .undos
            .iter()
            .filter_map(|undo| undo.message.clone())
            .collect();
        for message in undecided {
            self.keep(&message);
        }
    }

    /// 關掉訊息：AI 改動視為保留，提案視為還沒決定而留著。
    pub(super) fn dismiss(&mut self, id: &str) -> Result<(), ApiError> {
        if self.messages.get(id).is_none() {
            return Err(ApiError::not_found(id));
        }
        if self.proposals.contains_key(id) {
            self.messages.read(Some(&[id.to_owned()]));
            return Ok(());
        }
        self.keep(id);
        self.failures.remove(id);
        self.hidden_items.remove(id);
        self.messages.dismiss(id);
        Ok(())
    }

    pub(super) fn act(
        &mut self,
        caller: &Caller,
        id: &str,
        button: &str,
        time: Time,
    ) -> Result<Answer, ApiError> {
        let by = caller.by;
        let message = self
            .messages
            .get(id)
            .ok_or_else(|| ApiError::not_found(id))?;
        if !message.buttons.iter().any(|entry| entry.id == button) {
            return Err(ApiError::not_found(button));
        }
        let target = message.target.clone();
        match button {
            "accept" => {
                if !by.local {
                    return Err(ApiError::local_only());
                }
                self.accept(id, time)?;
            }
            "reject" => {
                let own = self
                    .proposals
                    .get(id)
                    .is_some_and(|proposal| proposal.connection == caller.connection);
                if !by.local && !own {
                    return Err(ApiError::local_only());
                }
                self.decide(id, false);
            }
            "undo" => {
                let undo = self
                    .undos
                    .iter()
                    .find(|undo| undo.message.as_deref() == Some(id))
                    .map(|undo| undo.id.clone())
                    .ok_or_else(|| ApiError::not_found(id))?;
                self.undo(&caller.client, by, Some(&undo))?;
            }
            "keep" => self.keep(id),
            "retry" => {
                let (pad, failures) = self
                    .failures
                    .remove(id)
                    .ok_or_else(|| ApiError::not_found(id))?;
                self.messages.finish(id, Outcome::Retried);
                self.state.core.retry_pad(by, &pad, &failures);
            }
            "show" => {
                if !by.local {
                    return Err(ApiError::local_only());
                }
                let items = self
                    .hidden_items
                    .remove(id)
                    .ok_or_else(|| ApiError::not_found(id))?;
                for (option, item) in items {
                    // 可能已經從別處重新顯示
                    if self.state.core.layout().is_item_hidden(&option, &item) {
                        self.state.core.update_option_item(&option, &item, false)?;
                    }
                }
                self.messages.finish(id, Outcome::Shown);
            }
            "restart" => {
                let plugin = target
                    .filter(|_| by.local)
                    .ok_or_else(ApiError::local_only)?
                    .id;
                return Ok(self.ask_app(caller, AppAction::RestartPlugin(plugin)));
            }
            _ => return self.act_notice(by, id, button, time),
        }
        Ok(Answer::Now(json!({ "status": "done" })))
    }

    /// 插件提醒的按鈕只能對應清單裡的指令或選項。
    pub(super) fn act_notice(
        &mut self,
        by: By,
        id: &str,
        button: &str,
        time: Time,
    ) -> Result<Answer, ApiError> {
        let Key { plugin, id: notice } = self
            .messages
            .notice(id)
            .ok_or_else(|| ApiError::not_found(id))?;
        let action = self
            .state
            .core
            .notices(&plugin)
            .find(|other| other.id == notice)
            .and_then(|notice| notice.buttons.get(button.parse::<usize>().ok()?))
            .map(|button| button.action.clone())
            .ok_or_else(|| ApiError::not_found(button))?;
        let core = &mut self.state.core;
        let pressed = match action {
            NoticeAction::Command { id } => {
                core.run_command(by, &Key::new(plugin, id), time.ticks)?
            }
            NoticeAction::Option { id, item } => {
                core.set_option(by, &Key::new(plugin, id), &item, time.ticks)?
            }
        };
        Ok(Answer::Now(press_result(pressed)))
    }

    pub(super) fn accept(&mut self, id: &str, time: Time) -> Result<(), ApiError> {
        let proposal = self
            .proposals
            .get(id)
            .cloned()
            .ok_or_else(|| ApiError::not_found(id))?;
        // 新建立的路由仍算外部連線建立的，要由使用者另外解除靜音
        let by = By {
            actor: proposal.connection,
            local: false,
        };
        let before = self.state.clone();
        let message = self.messages.next_id();
        self.apply_batch(&proposal.client, by, &proposal.ops, Some(message), time)?;
        let title = Say::key("change.applied").with("client", Client::say(&proposal.client));
        let mut applied = Message::new("change.applied", title)
            .button("undo", false)
            .button("keep", true);
        applied.attention = true;
        applied.items = describe(&before, &self.state);
        self.messages.post(applied, time.utc);
        self.record(&proposal.client, "changes.apply".to_owned(), None, time.utc);
        self.decide(id, true);
        Ok(())
    }

    pub(super) fn decide(&mut self, id: &str, accepted: bool) {
        self.messages.dismiss(id);
        if let Some(proposal) = self.proposals.remove(id)
            && self.connections.contains_key(&proposal.connection)
        {
            self.outputs.push(Output::Notify {
                connection: proposal.connection,
                method: "proposal.decided",
                params: json!({ "message": id, "accepted": accepted }),
            });
        }
    }
}
