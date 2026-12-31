//! 外部連線的整批調整與復原，等插件確認後才回報結果。視窗的操作馬上回覆，畫面依讀回的值更新。

use serde::Serialize;
use serde_json::json;
use sf_core::{Key, Obstacle, Receipt, Unapplied};

use super::{Answer, Api, Caller, Output};
use crate::message::MessageItem;
use crate::{ConnectionId, ErrorCode, Say};

/// 有結果後要回報什麼。`items` 是改了哪些內容，和預覽的格式相同。
pub(super) enum Awaiting {
    /// 直接套用的整批，`undo` 是復原用的識別碼
    Applied {
        undo: String,
        items: Vec<MessageItem>,
    },
    /// 直接復原。成功才拿掉這份紀錄，失敗時可以再復原一次
    Undone {
        undo: String,
        items: Vec<MessageItem>,
    },
    /// 使用者同意的提案，通知提出的連線
    Accepted {
        connection: ConnectionId,
        message: String,
        /// 復原用的識別碼；提案本身就是復原時沒有
        undo: Option<String>,
        items: Vec<MessageItem>,
    },
}

/// 沒有生效的一項。
#[derive(Serialize)]
struct Failed {
    /// `ops` 的第幾項，從 0 開始；復原時沒有
    #[serde(skip_serializing_if = "Option::is_none")]
    op: Option<usize>,
    /// 推桿、群組、選項或開關的識別碼
    target: String,
    code: ErrorCode,
    message: &'static str,
    /// 插件說明的原因
    reason: Option<Say>,
}

impl Api {
    /// 插件確認或失敗後才回覆這個要求。
    pub(super) fn answer_when_settled(
        &mut self,
        caller: &Caller,
        awaiting: Awaiting,
        receipt: Receipt,
    ) -> Answer {
        let ticket = self.ticket(caller);
        self.follow(ticket, awaiting, receipt);
        Answer::Later
    }

    pub(super) fn follow(&mut self, ticket: u64, awaiting: Awaiting, receipt: Receipt) {
        self.awaiting.insert(ticket, awaiting);
        self.state.core.follow(ticket, receipt);
    }

    pub(super) fn settled(&mut self, ticket: u64, unapplied: Vec<Unapplied>, has_effect: bool) {
        let Some(awaiting) = self.awaiting.remove(&ticket) else {
            return;
        };
        let is_done = unapplied.is_empty();
        let has_ops = match &awaiting {
            Awaiting::Applied { .. } => true,
            Awaiting::Undone { .. } => false,
            Awaiting::Accepted { undo, .. } => undo.is_some(),
        };
        let failed: Vec<Failed> = unapplied
            .into_iter()
            .map(|unapplied| self.explain_unapplied(unapplied, has_ops))
            .collect();
        match awaiting {
            Awaiting::Applied { undo, items } => {
                let json = if is_done {
                    json!({ "status": "applied", "undo": undo, "items": items })
                } else {
                    // 沒有改變任何東西時不留紀錄，否則下次復原會停在這裡，輪不到先前的改動
                    if !has_effect {
                        self.undos.retain(|record| record.id != undo);
                    }
                    let undo = has_effect.then_some(undo);
                    json!({ "status": "failed", "undo": undo, "failed": failed })
                };
                self.reply_later(ticket, Ok(json));
            }
            Awaiting::Undone { undo, items } => {
                let json = if is_done {
                    self.close_undo(&undo);
                    json!({ "status": "done", "items": items })
                } else {
                    json!({ "status": "failed", "failed": failed })
                };
                self.reply_later(ticket, Ok(json));
            }
            Awaiting::Accepted {
                connection,
                message,
                undo,
                items,
            } => {
                if !self.connections.contains_key(&connection) {
                    return;
                }
                let mut params = json!({
                    "message": message, "accepted": true, "undo": undo, "items": items,
                });
                if !is_done {
                    params["failed"] = json!(failed);
                }
                self.answers.push(Output::Notify {
                    connection,
                    method: "proposal.decided",
                    params,
                });
            }
        }
    }

    fn explain_unapplied(&self, unapplied: Unapplied, has_ops: bool) -> Failed {
        let Unapplied {
            op,
            target,
            obstacle,
        } = unapplied;
        let (code, message) = match &obstacle {
            Obstacle::Refused(_) => (ErrorCode::Failed, "軟體沒有照設定改變"),
            Obstacle::Offline => (
                ErrorCode::Offline,
                "軟體離線，或插件沒有回覆而重新啟動，所以沒有確認",
            ),
            Obstacle::Held => (ErrorCode::Held, "使用者正在拖曳"),
            Obstacle::Replaced => (ErrorCode::Conflict, "確認前又被別的操作改掉"),
        };
        let core = &self.state.core;
        let key = Key::parse(&target);
        let plugin = key
            .as_ref()
            .map(|key| key.plugin.as_str())
            .or_else(|| core.plugin_of(&target));
        let reason = match (&obstacle, plugin) {
            (Obstacle::Refused(Some(reason)), Some(plugin)) => {
                Some(Say::plugin_text(plugin, reason))
            }
            _ => None,
        };
        Failed {
            op: has_ops.then_some(op),
            target,
            code,
            message,
            reason,
        }
    }
}
