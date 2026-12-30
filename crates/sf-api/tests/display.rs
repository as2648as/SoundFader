//! 多個選項共用的顯示設定，以及插件標示的項目。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_core::PluginEvent;
use sf_protocol::{Choice, ChoiceState, DisplaySet, ItemState, State, Text, Usability};
use support::*;

/// 兩個裝置各有一個選項，共用一份顯示設定；`room` 預設不列出，`hall` 可能需要授權。
fn shared() -> Rig {
    let mut rig = Rig::new();
    share(&mut rig);
    rig.start(APPS);
    rig
}

fn share(rig: &mut Rig) {
    let software = rig.software.get_mut(APPS).unwrap();
    let mut effect = software.catalog.options.remove(0);
    effect.items[0].off = true;
    effect.items[2].hidden = true;
    effect.display_set = Some(DisplaySet {
        id: "formats".into(),
        label: "Choose".into(),
    });
    let other = Choice {
        id: "other".into(),
        ..effect.clone()
    };
    software.catalog.options = vec![effect, other];
    software.catalog.commands = vec![sf_protocol::Command {
        id: "open".into(),
        name: "Open".into(),
        ..sf_protocol::Command::default()
    }];
    let off = software.values["effect"].clone();
    software.values.insert("other".into(), off);
}

fn id(option: &str) -> String {
    format!("{APPS}/{option}")
}

fn item(rig: &mut Rig, option: &str, item: &str) -> Json {
    let state = rig.state();
    let items = state["options"][id(option)]["items"].as_array().unwrap();
    items
        .iter()
        .find(|entry| entry["id"] == item)
        .unwrap()
        .clone()
}

/// 每個選項是不是列在選單。
fn shown(rig: &mut Rig, name: &str) -> [bool; 2] {
    ["effect", "other"].map(|option| item(rig, option, name)["hidden"] == false)
}

fn hide(rig: &mut Rig, option: &str, item: &str, hidden: bool) {
    let params = json!({ "id": id(option), "item": item, "hidden": hidden });
    rig.run("option.item.update", params);
}

fn choose(rig: &mut Rig, option: &str, item: &str) {
    rig.run("function.run", set_option(&id(option), item));
}

/// 插件說 `hall` 需要授權，或已經可以用。
fn mark(rig: &mut Rig, within: &str, on: bool) {
    let needs_license = ItemState {
        state: Usability::NeedsAction,
        label: Some(Text::new("license").into()),
        note: Some(Text::new("license.body").into()),
        command: Some("open".into()),
    };
    let state = State {
        choices: vec![ChoiceState {
            within: within.into(),
            item: "hall".into(),
            state: if on {
                needs_license
            } else {
                ItemState::default()
            },
        }],
        ..State::default()
    };
    rig.event(APPS, PluginEvent::State(state));
}

#[test]
fn 勾選要顯示的項目_共用的選項一起改變_重新開啟後保留() {
    let mut rig = shared();
    assert_eq!(shown(&mut rig, "hall"), [true, true]);
    assert_eq!(shown(&mut rig, "room"), [false, false]);
    hide(&mut rig, "effect", "hall", true);
    hide(&mut rig, "other", "room", false);
    let mut rig = rig.reopen();
    rig.start(APPS);
    assert_eq!(shown(&mut rig, "hall"), [false, false]);
    assert_eq!(shown(&mut rig, "room"), [true, true]);
    hide(&mut rig, "other", "hall", false);
    assert_eq!(shown(&mut rig, "hall"), [true, true]);
}

#[test]
fn 使用中的項目_沒有勾選仍顯示_其他選項不受影響() {
    let mut rig = shared();
    choose(&mut rig, "effect", "room");
    assert_eq!(shown(&mut rig, "room"), [true, false]);
    assert_eq!(item(&mut rig, "effect", "room")["listed"], false);
    choose(&mut rig, "effect", "hall");
    hide(&mut rig, "effect", "hall", true);
    assert_eq!(shown(&mut rig, "hall"), [true, false]);
}

#[test]
fn 插件標示需要授權_套用到共用的選項並保留_取消後消失() {
    let mut rig = shared();
    assert_eq!(item(&mut rig, "effect", "hall")["mark"], Json::Null);
    mark(&mut rig, "formats", true);
    let expected = json!({
        "label": { "key": "license", "plugin": APPS },
        "note": { "key": "license.body", "plugin": APPS },
        "command": { "id": id("open"), "name": "Open" },
    });
    let mut rig = rig.reopen();
    // 授權過期後，別的裝置可能仍設定成它；只讀到這個值不代表已經有授權
    let hall = support::core::choice("hall");
    let software = rig.software.get_mut(APPS).unwrap();
    software.values.insert("effect".into(), hall);
    rig.start(APPS);
    for option in ["effect", "other"] {
        let hall = item(&mut rig, option, "hall");
        assert_eq!(
            (&hall["state"], &hall["mark"]),
            (&json!("needsAction"), &expected)
        );
    }
    assert_eq!(shown(&mut rig, "hall"), [true, true]);
    // 標示後仍會送給插件再試一次
    choose(&mut rig, "other", "hall");
    let sent = &rig.software[APPS].sent.last().unwrap();
    assert_eq!(sent.id, "other");
    mark(&mut rig, "formats", false);
    for option in ["effect", "other"] {
        let hall = item(&mut rig, option, "hall");
        assert_eq!(
            (&hall["state"], &hall["mark"]),
            (&json!("usable"), &Json::Null)
        );
    }
}

#[test]
fn 裝置不支援的項目_只在那個選項隱藏_重新顯示後恢復() {
    let mut rig = shared();
    let software = rig.software.get_mut(APPS).unwrap();
    software.unusable.insert("hall".to_owned());
    choose(&mut rig, "effect", "hall");
    assert_eq!(shown(&mut rig, "hall"), [false, true]);
    let mut rig = rig.reopen();
    rig.start(APPS);
    assert_eq!(shown(&mut rig, "hall"), [false, true]);
    hide(&mut rig, "other", "hall", false);
    assert_eq!(shown(&mut rig, "hall"), [true, true]);
}

#[test]
fn 只有一個裝置要先處理_以那個選項的狀態為準() {
    let mut rig = shared();
    mark(&mut rig, "effect", true);
    let states = ["effect", "other"].map(|option| item(&mut rig, option, "hall")["state"].clone());
    assert_eq!(states, ["needsAction", "usable"]);
}

#[test]
fn AI隱藏共用的項目_提案只列一次() {
    let mut rig = shared();
    let ai = rig.ai();
    let params = json!({ "id": id("effect"), "item": "hall", "hidden": true });
    let ops = json!({ "ops": [{ "method": "option.item.update", "params": params }] });
    rig.call(ai, "changes.apply", ops).unwrap();
    let items = rig.messages("change.proposal")[0]["items"].clone();
    assert_eq!(items.as_array().unwrap().len(), 1, "{items}");
    assert_eq!(items[0]["body"][0]["key"], "field.item.hidden");
}

#[test]
fn 編輯版面時標示需要授權_復原只還原勾選() {
    let mut rig = shared();
    rig.run("edit.begin", json!({}));
    hide(&mut rig, "effect", "hall", true);
    mark(&mut rig, "formats", true);
    rig.run("edit.step", json!({}));
    hide(&mut rig, "effect", "room", false);
    for _ in 0..2 {
        rig.run("edit.undo", json!({}));
    }
    assert_eq!(shown(&mut rig, "hall"), [true, true]);
    assert_eq!(shown(&mut rig, "room"), [false, false]);
    assert!(item(&mut rig, "effect", "hall")["mark"].is_object());
}
