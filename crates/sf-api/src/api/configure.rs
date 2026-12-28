//! 插件自己的設定：檢查、送給插件，插件接受後才存檔。

use serde_json::json;
use sf_core::PluginEvent;
use sf_protocol::{Configure, Field, Form, Run, SettingValues, Text};

use super::{Api, Caller, Output, PluginRequest};
use crate::{ApiError, ErrorCode, Say};

/// 等插件回覆的要求。
pub(super) struct Asked {
    plugin: String,
    /// 接受後要存檔的設定；開啟視窗時沒有
    values: Option<SettingValues>,
}

impl Api {
    /// 在核心處理之前，先處理和設定頁有關的事件。
    pub(super) fn page_event(&mut self, plugin: &str, event: &PluginEvent) {
        match event {
            PluginEvent::Running => {
                let values = self.configured.get(plugin).cloned().unwrap_or_default();
                let request = PluginRequest::Configure {
                    ticket: None,
                    request: Configure { values },
                };
                self.ask_plugin(plugin, request);
            }
            PluginEvent::Info(info) if info.summary.is_some() => self.adopt_summary_place(plugin),
            PluginEvent::Answered { ticket, result } => self.answered(plugin, *ticket, result),
            // 程式結束後不會再有回覆
            PluginEvent::Starting
            | PluginEvent::Restarting
            | PluginEvent::Stopped(_)
            | PluginEvent::Unresponsive => {
                self.refused.remove(plugin);
                let lost: Vec<u64> = self
                    .asked
                    .extract_if(.., |_, asked| asked.plugin == plugin)
                    .map(|(ticket, _)| ticket)
                    .collect();
                for ticket in lost {
                    self.reply_later(ticket, Err(not_running()));
                }
            }
            _ => {}
        }
    }

    /// 舊版只有一個共用的顯示位置，交給第一個提供摘要的內建插件。
    fn adopt_summary_place(&mut self, plugin: &str) {
        let is_builtin = self.plugins.get(plugin).is_some_and(|info| info.builtin);
        if is_builtin && let Some(place) = self.state.settings.engine_info.take() {
            let places = &mut self.state.settings.summaries;
            places.entry(plugin.to_owned()).or_insert(place);
            self.settings_changed = true;
        }
    }

    pub(super) fn configure(
        &mut self,
        caller: &Caller,
        plugin: String,
        changed: SettingValues,
    ) -> Result<(), ApiError> {
        let form = self.form(&plugin)?;
        for (id, value) in &changed {
            let field = fields(form).find(|field| field.id == *id);
            let field = field.ok_or_else(|| ApiError::not_found(id))?;
            if !field.accepts(value) {
                return Err(ApiError::invalid(format!("{id} 的類型或範圍不正確")));
            }
        }
        // 連續更改時，前一次可能還沒回覆，要接著它改，不能蓋掉
        let latest = self
            .asked
            .values()
            .rev()
            .filter(|asked| asked.plugin == plugin)
            .find_map(|asked| asked.values.as_ref());
        let mut values = latest
            .or(self.configured.get(&plugin))
            .cloned()
            .unwrap_or_default();
        values.extend(changed);
        let ticket = self.ticket(caller);
        let request = PluginRequest::Configure {
            ticket: Some(ticket),
            request: Configure {
                values: values.clone(),
            },
        };
        self.ask_plugin(&plugin, request);
        let values = Some(values);
        self.asked.insert(ticket, Asked { plugin, values });
        Ok(())
    }

    pub(super) fn open_window(&mut self, caller: &Caller, plugin: String) -> Result<(), ApiError> {
        let command = self.form(&plugin)?.window.clone();
        let command = command
            .ok_or_else(|| ApiError::new(ErrorCode::Unsupported, "這個插件沒有自己的視窗"))?;
        let ticket = self.ticket(caller);
        let request = PluginRequest::Open {
            ticket,
            request: Run { command },
        };
        self.ask_plugin(&plugin, request);
        let values = None;
        self.asked.insert(ticket, Asked { plugin, values });
        Ok(())
    }

    fn form(&self, plugin: &str) -> Result<&Form, ApiError> {
        self.installed(plugin)?;
        let page = self.state.core.page(plugin);
        page.map(|(_, form)| form)
            .filter(|form| **form != Form::default())
            .ok_or_else(not_running)
    }

    fn ask_plugin(&mut self, plugin: &str, request: PluginRequest) {
        self.outputs.push(Output::Plugin {
            plugin: plugin.to_owned(),
            request,
        });
    }

    fn answered(&mut self, plugin: &str, ticket: Option<u64>, result: &Result<(), Option<Text>>) {
        let Some(ticket) = ticket else {
            // 沒有設定可以拒絕時，只是插件不認得這個方法
            if let Err(reason) = result
                && self.configured.contains_key(plugin)
            {
                self.refused.insert(plugin.to_owned(), reason.clone());
            }
            return;
        };
        let Some(asked) = self.asked.remove(&ticket) else {
            return;
        };
        let json = match result {
            Ok(()) => {
                if let Some(values) = asked.values {
                    // 回覆的順序不固定，較早的要求晚到時不能蓋掉較新的
                    for (_, older) in self.asked.range_mut(..ticket) {
                        if older.plugin == plugin {
                            older.values = None;
                        }
                    }
                    self.refused.remove(plugin);
                    self.configured.insert(plugin.to_owned(), values);
                    self.settings_changed = true;
                }
                json!({ "status": "done" })
            }
            Err(reason) => {
                let reason = reason
                    .as_ref()
                    .map(|reason| Say::plugin_text(plugin, reason));
                json!({ "status": "refused", "reason": reason })
            }
        };
        self.reply_later(ticket, Ok(json));
    }
}

fn fields(form: &Form) -> impl Iterator<Item = &Field> {
    form.groups.iter().flat_map(|group| &group.fields)
}

fn not_running() -> ApiError {
    ApiError::new(ErrorCode::Offline, "插件沒有在執行")
}
