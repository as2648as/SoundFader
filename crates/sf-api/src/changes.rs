//! 整批操作的執行與說明。說明依實際變更產生，不採用外部連線寫的文字。

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value as Json;
use sf_core::{
    Amount, By, Core, FEATURES, FaderLayout, Function, GroupLayout, Id, Item, Key, Layout, Pad,
    Receipt, Screen, ShownLevel, Target, Until, display_key,
};
use sf_protocol::{Db, Value};

use crate::api::Time;
use crate::execute::State;
use crate::message::{Jump, JumpKind, MessageItem};
use crate::operation::{Op, Operation};
use crate::view::default_name;
use crate::{ApiError, Say, setting_changes};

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
        return Err(ApiError::invalid("要再按一次確認的內容要單獨操作"));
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
        let shortcut = shortcut_changes(old, new, id);
        let title = match old.pads.get(id) {
            None => Say::key("change.pad.add").with("pad", pad_name(pad)),
            // 修改的一律用原本的名稱，才看得出改的是哪一個
            Some(old) if old != pad || !shortcut.is_empty() => {
                Say::key("change.pad.update").with("pad", pad_name(old))
            }
            Some(_) => continue,
        };
        let mut body = pad_changes(core, old.pads.get(id), pad);
        body.extend(shortcut);
        items.push(MessageItem {
            title,
            body,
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
    for feature in FEATURES {
        let changes = shortcut_changes(old, new, feature.id);
        if !changes.is_empty() {
            items.push(MessageItem {
                title: Say::key("change.shortcut").with("feature", feature_name(feature.id)),
                body: changes,
                target: None,
            });
        }
    }

    for (id, fader) in &new.faders {
        let previous = old.faders.get(id);
        let body = fader_changes(core, previous, fader);
        let (key, named) = match previous {
            None => ("change.fader.add", core),
            Some(_) if !body.is_empty() => ("change.fader.update", &before.core),
            Some(_) => continue,
        };
        items.push(MessageItem {
            title: Say::key(key).with("fader", strip_name(named, id)),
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
        let name = || source_name(core, key);
        let body = look_changes(&previous.look, &source.look, name);
        if !body.is_empty() {
            let mut faders = new.faders.iter();
            let first = faders.find(|(_, fader)| fader.source_key().as_ref() == Some(key));
            let title = Say::key("change.source.update");
            items.push(MessageItem {
                // 來源不一定有推桿可以跳過去，所以另外寫出識別碼
                title: title
                    .with("source", source_name(&before.core, key))
                    .with("id", key.to_string()),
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
                title: Say::key("change.group.update").with("group", group_name(previous)),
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

    for (screen, title) in [
        (Screen::Main, "change.layout"),
        (Screen::Flyout, "change.flyoutLayout"),
    ] {
        if old.saved[screen] != new.saved[screen] {
            items.push(MessageItem {
                title: Say::key(title),
                body: Vec::new(),
                target: None,
            });
        }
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
                    && described.insert((set.clone(), &item.id))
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

    let settings = setting_changes::describe(before, after);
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

/// 功能的名稱；切換到第幾個排法只有數字不同，所以共用一句。
pub(crate) fn feature_name(id: &str) -> Say {
    match id.strip_prefix("layout").map(str::parse) {
        Some(Ok(number)) => Say::key("shortcut.layout").with_number("number", number),
        _ => Say::key(format!("shortcut.{id}")),
    }
}

/// 改了按鍵，或改了要不要在其他程式中也有效；沒有改變時是空的。
fn shortcut_changes(old: &Layout, new: &Layout, id: &str) -> Vec<Say> {
    let global = new.is_global(id);
    let scope = (old.is_global(id) != global).then(|| {
        Say::key(if global {
            "field.shortcut.global"
        } else {
            "field.shortcut.local"
        })
    });
    keys_change(old, new, id).into_iter().chain(scope).collect()
}

fn keys_change(old: &Layout, new: &Layout, id: &str) -> Option<Say> {
    let keys = new.keys_of(id);
    (old.keys_of(id) != keys).then(|| match keys {
        // 按鍵的名稱依鍵盤配置而不同，由畫面決定
        Some(keys) => {
            Say::key("field.shortcut").with("keys", Say::key("keys").with("keys", keys.to_string()))
        }
        None => Say::key("field.shortcut.none"),
    })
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
    if fader.is_master() {
        return Say::key("name.master").with("group", group);
    }
    Say::key("name.fader")
        .with("fader", fader_name(core, fader))
        .with("group", group)
}

/// 推桿上看得到的名稱：自己的、來源的，都沒有時是軟體給的。
fn fader_name(core: &Core, fader: &FaderLayout) -> Say {
    let layout = core.layout();
    let source = fader.source_key().and_then(|key| layout.sources.get(&key));
    let own = fader.look.name.as_ref();
    let own = own.or_else(|| source?.look.name.as_ref());
    let name = own.cloned().map(Say::from);
    let name = name.or_else(|| default_name(layout, fader));
    // 只有總推桿沒有來源
    name.unwrap_or_else(|| Say::key("master"))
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

fn level_changes(before: ShownLevel, after: ShownLevel) -> Vec<Say> {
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
        if old.function == pad.function {
            return body;
        }
        body.push(Say::key("field.function"));
    }
    say_function(core, &pad.function, &mut Vec::new(), &mut body);
    body
}

/// 逐層列出步驟與選項；裡面的前面加上是第幾個，例如「2.1」。
fn say_function(core: &Core, function: &Function, at: &mut Vec<String>, body: &mut Vec<Say>) {
    let mut lines = Vec::new();
    match function {
        Function::Set { until, items, .. } => {
            lines.extend(items.iter().flat_map(|item| say_item(core, item)));
            lines.push(Say::key(match until {
                _ if items.is_empty() => "function.empty",
                Until::Stay => "function.until.stay",
                Until::Press => "function.until.press",
                Until::Release => "function.until.release",
            }));
        }
        Function::Sequence { .. } => lines.push(Say::key("function.sequence")),
        Function::Choose { next, .. } => lines.push(Say::key(if *next {
            "function.choose.next"
        } else {
            "function.choose.menu"
        })),
        Function::Wait { seconds, .. } => {
            let (unit, count) = match seconds {
                hours if hours % 3_600 == 0 => ("hours", hours / 3_600),
                minutes if minutes % 60 == 0 => ("minutes", minutes / 60),
                seconds => ("seconds", *seconds),
            };
            let key = format!("function.wait.{unit}");
            lines.push(Say::key(key).with_number("n", count.into()));
        }
        Function::Command { command, .. } => {
            lines.push(Say::key("action.command").with("command", command_name(core, command)));
        }
    }
    let needs = core.own_needs(function);
    if function.confirm() || needs.confirm {
        lines.push(Say::key("function.confirm"));
    }
    if needs.person {
        lines.push(Say::key("function.person"));
    }
    body.extend(lines.into_iter().map(|line| say_at(at, line)));
    let names = match function {
        Function::Choose { choices, .. } => choices.iter().map(|it| it.name.as_str()).collect(),
        _ => Vec::new(),
    };
    for (index, child) in function.children().into_iter().enumerate() {
        at.push((index + 1).to_string());
        if let Some(name) = names.get(index) {
            body.push(say_at(at, Say::key("function.choice").with("name", *name)));
        }
        say_function(core, child, at, body);
        at.pop();
    }
}

fn say_at(at: &[String], line: Say) -> Say {
    if at.is_empty() {
        return line;
    }
    Say::key("function.at")
        .with("at", at.join("."))
        .with("what", line)
}

/// 多個對象各自一句，才看得出會動到哪些推桿。
fn say_item(core: &Core, item: &Item) -> Vec<Say> {
    let on_off = |key: &str, on: bool| Say::key(format!("{key}.{}", if on { "on" } else { "off" }));
    match item {
        Item::Faders {
            target,
            level,
            mute,
        } => {
            let targets: Vec<Say> = match target {
                Target::Faders(ids) => ids.iter().map(|id| strip_name(core, id)).collect(),
                kind if *kind == Target::masters() => vec![Say::key("target.masters")],
                Target::Kind(id) => {
                    vec![Say::key("target.source").with("source", source_name(core, id))]
                }
            };
            let say = |target: Say| {
                let level = level.map(|level| match level {
                    Amount::To(db) => say_level("action.volume", db),
                    Amount::By(by) => Say::key("action.adjust").with_number("by", by),
                });
                let mute = mute.map(|on| on_off("action.mute", on));
                let lines = level.into_iter().chain(mute);
                lines
                    .map(|line| line.with("target", target.clone()))
                    .collect::<Vec<_>>()
            };
            targets.into_iter().flat_map(say).collect()
        }
        Item::Option { option, item } => vec![
            Say::key("action.option")
                .with("option", option_name(core, option))
                .with("item", item_name(core, option, item)),
        ],
        Item::Switch { switch, on } => {
            vec![on_off("action.switch", *on).with("switch", option_name(core, switch))]
        }
    }
}

fn fader_changes(core: &Core, old: Option<&FaderLayout>, fader: &FaderLayout) -> Vec<Say> {
    let Some(old) = old else {
        let source = fader.source_key().map(|key| source_name(core, &key));
        let new = source.map(|source| Say::key("field.newRoute").with("source", source));
        return new.into_iter().collect();
    };
    let mut body = look_changes(&old.look, &fader.look, || fader_name(core, fader));
    if old.slot.is_some() != fader.slot.is_some() {
        body.push(Say::key(if fader.slot.is_some() {
            "field.locked"
        } else {
            "field.unlocked"
        }));
    }
    if old.limit() != fader.limit() {
        body.push(Say::key("field.maxDb").with_number("db", fader.limit().0));
    }
    for screen in SCREENS {
        let change = shown_change(old.seen[screen].shown, fader.seen[screen].shown);
        body.extend(change.map(|change| on(screen, change)));
    }
    if !old.is_same(fader) {
        body.push(Say::key("field.source"));
    }
    body
}

const SCREENS: [Screen; 2] = [Screen::Main, Screen::Flyout];

/// 改的是小面板時要寫出來；沒有寫的是主畫面。
fn on(screen: Screen, change: Say) -> Say {
    match screen {
        Screen::Main => change,
        Screen::Flyout => Say::key("field.setting")
            .with("name", Say::key("flyout"))
            .with("value", change),
    }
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
    for screen in SCREENS {
        let (old, seen) = (&old.seen[screen], &group.seen[screen]);
        let fold = (old.folded != seen.folded).then(|| {
            Say::key(if seen.folded {
                "field.folded"
            } else {
                "field.unfolded"
            })
        });
        let changes = shown_change(old.shown, seen.shown).into_iter().chain(fold);
        body.extend(changes.map(|change| on(screen, change)));
    }
    if old.layout_data != group.layout_data {
        body.push(Say::key("field.position"));
    }
    body
}

/// `name` 是改完之後看得到的名稱；取消自訂名稱時，是軟體給的名稱。
fn look_changes(old: &sf_core::Look, new: &sf_core::Look, name: impl Fn() -> Say) -> Vec<Say> {
    let mut body = Vec::new();
    if old.name != new.name {
        body.push(Say::key("field.name").with("value", name()));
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
    body
}
