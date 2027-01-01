//! 提案、使用者同意、復原，以及訊息上的按鈕。

use serde_json::{Value as Json, json};
use sf_core::{By, Function, Key, Receipt};
use sf_protocol::NoticeAction;

use super::confirm::Awaiting;
use super::{
    Answer, Api, AppAction, Caller, Change, Client, MAX_PROPOSALS, MAX_UNDO, Output, Proposal, Time,
};
use crate::changes::{self, describe};
use crate::execute::{State, press_result};
use crate::message::{Jump, JumpKind, Message, MessageItem, MessageLevel, Outcome};
use crate::module::ModuleProblem;
use crate::operation::Op;
use crate::settings::AccessLevel;
use crate::undo::UndoRecord;
use crate::{ApiError, ConnectionId, ErrorCode, Say};

/// 提案沒有套用的原因，通知送出提案的連線。
pub(super) enum Decision {
    Rejected,
    /// 面板在這段期間改變，已經不能套用
    Outdated,
    /// 使用者改了這個連線的權限
    AccessChanged,
}

impl Api {
    /// 版面與設定的改動一律由使用者在視窗按同意，沒有自動套用。只有略過的項目時不必同意，直接算完成。
    pub(super) fn propose(
        &mut self,
        connection: ConnectionId,
        client: &Client,
        change: Change,
        time: Time,
    ) -> Result<Json, ApiError> {
        let waiting = self.proposals.values();
        if waiting
            .filter(|other| other.client == client.name())
            .count()
            >= MAX_PROPOSALS
        {
            let message = "還有太多提案在等使用者決定";
            return Err(ApiError::new(ErrorCode::Conflict, message));
        }
        let by = By {
            actor: connection,
            local: false,
            can_hold: false,
        };
        let next = self.plan(&change, by, time)?.0;
        let items = self.proposal_items(&next);
        if items.is_empty() {
            if next.skipped {
                return Ok(json!({ "status": "applied" }));
            }
            return Err(ApiError::invalid("這份清單不會改變任何東西"));
        }
        let title = Say::key("change.proposal").with("client", Client::say(client.name()));
        let mut message = Message::new("change.proposal", title)
            .button("reject", false)
            .button("accept", true);
        message.attention = true;
        message.items = items;
        let id = self.messages.post(message, time.utc);
        self.proposals.insert(
            id.clone(),
            Proposal {
                connection,
                client: client.name().to_owned(),
                change,
            },
        );
        Ok(json!({ "status": "pending", "message": id }))
    }

    /// 套用後的狀態與要等插件確認的項目；目前的狀態不變。
    fn plan(&self, change: &Change, by: By, time: Time) -> Result<(State, Receipt), ApiError> {
        match change {
            Change::Ops(ops) => {
                let mut next = self.state.clone();
                next.skipped = false;
                let receipt = changes::run(&mut next, by, ops, time)?;
                Ok((next, receipt))
            }
            Change::Undo(id) => {
                let record = self.undos.iter().find(|undo| undo.id == *id);
                let record = record.ok_or_else(|| ApiError::not_found(id))?;
                let (mut next, _, receipt) = self.reverted(by, record)?;
                next.skipped = false;
                Ok((next, receipt))
            }
        }
    }

    fn proposal_items(&self, next: &State) -> Vec<MessageItem> {
        let mut items = describe(&self.state, next);
        for item in &mut items {
            // 還沒套用，新增的東西沒有地方可以跳
            item.target = item.target.take().filter(|target| self.exists(target));
        }
        items
    }

    pub(super) fn exists(&self, target: &Jump) -> bool {
        let layout = self.state.core.layout();
        match target.kind {
            JumpKind::Fader => {
                layout.faders.contains_key(&target.id) || layout.groups.contains_key(&target.id)
            }
            JumpKind::Group => layout.groups.contains_key(&target.id),
            JumpKind::Pad => layout.pads.contains_key(&target.id),
            JumpKind::Settings | JumpKind::Plugin => true,
        }
    }

    /// 在副本上全部成功才換過來；回傳復原用的識別碼、改了哪些內容，以及要等插件確認的項目。
    pub(super) fn apply_batch(
        &mut self,
        client: &str,
        by: By,
        ops: &[Op],
        time: Time,
    ) -> Result<(String, Vec<MessageItem>, Receipt), ApiError> {
        let mut next = self.state.clone();
        let receipt = changes::run(&mut next, by, ops, time)?;
        let items = describe(&self.state, &next);
        Ok((self.replace_state(client, next, None)?, items, receipt))
    }

    fn replace_state(
        &mut self,
        client: &str,
        next: State,
        message: Option<String>,
    ) -> Result<String, ApiError> {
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
        // 還沒決定保留或復原的不算，也不移除
        let mut decided = (0..self.undos.len()).filter(|at| self.undos[*at].message.is_none());
        if let Some(oldest) = decided.next()
            && decided.count() >= MAX_UNDO
        {
            self.undos.remove(oldest);
        }
        Ok(id)
    }

    /// 外部連線復原版面或設定時，也要由使用者同意。
    pub(super) fn undo(
        &mut self,
        caller: &Caller,
        id: Option<&str>,
        time: Time,
    ) -> Result<Answer, ApiError> {
        let Caller { client, by, .. } = caller;
        if let Some(id) = id
            && let Some(result) = self.undo_edit(caller, id)
        {
            return result.map(Answer::Now);
        }
        let found = self.undos.iter().rfind(|undo| {
            let own = *client == Client::Window || undo.client == client.name();
            own && match id {
                Some(id) => undo.id == id,
                None => undo.client == client.name(),
            }
        });
        let record = found.ok_or_else(|| ApiError::not_found(id.unwrap_or("undo")))?;
        let id = record.id.clone();
        let (next, is_edit, receipt) = self.reverted(*by, record)?;
        if is_edit && let Some(access) = self.access_of(client) {
            if access != AccessLevel::Ask {
                return Err(ApiError::new(ErrorCode::Denied, "這個連線不能改版面"));
            }
            let change = Change::Undo(id);
            let proposed = self.propose(caller.connection, client, change, time);
            return proposed.map(Answer::Now);
        }
        let items = describe(&self.state, &next);
        self.adopt_state(next);
        if !by.local {
            let awaiting = Awaiting::Undone { undo: id, items };
            return Ok(self.answer_when_settled(caller, awaiting, receipt));
        }
        self.close_undo(&id);
        Ok(Answer::Now(json!({ "status": "done" })))
    }

    /// 復原後的狀態、有沒有動到版面或設定，以及要等插件確認的項目。
    pub(super) fn reverted(
        &self,
        by: By,
        record: &UndoRecord,
    ) -> Result<(State, bool, Receipt), ApiError> {
        let mut next = self.state.clone();
        let edited = record.revert(next.core.layout(), &next.settings)?;
        let is_edit = edited.is_some();
        if let Some((layout, settings)) = edited {
            next.lost_shortcuts = next.core.replace_layout(layout)?;
            next.settings = settings;
        }
        next.core.track(0);
        for change in &record.levels {
            next.core
                .revert_level(by, &change.strip, change.before, change.after);
        }
        for change in &record.options {
            next.core
                .revert_option(&change.option, &change.before, &change.after);
        }
        let receipt = next.core.take_receipt();
        Ok((next, is_edit, receipt))
    }

    fn adopt_state(&mut self, next: State) {
        self.settings_changed |= next.settings != self.state.settings;
        self.state = next;
    }

    /// 已經復原，不能再復原一次。
    pub(super) fn close_undo(&mut self, id: &str) {
        let index = self.undos.iter().position(|undo| undo.id == id);
        if let Some(message) = index.and_then(|index| self.undos.remove(index).message) {
            self.undo_changed = true;
            self.messages.finish(&message, Outcome::Undone);
        }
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
            // 由使用者決定要不要留下 AI 的改動，也才能復原
            "keep" if !by.local => return Err(ApiError::local_only()),
            "reject" => {
                let own = self
                    .proposals
                    .get(id)
                    .is_some_and(|proposal| proposal.connection == caller.connection);
                if !by.local && !own {
                    return Err(ApiError::local_only());
                }
                self.decide(id, &Decision::Rejected);
            }
            "undo" => {
                let undo = self
                    .undos
                    .iter()
                    .find(|undo| undo.message.as_deref() == Some(id))
                    .map(|undo| undo.id.clone())
                    .ok_or_else(|| ApiError::not_found(id))?;
                let result = self.undo(caller, Some(&undo), time);
                if by.local && result.is_err() {
                    self.explain("undo.failed", None, "undo.failed.body", time);
                }
                return result;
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
                    if !self.state.core.is_item_listed(&option, &item) {
                        self.state.core.update_option_item(&option, &item, false)?;
                    }
                }
                self.messages.finish(id, Outcome::Shown);
            }
            "install" | "openPage" | "skip" => {
                if !by.local {
                    return Err(ApiError::local_only());
                }
                self.press_update(button)?;
            }
            "restart" => {
                let plugin = target
                    .filter(|_| by.local)
                    .ok_or_else(ApiError::local_only)?
                    .id;
                return Ok(self.ask_app(caller, AppAction::RestartPlugin(plugin)));
            }
            "addPlugin" => {
                let plugin = target
                    .filter(|_| by.local)
                    .ok_or_else(ApiError::local_only)?
                    .id;
                return self.enable(caller, plugin);
            }
            "skipPlugin" => {
                if !by.local {
                    return Err(ApiError::local_only());
                }
                self.dismiss(id)?;
            }
            "tryViews" => {
                if !by.local {
                    return Err(ApiError::local_only());
                }
                let problems = [ModuleProblem::Stuck, ModuleProblem::Skipped];
                let plugins = problems
                    .into_iter()
                    .flat_map(|it| self.withheld_plugins(it));
                let plugins = plugins.map(|(plugin, _)| plugin.to_owned()).collect();
                return Ok(self.ask_app(caller, AppAction::RestartModules(plugins)));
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
        let function = match action {
            NoticeAction::Command { id } => Function::command(Key::new(plugin, id)),
            NoticeAction::Option { id, item } => Function::option(Key::new(plugin, id), item),
        };
        let pressed = core.run_function(by, function, time.ticks)?;
        Ok(Answer::Now(press_result(pressed)))
    }

    /// 使用者看到的內容要和實際執行的相同：這段期間有變化時，先更新內容，等使用者再按一次。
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
            can_hold: false,
        };
        let client = &proposal.client;
        let (next, receipt) = match self.plan(&proposal.change, by, time) {
            Ok(planned) => planned,
            Err(error) if matches!(error.code, ErrorCode::Offline | ErrorCode::Held) => {
                self.explain("change.failed", Some(client), "change.failed.offline", time);
                return Err(error);
            }
            Err(error) => {
                self.explain("change.failed", Some(client), "change.failed.changed", time);
                self.decide(id, &Decision::Outdated);
                return Err(error);
            }
        };
        let items = self.proposal_items(&next);
        let shown = self.messages.get(id).map(|message| &message.items);
        if !shown.is_some_and(|shown| covers(shown, &items)) {
            let note = Say::key("change.proposal.updated");
            self.messages.revise(id, note, items);
            return Ok(());
        }
        self.record(client, "changes.apply".to_owned(), None, time.utc);
        // 給使用者看的拿掉了新東西的識別碼，這裡要保留
        let items = describe(&self.state, &next);
        if let Change::Undo(undo) = &proposal.change {
            self.adopt_state(next);
            self.close_undo(undo);
            self.accepted(id, proposal.connection, None, items, receipt);
            return Ok(());
        }
        let message = self.messages.next_id();
        let undo = self.replace_state(client, next, Some(message))?;
        let title = Say::key("change.applied").with("client", Client::say(client));
        let mut applied = Message::new("change.applied", title)
            .button("undo", false)
            .button("keep", true);
        applied.attention = true;
        applied.items.clone_from(&items);
        self.messages.post(applied, time.utc);
        self.accepted(id, proposal.connection, Some(undo), items, receipt);
        Ok(())
    }

    /// 訊息馬上關閉；送出提案的連線等插件確認後才收到通知。
    fn accepted(
        &mut self,
        message: &str,
        connection: ConnectionId,
        undo: Option<String>,
        items: Vec<MessageItem>,
        receipt: Receipt,
    ) {
        self.messages.dismiss(message);
        self.proposals.remove(message);
        self.last_number += 1;
        let awaiting = Awaiting::Accepted {
            connection,
            message: message.to_owned(),
            undo,
            items,
        };
        self.follow(self.last_number, awaiting, receipt);
    }

    /// 使用者按了按鈕卻沒有套用時，說明原因。
    fn explain(&mut self, title: &str, client: Option<&str>, reason: &str, time: Time) {
        let mut title_say = Say::key(title);
        if let Some(client) = client {
            title_say = title_say.with("client", Client::say(client));
        }
        let mut message = Message::new(title, title_say);
        message.level = MessageLevel::Warning;
        message.attention = true;
        message.body = Some(Say::key(reason));
        self.messages.post(message, time.utc);
    }

    /// 權限改變後，先前的提案不再有效。
    pub(super) fn close_proposals(&mut self, client: &str) {
        let ours = self.proposals.iter();
        let ours: Vec<String> = ours
            .filter(|(_, proposal)| proposal.client == client)
            .map(|(id, _)| id.clone())
            .collect();
        for id in ours {
            self.decide(&id, &Decision::AccessChanged);
        }
    }

    pub(super) fn decide(&mut self, id: &str, decision: &Decision) {
        self.messages.dismiss(id);
        if let Some(proposal) = self.proposals.remove(id)
            && self.connections.contains_key(&proposal.connection)
        {
            let params = match decision {
                Decision::Rejected => refused(id, "rejected"),
                Decision::Outdated => refused(id, "outdated"),
                Decision::AccessChanged => refused(id, "accessChanged"),
            };
            self.outputs.push(Output::Notify {
                connection: proposal.connection,
                method: "proposal.decided",
                params,
            });
        }
    }
}

fn refused(id: &str, reason: &str) -> Json {
    json!({ "message": id, "accepted": false, "reason": reason })
}

/// 即將執行的每一項都已經給使用者看過；比看過的少時不必再問。
fn covers(shown: &[MessageItem], items: &[MessageItem]) -> bool {
    items.iter().all(|item| {
        shown.iter().any(|seen| {
            seen.title == item.title && item.body.iter().all(|line| seen.body.contains(line))
        })
    })
}
