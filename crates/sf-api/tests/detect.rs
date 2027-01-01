//! 偵測到還沒用過的內建插件控制的軟體：只提示一次，由使用者決定要不要加入。
#![allow(non_snake_case)]

mod support;

use std::collections::BTreeMap;

use serde_json::json;
use sf_api::{AppAction, ErrorCode, PluginInfo};
use sf_protocol::Ability;
use support::*;

const STUDIO: &str = "test.studio";

/// 裝有一個寫明控制哪個軟體的內建插件。
fn with_studio(mut rig: Rig) -> Rig {
    let info = PluginInfo {
        id: STUDIO.to_owned(),
        name: "Studio".into(),
        version: "1.0".to_owned(),
        builtin: true,
        order: 0,
        provides: vec![Ability::Device],
        detect: vec!["studio".to_owned()],
    };
    let outputs = rig.api.install(info, rig.time);
    rig.perform(outputs);
    rig
}

fn show_window(rig: &mut Rig) {
    let outputs = rig.api.window_shown(rig.time);
    rig.perform(outputs);
}

fn found(rig: &mut Rig) {
    let outputs = rig.api.software_found(&[STUDIO.to_owned()], rig.time);
    rig.perform(outputs);
}

/// 看完教學，並找到軟體。
fn detected() -> Rig {
    let mut rig = with_studio(Rig::new());
    rig.run("page.seen", json!({ "guide": "tour" }));
    found(&mut rig);
    rig
}

fn press(rig: &mut Rig, button: &str) {
    let message = rig.messages("plugin.detected")[0]["id"].clone();
    let params = json!({ "id": message, "button": button });
    rig.send(rig.window, "message.act", params);
}

#[test]
fn 看完教學與之後每次顯示視窗才找_貼出後不再找() {
    let mut rig = with_studio(Rig::new());
    show_window(&mut rig);
    assert!(rig.wanted.is_empty());
    rig.run("page.seen", json!({ "guide": "tour" }));
    show_window(&mut rig);
    let wanted = BTreeMap::from([(STUDIO.to_owned(), vec!["studio".to_owned()])]);
    assert_eq!(rig.wanted, [wanted.clone(), wanted]);

    found(&mut rig);
    found(&mut rig);
    let messages = rig.messages("plugin.detected");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["attention"], true);
    assert_eq!(messages[0]["title"]["args"]["plugin"], "Studio");
    assert_eq!(rig.state()["plugins"][STUDIO]["enabled"], false);
    let mut rig = with_studio(rig.reopen());
    show_window(&mut rig);
    assert!(rig.wanted.is_empty());
    assert!(rig.messages("plugin.detected").is_empty());
}

#[test]
fn 按加入_啟用插件並收掉提示() {
    let mut rig = detected();
    press(&mut rig, "addPlugin");
    let (_, action) = rig.app.pop().unwrap();
    assert_eq!(action, AppAction::EnablePlugin(STUDIO.to_owned()));
    assert_eq!(rig.state()["plugins"][STUDIO]["enabled"], true);
    assert!(rig.messages("plugin.detected").is_empty());
}

#[test]
fn 按不用_收掉提示且維持停用_不再提示() {
    let mut rig = detected();
    press(&mut rig, "skipPlugin");
    assert!(rig.app.is_empty());
    assert_eq!(rig.state()["plugins"][STUDIO]["enabled"], false);
    assert!(rig.messages("plugin.detected").is_empty());
    rig.wanted.clear();
    show_window(&mut rig);
    assert!(rig.wanted.is_empty());
}

#[test]
fn 自己在設定頁啟用_收掉提示_停用後也不再提示() {
    let mut rig = detected();
    rig.send(rig.window, "plugin.enable", json!({ "id": STUDIO }));
    assert!(rig.messages("plugin.detected").is_empty());

    let mut rig = with_studio(Rig::new());
    rig.send(rig.window, "plugin.enable", json!({ "id": STUDIO }));
    rig.send(rig.window, "plugin.disable", json!({ "id": STUDIO }));
    rig.run("page.seen", json!({ "guide": "tour" }));
    assert!(rig.wanted.is_empty());
}

#[test]
fn 外部連線_不能替使用者決定() {
    let mut rig = detected();
    let ai = rig.ai();
    let message = rig.messages("plugin.detected")[0]["id"].clone();
    for button in ["addPlugin", "skipPlugin"] {
        let refused = rig.call(
            ai,
            "message.act",
            json!({ "id": message, "button": button }),
        );
        assert_eq!(refused.unwrap_err().code, ErrorCode::LocalOnly, "{button}");
    }
    assert_eq!(rig.messages("plugin.detected").len(), 1);
}
