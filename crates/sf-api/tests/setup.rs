//! 第一次開啟：挑選插件、推桿與名稱，以及舊版更新後不再出現。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::{AppAction, ErrorCode, Files};
use sf_core::{Key, RouteSpec};
use support::*;

/// 兩個插件都連線，並列出軟體裡已經接通的路由；回傳各路由的推桿。
fn first_run() -> (Rig, [String; 3]) {
    let mut rig = Rig::new();
    rig.start(MIXER);
    rig.start(APPS);
    let faders = [("main", "mic"), ("main", "music"), ("phones", "mic")].map(|(group, source)| {
        let id = rig.group(group);
        let route = RouteSpec {
            source: Key::new(MIXER, source),
            channels: Vec::new(),
        };
        let outputs = rig.api.adopt_routes([(id.clone(), route)], rig.time);
        rig.perform(outputs);
        let faders = rig.state()["groups"][&id]["faders"].clone();
        let mut added = faders.as_array().unwrap().iter().rev();
        // 總推桿排在最後
        added.nth(1).unwrap().as_str().unwrap().to_owned()
    });
    (rig, faders)
}

/// 主程式要做的事；回覆要等它做完。
fn finish(rig: &mut Rig, params: Json) -> Vec<AppAction> {
    assert_eq!(rig.send(rig.window, "setup.finish", params), None);
    rig.app.drain(..).map(|(_, action)| action).collect()
}

fn exists(rig: &mut Rig, id: &str) -> bool {
    rig.state()["faders"].get(id).is_some()
}

#[test]
fn 挑選推桿並改名_只留下選的_沒選的插件停用_不送出任何設定() {
    let (mut rig, [mic, music, phones]) = first_run();
    assert_eq!(rig.state()["remembered"]["seen"], json!([]));
    assert_eq!(rig.state()["plugins"][MIXER]["listed"], true);
    let main = rig.group("main");
    let done = finish(
        &mut rig,
        json!({
            "plugins": [MIXER],
            "faders": { (MIXER): [mic, phones] },
            "names": { (&mic): "麥克風", (&phones): "麥克風", (&main): " 喇叭 " },
        }),
    );
    let disabled = AppAction::DisablePlugin(APPS.to_owned());
    assert_eq!(done, [disabled, AppAction::DeclineRoutes(Vec::new())]);
    assert!(!exists(&mut rig, &music));
    let state = rig.state();
    assert_eq!(state["remembered"]["seen"], json!(["setup"]));
    assert_eq!(state["faders"][&mic]["name"], "麥克風");
    assert_eq!(state["faders"][&phones]["name"], "麥克風");
    assert_eq!(state["groups"][&main]["name"], "喇叭");
    assert_eq!(state["plugins"][APPS]["enabled"], false);
    assert_eq!(rig.undo_before_set.len(), 0, "送出了設定");

    let mut rig = rig.reopen();
    assert_eq!(rig.state()["remembered"]["seen"], json!(["setup"]));
    let window = rig.window;
    let again = rig.call(window, "setup.finish", json!({ "plugins": [MIXER] }));
    assert_eq!(again.unwrap_err().code, ErrorCode::Conflict);
}

#[test]
fn 先不建立_移除需要挑選的推桿_自動列出的不受影響() {
    let (mut rig, chosen) = first_run();
    let params = json!({ "plugins": [MIXER, APPS], "faders": { (MIXER): [] } });
    let done = finish(&mut rig, params);
    assert_eq!(done, [AppAction::DeclineRoutes(vec![MIXER.to_owned()])]);
    let state = rig.state();
    let faders = state["faders"].as_object().unwrap();
    assert!(chosen.iter().all(|id| !faders.contains_key(id)));
    let apps = faders.values().filter(|fader| fader["plugin"] == APPS);
    let apps = apps.filter(|fader| fader["master"] == false);
    assert_eq!(apps.count(), 2);
    assert_eq!(rig.undo_before_set.len(), 0, "送出了設定");
}

#[test]
fn 內容不正確或不是視窗送出_維持第一次開啟且版面不變() {
    let (mut rig, [mic, ..]) = first_run();
    let before = rig.state();
    let ai = rig.ai();
    let good = json!({ "plugins": [MIXER] });
    for (connection, params, code) in [
        (ai, good, ErrorCode::LocalOnly),
        (
            rig.window,
            json!({ "plugins": [] }),
            ErrorCode::InvalidParams,
        ),
        (
            rig.window,
            json!({ "plugins": ["test.external"] }),
            ErrorCode::InvalidParams,
        ),
        (
            rig.window,
            json!({ "plugins": [APPS], "faders": { (MIXER): [] } }),
            ErrorCode::InvalidParams,
        ),
        // 前面的推桿已經移除，最後一項才失敗
        (
            rig.window,
            json!({ "plugins": [MIXER], "faders": { (MIXER): [] }, "names": { (&mic): "a" } }),
            ErrorCode::NotFound,
        ),
    ] {
        let refused = rig.call(connection, "setup.finish", params.clone());
        assert_eq!(refused.unwrap_err().code, code, "{params}");
    }
    assert_eq!(rig.state(), before);
    assert!(rig.app.is_empty());
}

#[test]
fn 舊版的設定檔_不出現第一次開啟與教學() {
    // 舊版從來沒有改過 firstRun
    let old =
        json!({ "version": 1, "settings": { "firstRun": true, "step": 2 }, "plugins": [MIXER] });
    let settings = saved_settings(old);
    let mut rig = Rig::open(Files {
        settings,
        ..Files::default()
    });
    for _ in 0..2 {
        let state = rig.state();
        assert_eq!(state["remembered"]["seen"], json!(["setup", "tour"]));
        assert_eq!(state["settings"]["step"], 2.0);
        rig = rig.reopen();
    }
}

#[test]
fn 看過的說明與收合_重開後保留_外部連線不能直接或提案修改() {
    let mut rig = Rig::new();
    let ai = rig.ai();
    for (method, params) in [
        ("page.seen", json!({ "guide": "tray" })),
        ("page.fold", json!({ "section": "pads", "folded": true })),
    ] {
        let refused = rig.call(ai, method, params.clone()).unwrap_err();
        assert_eq!(refused.code, ErrorCode::LocalOnly, "{method}");
        let ops = json!({ "ops": [{ "method": method, "params": params }] });
        assert!(rig.call(ai, "changes.apply", ops).is_err(), "{method}");
        rig.run(method, params);
    }
    for change in [
        json!({ "seen": [] }),
        json!({ "firstRun": true }),
        json!({ "remembered": { "seen": [] } }),
        json!({ "image": { "name": "不存在.png" } }),
    ] {
        let ops = json!({ "ops": [{ "method": "settings.update", "params": change }] });
        let refused = rig.call(ai, "changes.apply", ops).unwrap_err();
        assert_eq!(refused.code, ErrorCode::InvalidParams, "{change}");
    }
    let mut rig = rig.reopen();
    let remembered = json!({ "seen": ["tray"], "folded": ["pads"], "image": null });
    assert_eq!(rig.state()["remembered"], remembered);
    rig.run("page.fold", json!({ "section": "pads", "folded": false }));
    assert_eq!(rig.state()["remembered"]["folded"], json!([]));
}
