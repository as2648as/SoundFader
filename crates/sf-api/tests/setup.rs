//! 第一次開啟：挑選插件、推桿與名稱，以及舊版更新後不再出現。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::{AppAction, ErrorCode, Files, SettingsFile};
use support::*;

/// 兩個插件都連線，並列出軟體裡已經接通的路由；回傳各路由的推桿。
fn first_run() -> (Rig, [String; 3]) {
    let mut rig = Rig::new();
    let routes = [("main", "mic"), ("main", "music"), ("phones", "mic")];
    let found = routes.map(|(group, source)| format!("{source}>{group}"));
    rig.software.get_mut(MIXER).unwrap().found.extend(found);
    rig.start(MIXER);
    rig.start(APPS);
    let faders = routes.map(|(group, source)| {
        let group = rig.group(group);
        let source = format!("{MIXER}/{source}");
        let state = rig.state();
        let faders = state["faders"].as_object().unwrap();
        let mut faders = faders.iter();
        let found = faders.find(|(_, it)| it["group"] == *group && it["source"] == *source);
        found.unwrap().0.clone()
    });
    (rig, faders)
}

/// 主程式要做的事。
fn finish(rig: &mut Rig, params: Json) -> Vec<AppAction> {
    rig.run("setup.finish", params);
    rig.app.drain(..).map(|(_, action)| action).collect()
}

fn is_hidden(rig: &mut Rig, id: &str) -> bool {
    rig.state()["faders"][id]["hidden"] == true
}

#[test]
fn 挑選推桿並改名_隱藏沒選的_沒選的插件停用_不送出任何設定() {
    let (mut rig, [mic, music, phones]) = first_run();
    assert_eq!(rig.state()["settings"]["firstRun"], true);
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
    assert_eq!(done, [disabled]);
    let hidden = [&mic, &music, &phones].map(|id| is_hidden(&mut rig, id));
    assert_eq!(hidden, [false, true, false]);
    let state = rig.state();
    assert_eq!(state["settings"]["firstRun"], false);
    assert_eq!(state["settings"]["tourSeen"], false);
    assert_eq!(state["faders"][&mic]["name"], "麥克風");
    assert_eq!(state["faders"][&phones]["name"], "麥克風");
    assert_eq!(state["groups"][&main]["name"], "喇叭");
    assert_eq!(state["plugins"][APPS]["enabled"], false);
    assert_eq!(rig.undo_before_set.len(), 0, "送出了設定");

    let mut rig = rig.reopen();
    assert_eq!(rig.state()["settings"]["firstRun"], false);
    let window = rig.window;
    let again = rig.call(window, "setup.finish", json!({ "plugins": [MIXER] }));
    assert_eq!(again.unwrap_err().code, ErrorCode::Conflict);
}

#[test]
fn 先不建立_隱藏找到的推桿_其他插件的不受影響() {
    let (mut rig, chosen) = first_run();
    let params = json!({ "plugins": [MIXER, APPS], "faders": { (MIXER): [] } });
    let done = finish(&mut rig, params);
    assert_eq!(done, []);
    assert!(chosen.iter().all(|id| is_hidden(&mut rig, id)));
    let state = rig.state();
    let faders = state["faders"].as_object().unwrap();
    let apps = faders.values().filter(|fader| fader["plugin"] == APPS);
    let apps = apps.filter(|fader| fader["master"] == false && fader["hidden"] == false);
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
        // 前面的推桿已經隱藏，最後一項才失敗
        (
            rig.window,
            json!({ "plugins": [MIXER], "faders": { (MIXER): [] }, "names": { (&mic): "a", "f99": "b" } }),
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
    let settings: SettingsFile = serde_json::from_value(old).unwrap();
    let mut rig = Rig::open(Files {
        settings,
        ..Files::default()
    });
    for _ in 0..2 {
        let settings = rig.state()["settings"].clone();
        assert_eq!(settings["firstRun"], false);
        assert_eq!(settings["tourSeen"], true);
        assert_eq!(settings["step"], 2.0);
        rig = rig.reopen();
    }
}
