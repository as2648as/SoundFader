//! 快捷鍵經過控制接口：畫面看到的內容、AI 的同意流程，以及復原。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::{ErrorCode, HotkeyEvent};
use support::*;

fn ready() -> (Rig, String) {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let pad = rig.mute_pad(0, &music);
    (rig, pad)
}

fn set(rig: &mut Rig, id: &str, keys: &str) {
    rig.run("shortcut.set", json!({ "id": id, "keys": keys }));
}

fn feature(rig: &mut Rig, id: &str) -> Json {
    let features = rig.state()["features"].clone();
    let mut features = features.as_array().unwrap().iter();
    features.find(|one| one["id"] == id).unwrap().clone()
}

fn keys_of(rig: &mut Rig, pad: &str) -> Json {
    rig.state()["pads"][pad]["shortcut"]["keys"].clone()
}

#[test]
fn 功能與按鈕的快捷鍵_畫面看得到按鍵_預設值與能不能改() {
    let (mut rig, pad) = ready();
    assert_eq!(rig.state()["pads"][&pad]["shortcut"], Json::Null);
    set(&mut rig, &pad, "Ctrl+KeyM");
    assert_eq!(keys_of(&mut rig, &pad), "Ctrl+KeyM");
    assert_eq!(
        feature(&mut rig, "undo"),
        json!({
            "id": "undo", "name": { "key": "shortcut.undo" },
            "keys": "Ctrl+KeyZ", "default": "Ctrl+KeyZ", "fixed": false,
            "global": false, "blocked": "window", "problem": null,
        })
    );
    assert_eq!(feature(&mut rig, "reload")["fixed"], true);
    assert_eq!(
        feature(&mut rig, "layout3")["name"],
        json!({ "key": "shortcut.layout", "args": { "number": 3.0 } })
    );
}

#[test]
fn 不能指定時_錯誤附上誰在使用或原因代號() {
    let (mut rig, pad) = ready();
    let window = rig.window;
    let mut error = |keys: &str| {
        let params = json!({ "id": pad, "keys": keys });
        rig.call(window, "shortcut.set", params).unwrap_err()
    };
    let taken = error("Ctrl+KeyZ");
    assert_eq!(taken.code, ErrorCode::Conflict);
    assert_eq!(taken.target.as_deref(), Some("undo"));
    let wrong = error("Tab");
    assert_eq!(wrong.code, ErrorCode::InvalidParams);
    assert_eq!(wrong.target.as_deref(), Some("navigation"));
}

#[test]
fn AI修改快捷鍵_同意前不變_清單列出改了什麼_復原後恢復() {
    let (mut rig, pad) = ready();
    let ai = rig.ai();
    let ops = json!({ "ops": [{
        "method": "shortcut.set",
        "params": { "id": pad, "keys": "Ctrl+KeyZ", "replace": true },
    }] });
    let pending = rig.call(ai, "changes.apply", ops).unwrap();
    assert_eq!(pending["status"], "pending");
    assert_eq!(keys_of(&mut rig, &pad), Json::Null);
    let proposal = rig.messages("change.proposal").remove(0);
    let keys = json!({ "key": "keys", "args": { "keys": "Ctrl+KeyZ" } });
    assert_eq!(
        proposal["items"][0]["body"],
        json!([{ "key": "field.shortcut", "args": { "keys": keys } }])
    );
    let other = &proposal["items"][1];
    assert_eq!(other["title"]["key"], "change.shortcut");
    assert_eq!(other["body"], json!([{ "key": "field.shortcut.none" }]));

    let act = json!({ "id": pending["message"], "button": "accept" });
    rig.run("message.act", act);
    assert_eq!(keys_of(&mut rig, &pad), "Ctrl+KeyZ");
    assert_eq!(feature(&mut rig, "undo")["keys"], Json::Null);

    let applied = rig.messages("change.applied").remove(0);
    let act = json!({ "id": applied["id"], "button": "undo" });
    rig.run("message.act", act);
    assert_eq!(keys_of(&mut rig, &pad), Json::Null);
    assert_eq!(feature(&mut rig, "undo")["keys"], "Ctrl+KeyZ");
}

#[test]
fn 復原刪除的按鈕_快捷鍵跟著回來() {
    let (mut rig, pad) = ready();
    set(&mut rig, &pad, "KeyM");
    let removed = rig.run("pad.remove", json!({ "id": pad }));
    rig.run("changes.undo", json!({ "undo": removed["undo"] }));
    assert_eq!(keys_of(&mut rig, &pad), "KeyM");
    assert_eq!(rig.messages("shortcut.lost").len(), 0);
}

#[test]
fn 復原時按鍵已經有別的用途_留空並說明_目前的不變() {
    let (mut rig, pad) = ready();
    rig.run("edit.begin", json!({}));
    set(&mut rig, &pad, "KeyM");
    rig.run("edit.step", json!({}));
    rig.run("pad.remove", json!({ "id": pad }));
    rig.run("edit.end", json!({}));
    // 離開編輯後才指定，不算編輯的一步
    set(&mut rig, "mute", "KeyM");

    rig.run("edit.begin", json!({}));
    assert_eq!(rig.run("edit.undo", json!({}))["status"], "done");
    let state = rig.state();
    assert!(state["pads"][&pad].is_object());
    assert_eq!(state["pads"][&pad]["shortcut"], Json::Null);
    assert_eq!(feature(&mut rig, "mute")["keys"], "KeyM");
    let message = rig.messages("shortcut.lost").remove(0);
    assert_eq!(message["items"][0]["title"], "靜音");
    assert_eq!(message["items"][0]["target"]["id"], json!(pad));
    assert_eq!(message["attention"], true);
}

#[test]
fn 編輯版面時換走別的快捷鍵_算一步_復原後兩邊都恢復() {
    let (mut rig, pad) = ready();
    rig.run("edit.begin", json!({}));
    let params = json!({ "id": pad, "keys": "Ctrl+KeyZ", "replace": true });
    rig.run("shortcut.set", params);
    assert_eq!(rig.run("edit.undo", json!({}))["status"], "done");
    assert_eq!(keys_of(&mut rig, &pad), Json::Null);
    assert_eq!(feature(&mut rig, "undo")["keys"], "Ctrl+KeyZ");
    assert_eq!(rig.state()["undoSteps"], 0);
}

fn set_global(rig: &mut Rig, id: &str, keys: &str) {
    let params = json!({ "id": id, "keys": keys, "global": true });
    rig.run("shortcut.set", params);
}

fn registered(rig: &Rig) -> Vec<String> {
    let hotkeys = rig.hotkeys.iter();
    hotkeys
        .map(|hotkey| format!("{} {}", hotkey.id, hotkey.keys))
        .collect()
}

#[test]
fn 指定新的快捷鍵期間_不登記任何快捷鍵_結束或畫面關閉後恢復() {
    let (mut rig, _) = ready();
    set_global(&mut rig, "settings", "F13");
    assert_eq!(registered(&rig), ["settings F13"]);
    rig.run("shortcut.record", json!({ "on": true }));
    assert_eq!(registered(&rig), [""; 0]);
    rig.run("shortcut.record", json!({ "on": false }));
    assert_eq!(registered(&rig), ["settings F13"]);

    rig.run("shortcut.record", json!({ "on": true }));
    let outputs = rig.api.disconnect(rig.window, rig.time);
    rig.perform(outputs);
    assert_eq!(registered(&rig), ["settings F13"]);
}

#[test]
fn AI把快捷鍵改成在其他程式中也有效_要先同意_清單列出改了什麼() {
    let (mut rig, pad) = ready();
    set(&mut rig, &pad, "Ctrl+KeyM");
    let ai = rig.ai();
    let ops = json!({ "ops": [{
        "method": "shortcut.set", "params": { "id": pad, "global": true },
    }] });
    let pending = rig.call(ai, "changes.apply", ops).unwrap();
    assert_eq!(registered(&rig), [""; 0]);
    let proposal = rig.messages("change.proposal").remove(0);
    assert_eq!(
        proposal["items"][0]["body"],
        json!([{ "key": "field.shortcut.global" }])
    );
    let act = json!({ "id": pending["message"], "button": "accept" });
    rig.run("message.act", act);
    assert_eq!(registered(&rig), [format!("{pad} Ctrl+KeyM")]);
}

#[test]
fn 取消登記前已經按下的_不執行() {
    let (mut rig, pad) = ready();
    set_global(&mut rig, &pad, "F13");
    rig.run("shortcut.set", json!({ "id": pad, "global": false }));
    let pressed = HotkeyEvent::Pressed {
        id: pad.clone(),
        in_front: false,
    };
    let outputs = rig.api.hotkey(pressed, rig.time);
    rig.perform(outputs);
    assert_eq!(rig.state()["pads"][&pad]["lamp"], "off");
}

#[test]
fn AI不能顯示或隱藏視窗() {
    let (mut rig, _) = ready();
    let ai = rig.ai();
    let error = rig.call(ai, "window.toggle", json!({})).unwrap_err();
    assert_eq!(error.code, ErrorCode::LocalOnly);
    assert_eq!(rig.toggled, 0);
}
