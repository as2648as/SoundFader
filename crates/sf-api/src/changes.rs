//! 整批操作的執行與說明。說明依實際變更產生，不採用外部連線寫的文字。

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value as Json};
use sf_core::{
    Action, By, Core, FaderLayout, GroupLayout, Id, Key, Mode, Pad, Receipt, SceneValue, Switching,
    Target, display_key,
};
use sf_protocol::{Db, Value};

use crate::api::Time;
use crate::execute::State;
use crate::message::{Jump, JumpKind, MessageItem};
use crate::operation::{Op, Operation};
use crate::view::default_name;
use crate::{ApiError, Say};

const MAX_OPS: usize = 200;

/// 依序執行，回傳要等插件確認的項目；其中一項失敗時回傳是第幾項，呼叫端要丟掉整個 `state`。
pub(crate) fn run(state: &mut State, by: By, ops: &[Op], time: Time) -> Result<Receipt, ApiError> {
    if ops.is_empty() || ops.len() > MAX_OPS {
        return Err(ApiError::invalid(format!("一次要有 1 到 {MAX_OPS} 項操作")));
    }
    let mut aliases = BTreeMap::new();
    for (index, op) in ops.iter().enumerate() {
        state.core.track(index);
        let result = run_one(state, by, op, &mut aliases, time);
        result.map_err(|error| ApiError {
            target: Some(index.to_string()),
            ..error
        })?;
    }
    Ok(state.core.take_receipt())
}

fn run_one(
    state: &mut State,
    by: By,
    op: &Op,
    aliases: &mut BTreeMap<String, String>,
    time: Time,
) -> Result<(), ApiError> {
    if !Operation::batchable(&op.method) {
        // 先確認方法存在，錯誤才說得清楚
        Operation::parse(&op.method, op.params.clone())?;
        return Err(ApiError::invalid(format!("{} 不能放進整批", op.method)));
    }
    let mut params = op.params.clone();
    if let Some(params) = &mut params {
        replace_aliases(params, aliases);
    }
    let (_, operation) = Operation::parse(&op.method, params)?;
    let result = state.edit(by, operation, time)?;
    if result["status"] == "confirm" {
        return Err(ApiError::invalid("有風險的選項要單獨操作"));
    }
    if let Some(alias) = &op.alias {
        let id = result["id"]
            .as_str()
            .ok_or_else(|| ApiError::invalid("只有新增的操作可以使用 as"))?;
        aliases.insert(format!("${alias}"), id.to_owned());
    }
    Ok(())
}

fn replace_aliases(json: &mut Json, aliases: &BTreeMap<String, String>) {
    match json {
        Json::String(text) => {
            if let Some(id) = aliases.get(text) {
                text.clone_from(id);
            }
        }
        Json::Array(items) => {
            for item in items {
                replace_aliases(item, aliases);
            }
        }
        Json::Object(fields) => {
            for value in fields.values_mut() {
                replace_aliases(value, aliases);
            }
        }
        _ => {}
    }
}

/// 比較前後，列出每一項變更。
pub(crate) fn describe(before: &State, after: &State) -> Vec<MessageItem> {
    let (old, new) = (before.core.layout(), after.core.layout());
    let core = &after.core;
    let mut items = Vec::new();

    for (id, pad) in &new.pads {
        let name = Say::key(match old.pads.get(id) {
            None => "change.pad.add",
            Some(old) if old != pad => "change.pad.update",
            Some(_) => continue,
        });
        items.push(MessageItem {
            title: name.with("pad", pad_name(pad)),
            body: pad_changes(core, old.pads.get(id), pad),
            target: Some(Jump::new(JumpKind::Pad, id)),
        });
    }
    for (_, pad) in old
        .pads
        .iter()
        .filter(|(id, _)| !new.pads.contains_key(*id))
    {
        items.push(removed("change.pad.remove", "pad", pad_name(pad)));
    }

    for (id, fader) in &new.faders {
        let previous = old.faders.get(id);
        let body = fader_changes(core, previous, fader);
        let key = match previous {
            None => "change.fader.add",
            Some(_) if !body.is_empty() => "change.fader.update",
            Some(_) => continue,
        };
        items.push(MessageItem {
            title: Say::key(key).with("fader", strip_name(core, id)),
            body,
            target: Some(Jump::new(JumpKind::Fader, id)),
        });
    }
    for id in old.faders.keys().filter(|id| !new.faders.contains_key(*id)) {
        let name = strip_name(&before.core, id);
        items.push(removed("change.fader.remove", "fader", name));
    }

    for (key, source) in &new.sources {
        let Some(previous) = old.sources.get(key) else {
            continue;
        };
        let body = look_changes(&previous.look, &source.look, None, None);
        if !body.is_empty() {
            let mut faders = new.faders.iter();
            let first = faders.find(|(_, fader)| fader.source_key().as_ref() == Some(key));
            items.push(MessageItem {
                title: Say::key("change.source.update").with("source", source_name(core, key)),
                body,
                target: first.map(|(id, _)| Jump::new(JumpKind::Fader, id)),
            });
        }
    }

    for (id, group) in &new.groups {
        let Some(previous) = old.groups.get(id) else {
            continue;
        };
        let body = group_changes(previous, group);
        if !body.is_empty() {
            items.push(MessageItem {
                title: Say::key("change.group.update").with("group", group_name(group)),
                body,
                target: Some(Jump::new(JumpKind::Group, id)),
            });
        }
    }
    // 新增或刪除本來就會改變順序，只有單純換位置才列出來
    let common = |order: &[Id], other: &[Id]| -> Vec<Id> {
        order
            .iter()
            .filter(|id| other.contains(id))
            .cloned()
            .collect()
    };
    let moved = |a: &[Id], b: &[Id]| common(a, b) != common(b, a);
    let reordered = moved(&old.group_order, &new.group_order)
        || new.groups.iter().any(|(id, group)| {
            old.groups
                .get(id)
                .is_some_and(|old| moved(&old.order, &group.order))
        });
    if reordered {
        items.push(MessageItem {
            title: Say::key("change.order"),
            body: Vec::new(),
            target: None,
        });
    }

    if old.layout_shared != new.layout_shared {
        items.push(MessageItem {
            title: Say::key("change.layout"),
            body: Vec::new(),
            target: None,
        });
    }

    for (id, scene) in &new.scenes {
        let previous = old.scenes.get(id);
        let mut body = Vec::new();
        let key = match previous {
            None => "change.scene.add",
            Some(previous) if previous != scene => {
                if previous.name != scene.name {
                    body.push(Say::key("field.name").with("value", scene.name.clone()));
                }
                if (&previous.values, &previous.options) != (&scene.values, &scene.options) {
                    body.push(Say::key("field.values"));
                }
                "change.scene.update"
            }
            Some(_) => continue,
        };
        items.push(MessageItem {
            title: Say::key(key).with("scene", scene.name.clone()),
            body,
            target: Some(Jump::new(JumpKind::Scene, id)),
        });
    }
    for (_, scene) in old
        .scenes
        .iter()
        .filter(|(id, _)| !new.scenes.contains_key(*id))
    {
        items.push(removed(
            "change.scene.remove",
            "scene",
            scene.name.clone().into(),
        ));
    }

    for id in old.faders.keys() {
        let body = level_changes(before.core.shown(id), core.shown(id));
        if !body.is_empty() && new.faders.contains_key(id) {
            items.push(MessageItem {
                title: Say::key("change.fader.level").with("fader", strip_name(core, id)),
                body,
                target: Some(Jump::new(JumpKind::Fader, id)),
            });
        }
    }

    // 多個選項共用的勾選只列一次
    let mut described = BTreeSet::new();
    for (plugin, catalog) in core.catalogs() {
        for option in &catalog.options {
            let key = Key::new(plugin, &option.id);
            let set = display_key(plugin, option);
            let mut body = Vec::new();
            let value = core.option_value(&key);
            if value != before.core.option_value(&key)
                && let Some(Value::Choice(item)) = value
            {
                body.push(Say::key("field.option").with("item", item_name(core, &key, &item)));
            }
            for item in &option.items {
                let hidden = !core.is_item_listed(&key, &item.id);
                if hidden == before.core.is_item_listed(&key, &item.id)
                    && set
                        .as_ref()
                        .is_none_or(|set| described.insert((set.clone(), &item.id)))
                {
                    let name = if hidden {
                        "field.item.hidden"
                    } else {
                        "field.item.shown"
                    };
                    let item = Say::label(plugin, &item.name);
                    body.push(Say::key(name).with("item", item));
                }
            }
            if !body.is_empty() {
                items.push(MessageItem {
                    title: Say::key("change.option").with("option", option_name(core, &key)),
                    body,
                    target: None,
                });
            }
        }
    }

    let settings = setting_changes(before, after);
    if !settings.is_empty() {
        items.push(MessageItem {
            title: Say::key("change.settings"),
            body: settings,
            target: Some(Jump::new(JumpKind::Settings, "settings")),
        });
    }
    items
}

fn removed(key: &str, arg: &str, name: Say) -> MessageItem {
    MessageItem {
        title: Say::key(key).with(arg, name),
        body: Vec::new(),
        target: None,
    }
}

pub(crate) fn pad_name(pad: &Pad) -> Say {
    if pad.text.trim().is_empty() {
        Say::key("name.untitled")
    } else {
        pad.text.clone().into()
    }
}

pub(crate) fn group_name(group: &GroupLayout) -> Say {
    group
        .name
        .clone()
        .map_or_else(|| Say::label(&group.plugin, &group.last.name), Say::from)
}

/// 「推桿 → 群組」；總推桿是「群組的總輸出」。
pub(crate) fn strip_name(core: &Core, id: &str) -> Say {
    let layout = core.layout();
    let Some(fader) = layout.faders.get(id) else {
        return Say::key("target.missing");
    };
    let group = layout.groups.get(&fader.group).map(group_name);
    let group = group.unwrap_or_else(|| Say::key("name.untitled"));
    let Some(source) = fader.source_key() else {
        return Say::key("name.master").with("group", group);
    };
    let source = layout.sources.get(&source);
    let own = fader.look.name.as_ref();
    let name = own.or_else(|| source?.look.name.as_ref()).cloned();
    let name = name.map(Say::from).or_else(|| default_name(layout, fader));
    Say::key("name.fader")
        .with("fader", name.unwrap_or_else(|| Say::key("name.untitled")))
        .with("group", group)
}

pub(crate) fn option_name(core: &Core, key: &Key) -> Say {
    let option = core
        .catalog(&key.plugin)
        .and_then(|catalog| catalog.options.iter().find(|option| option.id == key.id));
    if let Some(option) = option {
        return Say::label(&key.plugin, &option.name);
    }
    let switch = core
        .catalog(&key.plugin)
        .and_then(|catalog| catalog.switches.iter().find(|switch| switch.id == key.id));
    switch.map_or_else(
        || Say::key("target.missing"),
        |switch| Say::label(&key.plugin, &switch.name),
    )
}

pub(crate) fn item_name(core: &Core, key: &Key, item: &str) -> Say {
    core.catalog(&key.plugin)
        .and_then(|catalog| catalog.options.iter().find(|option| option.id == key.id))
        .and_then(|option| option.items.iter().find(|entry| entry.id == item))
        .map_or_else(
            || Say::key("target.missing"),
            |entry| Say::label(&key.plugin, &entry.name),
        )
}

pub(crate) fn command_name(core: &Core, key: &Key) -> Say {
    core.catalog(&key.plugin)
        .and_then(|catalog| catalog.commands.iter().find(|command| command.id == key.id))
        .map_or_else(
            || Say::key("target.missing"),
            |command| Say::label(&key.plugin, &command.name),
        )
}

fn source_name(core: &Core, key: &Key) -> Say {
    let Some(source) = core.layout().sources.get(key) else {
        return Say::key("target.missing");
    };
    let own = source.look.name.clone().map(Say::from);
    own.unwrap_or_else(|| Say::label(&key.plugin, &source.last.name))
}

/// 負無限大不是 JSON 數字，改用另一句。
fn say_level(key: &str, db: Db) -> Say {
    if db == Db::SILENCE {
        Say::key(format!("{key}.off"))
    } else {
        Say::key(key).with_number("db", db.0)
    }
}

fn level_changes(before: SceneValue, after: SceneValue) -> Vec<Say> {
    let mut body = Vec::new();
    if let Some(db) = after.db.filter(|_| before.db != after.db) {
        body.push(say_level("field.volume", db));
    }
    if let Some(on) = after.mute.filter(|_| before.mute != after.mute) {
        body.push(Say::key(if on { "field.muted" } else { "field.unmuted" }));
    }
    body
}

fn pad_changes(core: &Core, old: Option<&Pad>, pad: &Pad) -> Vec<Say> {
    let mut body = Vec::new();
    if let Some(old) = old {
        if old.text != pad.text {
            body.push(Say::key("field.text").with("value", pad_name(pad)));
        }
        if old.style != pad.style {
            body.push(Say::key("field.style"));
        }
        if (old.x, old.y, old.w, old.h) != (pad.x, pad.y, pad.w, pad.h) {
            body.push(Say::key("field.position"));
        }
        if (old.mode, old.confirm, old.pick) != (pad.mode, pad.confirm, pad.pick) {
            body.push(Say::key("field.mode"));
        }
        if (&old.actions, &old.options) == (&pad.actions, &pad.options) {
            return body;
        }
    }
    if pad.mode == Mode::Multi {
        for option in &pad.options {
            body.push(Say::key("action.choice").with("name", option.name.clone()));
            body.extend(
                option
                    .actions
                    .iter()
                    .flat_map(|action| say_action(core, action)),
            );
        }
    } else {
        body.extend(
            pad.actions
                .iter()
                .flat_map(|action| say_action(core, action)),
        );
    }
    body
}

/// 多個對象各自一句，才看得出會動到哪些推桿。
fn say_action(core: &Core, action: &Action) -> Vec<Say> {
    let targets = |target: &Target| -> Vec<Say> {
        match target {
            Target::Faders(ids) => ids.iter().map(|id| strip_name(core, id)).collect(),
            kind if *kind == Target::masters() => vec![Say::key("target.masters")],
            Target::Kind(id) => {
                vec![Say::key("target.source").with("source", source_name(core, id))]
            }
        }
    };
    let suffix = |value: Switching| match value {
        Switching::On => "on",
        Switching::Off => "off",
        Switching::Toggle => "toggle",
    };
    match action {
        Action::Mute { target, value } => targets(target)
            .into_iter()
            .map(|target| {
                Say::key(format!("action.mute.{}", suffix(*value))).with("target", target)
            })
            .collect(),
        Action::Volume { target, db } => targets(target)
            .into_iter()
            .map(|target| say_level("action.volume", *db).with("target", target))
            .collect(),
        Action::Adjust { target, by } => targets(target)
            .into_iter()
            .map(|target| {
                Say::key("action.adjust")
                    .with("target", target)
                    .with_number("by", *by)
            })
            .collect(),
        Action::Scene { scene } => {
            let name = core.layout().scenes.get(scene).map_or_else(
                || Say::key("target.missing"),
                |scene| scene.name.clone().into(),
            );
            vec![Say::key("action.scene").with("scene", name)]
        }
        Action::Option { option, item } => vec![
            Say::key("action.option")
                .with("option", option_name(core, option))
                .with("item", item_name(core, option, item)),
        ],
        Action::Switch { switch, value } => vec![
            Say::key(format!("action.switch.{}", suffix(*value)))
                .with("switch", option_name(core, switch)),
        ],
        Action::Command { command } => {
            vec![Say::key("action.command").with("command", command_name(core, command))]
        }
    }
}

fn fader_changes(core: &Core, old: Option<&FaderLayout>, fader: &FaderLayout) -> Vec<Say> {
    let Some(old) = old else {
        let source = fader.source_key().map(|key| source_name(core, &key));
        let new = source.map(|source| Say::key("field.newRoute").with("source", source));
        return new.into_iter().collect();
    };
    let mut body = look_changes(&old.look, &fader.look, old.slot, fader.slot);
    body.extend(shown_change(old.shown, fader.shown));
    if !old.is_same(fader) {
        body.push(Say::key("field.source"));
    }
    body
}

fn shown_change(old: Option<bool>, new: Option<bool>) -> Option<Say> {
    (old != new).then(|| {
        Say::key(if new == Some(false) {
            "field.hidden"
        } else {
            "field.shown"
        })
    })
}

fn group_changes(old: &GroupLayout, group: &GroupLayout) -> Vec<Say> {
    let mut body = Vec::new();
    if old.name != group.name {
        body.push(Say::key("field.name").with("value", group_name(group)));
    }
    body.extend(shown_change(old.shown, group.shown));
    if old.folded != group.folded {
        body.push(Say::key(if group.folded {
            "field.folded"
        } else {
            "field.unfolded"
        }));
    }
    if old.layout_data != group.layout_data {
        body.push(Say::key("field.position"));
    }
    body
}

fn look_changes(
    old: &sf_core::Look,
    new: &sf_core::Look,
    old_slot: Option<usize>,
    new_slot: Option<usize>,
) -> Vec<Say> {
    let mut body = Vec::new();
    if old.name != new.name {
        let name = new
            .name
            .clone()
            .map_or_else(|| Say::key("name.untitled"), Say::from);
        body.push(Say::key("field.name").with("value", name));
    }
    if old.color != new.color {
        body.push(Say::key("field.color"));
    }
    if old.icon != new.icon {
        body.push(Say::key("field.icon"));
    }
    if old.title != new.title {
        body.push(Say::key("field.title"));
    }
    if old.style != new.style {
        body.push(Say::key("field.faderStyle"));
    }
    if old_slot.is_some() != new_slot.is_some() {
        body.push(Say::key(if new_slot.is_some() {
            "field.locked"
        } else {
            "field.unlocked"
        }));
    }
    body
}

fn setting_changes(before: &State, after: &State) -> Vec<Say> {
    let json = |state: &State| serde_json::to_value(&state.settings).unwrap_or_default();
    let mut body = Vec::new();
    list_settings("", &json(before), &json(after), &mut body);
    body
}

/// 巢狀的設定逐項列出，例如 `image.dim`；第一次選的也一樣。
fn list_settings(prefix: &str, old: &Json, new: &Json, body: &mut Vec<Say>) {
    // 還原成預設值的選項不再有紀錄
    for name in old.as_object().into_iter().flat_map(Map::keys) {
        if new.get(name).is_none() {
            let say = Say::key("field.setting").with("name", format!("{prefix}{name}"));
            body.push(say.with("value", Say::key("field.setting.default")));
        }
    }
    for (name, value) in new.as_object().into_iter().flatten() {
        let before = &old[name];
        let name = format!("{prefix}{name}");
        if value.is_object() {
            list_settings(&format!("{name}."), before, value, body);
        } else if before != value {
            let value = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            let say = Say::key("field.setting").with("name", name);
            body.push(say.with("value", value));
        }
    }
}
