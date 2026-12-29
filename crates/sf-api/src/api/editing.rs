//! 編輯版面時逐步復原。紀錄只在編輯期間留在記憶體，和 AI 的改動分開保管。

use serde_json::{Value as Json, json};
use sf_core::Layout;

use super::{Api, Caller, Client, Time};
use crate::operation::Operation;
use crate::undo::UndoRecord;
use crate::{ApiError, ConnectionId, Settings};

const MAX_STEPS: usize = 100;

/// 一個視窗從進入到離開編輯版面。
pub(super) struct Editing {
    connection: ConnectionId,
    steps: Vec<Step>,
    /// 之後的修改仍算在這一步
    current: Option<Current>,
}

struct Step {
    record: UndoRecord,
    /// 已經告訴使用者這一步不能復原；再按時改退回更早的
    refused: bool,
}

struct Current {
    id: String,
    before: Edited,
    after: Edited,
}

#[derive(Clone, PartialEq)]
struct Edited {
    layout: Layout,
    settings: Settings,
}

impl Editing {
    pub fn new(connection: ConnectionId) -> Self {
        Self {
            connection,
            steps: Vec::new(),
            current: None,
        }
    }

    pub fn len(&self) -> usize {
        self.steps.len()
    }
}

impl Edited {
    fn record(&self, id: String, after: &Self) -> Result<UndoRecord, ApiError> {
        UndoRecord::edit(
            id,
            Client::Window.name().to_owned(),
            (&self.layout, &self.settings),
            (&after.layout, &after.settings),
        )
    }

    /// 復原 `record` 會不會改變這份版面。
    fn is_changed_by(&self, record: &UndoRecord) -> Result<bool, ApiError> {
        Ok(record.revert(&self.layout, &self.settings)?.is_some())
    }

    /// 只有音量、插件更新的描述等不能復原的內容不同時，也算相同。
    fn is_same(&self, other: &Self) -> Result<bool, ApiError> {
        Ok(self == other || !other.is_changed_by(&self.record(String::new(), other)?)?)
    }
}

impl Api {
    pub(super) fn is_editing(&self, connection: ConnectionId) -> bool {
        self.editing
            .as_ref()
            .is_some_and(|editing| editing.connection == connection)
    }

    pub(super) fn end_editing(&mut self, connection: ConnectionId) {
        if self.is_editing(connection) {
            self.editing = None;
            self.state.editing = false;
        }
    }

    pub(super) fn next_step(&mut self, connection: ConnectionId) {
        if self.is_editing(connection)
            && let Some(editing) = &mut self.editing
        {
            editing.current = None;
        }
    }

    fn edited(&self) -> Edited {
        Edited {
            layout: self.state.core.layout().clone(),
            settings: self.state.settings.clone(),
        }
    }

    /// 執行編輯版面時的修改，並記成一步。
    pub(super) fn edit_step(
        &mut self,
        caller: &Caller,
        operation: Operation,
        time: Time,
    ) -> Result<Json, ApiError> {
        let is_removal = matches!(
            operation,
            Operation::FaderRemove { .. }
                | Operation::PadRemove { .. }
                | Operation::SceneRemove { .. }
        );
        let before = self.edited();
        let result = self.state.edit(caller.by, operation, time)?;
        self.settings_changed |= before.settings != self.state.settings;
        let undo = self.remember_step(before)?;
        Ok(if is_removal {
            json!({ "undo": undo })
        } else {
            result
        })
    }

    /// 回傳這一步的識別碼；沒有實際改變時不留紀錄。
    fn remember_step(&mut self, before: Edited) -> Result<String, ApiError> {
        let after = self.edited();
        let current = self.editing.as_mut().and_then(|one| one.current.take());
        let (id, before) = match current {
            // 中間有別處改過時不能合併，否則會連別處的修改一起復原
            Some(current) if current.after.is_same(&before)? => (current.id, current.before),
            _ => {
                self.last_number += 1;
                (format!("u{}", self.last_number), before)
            }
        };
        let record = before.record(id.clone(), &after)?;
        let is_changed = after.is_changed_by(&record)?;
        if let Some(editing) = &mut self.editing {
            editing.steps.retain(|step| step.record.id != id);
            if is_changed {
                editing.steps.push(Step {
                    record,
                    refused: false,
                });
            }
            if editing.steps.len() > MAX_STEPS {
                editing.steps.remove(0);
            }
            editing.current = Some(Current {
                id: id.clone(),
                before,
                after,
            });
        }
        Ok(id)
    }

    /// 復原第 `index` 步並移除紀錄；失敗時保留。回傳有沒有改變。
    fn revert_step(&mut self, caller: &Caller, index: usize) -> Result<bool, ApiError> {
        let Some(editing) = &self.editing else {
            return Ok(false);
        };
        let (next, is_changed) = self.reverted(caller.by, &editing.steps[index].record)?;
        if let Some(editing) = &mut self.editing {
            editing.steps.remove(index);
        }
        if is_changed {
            self.settings_changed |= next.settings != self.state.settings;
            self.state = next;
        }
        Ok(is_changed)
    }

    /// 退回上一步。之後又被別處改過、沒有內容可以還原的跳過。
    pub(super) fn undo_step(&mut self, caller: &Caller) -> Result<Json, ApiError> {
        self.next_step(caller.connection);
        let count = self
            .editing
            .as_ref()
            .filter(|editing| editing.connection == caller.connection)
            .map_or(0, Editing::len);
        let mut failure = None;
        for index in (0..count).rev() {
            match self.revert_step(caller, index) {
                Ok(true) => return Ok(json!({ "status": "done" })),
                Ok(false) => {}
                Err(error) => {
                    let step = self.editing.as_mut().map(|one| &mut one.steps[index]);
                    if step.is_some_and(|step| !std::mem::replace(&mut step.refused, true)) {
                        return Err(error);
                    }
                    failure.get_or_insert(error);
                }
            }
        }
        failure.map_or_else(|| Ok(json!({ "status": "nothing" })), Err)
    }

    /// 復原指定的一步，例如剛才的刪除；不是這次編輯的一步時是 `None`。
    pub(super) fn undo_edit(
        &mut self,
        caller: &Caller,
        id: &str,
    ) -> Option<Result<Json, ApiError>> {
        let editing = self.editing.as_ref();
        let index = editing
            .filter(|editing| editing.connection == caller.connection)?
            .steps
            .iter()
            .position(|step| step.record.id == id)?;
        self.next_step(caller.connection);
        let result = self.revert_step(caller, index);
        Some(result.map(|_| json!({ "status": "done" })))
    }
}
