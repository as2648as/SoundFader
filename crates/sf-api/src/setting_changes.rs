//! 說明設定改了什麼，名稱和設定頁上的相同。

use serde_json::{Map, Value as Json};
use sf_core::Core;
use sf_protocol::{Ability, Field, FieldKind, Label};

use crate::Say;
use crate::execute::State;
use crate::settings::{OPTION_FIELDS, SUMMARY_WIDGET};

pub(crate) fn describe(before: &State, after: &State) -> Vec<Say> {
    let json = |state: &State| serde_json::to_value(&state.settings).unwrap_or_default();
    let mut body = Vec::new();
    list(
        after,
        &mut Vec::new(),
        &json(before),
        &json(after),
        &mut body,
    );
    body
}

/// 逐層比較，只列有改變的欄位；還原成預設值的選項不再有紀錄，也要列出。
fn list<'a>(
    state: &State,
    path: &mut Vec<&'a str>,
    old: &'a Json,
    new: &'a Json,
    body: &mut Vec<Say>,
) {
    if old == new {
        return;
    }
    if !old.is_object() && !new.is_object() {
        body.push(
            Say::key("field.setting")
                .with("name", name(state, path))
                .with("value", value(state, path, new)),
        );
        return;
    }
    let keys = |json: &'a Json| json.as_object().into_iter().flat_map(Map::keys);
    let removed = keys(old).filter(|key| new.get(key.as_str()).is_none());
    for key in keys(new).chain(removed) {
        path.push(key);
        list(state, path, &old[key], &new[key], body);
        path.pop();
    }
}

fn ability(field: &str) -> Option<Ability> {
    match field {
        "layout" | "flyout" => Some(Ability::Layouts),
        "style" | "flyoutStyle" => Some(Ability::Styles),
        "widgets" => Some(Ability::Widgets),
        _ => OPTION_FIELDS
            .iter()
            .find_map(|(name, ability)| (*name == field).then_some(*ability)),
    }
}

fn name(state: &State, path: &[&str]) -> Say {
    let part = |of: Say, name: Say| Say::key("setting.part").with("of", of).with("name", name);
    match path {
        ["layout"] => Say::key("layoutsPage"),
        ["style"] => Say::key("faderStyle"),
        ["flyout"] => part(Say::key("flyout"), Say::key("layoutsPage")),
        ["flyoutStyle"] => part(Say::key("flyout"), Say::key("faderStyle")),
        ["flyoutOptions", rest @ ..] => part(
            Say::key("flyout"),
            name(state, &[&["layoutOptions"], rest].concat()),
        ),
        ["flyoutStyleOptions", rest @ ..] => part(
            Say::key("flyout"),
            name(state, &[&["styleOptions"], rest].concat()),
        ),
        ["soloButton"] => Say::key("showSolo"),
        ["background", "source"] => Say::key("background"),
        ["background", "layers", layer] => {
            part(Say::key("layers"), Say::key(format!("layers.{layer}")))
        }
        ["background", "place", "fit"] => Say::key("imageFit"),
        ["background", "place", axis @ ("x" | "y")] => {
            part(Say::key("imagePosition"), axis.to_uppercase().into())
        }
        ["background", "place", field] => Say::key(*field),
        ["background", source, field] => part(Say::key(*source), Say::key(*field)),
        ["widgets", id] => part(Say::key("statusBarWidgets"), item(state, path[0], id)),
        [field, id, option] if ability(field).is_some() => part(
            item(state, field, id),
            option_name(state, field, id, option),
        ),
        _ => Say::key(path.join(".")),
    }
}

fn value(state: &State, path: &[&str], value: &Json) -> Say {
    let text = match value {
        Json::Null => return Say::key("field.setting.default"),
        Json::Bool(on) => return Say::key(if *on { "on" } else { "off" }),
        Json::String(text) => text,
        // 7.0 寫成 7，和設定頁相同
        other => {
            let number = other.as_f64().map(|number| number.to_string());
            return number.unwrap_or_else(|| other.to_string()).into();
        }
    };
    match path {
        [field @ ("layout" | "flyout" | "style" | "flyoutStyle")] => item(state, field, text),
        ["language"] => match text.as_str() {
            "zh-TW" => "繁體中文".into(),
            "zh-CN" => "简体中文".into(),
            "ja" => "日本語".into(),
            "en" => "English".into(),
            _ => Say::key("followSystem"),
        },
        ["background", "source"] => Say::key(text),
        ["background", "place", "fit"] => Say::key(joined("fit", text)),
        [field @ ("popup" | "aiMark")] => Say::key(joined(field, text)),
        ["updateMode"] => Say::key(format!("updateMode.{text}")),
        [field, id, option] => {
            let declared = ability(field).and_then(|it| state.declared.field(it, id, option));
            let named = declared.and_then(|field| label(field, text));
            named.map_or_else(|| text.as_str().into(), |name| Say::label(owner(id), name))
        }
        _ => text.as_str().into(),
    }
}

/// 選項的值在設定頁上的名稱；自己輸入的文字沒有。
fn label<'a>(field: &'a Field, value: &str) -> Option<&'a Label> {
    match &field.kind {
        FieldKind::Choice { items, .. } => Some(&items.iter().find(|item| item.id == value)?.name),
        FieldKind::Number { auto, .. } => auto.as_ref(),
        _ => None,
    }
}

/// 介面的句子代號：`popup` 與 `needed` 是 `popupNeeded`。
fn joined(field: &str, value: &str) -> String {
    let (first, rest) = value.split_at(value.len().min(1));
    format!("{field}{}{rest}", first.to_uppercase())
}

fn owner(id: &str) -> &str {
    id.split_once('/').map_or(id, |(plugin, _)| plugin)
}

/// 排法、樣式或小工具的名稱。插件停用或還沒載入時沒有名稱，只能寫識別碼。
fn item(state: &State, field: &str, id: &str) -> Say {
    let declared = ability(field).and_then(|ability| state.declared.name(ability, id));
    let named = declared.or_else(|| summary(&state.core, id));
    named.unwrap_or_else(|| id.into())
}

/// 裝置插件的摘要也是小工具。
fn summary(core: &Core, id: &str) -> Option<Say> {
    let (plugin, item) = id.split_once('/')?;
    let summary = core.page(plugin)?.0.summary.as_ref()?;
    (item == SUMMARY_WIDGET).then(|| Say::label(plugin, &summary.name))
}

fn option_name(state: &State, field: &str, id: &str, option: &str) -> Say {
    let declared = ability(field).and_then(|it| state.declared.field(it, id, option));
    declared.map_or_else(|| option.into(), |field| Say::label(owner(id), &field.name))
}
