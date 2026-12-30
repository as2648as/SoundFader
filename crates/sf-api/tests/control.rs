//! 狀態、權限、多人操作、即時音量與插件管理。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::{AppAction, Client, ErrorCode, Files, Output, Request};
use sf_core::{Phase, PluginEvent};
use sf_protocol::{Channel, Connection, Db, Meter, MeterItem, State, StateItem, Text, Value};
use support::*;

/// 和介面相同的合併方式：依識別碼的集合只送有變的項目，`null` 是移除；其他欄位整份換掉。
fn merge(state: &mut Json, change: &Json) {
    const RECORDS: [&str; 8] = [
        "plugins", "groups", "faders", "pads", "options", "switches", "commands", "messages",
    ];
    state["rev"] = change["rev"].clone();
    for (name, value) in change["state"].as_object().unwrap() {
        if RECORDS.contains(&name.as_str()) {
            let record = state[name].as_object_mut().unwrap();
            for (id, entry) in value.as_object().unwrap() {
                if entry.is_null() {
                    record.remove(id);
                } else {
                    record.insert(id.clone(), entry.clone());
                }
            }
        } else {
            state[name] = value.clone();
        }
    }
}

#[test]
fn 訂閱後依序合併變更_和完整快照相同() {
    let mut rig = Rig::new();
    let mut state = rig.run("state.subscribe", json!({}));
    rig.start(MIXER);
    rig.start(APPS);
    let mic = rig.add("mic", "main");
    let music = rig.add("music", "main");
    let pad = rig.mute_pad(0, &mic);
    rig.run("pad.press", json!({ "id": pad }));
    rig.run("fader.solo", json!({ "id": mic, "solo": true }));
    rig.run("scene.add", json!({ "name": "日常" }));
    rig.run("settings.update", json!({ "step": 2 }));
    rig.run("settings.update", json!({ "title": "both" }));
    rig.run("settings.update", json!({ "title": null }));
    rig.run("fader.remove", json!({ "id": music }));
    rig.status(MIXER, Connection::Offline);

    let notes = std::mem::take(&mut rig.notes);
    for (index, (_, method, change)) in notes.iter().enumerate() {
        assert_eq!(*method, "state.changed");
        assert_eq!(
            change["rev"],
            state["rev"].as_u64().unwrap() + 1,
            "第 {index} 筆"
        );
        merge(&mut state, change);
    }
    assert_eq!(state, rig.state());
}

#[test]
fn 調整一支推桿_只送出那支推桿的變更() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let mic = rig.add("mic", "main");
    rig.add("music", "main");
    rig.run("state.subscribe", json!({}));
    rig.notes.clear();

    let result = rig.run("fader.set", json!({ "id": mic, "db": -5.04 }));
    assert_eq!(result, json!({ "db": -5.0 }));
    let (_, _, change) = &rig.notes[0];
    let state = change["state"].as_object().unwrap();
    assert_eq!(state.keys().collect::<Vec<_>>(), ["faders"]);
    let faders = state["faders"].as_object().unwrap();
    assert_eq!(faders.keys().collect::<Vec<_>>(), [&mic]);
    assert_eq!(faders[&mic]["db"], -5.0);
}

#[test]
fn 調整推桿_先送出變更再回覆() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let mic = rig.add("mic", "main");
    rig.run("state.subscribe", json!({}));
    let request = Request {
        id: 99,
        method: "fader.set".to_owned(),
        params: Some(json!({ "id": mic, "db": -5 })),
    };
    let outputs = rig.api.handle(rig.window, request, rig.time);
    let at = |wanted: fn(&Output) -> bool| outputs.iter().position(wanted).unwrap();
    let changed = at(|output| matches!(output, Output::Notify { .. }));
    let reply = at(|output| matches!(output, Output::Reply { .. }));
    assert!(changed < reply);
}

#[test]
fn 不認得的操作與多寫的欄位_回報錯誤() {
    let mut rig = Rig::new();
    let window = rig.window;
    let error = |rig: &mut Rig, method: &str, params: Json| {
        rig.call(window, method, params).unwrap_err().code
    };
    assert_eq!(
        error(&mut rig, "fader.sett", json!({})),
        ErrorCode::UnknownMethod
    );
    assert_eq!(
        error(
            &mut rig,
            "fader.set",
            json!({ "id": "f1", "db": 0, "dB": 1 })
        ),
        ErrorCode::InvalidParams
    );
    assert_eq!(
        error(
            &mut rig,
            "fader.update",
            json!({ "id": "f1", "colour": null })
        ),
        ErrorCode::InvalidParams
    );
    assert_eq!(
        error(&mut rig, "fader.set", json!({ "id": "f1", "db": 0 })),
        ErrorCode::NotFound
    );
}

#[test]
fn 外部連線_依權限等級決定能做什麼() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let mic = rig.add("mic", "main");
    let set = json!({ "id": mic, "db": -6 });
    let rename = json!({ "id": mic, "name": "主麥" });
    let expected = [
        ("view", Some(ErrorCode::Denied), Some(ErrorCode::Denied)),
        ("control", None, Some(ErrorCode::Denied)),
        ("ask", None, None),
    ];
    for (level, control, edit) in expected {
        rig.run("access.set", json!({ "client": "ai", "level": level }));
        let ai = rig.ai();
        assert!(rig.call(ai, "state.get", json!({})).is_ok(), "{level}");
        let result = rig.call(ai, "fader.set", set.clone());
        assert_eq!(result.err().map(|error| error.code), control, "{level}");
        let result = rig.call(ai, "fader.update", rename.clone());
        assert_eq!(result.err().map(|error| error.code), edit, "{level}");
    }
    assert_eq!(rig.state()["faders"][&mic]["name"], Json::Null);
}

#[test]
fn 沒有設定過的外部連線_不能連線() {
    let mut rig = Rig::new();
    let result = rig.api.connect(Client::External("phone".to_owned()));
    assert_eq!(result.unwrap_err().code, ErrorCode::Denied);
}

#[test]
fn 權限改為關閉_中斷連線並放開按住的按鈕() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let mic = rig.add("mic", "main");
    let mut hold = mute_pad(0, &mic);
    hold["mode"] = json!("hold");
    let pad = rig.run("pad.add", hold)["id"].clone();
    let ai = rig.ai();
    rig.call(ai, "pad.press", json!({ "id": pad })).unwrap();
    assert_eq!(rig.state()["faders"][&mic]["mute"], true);

    rig.run("access.set", json!({ "client": "ai", "level": "off" }));
    assert_eq!(rig.closed, [ai]);
    assert_eq!(rig.state()["faders"][&mic]["mute"], false);
}

#[test]
fn 只能在視窗操作的項目_外部連線一律拒絕() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let ai = rig.ai();
    for (method, params) in [
        ("access.set", json!({ "client": "ai", "level": "ask" })),
        ("plugin.enable", json!({ "id": "test.external" })),
        ("plugin.restart", json!({ "id": MIXER })),
        ("command.run", json!({ "id": format!("{MIXER}/restart") })),
        (
            "action.run",
            json!({ "action": { "type": "mute", "target": { "type": "masters" }, "value": "on" } }),
        ),
    ] {
        let error = rig.call(ai, method, params).unwrap_err();
        assert_eq!(error.code, ErrorCode::LocalOnly, "{method}");
    }
}

#[test]
fn 有風險的指令_再按一次才執行() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let command = json!({ "id": format!("{MIXER}/restart") });
    assert_eq!(rig.run("command.run", command.clone())["status"], "confirm");
    assert!(rig.software[MIXER].log.is_empty());
    assert_eq!(rig.run("command.run", command)["status"], "done");
    assert_eq!(rig.software[MIXER].log, ["restart"]);
}

#[test]
fn 執行一個動作_格式和按鈕相同_結果也和按鈕相同() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    rig.start(APPS);
    let mic = rig.add("mic", "main");
    let night = format!("{APPS}/night");
    let effect = format!("{APPS}/effect");
    let target = json!({ "type": "faders", "ids": [mic] });
    let scene = rig.run("scene.add", json!({ "name": "原本" }))["id"].clone();
    for action in [
        json!({ "type": "volume", "target": target, "db": -20 }),
        json!({ "type": "adjust", "target": target, "by": 3 }),
        json!({ "type": "mute", "target": target, "value": "toggle" }),
        json!({ "type": "switch", "switch": night, "value": "toggle" }),
        json!({ "type": "option", "option": effect, "item": "hall" }),
    ] {
        let result = rig.run("action.run", json!({ "action": action }));
        assert_eq!(result, json!({ "status": "done" }), "{action}");
    }
    let state = rig.state();
    let fader = &state["faders"][&mic];
    assert_eq!(
        (&fader["db"], &fader["mute"]),
        (&json!(-17.0), &json!(true))
    );
    assert_eq!(state["switches"][&night]["on"], true);
    assert_eq!(state["options"][&effect]["value"], "hall");

    rig.run(
        "action.run",
        json!({ "action": { "type": "scene", "scene": scene } }),
    );
    let state = rig.state();
    assert_eq!(state["faders"][&mic]["db"], -12.0);
    assert_eq!(state["faders"][&mic]["mute"], false);
    assert_eq!(state["options"][&effect]["value"], "off");
}

#[test]
fn 執行有風險的動作_再執行一次才算確認() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let run = |command: &str| {
        let command = format!("{MIXER}/{command}");
        json!({ "action": { "type": "command", "command": command } })
    };
    assert_eq!(rig.run("action.run", run("restart"))["status"], "confirm");
    // 中間執行了別的，要重新確認
    assert_eq!(rig.run("action.run", run("tap"))["status"], "done");
    rig.time.ticks += 3_000;
    assert_eq!(rig.run("action.run", run("restart"))["status"], "confirm");
    assert_eq!(rig.software[MIXER].log, ["tap"]);
    assert_eq!(rig.run("action.run", run("restart"))["status"], "done");
    assert_eq!(rig.software[MIXER].log, ["tap", "restart"]);
}

#[test]
fn 執行做不到的動作_回報原因_什麼都不改變() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let mic = rig.add("mic", "main");
    let before = rig.state();
    let faders = |ids: Json| json!({ "type": "faders", "ids": ids });
    for (action, code) in [
        (
            json!({ "type": "scene", "scene": "s9" }),
            ErrorCode::NotFound,
        ),
        (
            json!({ "type": "command", "command": format!("{MIXER}/nothing") }),
            ErrorCode::NotFound,
        ),
        (
            json!({ "type": "volume", "target": faders(json!(["f99"])), "db": 0 }),
            ErrorCode::NotFound,
        ),
        (
            json!({ "type": "adjust", "target": faders(json!([mic])), "by": 99 }),
            ErrorCode::InvalidParams,
        ),
        (
            json!({ "type": "press", "pad": "p1" }),
            ErrorCode::InvalidParams,
        ),
    ] {
        let error = rig.call(rig.window, "action.run", json!({ "action": action }));
        assert_eq!(error.unwrap_err().code, code, "{action}");
    }
    assert_eq!(rig.state(), before);

    let software = rig.software.get_mut(MIXER).unwrap();
    software.refused.insert("mic>main.mute".to_owned());
    rig.run(
        "action.run",
        json!({ "action": { "type": "mute", "target": faders(json!([mic])), "value": "on" } }),
    );
    assert_eq!(rig.messages("fader.failed").len(), 1);
    rig.status(MIXER, sf_protocol::Connection::Offline);
    let error = rig.call(
        rig.window,
        "action.run",
        json!({ "action": { "type": "mute", "target": { "type": "masters" }, "value": "on" } }),
    );
    assert_eq!(error.unwrap_err().code, ErrorCode::Offline);
}

#[test]
fn 拖曳中的推桿_顯示是誰並拒絕其他人() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let mic = rig.add("mic", "main");
    let ai = rig.ai();
    rig.run("fader.hold", json!({ "id": mic, "held": true }));

    assert_eq!(rig.state()["faders"][&mic]["heldBy"], "window");
    let error = rig
        .call(ai, "fader.set", json!({ "id": mic, "db": 0 }))
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::Held);

    let outputs = rig.api.disconnect(rig.window, rig.time);
    rig.perform(outputs);
    assert!(
        rig.call(ai, "fader.set", json!({ "id": mic, "db": 0 }))
            .is_ok()
    );
}

#[test]
fn 操作紀錄_記下是誰並合併連續的調整() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let mic = rig.add("mic", "main");
    let ai = rig.ai();
    for db in [-3, -4, -5] {
        rig.call(ai, "fader.set", json!({ "id": mic, "db": db }))
            .unwrap();
    }
    let entries = rig.run("activity.get", json!({}))["entries"].clone();
    assert_eq!(entries[0]["actor"], "ai");
    assert_eq!(entries[0]["target"], mic);
    assert_eq!(entries[0]["count"], 3);
    assert_eq!(entries[1]["actor"], "window");
}

#[test]
fn 設定只寫要改的欄位_其他不變且超出範圍時拒絕() {
    let mut rig = Rig::new();
    let window = rig.window;
    rig.run(
        "settings.update",
        json!({ "background": { "image": { "blur": 12.5 } } }),
    );
    rig.run(
        "settings.update",
        json!({ "background": { "image": { "dim": 40 } }, "language": "zh-TW" }),
    );
    let settings = rig.state()["settings"].clone();
    assert_eq!(
        settings["background"]["image"],
        json!({ "blur": 12.5, "dim": 40, "saturation": 100 })
    );
    assert_eq!(settings["language"], "zh-TW");

    for patch in [
        json!({ "step": 2, "background": { "image": { "dim": 10 } } }),
        json!({ "background": { "mica": { "blur": 101 } } }),
        json!({ "background": "mica" }),
        json!({ "accent": "red" }),
        json!({ "view": "single" }),
        json!({ "pinnedLayouts": null }),
        json!({ "pinnedLayouts": ["fill"] }),
        json!({ "pinnedLayouts": ["a.layouts/x", "a.layouts/x"] }),
        json!({ "stepp": 1 }),
    ] {
        let error = rig.call(window, "settings.update", patch).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidParams);
    }
    assert_eq!(rig.state()["settings"], settings);
}

fn open_with_settings(settings: Json) -> Rig {
    let file = json!({ "version": 1, "settings": settings });
    Rig::open(Files {
        settings: saved_settings(file),
        ..Files::default()
    })
}

const SINGLE: &str = "soundfader.layouts/single";
const FILL: &str = "soundfader.layouts/fill";
const PACK: &str = "soundfader.layouts/pack";
const SIDE: &str = "soundfader.layouts/side";

#[test]
fn 全新安裝_顯示單一輸出並釘選單一輸出與填滿空間() {
    let settings = Rig::new().state()["settings"].clone();
    assert_eq!(settings["layout"], SINGLE);
    assert_eq!(settings["pinnedLayouts"], json!([SINGLE, FILL]));
    assert_eq!(settings["layoutOptions"], json!({}));
}

/// 單一與總覽原本各記一份的設定，搬到各自的排法。
#[test]
fn 舊設定的檢視與方向等_轉成排法與它的選項() {
    let old = json!({
        "view": "overview", "layout": SIDE, "layoutOptions": { SIDE: { "side": "right" } },
        "directions": { "single": "horizontal", "overview": "vertical" },
        "heights": { "vertical": 240, "horizontal": null },
        "align": "right", "outputPosition": "top", "outputListWidth": 240, "step": 2.0,
    });
    let mut rig = open_with_settings(old);
    let settings = rig.state()["settings"].clone();
    assert_eq!(settings["layout"], SIDE);
    assert_eq!(settings["pinnedLayouts"], json!([SINGLE, SIDE]));
    let shared = json!({ "direction": "vertical", "faderAlign": "right", "verticalHeight": 240 });
    let mut side = shared.clone();
    side["side"] = "right".into();
    assert_eq!(
        settings["layoutOptions"],
        json!({
            SINGLE: { "direction": "horizontal", "faderAlign": "right", "outputs": "top", "listWidth": 240 },
            FILL: shared, PACK: shared, SIDE: side,
            "soundfader.layouts/grid": { "direction": "vertical", "faderAlign": "right" },
        })
    );
    assert_eq!(settings["step"], 2.0);
    for name in [
        "view",
        "directions",
        "heights",
        "align",
        "outputPosition",
        "outputListWidth",
        "columns",
    ] {
        assert_eq!(settings.get(name), None, "{name}");
    }

    // 之後改的不能在重新開啟時又被轉換蓋掉
    let change = json!({
        "layout": FILL, "pinnedLayouts": [],
        "layoutOptions": { SINGLE: { "direction": "vertical" } },
    });
    rig.run("settings.update", change);
    let settings = rig.reopen().state()["settings"].clone();
    assert_eq!(settings["layout"], FILL);
    assert_eq!(settings["pinnedLayouts"], json!([]));
    assert_eq!(settings["layoutOptions"][SINGLE]["direction"], "vertical");
    assert_eq!(settings["layoutOptions"][FILL]["direction"], "vertical");
}

/// 「固定側欄」合併到「收合側欄」之前存的設定。
#[test]
fn 舊設定的固定側欄_轉成收合側欄_正在用時採用它的選項() {
    let old = "soundfader.layouts/rail";
    let (rail, side) = (json!({ "side": "right" }), json!({ "side": "left" }));
    let convert = |layout: &str, options: Json, pinned: Json| {
        let settings =
            json!({ "layout": layout, "layoutOptions": options, "pinnedLayouts": pinned });
        open_with_settings(settings).state()["settings"].clone()
    };
    for (layout, options, now, kept) in [
        (
            old,
            json!({ old: rail, SIDE: side }),
            SIDE,
            json!({ SIDE: rail }),
        ),
        // 沒有改過選項時是預設值，不能換成另一種的
        (old, json!({ SIDE: side }), SIDE, json!({})),
        (
            FILL,
            json!({ old: rail, SIDE: side }),
            FILL,
            json!({ SIDE: side }),
        ),
        (
            SIDE,
            json!({ old: rail, SIDE: side }),
            SIDE,
            json!({ SIDE: side }),
        ),
        (FILL, json!({ old: rail }), FILL, json!({ SIDE: rail })),
    ] {
        let settings = convert(layout, options.clone(), json!([]));
        assert_eq!(settings["layout"], now, "{options}");
        assert_eq!(settings["layoutOptions"], kept, "{layout} {options}");
    }
    for (pinned, kept) in [
        (json!([old, FILL, SIDE, PACK]), json!([SIDE, FILL, PACK])),
        (json!([SIDE, FILL, old]), json!([SIDE, FILL])),
        (json!([FILL, old, PACK]), json!([FILL, SIDE, PACK])),
    ] {
        let settings = convert(FILL, json!({}), pinned);
        assert_eq!(settings["pinnedLayouts"], kept);
    }

    // 更舊的存檔沒有釘選，也還沒有各自的選項
    let older =
        json!({ "view": "overview", "layout": old, "directions": { "overview": "vertical" } });
    let mut rig = open_with_settings(older);
    let settings = rig.state()["settings"].clone();
    assert_eq!(settings["layout"], SIDE);
    assert_eq!(settings["pinnedLayouts"], json!([SINGLE, SIDE]));
    assert_eq!(
        settings["layoutOptions"][SIDE],
        json!({ "direction": "vertical" })
    );
    assert_eq!(settings["layoutOptions"].get(old), None);

    // 之後改的不能在重新開啟時又被轉換蓋掉
    let change = json!({ "layout": FILL, "layoutOptions": { SIDE: { "side": "right" } } });
    rig.run("settings.update", change);
    let settings = rig.reopen().state()["settings"].clone();
    assert_eq!(settings["layout"], FILL);
    assert_eq!(
        settings["layoutOptions"][SIDE],
        json!({ "direction": "vertical", "side": "right" })
    );
}

#[test]
fn 舊設定停在單一輸出_釘選原本在總覽選的那一種() {
    let external = "com.example.studio/board";
    for (old, overview) in [
        (json!({ "view": "single", "layout": external }), external),
        (json!({ "view": "single", "columns": 3 }), PACK),
        (json!({ "view": "single", "columns": null }), FILL),
        // 沒有寫檢視時，以前顯示單一輸出
        (json!({ "layout": SIDE }), SIDE),
        (json!({}), FILL),
    ] {
        let settings = open_with_settings(old).state()["settings"].clone();
        assert_eq!(settings["layout"], SINGLE);
        assert_eq!(settings["pinnedLayouts"], json!([SINGLE, overview]));
    }
    let old = json!({ "view": "overview", "layout": external });
    let settings = open_with_settings(old).state()["settings"].clone();
    assert_eq!(settings["layout"], external);
    assert_eq!(settings["layoutOptions"], json!({}));
}

#[test]
fn 舊設定的一項內容壞掉_只有那一項用預設值() {
    let old = json!({
        "view": "overview", "columns": 3, "directions": { "single": [1], "overview": "vertical" },
        "heights": "x", "align": null, "outputPosition": { "a": 1 }, "outputListWidth": "寬", "step": 2,
    });
    let settings = open_with_settings(old).state()["settings"].clone();
    assert_eq!(settings["layout"], PACK);
    assert_eq!(settings["step"], 2.0);
    let options = &settings["layoutOptions"];
    // 值合不合適由排法判斷，這裡只看能不能當成選項
    assert_eq!(options[SINGLE], json!({ "listWidth": "寬" }));
    assert_eq!(
        options[PACK],
        json!({ "columns": "3", "direction": "vertical" })
    );
}

/// 樣式以前是三種寫死的設定，選項三種共用。
#[test]
fn 舊設定的推桿樣式_轉成內建樣式與選項_沒有寫的用預設() {
    let old = json!({
        "faderStyle": "split", "knob": "arrows", "effects": "subtle", "ticks": false, "meterChannels": "split",
    });
    let mut rig = open_with_settings(old);
    let settings = rig.state()["settings"].clone();
    assert_eq!(settings["style"], "soundfader.styles/beside");
    let options =
        json!({ "cap": "arrows", "effects": "subtle", "ticks": false, "channels": "split" });
    for style in ["beside", "inside", "meter"] {
        assert_eq!(
            settings["styleOptions"][format!("soundfader.styles/{style}")],
            options,
            "{style}"
        );
    }
    assert_eq!(settings.get("faderStyle"), None);

    // 之後改的不能在重新開啟時又被轉換蓋掉
    let change = json!({
        "style": "soundfader.styles/meter",
        "styleOptions": { "soundfader.styles/beside": { "ticks": true } },
    });
    rig.run("settings.update", change);
    let mut rig = rig.reopen();
    let settings = rig.state()["settings"].clone();
    assert_eq!(settings["style"], "soundfader.styles/meter");
    let beside = &settings["styleOptions"]["soundfader.styles/beside"];
    assert_eq!(beside["ticks"], true);
    assert_eq!(beside["cap"], "arrows");

    for (old, new) in [("meterInside", "inside"), ("meterFirst", "meter")] {
        let settings = open_with_settings(json!({ "faderStyle": old })).state()["settings"].clone();
        assert_eq!(settings["style"], format!("soundfader.styles/{new}"));
        assert_eq!(settings["styleOptions"], json!({}));
    }
    let settings = open_with_settings(json!({ "step": 2 })).state()["settings"].clone();
    assert_eq!(settings["style"], "soundfader.styles/inside");
}

#[test]
fn 選擇排法與選項_各種排法的選項分開記住且重新開啟後維持() {
    let mut rig = Rig::new();
    let change =
        |layout: &str, options: Json| json!({ "layout": layout, "layoutOptions": options });
    rig.run(
        "settings.update",
        change(
            "soundfader.layouts/pack",
            json!({ "soundfader.layouts/pack": { "columns": "2", "align": "left" } }),
        ),
    );
    rig.run(
        "settings.update",
        change(
            "soundfader.layouts/side",
            json!({ "soundfader.layouts/pack": { "align": "right" }, "soundfader.layouts/side": { "side": "right" } }),
        ),
    );
    let mut rig = rig.reopen();
    let settings = rig.state()["settings"].clone();
    assert_eq!(settings["layout"], "soundfader.layouts/side");
    assert_eq!(
        settings["layoutOptions"],
        json!({ "soundfader.layouts/pack": { "columns": "2", "align": "right" }, "soundfader.layouts/side": { "side": "right" } })
    );

    let window = rig.window;
    for patch in [
        json!({ "layout": "soundfader.layouts/Pack!" }),
        json!({ "layout": "" }),
        json!({ "layout": "fill" }),
        json!({ "layout": "layouts/fill" }),
        json!({ "layoutOptions": { "soundfader.layouts/pack": 3 } }),
        json!({ "layoutOptions": { "soundfader.layouts/pack": { "columns": [1] } } }),
        json!({ "layoutOptions": { "soundfader.layouts/pack": { "columns": null } } }),
        json!({ "layoutOptions": { "soundfader.layouts/pack": { "columns": "x".repeat(9000) } } }),
        json!({ "style": "knob" }),
        json!({ "styleOptions": { "soundfader.styles/inside": { "cap": null } } }),
    ] {
        let error = rig.call(window, "settings.update", patch).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidParams);
    }
    assert_eq!(rig.state()["settings"], settings);
}

/// 可能來自之後的版本；連選項的格式都不同時也不能弄丟，或擋住其他設定。
#[test]
fn 存檔有不認得的排法_原樣保留() {
    let options = json!({ "future": { "zones": [1, { "a": 2 }] } });
    let saved =
        json!({ "layout": "Future.2", "layoutOptions": options, "pinnedLayouts": ["Future.2"] });
    let mut rig = open_with_settings(saved);
    rig.run("settings.update", json!({ "step": 2 }));
    rig.run(
        "settings.update",
        json!({ "pinnedLayouts": ["Future.2", FILL] }),
    );
    let mut rig = rig.reopen();
    let settings = rig.state()["settings"].clone();
    assert_eq!(settings["step"], 2.0);
    assert_eq!(settings["layout"], "Future.2");
    assert_eq!(settings["layoutOptions"], options);
}

#[test]
fn 舊的版面檔沒有排法的內容_其他內容不變_之後存的重新開啟後維持() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    rig.add("music", "main");
    let main = rig.group("main");
    rig.run("group.update", json!({ "id": main, "folded": true }));
    let old = serde_json::to_value(rig.api.layout()).unwrap();
    assert_eq!(old["groups"][&main].get("layoutData"), None);
    assert_eq!(old.get("layoutShared"), None);

    let mut rig = Rig::open(Files {
        layout: serde_json::from_value(old).unwrap(),
        settings: rig.api.settings_file(),
        ..Files::default()
    });
    rig.start(MIXER);
    let group = rig.state()["groups"][&main].clone();
    assert_eq!(group["folded"], true);
    assert_eq!(group["layoutData"], json!({}));
    assert_eq!(rig.state()["layoutShared"], json!({}));

    let data = json!({ "x": 3, "sizes": { "vertical": [2, 7] } });
    rig.run(
        "group.arrange",
        json!({ "layout": "test.layouts/demo", "data": { &main: data }, "shared": ["區域"] }),
    );
    // 只換群組的內容時，共用的內容不變
    rig.run(
        "group.arrange",
        json!({ "layout": "test.layouts/demo", "data": { &main: data } }),
    );
    let mut rig = rig.reopen();
    rig.start(MIXER);
    assert_eq!(
        rig.state()["groups"][&main]["layoutData"],
        json!({ "test.layouts/demo": data })
    );
    assert_eq!(
        rig.state()["layoutShared"],
        json!({ "test.layouts/demo": ["區域"] })
    );
    let clear = json!({ "layout": "test.layouts/demo", "shared": null });
    rig.run("group.arrange", clear);
    assert_eq!(rig.state()["layoutShared"], json!({}));
}

#[test]
fn 關閉獨奏按鈕_解除所有獨奏() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let mic = rig.add("mic", "main");
    rig.add("music", "main");
    rig.run("fader.solo", json!({ "id": mic, "solo": true }));
    assert_eq!(rig.software[MIXER].values["music>main.mute"], on(true));

    rig.run("settings.update", json!({ "soloButton": false }));
    assert_eq!(rig.software[MIXER].values["music>main.mute"], on(false));
    let window = rig.window;
    assert!(
        rig.call(window, "fader.solo", json!({ "id": mic, "solo": true }))
            .is_err()
    );
}

fn meter(rig: &mut Rig, plugin: &str, items: &[(&str, f64)]) {
    let items = items
        .iter()
        .map(|(id, value)| MeterItem {
            id: (*id).to_owned(),
            value: Db(*value),
        })
        .collect();
    rig.api.meter(plugin, &Meter { items });
}

fn frame(rig: &Rig) -> (u32, Vec<f32>) {
    let mut bytes = Vec::new();
    assert!(rig.api.meter_frame(rig.window, &mut bytes));
    let (version, levels) = bytes.split_at(4);
    let (levels, rest) = levels.as_chunks::<4>();
    assert!(rest.is_empty());
    let levels = levels.iter().copied().map(f32::from_le_bytes).collect();
    (u32::from_le_bytes(version.try_into().unwrap()), levels)
}

/// 讓瀏覽器有左右兩個聲道的電平。
fn with_meters(rig: &mut Rig) {
    let software = rig.software.get_mut(APPS).unwrap();
    software.catalog.faders[0].meters = vec!["browser.l".to_owned(), "browser.r".to_owned()];
}

fn browser(rig: &mut Rig) -> String {
    let state = rig.state();
    let faders = state["faders"].as_object().unwrap();
    faders
        .values()
        .find(|fader| fader["defaultNames"] == json!(["browser"]))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn 訂閱即時音量_依對照表的順序送出且離線時歸零() {
    let mut rig = Rig::new();
    with_meters(&mut rig);
    rig.start(APPS);
    let id = browser(&mut rig);
    let table = rig.run(
        "meters.subscribe",
        json!({ "faders": [id], "format": "binary" }),
    );
    assert_eq!(
        table["columns"],
        json!([{ "id": id, "channel": 0 }, { "id": id, "channel": 1 }])
    );

    meter(&mut rig, APPS, &[("browser.r", -6.5), ("browser.l", -3.0)]);
    let (version, levels) = frame(&rig);
    assert_eq!(table["version"], version);
    assert_eq!(levels, [-3.0, -6.5]);

    rig.status(APPS, Connection::Offline);
    assert_eq!(frame(&rig).1, [f32::NEG_INFINITY; 2]);
}

#[test]
fn 推桿的電平改變_送出新的對照表且版本增加() {
    let mut rig = Rig::new();
    with_meters(&mut rig);
    rig.start(APPS);
    let id = browser(&mut rig);
    let table = rig.run("meters.subscribe", json!({ "faders": [id] }));
    rig.notes.clear();

    let software = rig.software.get_mut(APPS).unwrap();
    software.catalog.faders[0].meters.pop();
    rig.event(APPS, PluginEvent::Changed);

    let (_, method, next) = &rig.notes[0];
    assert_eq!(*method, "meters.table");
    assert!(next["version"].as_u64() > table["version"].as_u64());
    assert_eq!(next["columns"].as_array().unwrap().len(), 1);
}

#[test]
fn 來源有電平時開啟新增推桿_送出來源的電平() {
    let mut rig = Rig::new();
    let software = rig.software.get_mut(MIXER).unwrap();
    software.catalog.sources[0].meters = vec!["mic.l".to_owned(), "mic.r".to_owned()];
    rig.start(MIXER);
    let state = rig.state();
    assert_eq!(state["sources"][0]["meters"], 2);
    assert_eq!(state["sources"][1]["meters"], 0);

    let mic = format!("{MIXER}/mic");
    let table = rig.run(
        "meters.subscribe",
        json!({ "faders": [], "sources": [mic, format!("{MIXER}/music")], "format": "binary" }),
    );
    assert_eq!(
        table["columns"],
        json!([{ "id": mic, "channel": 0 }, { "id": mic, "channel": 1 }])
    );
    meter(&mut rig, MIXER, &[("mic.l", -20.0), ("mic.r", -12.0)]);
    assert_eq!(frame(&rig).1, [-20.0, -12.0]);
}

#[test]
fn 選項的項目有短名稱與關閉_介面取得文字與標記() {
    let mut rig = Rig::new();
    let software = rig.software.get_mut(APPS).unwrap();
    let items = &mut software.catalog.options[0].items;
    items[0].off = true;
    items[1].short_name = Some(Text::new("effect.short").into());
    rig.start(APPS);
    let items = &rig.state()["options"][format!("{APPS}/effect")]["items"];
    assert_eq!(
        (&items[0]["off"], &items[0]["shortName"]),
        (&json!(true), &Json::Null)
    );
    assert_eq!(
        (&items[1]["off"], &items[1]["shortName"]),
        (
            &json!(false),
            &json!({ "key": "effect.short", "plugin": APPS })
        )
    );
}

#[test]
fn 不能用的項目隱藏後_按訊息的按鈕重新顯示() {
    let mut rig = Rig::new();
    rig.start(APPS);
    let software = rig.software.get_mut(APPS).unwrap();
    software.unusable.insert("hall".to_owned());
    let id = format!("{APPS}/effect");
    let hidden = |rig: &mut Rig| rig.state()["options"][&id]["items"][1]["hidden"].clone();
    rig.run("option.set", json!({ "id": id, "item": "hall" }));
    assert_eq!(hidden(&mut rig), true);
    let message = rig.messages("option.failed").remove(0);
    assert_eq!(
        message["items"][0]["title"],
        json!({ "key": "option.item.hidden", "args": { "item": "hall" } })
    );
    let show = json!({ "id": message["id"], "button": "show" });
    let ai = rig.ai();
    let error = rig.call(ai, "message.act", show.clone()).unwrap_err();
    assert_eq!(error.code, ErrorCode::LocalOnly);
    assert_eq!(hidden(&mut rig), true);
    rig.run("message.act", show);
    assert_eq!(hidden(&mut rig), false);
    assert_eq!(rig.messages("option.failed")[0]["outcome"], "shown");
}

#[test]
fn 按鈕選了不能用的項目_同一則訊息可以重新顯示() {
    let mut rig = Rig::new();
    rig.start(APPS);
    let software = rig.software.get_mut(APPS).unwrap();
    software.unusable.insert("hall".to_owned());
    let option = format!("{APPS}/effect");
    let pad = rig.run(
        "pad.add",
        json!({
            "x": 0, "y": 0, "w": 1, "h": 1, "text": "音效", "mode": "tap",
            "actions": [{ "type": "option", "option": option, "item": "hall" }],
        }),
    );
    rig.run("pad.press", json!({ "id": pad["id"] }));
    let message = rig.messages("pad.failed").remove(0);
    assert_eq!(message["items"][0]["body"][1]["key"], "option.item.hidden");
    let show = json!({ "id": message["id"], "button": "show" });
    rig.run("message.act", show);
    assert_eq!(rig.state()["options"][&option]["items"][1]["hidden"], false);
}

#[test]
fn 選項的項目代表群組_只對應到自己插件的群組() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let options = &mut rig.software.get_mut(APPS).unwrap().catalog.options;
    let ids = ["speakers", "phones", "missing"];
    for (item, group) in options[0].items.iter_mut().zip(ids) {
        item.group = Some(group.to_owned());
    }
    rig.start(APPS);
    let speakers = rig.group("Speakers");
    let items = &rig.state()["options"][format!("{APPS}/effect")]["items"];
    assert_eq!(items[0]["group"], speakers);
    // 這是另一個插件的群組
    assert_eq!(items[1]["group"], Json::Null);
}

#[test]
fn 插件附上音量的顯示文字_讀到新的音量時更新且離線後清除() {
    let mut rig = Rig::new();
    rig.start(APPS);
    let id = browser(&mut rig);
    let read = |rig: &mut Rig, db: f64, display: Option<&str>| {
        let item = StateItem {
            id: "browser.volume".to_owned(),
            value: Value::Level(Db(db)),
            display: display.map(Into::into),
            reason: None,
        };
        let state = State {
            items: vec![item],
            ..State::default()
        };
        rig.event(APPS, PluginEvent::State(state));
        rig.state()["faders"][&id]["display"].clone()
    };
    assert_eq!(read(&mut rig, -6.0, Some("50%")), "50%");
    assert_eq!(read(&mut rig, -12.0, Some("25%")), "25%");
    assert_eq!(read(&mut rig, -20.0, None), Json::Null);
    assert_eq!(read(&mut rig, -6.0, Some("50%")), "50%");

    // 剛改音量、軟體還沒回報時，不能顯示上一個音量的文字
    let request = Request {
        id: 9_000,
        method: "fader.set".to_owned(),
        params: Some(json!({ "id": id, "db": -30.0 })),
    };
    let outputs = rig.api.handle(rig.window, request, rig.time);
    assert_eq!(rig.state()["faders"][&id]["display"], Json::Null);
    rig.perform(outputs);

    assert_eq!(read(&mut rig, -6.0, Some("50%")), "50%");
    rig.status(APPS, Connection::Offline);
    assert_eq!(rig.state()["faders"][&id]["display"], Json::Null);
}

#[test]
fn 查詢路由_插件回覆後才回答() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let mic = rig.add("mic", "main");
    let group = rig.group("main");
    let route = |source: &str| json!({ "group": group, "source": format!("{MIXER}/{source}") });
    let result = rig.run(
        "route.probe",
        json!({ "routes": [route("mic"), route("chat")] }),
    );
    assert_eq!(
        result["results"],
        json!([
            { "exists": true, "usedBy": mic },
            { "exists": false, "usedBy": null },
        ])
    );
}

/// `pairs` 是來源與輸出的聲道。
fn add_channels(rig: &mut Rig, source: &str, group: &str, pairs: &[(&str, &str)]) -> String {
    let group = rig.group(group);
    let pairs: Vec<Json> = pairs
        .iter()
        .map(|(from, to)| json!({ "from": from, "to": to }))
        .collect();
    let routes = json!([{ "source": format!("{MIXER}/{source}"), "channels": pairs }]);
    let added = rig.run("fader.add", json!({ "group": group, "routes": routes }));
    added["id"].as_str().unwrap().to_owned()
}

#[test]
fn 推桿用到第三聲道以後_名稱加上聲道且來源停止後不變() {
    let mut rig = Rig::new();
    let catalog = &mut rig.software.get_mut(MIXER).unwrap().catalog;
    catalog.sources[3].channels = ["1", "2", "3", "4"]
        .map(|id| Channel {
            id: id.to_owned(),
            name: id.into(),
        })
        .to_vec();
    rig.start(MIXER);
    let stereo = [("left", "left"), ("right", "right")];
    let first = add_channels(&mut rig, "mic", "main", &stereo);
    let next = add_channels(&mut rig, "chat", "main", &[("3", "left"), ("4", "right")]);
    let every = [("1", "left"), ("2", "right"), ("3", "left"), ("4", "right")];
    let every = add_channels(&mut rig, "chat", "phones", &every);
    let named = |channels: &str| json!([{ "key": "name.channels", "args": { "source": "chat", "channels": channels } }]);
    let names = |rig: &mut Rig, id: &str| rig.state()["faders"][id]["defaultNames"].clone();
    assert_eq!(names(&mut rig, &first), json!(["mic"]));
    assert_eq!(names(&mut rig, &next), named("3+4"));
    assert_eq!(names(&mut rig, &every), named("1–4"));

    rig.software
        .get_mut(MIXER)
        .unwrap()
        .catalog
        .sources
        .truncate(3);
    rig.event(MIXER, PluginEvent::Changed);
    assert_eq!(names(&mut rig, &next), named("3+4"));
}

#[test]
fn 啟用外部插件_交給主程式執行並在完成後回覆() {
    let mut rig = Rig::new();
    let window = rig.window;
    let params = json!({ "id": "test.external" });
    assert_eq!(rig.send(window, "plugin.enable", params), None);
    let (ticket, action) = rig.app.remove(0);
    assert_eq!(action, AppAction::EnablePlugin("test.external".to_owned()));

    let outputs = rig.api.finish(ticket, Ok(json!({})), rig.time);
    rig.perform(outputs);
    assert_eq!(rig.replies.len(), 1);
    assert!(rig.api.settings_file().plugins.contains("test.external"));
}

#[test]
fn 停用插件_先恢復獨奏造成的靜音再停用() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let mic = rig.add("mic", "main");
    rig.add("music", "main");
    rig.run("fader.solo", json!({ "id": mic, "solo": true }));

    let window = rig.window;
    rig.send(window, "plugin.disable", json!({ "id": MIXER }));
    assert_eq!(rig.software[MIXER].values["music>main.mute"], on(false));
    rig.event(MIXER, PluginEvent::Stopped(Phase::Disabled));
    let state = rig.state();
    assert_eq!(state["plugins"][MIXER]["state"], "disabled");
    assert_eq!(state["faders"], json!({}));
}

#[test]
fn 結束程式_解除獨奏() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let mic = rig.add("mic", "main");
    rig.add("music", "main");
    rig.run("fader.solo", json!({ "id": mic, "solo": true }));

    let outputs = rig.api.shutdown(rig.time);
    rig.perform(outputs);
    assert_eq!(rig.software[MIXER].values["music>main.mute"], on(false));
}

#[test]
fn 還原獨奏的設定還沒確認_插件還不能關閉() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let mic = rig.add("mic", "main");
    rig.add("music", "main");
    rig.run("fader.solo", json!({ "id": mic, "solo": true }));
    assert!(rig.api.is_settled(MIXER));

    let outputs = rig.api.shutdown(rig.time);
    assert!(!rig.api.is_settled(MIXER));
    rig.perform(outputs);
    assert!(rig.api.is_settled(MIXER));
}

#[test]
fn 替總推桿選圖示_群組跟著換_取消後都用插件的圖示() {
    let mut rig = Rig::new();
    let mut catalog = self::core::mixer().catalog;
    catalog.groups[0].icon = Some("speaker".to_owned());
    rig.software.get_mut(MIXER).unwrap().catalog = catalog;
    rig.start(MIXER);
    let group = rig.group("main");
    let icons = |rig: &mut Rig| {
        let state = rig.state();
        ["groups", "faders"].map(|kind| state[kind][&group]["icon"].clone())
    };
    let offered = json!({ "plugin": MIXER, "id": "speaker" });
    assert_eq!(icons(&mut rig), [offered.clone(), offered.clone()]);

    rig.run("fader.update", json!({ "id": group, "icon": "headphones" }));
    let chosen = json!({ "builtin": "headphones" });
    assert_eq!(icons(&mut rig), [chosen.clone(), chosen]);

    rig.run("fader.update", json!({ "id": group, "icon": null }));
    assert_eq!(icons(&mut rig), [offered.clone(), offered]);
}

#[test]
fn 單獨指定推桿的樣式_改全部推桿時不變_重新開啟後維持_不正確的拒絕() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let knob = "soundfader.styles/knob";
    let master = rig.state()["faders"][&music]["group"].clone();
    for id in [&json!(music), &master] {
        rig.run("fader.update", json!({ "id": id, "style": knob }));
    }
    rig.run(
        "settings.update",
        json!({ "style": "soundfader.styles/meter" }),
    );
    let mut rig = rig.reopen();
    let master = master.as_str().unwrap();
    for id in [music.as_str(), master] {
        assert_eq!(rig.state()["faders"][id]["style"], knob);
    }

    // 插件不在時也保留；格式不對的不能存
    let missing = "com.example.gone/neon";
    rig.run("fader.update", json!({ "id": music, "style": missing }));
    let window = rig.window;
    for style in ["knob", "", "soundfader.styles/Knob!"] {
        let error = rig.call(
            window,
            "fader.update",
            json!({ "id": music, "style": style }),
        );
        assert_eq!(error.unwrap_err().code, ErrorCode::InvalidParams, "{style}");
    }
    assert_eq!(rig.state()["faders"][&music]["style"], missing);
    rig.run("fader.update", json!({ "id": music, "style": null }));
    assert_eq!(rig.state()["faders"][&music]["style"], Json::Null);
    assert_eq!(rig.state()["faders"][master]["style"], knob);
}
