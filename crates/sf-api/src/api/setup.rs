//! 完成第一次開啟：啟用選好的插件，隱藏沒選的來源推桿，並套用名稱。
//!
//! 只改版面與設定，不改變音量與靜音，也不建立路由。

use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;
use sf_core::{Core, FaderPatch, Id};

use super::{Answer, Api, AppAction, Caller, Output, Time};
use crate::{ApiError, ErrorCode};

impl Api {
    /// 全部成功才套用；失敗時仍停在第一次開啟。
    pub(super) fn finish_setup(
        &mut self,
        caller: &Caller,
        plugins: &BTreeSet<String>,
        faders: &BTreeMap<String, BTreeSet<Id>>,
        names: BTreeMap<Id, String>,
        time: Time,
    ) -> Result<Answer, ApiError> {
        if !self.remembered.is_first_run() {
            return Err(ApiError::new(ErrorCode::Conflict, "已經完成第一次開啟"));
        }
        for id in plugins {
            if !self.installed(id)?.has_device() || !self.enabled.contains(id) {
                return Err(ApiError::invalid(format!("{id} 沒有啟用，或不能控制軟體")));
            }
        }
        if plugins.is_empty() || !faders.keys().all(|id| plugins.contains(id)) {
            return Err(ApiError::invalid(
                "至少要選一個插件，推桿也要屬於選好的插件",
            ));
        }

        let mut next = self.state.clone();
        for (plugin, kept) in faders {
            for id in unwanted(&next.core, plugin, kept) {
                let patch = FaderPatch {
                    hidden: Some(true),
                    ..FaderPatch::default()
                };
                next.core.update_fader(caller.by, &id, patch)?;
            }
        }
        for (id, name) in names {
            if next.core.layout().groups.contains_key(&id) {
                next.core.update_group(&id, Some(Some(name)), None, None)?;
            } else {
                let patch = FaderPatch {
                    name: Some(Some(name)),
                    ..FaderPatch::default()
                };
                next.core.update_fader(caller.by, &id, patch)?;
            }
        }
        self.state = next;
        self.remembered.finish_setup();
        self.settings_changed = true;

        let unused = self.enabled_plugins().filter(|info| info.has_device());
        let unused = unused.filter(|info| !plugins.contains(&info.id));
        let unused: Vec<String> = unused.map(|info| info.id.clone()).collect();
        for id in unused {
            self.turn_off(&id, time);
            // 不必等它停止才回覆
            self.last_number += 1;
            self.outputs.push(Output::App {
                ticket: self.last_number,
                action: AppAction::DisablePlugin(id),
            });
        }
        Ok(Answer::Now(json!({})))
    }
}

/// 使用者挑選後不要的推桿。總推桿沒有給使用者挑，所以維持原樣。
fn unwanted(core: &Core, plugin: &str, kept: &BTreeSet<Id>) -> Vec<Id> {
    let own = core.layout().faders.iter();
    own.filter(|(_, fader)| fader.plugin == plugin && !fader.is_master())
        .filter(|(id, _)| !kept.contains(*id))
        .map(|(id, _)| id.clone())
        .collect()
}
