//! 復原：只還原當時改過、而且之後沒有再被改過的部分。

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};
use sf_core::{Core, Id, Key, Layout, SceneValue};
use sf_protocol::Value;

use crate::ApiError;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UndoRecord {
    pub id: String,
    /// 誰做的改動；外部連線只能復原自己的
    pub client: String,
    /// 對應的訊息；有結果後就不必再存檔
    pub message: Option<String>,
    pub layout: Difference,
    pub settings: Difference,
    pub levels: Vec<LevelChange>,
    pub options: Vec<OptionChange>,
}

/// 前後不同的部分，相同的不記。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Difference {
    pub before: Json,
    pub after: Json,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelChange {
    pub strip: Id,
    pub before: SceneValue,
    pub after: SceneValue,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OptionChange {
    pub option: Key,
    pub before: Value,
    pub after: Value,
}

impl Difference {
    pub fn new<T: Serialize>(before: &T, after: &T) -> Result<Self, ApiError> {
        let mut before = serde_json::to_value(before).map_err(ApiError::invalid)?;
        let mut after = serde_json::to_value(after).map_err(ApiError::invalid)?;
        trim(&mut before, &mut after);
        Ok(Self { before, after })
    }

    pub fn revert<T: Serialize + for<'de> Deserialize<'de>>(
        &self,
        current: &T,
        entities: bool,
    ) -> Result<T, ApiError> {
        let current = serde_json::to_value(current).map_err(ApiError::invalid)?;
        let depth = if entities { 0 } else { FIELDS };
        let reverted = revert(Some(&self.before), Some(&self.after), Some(current), depth);
        serde_json::from_value(reverted.unwrap_or_default()).map_err(ApiError::invalid)
    }
}

/// 去掉兩邊相同的欄位。
fn trim(before: &mut Json, after: &mut Json) {
    let (Json::Object(before), Json::Object(after)) = (before, after) else {
        return;
    };
    let names: Vec<String> = before.keys().cloned().collect();
    for name in names {
        let (Some(old), Some(new)) = (before.get_mut(&name), after.get_mut(&name)) else {
            continue;
        };
        if old == new {
            before.remove(&name);
            after.remove(&name);
        } else if !OPAQUE.contains(&name.as_str()) {
            trim(old, new);
        }
    }
}

/// 版面的第 0 層是推桿、按鈕等分類，第 1 層是識別碼，第 2 層是一支推桿或一顆按鈕，再往下是欄位。
const FIELDS: u8 = 2;

fn revert(
    before: Option<&Json>,
    after: Option<&Json>,
    current: Option<Json>,
    depth: u8,
) -> Option<Json> {
    if before == after {
        return current;
    }
    match (before, after, current) {
        // 當時新增的欄位，例如排法的一個選項：只拿掉之後沒有再改的
        (None, Some(after), Some(current)) if depth > FIELDS => match (after, current) {
            (Json::Object(after), Json::Object(mut current)) => {
                for (name, added) in after {
                    let now = current.remove(name);
                    if let Some(left) = revert(None, Some(added), now, depth + 1) {
                        current.insert(name.clone(), left);
                    }
                }
                (!current.is_empty()).then_some(Json::Object(current))
            }
            (after, current) => (current != *after).then_some(current),
        },
        // 當時新增的推桿或按鈕：整個拿掉，之後又改過也一樣
        (None, _, _) => None,
        // 當時刪除的：放回去
        (Some(before), None, None) => Some(before.clone()),
        (Some(_), None, Some(current)) => Some(current),
        // 之後被刪除，不再放回去
        (Some(_), Some(_), None) => None,
        (
            Some(Json::Object(before)),
            Some(Json::Object(after)),
            Some(Json::Object(mut current)),
        ) => {
            let names: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
            let mut result = Map::new();
            for name in names {
                // 音量用實際操作復原；清單與路由的描述隨時由插件更新
                if depth == FIELDS && IGNORED.contains(&name.as_str()) {
                    continue;
                }
                if OPAQUE.contains(&name.as_str()) {
                    let value =
                        revert_opaque(before.get(name), after.get(name), current.remove(name));
                    result.insert(name.clone(), value);
                    continue;
                }
                let value = revert(
                    before.get(name),
                    after.get(name),
                    current.remove(name),
                    depth + 1,
                );
                if let Some(value) = value {
                    result.insert(name.clone(), value);
                }
            }
            for (name, value) in current {
                result.insert(name, value);
            }
            Some(Json::Object(result))
        }
        (Some(before), Some(after), Some(current)) => {
            if current == *after || same_routes(&current, after) {
                Some(before.clone())
            } else {
                Some(reorder(before, after, current))
            }
        }
    }
}

/// 總覽的排法存的內容：各群組的，以及共用的。格式只有排法自己知道，不能只還原其中一部分。
const OPAQUE: [&str; 2] = ["layoutData", "layoutShared"];

/// 每種排法的內容整份還原；之後又改過的維持目前的。
fn revert_opaque(before: Option<&Json>, after: Option<&Json>, current: Option<Json>) -> Json {
    let empty = Json::Null;
    let (before, after) = (before.unwrap_or(&empty), after.unwrap_or(&empty));
    let mut result = match current {
        Some(Json::Object(current)) => current,
        _ => Map::new(),
    };
    let layouts = [before, after].into_iter().filter_map(Json::as_object);
    for layout in layouts.flat_map(Map::keys) {
        if before[layout] == after[layout] || result.get(layout).unwrap_or(&empty) != &after[layout]
        {
            continue;
        }
        if before[layout].is_null() {
            result.remove(layout);
        } else {
            result.insert(layout.clone(), before[layout].clone());
        }
    }
    Json::Object(result)
}

const IGNORED: [&str; 4] = ["level", "last", "guarded", "tint"];

/// 路由重新取得後描述會改變，只比來源與聲道。
fn same_routes(a: &Json, b: &Json) -> bool {
    let (Some(a), Some(b)) = (a.as_array(), b.as_array()) else {
        return false;
    };
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            a.get("source").is_some()
                && a.get("source") == b.get("source")
                && a.get("channels") == b.get("channels")
        })
}

/// 順序清單：放回當時刪除的，拿掉當時新增的，其餘保持目前的順序。
fn reorder(before: &Json, after: &Json, current: Json) -> Json {
    let ids = |json: &Json| -> Option<Vec<Json>> {
        let list = json.as_array()?;
        list.iter().all(Json::is_string).then(|| list.clone())
    };
    let (Some(before), Some(after), Some(mut list)) = (ids(before), ids(after), ids(&current))
    else {
        return current;
    };
    list.retain(|id| before.contains(id) || !after.contains(id));
    for (index, id) in before.iter().enumerate() {
        if !after.contains(id) && !list.contains(id) {
            list.insert(index.min(list.len()), id.clone());
        }
    }
    Json::Array(list)
}

/// 編輯版面時會改變的設定；其他設定不跟著版面復原。
const EDITED_SETTINGS: [&str; 2] = ["layout", "layoutOptions"];

impl UndoRecord {
    /// 編輯版面的一步：只有版面和它的設定，不含音量、靜音與選項。
    pub fn edit(
        id: String,
        client: String,
        before: (&Layout, &crate::Settings),
        after: (&Layout, &crate::Settings),
    ) -> Result<Self, ApiError> {
        let mut settings = Difference::new(before.1, after.1)?;
        for side in [&mut settings.before, &mut settings.after] {
            if let Json::Object(fields) = side {
                fields.retain(|name, _| EDITED_SETTINGS.contains(&name.as_str()));
            }
        }
        Ok(Self {
            id,
            client,
            message: None,
            layout: Difference::new(before.0, after.0)?,
            settings,
            levels: Vec::new(),
            options: Vec::new(),
        })
    }

    /// 復原後的版面與設定；沒有可以還原的內容時是 `None`。
    pub fn revert(
        &self,
        layout: &Layout,
        settings: &crate::Settings,
    ) -> Result<Option<(Layout, crate::Settings)>, ApiError> {
        let mut reverted = (
            self.layout.revert(layout, true)?,
            self.settings.revert(settings, false)?,
        );
        // 用過的識別碼不再使用，否則按鈕會對應到之後新增的推桿
        reverted.0.next_id = layout.next_id;
        Ok((reverted.0 != *layout || reverted.1 != *settings).then_some(reverted))
    }

    /// 比較前後，記下復原需要的資料。
    pub fn compare(
        id: String,
        client: String,
        before: (&Core, &crate::Settings),
        after: (&Core, &crate::Settings),
    ) -> Result<Self, ApiError> {
        let layout = Difference::new(before.0.layout(), after.0.layout())?;
        let settings = Difference::new(before.1, after.1)?;
        let strips = |layout: &Layout| -> Vec<Id> {
            layout
                .faders
                .keys()
                .chain(layout.groups.keys())
                .cloned()
                .collect()
        };
        let levels: Vec<LevelChange> = strips(before.0.layout())
            .into_iter()
            .filter_map(|strip| {
                let change = LevelChange {
                    before: before.0.shown(&strip),
                    after: after.0.shown(&strip),
                    strip,
                };
                let exists = after.0.layout().faders.contains_key(&change.strip)
                    || after.0.layout().groups.contains_key(&change.strip);
                (exists && change.before != change.after).then_some(change)
            })
            .collect();
        let mut options = Vec::new();
        for (plugin, catalog) in before.0.catalogs() {
            for option in &catalog.options {
                let key = Key::new(plugin, &option.id);
                let old = before.0.option_value(&key);
                let new = after.0.option_value(&key);
                if let (Some(before), Some(after)) = (old, new)
                    && before != after
                {
                    options.push(OptionChange {
                        option: key,
                        before,
                        after,
                    });
                }
            }
        }
        Ok(Self {
            id,
            client,
            message: None,
            layout,
            settings,
            levels,
            options,
        })
    }
}
