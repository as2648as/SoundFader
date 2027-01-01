//! 執行可以放進整批的操作。直接操作與整批走同一段程式，檢查才會一致。

use std::sync::Arc;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value as Json, json};
use sf_core::{
    By, Core, FaderPatch, Function, Id, Key, Layout, Pad, Pressed, Screen, ShortcutPatch,
    SourcePatch, Until,
};
use sf_protocol::Db;

use crate::ApiError;
use crate::api::Time;
use crate::module::Declared;
use crate::operation::Operation;
use crate::settings::Settings;

/// 使用者能改變的全部內容；整批操作先在副本上執行，全部成功才換過來。
#[derive(Clone, Debug)]
pub(crate) struct State {
    pub core: Core,
    pub settings: Settings,
    /// 檢查排法、樣式與小工具的選項用
    pub declared: Arc<Declared>,
    /// 有視窗正在編輯版面，隱藏的推桿也看得到
    pub editing: bool,
    /// 有群組不能折疊，所以略過了；沒有其他改變時也不算錯誤
    pub skipped: bool,
    /// 復原後，因為按鍵已經有別的用途而沒有恢復快捷鍵的功能與按鈕；還沒告訴使用者
    pub lost_shortcuts: Vec<Id>,
}

impl State {
    /// 只有總輸出的群組不能折疊或展開，存的狀態不變。找不到的群組留給核心回報。
    fn accepts_fold(&mut self, group: &str, screen: Screen) -> bool {
        let with_hidden = self.editing && screen == Screen::Main;
        let accepts = !self.core.layout().groups.contains_key(group)
            || self.core.can_fold(group, screen, with_hidden);
        self.skipped |= !accepts;
        accepts
    }

    pub fn edit(&mut self, by: By, operation: Operation, time: Time) -> Result<Json, ApiError> {
        let core = &mut self.core;
        match operation {
            Operation::FaderSet { id, db } => {
                let db: Db = core.set_volume(by, &id, db)?;
                return Ok(json!({ "db": db }));
            }
            Operation::FaderMute { id, mute } => core.set_mute(by, &id, mute)?,
            Operation::FunctionRun { function } => {
                // 會恢復的內容與等待沒有辦法放進整批的結果與復原
                let is_plain = matches!(
                    function,
                    Function::Set {
                        until: Until::Stay,
                        ..
                    }
                );
                if !is_plain {
                    return Err(ApiError::invalid(
                        "整批裡的 function.run 只能是 until 為 stay 的 set",
                    ));
                }
                let pressed = core.run_function(by, function, time.ticks)?;
                return Ok(press_result(pressed));
            }
            Operation::FaderAdd(new) => return Ok(json!({ "id": core.add_fader(by, new)? })),
            Operation::FaderUpdate(params) => {
                let (id, patch): (_, FaderPatch) = split_id(params)?;
                let own = patch.style.clone().flatten();
                let from = own_style(core.layout(), &id);
                core.update_fader(by, &id, patch)?;
                if let Some(own) = own {
                    let from = from.unwrap_or_else(|| self.settings.style.clone());
                    self.settings.use_style(&from, &own, &self.declared);
                }
            }
            Operation::SourceUpdate(params) => {
                let (id, patch): (_, SourcePatch) = split_id(params)?;
                let key = Key::parse(&id).ok_or_else(|| ApiError::not_found(&id))?;
                let own = patch.style.clone().flatten();
                let source = core.layout().sources.get(&key);
                let from = source.and_then(|source| source.look.style.clone());
                core.update_source(&key, patch)?;
                if let Some(own) = own {
                    let from = from.unwrap_or_else(|| self.settings.style.clone());
                    self.settings.use_style(&from, &own, &self.declared);
                }
            }
            Operation::FaderRemove { id } => core.remove_fader(&id)?,
            Operation::FaderOrder { group, ids } => core.order_faders(&group, &ids)?,
            Operation::GroupUpdate {
                id,
                screen,
                name,
                hidden,
                folded,
            } => {
                let folded = folded.filter(|_| self.accepts_fold(&id, screen));
                self.core.update_group(screen, &id, name, hidden, folded)?;
            }
            Operation::OptionItemUpdate { id, item, hidden } => {
                core.update_option_item(&id, &item, hidden)?;
            }
            Operation::GroupOrder { ids } => core.order_groups(&ids)?,
            Operation::GroupArrange {
                layout,
                screen,
                order,
                data,
                shared,
                mut folded,
            } => {
                folded.retain(|id, _| self.accepts_fold(id, screen));
                self.core
                    .arrange_groups(screen, &layout, &order, data, shared, &folded)?;
            }
            Operation::PadAdd(pad) => return Ok(json!({ "id": core.add_pad(pad)? })),
            Operation::PadUpdate(params) => {
                let (id, patch): (String, Map<String, Json>) = split_id(params)?;
                let pad = core
                    .layout()
                    .pads
                    .get(&id)
                    .ok_or_else(|| ApiError::not_found(&id))?;
                let pad = patch_pad(pad, patch)?;
                core.update_pad(&id, pad)?;
            }
            Operation::PadsPlace { pads } => core.place_pads(&pads)?,
            Operation::PadRemove { id } => core.remove_pad(&id)?,
            Operation::ShortcutSet {
                id,
                keys,
                global,
                replace,
            } => {
                let patch = ShortcutPatch {
                    keys,
                    global,
                    replace,
                };
                core.set_shortcut(&id, patch)?;
            }
            Operation::SettingsUpdate(patch) => {
                self.settings = self.settings.patched(&patch, &self.declared)?;
                if !self.settings.solo_button {
                    // 看不到 S 按鈕就無法解除獨奏
                    core.clear_solos();
                }
            }
            _ => return Err(ApiError::invalid("這個操作不能放進整批")),
        }
        Ok(json!({}))
    }
}

/// 這支推桿單獨指定的樣式；沒有時跟著全部推桿。
fn own_style(layout: &Layout, id: &str) -> Option<String> {
    let fader = layout.faders.get(id)?;
    let source = fader.source_key().and_then(|key| layout.sources.get(&key));
    let look = &fader.look.style;
    look.clone().or_else(|| source?.look.style.clone())
}

pub(crate) fn press_result(pressed: Pressed) -> Json {
    json!({ "status": match pressed {
        Pressed::Done => "done",
        Pressed::Confirm => "confirm",
        Pressed::Menu => "menu",
    }})
}

/// 取出 `id`，其餘是要改的欄位。
fn split_id<T: DeserializeOwned>(params: Json) -> Result<(String, T), ApiError> {
    let Json::Object(mut fields) = params else {
        return Err(ApiError::invalid("參數要是物件"));
    };
    let Some(Json::String(id)) = fields.remove("id") else {
        return Err(ApiError::invalid("缺少 id"));
    };
    let patch = T::deserialize(Json::Object(fields)).map_err(ApiError::invalid)?;
    Ok((id, patch))
}

fn patch_pad(pad: &Pad, patch: Map<String, Json>) -> Result<Pad, ApiError> {
    let mut json = serde_json::to_value(pad).map_err(ApiError::invalid)?;
    for (name, value) in patch {
        match (json.get_mut(&name), value) {
            // 外觀也只要寫要改的欄位
            (Some(Json::Object(style)), Json::Object(patch)) if name == "style" => {
                style.extend(patch);
            }
            (_, value) => json[name] = value,
        }
    }
    Pad::deserialize(json).map_err(ApiError::invalid)
}
