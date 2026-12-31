//! 編輯版面時逐步復原。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::{Client, ConnectionId, ErrorCode};
use support::{core::db, *};

const GRID: &str = "soundfader.layouts/grid";

/// 還沒進入編輯版面，這時的修改不算步驟。
fn ready() -> Rig {
    let mut rig = Rig::new();
    rig.start(MIXER);
    rig
}

fn editing() -> Rig {
    let mut rig = ready();
    rig.run("edit.begin", json!({}));
    rig
}

/// 使用者的一個動作：和前一個動作分成不同步。
fn act(rig: &mut Rig, method: &str, params: Json) -> Json {
    rig.run("edit.step", json!({}));
    rig.run(method, params)
}

fn undo(rig: &mut Rig) -> Json {
    rig.run("edit.undo", json!({}))["status"].clone()
}

fn steps(rig: &mut Rig) -> u64 {
    rig.state()["undoSteps"].as_u64().unwrap()
}

fn accept(rig: &mut Rig, ai: ConnectionId, method: &str, params: Json) -> Json {
    let ops = json!({ "ops": [{ "method": method, "params": params }] });
    let pending = rig.call(ai, "changes.apply", ops).unwrap();
    let act = json!({ "id": pending["message"], "button": "accept" });
    rig.run("message.act", act);
    let mut applied = rig.messages("change.applied");
    applied.sort_by_key(|message| message["id"].as_str().map(|id| (id.len(), id.to_owned())));
    applied.pop().unwrap()
}

/// 除了步數以外，畫面看到的版面與設定。
fn shown(rig: &mut Rig) -> Json {
    let mut state = rig.state();
    for name in ["rev", "undoSteps", "messages"] {
        state.as_object_mut().unwrap().remove(name);
    }
    state
}

#[test]
fn 編輯版面的每一種修改_逐步復原到開始前() {
    let mut rig = ready();
    let music = rig.add("music", "main");
    let mic = rig.add("mic", "main");
    let web = rig.add("web", "main");
    rig.unlink("web>main");
    let group = rig.group("main");
    let pad = rig.mute_pad(0, &music);
    rig.run("edit.begin", json!({}));

    let edits = [
        ("fader.update", json!({ "id": music, "name": "音樂" })),
        ("fader.update", json!({ "id": music, "color": "#112233" })),
        ("fader.update", json!({ "id": music, "icon": "star" })),
        ("fader.update", json!({ "id": music, "title": "icon" })),
        (
            "fader.update",
            json!({ "id": music, "style": "soundfader.styles/knob" }),
        ),
        ("fader.update", json!({ "id": music, "hidden": true })),
        ("fader.update", json!({ "id": mic, "locked": true })),
        (
            "fader.update",
            json!({ "id": mic, "source": format!("{MIXER}/chat") }),
        ),
        (
            "fader.order",
            json!({ "group": group, "ids": [mic, music] }),
        ),
        ("group.update", json!({ "id": group, "name": "主要" })),
        ("group.update", json!({ "id": group, "hidden": true })),
        ("group.update", json!({ "id": group, "folded": true })),
        (
            "group.arrange",
            json!({ "layout": GRID, "data": { group.clone(): { "x": 1, "w": 3 } }, "shared": { "gap": 2 } }),
        ),
        (
            "pad.update",
            json!({ "id": pad, "text": "開會", "style": { "color": "#ffffff" } }),
        ),
        (
            "pad.place",
            json!({ "pads": [{ "id": pad, "x": 2, "y": 1 }] }),
        ),
        ("pad.add", mute_pad(0, &mic)),
        ("pad.remove", json!({ "id": pad })),
        ("fader.remove", json!({ "id": web })),
        ("settings.update", json!({ "layout": GRID })),
        (
            "settings.update",
            json!({ "layoutOptions": { GRID: { "columns": 6 } } }),
        ),
        (
            "settings.update",
            json!({ "layoutOptions": { "soundfader.layouts/list": { "side": "right", "listWidth": 240 } } }),
        ),
    ];
    let mut history = Vec::new();
    for (method, params) in edits {
        history.push(shown(&mut rig));
        act(&mut rig, method, params);
        assert_eq!(steps(&mut rig), history.len() as u64, "{method}");
    }
    while let Some(before) = history.pop() {
        assert_eq!(undo(&mut rig), "done");
        assert_eq!(shown(&mut rig), before, "第 {} 步", history.len());
    }
    assert_eq!(steps(&mut rig), 0);
    assert_eq!(undo(&mut rig), "nothing");
}

#[test]
fn 同一個動作連續送出的修改_合併成一步() {
    let mut rig = ready();
    let music = rig.add("music", "main");
    rig.run("edit.begin", json!({}));
    for name in ["音", "音樂", "音樂台"] {
        rig.run("fader.update", json!({ "id": music, "name": name }));
        // 輸入期間音量被別處改變，不能把輸入拆開
        rig.event(MIXER, change("music>main.left", -20.0 - name.len() as f64));
    }
    act(
        &mut rig,
        "fader.update",
        json!({ "id": music, "color": "#112233" }),
    );
    assert_eq!(steps(&mut rig), 2);
    undo(&mut rig);
    assert_eq!(rig.state()["faders"][&music]["name"], "音樂台");
    undo(&mut rig);
    assert_eq!(rig.state()["faders"][&music]["name"], Json::Null);
}

#[test]
fn 沒有實際改變_不留紀錄() {
    let mut rig = ready();
    let music = rig.add("music", "main");
    let group = rig.group("main");
    rig.run("edit.begin", json!({}));
    act(
        &mut rig,
        "fader.update",
        json!({ "id": music, "name": null }),
    );
    act(
        &mut rig,
        "fader.order",
        json!({ "group": group, "ids": [music] }),
    );
    // 不屬於版面的設定
    act(
        &mut rig,
        "settings.update",
        json!({ "step": 2, "fineStep": 0.2 }),
    );
    act(&mut rig, "fader.set", json!({ "id": music, "db": -20 }));
    assert_eq!(steps(&mut rig), 0);
    // 改了又改回來
    act(
        &mut rig,
        "fader.update",
        json!({ "id": music, "name": "音樂" }),
    );
    rig.run("fader.update", json!({ "id": music, "name": null }));
    assert_eq!(steps(&mut rig), 0);
}

#[test]
fn 復原版面_音量靜音與獨奏維持編輯期間調過的() {
    let mut rig = editing();
    let music = rig.add("music", "main");
    let mic = rig.add("mic", "main");
    act(
        &mut rig,
        "fader.update",
        json!({ "id": music, "name": "音樂" }),
    );
    rig.run("fader.set", json!({ "id": music, "db": -20 }));
    rig.run("fader.mute", json!({ "id": music, "mute": true }));
    rig.run("fader.solo", json!({ "id": mic, "solo": true }));
    undo(&mut rig);
    let state = rig.state();
    assert_eq!(state["faders"][&music]["name"], Json::Null);
    assert_eq!(state["faders"][&music]["db"], -20.0);
    assert_eq!(state["faders"][&music]["mute"], true);
    assert_eq!(state["faders"][&mic]["solo"], true);
}

fn change(item: &str, value: f64) -> sf_core::PluginEvent {
    let mut software = self::core::mixer();
    software.values.insert(item.to_owned(), db(value));
    let request = sf_protocol::Watch {
        items: vec![item.to_owned()],
        meters: Vec::new(),
    };
    let effect = sf_core::Effect::Watch {
        plugin: MIXER.to_owned(),
        request,
    };
    software.answer(effect).remove(0)
}

#[test]
fn 刪除推桿後軟體的音量改變_復原時不寫回刪除前的音量() {
    let mut rig = editing();
    let music = rig.add("music", "main");
    rig.unlink("music>main");
    act(&mut rig, "fader.remove", json!({ "id": music }));
    rig.relink();
    let software = rig.software.get_mut(MIXER).unwrap();
    for side in ["left", "right"] {
        let item = format!("music>main.{side}");
        if software.values.contains_key(&item) {
            software.values.insert(item, db(-30.0));
        }
    }
    let values = rig.software[MIXER].values.clone();
    undo(&mut rig);
    assert_eq!(rig.software[MIXER].values, values);
    assert_eq!(rig.state()["faders"][&music]["db"], -30.0);
}

#[test]
fn 之後被AI改過的部分不覆蓋_整筆都被改過時退回前一筆() {
    let mut rig = editing();
    let music = rig.add("music", "main");
    act(
        &mut rig,
        "fader.update",
        json!({ "id": music, "name": "音樂" }),
    );
    act(
        &mut rig,
        "fader.update",
        json!({ "id": music, "color": "#112233" }),
    );
    let ai = rig.ai();
    accept(
        &mut rig,
        ai,
        "fader.update",
        json!({ "id": music, "color": "#445566" }),
    );

    assert_eq!(undo(&mut rig), "done");
    let fader = rig.state()["faders"][&music].clone();
    assert_eq!(fader["color"], "#445566");
    assert_eq!(fader["name"], Json::Null);
}

#[test]
fn 輸入到一半AI改了別的_復原輸入不會動到AI的改動() {
    let mut rig = editing();
    let music = rig.add("music", "main");
    rig.run("edit.step", json!({}));
    rig.run("fader.update", json!({ "id": music, "name": "音" }));
    let ai = rig.ai();
    accept(
        &mut rig,
        ai,
        "fader.update",
        json!({ "id": music, "color": "#445566" }),
    );
    rig.run("fader.update", json!({ "id": music, "name": "音樂" }));
    undo(&mut rig);
    undo(&mut rig);
    let fader = rig.state()["faders"][&music].clone();
    assert_eq!(fader["name"], Json::Null);
    assert_eq!(fader["color"], "#445566");
}

#[test]
fn 原本的位置被使用_說明後保留紀錄並可退回更早的_空出後再復原() {
    let mut rig = editing();
    let music = rig.add("music", "main");
    let pad = rig.mute_pad(0, &music);
    act(
        &mut rig,
        "fader.update",
        json!({ "id": music, "name": "音樂" }),
    );
    act(
        &mut rig,
        "fader.update",
        json!({ "id": music, "color": "#112233" }),
    );
    act(&mut rig, "pad.remove", json!({ "id": pad }));
    let ai = rig.ai();
    let applied = accept(&mut rig, ai, "pad.add", mute_pad(0, &music));

    let window = rig.window;
    let error = rig.call(window, "edit.undo", json!({})).unwrap_err();
    assert_eq!(error.code, ErrorCode::Conflict);
    let before = steps(&mut rig);
    assert_eq!(undo(&mut rig), "done");
    assert_ne!(rig.state()["faders"][&music]["color"], "#112233");
    assert_eq!(steps(&mut rig), before - 1);

    let take_back = json!({ "id": applied["id"], "button": "undo" });
    rig.run("message.act", take_back);
    assert_eq!(undo(&mut rig), "done");
    assert!(rig.state()["pads"][&pad].is_object());
    assert_eq!(rig.state()["faders"][&music]["name"], "音樂");
}

#[test]
fn 變更來源後再新增原本的路由_依序復原後新增的不留下() {
    let mut rig = ready();
    let mic = rig.add("mic", "main");
    let group = rig.group("main");
    rig.run("edit.begin", json!({}));
    let source = |id: &str| format!("{MIXER}/{id}");
    act(
        &mut rig,
        "fader.update",
        json!({ "id": mic, "source": source("web") }),
    );
    let new = json!({ "group": group, "source": source("mic") });
    let added = act(&mut rig, "fader.add", new)["id"].clone();
    let added = added.as_str().unwrap();

    assert_eq!(undo(&mut rig), "done");
    assert_eq!(rig.state()["faders"][added]["hidden"], true);
    assert_eq!(undo(&mut rig), "done");
    let state = rig.state();
    assert_eq!(state["faders"][&mic]["source"], source("mic"));
    assert_eq!(state["faders"][&mic]["db"], -12.0);
    assert_eq!(state["faders"][added], Json::Null);
}

#[test]
fn 路由已經有別的推桿_不能放回刪除的推桿() {
    let mut rig = ready();
    let music = rig.add("music", "main");
    rig.run("edit.begin", json!({}));
    rig.unlink("music>main");
    act(&mut rig, "fader.remove", json!({ "id": music }));
    let group = rig.group("main");
    let ai = rig.ai();
    let source = format!("{MIXER}/music");
    accept(
        &mut rig,
        ai,
        "fader.add",
        json!({ "group": group, "source": source, "name": "新的" }),
    );
    let window = rig.window;
    // 只剩這一步時，每次都說明原因
    for _ in 0..2 {
        let error = rig.call(window, "edit.undo", json!({})).unwrap_err();
        assert_eq!(error.code, ErrorCode::Conflict);
        assert_eq!(steps(&mut rig), 1);
    }
}

#[test]
fn 視窗的步驟很多_AI還沒決定的改動仍可復原_彼此不會復原對方的() {
    let mut rig = ready();
    let music = rig.add("music", "main");
    let ai = rig.ai();
    let applied = accept(
        &mut rig,
        ai,
        "fader.update",
        json!({ "id": music, "color": "#445566" }),
    );
    rig.run("edit.begin", json!({}));
    for number in 0..60 {
        act(
            &mut rig,
            "fader.update",
            json!({ "id": music, "name": format!("音樂 {number}") }),
        );
    }
    assert_eq!(steps(&mut rig), 60);

    let step = act(&mut rig, "pad.add", mute_pad(0, &music));
    act(&mut rig, "pad.remove", step.clone());
    for id in 1..500 {
        let undo = json!({ "undo": format!("u{id}") });
        if let Ok(result) = rig.call(ai, "changes.undo", undo) {
            let message = json!({ "id": result["message"], "button": "reject" });
            rig.run("message.act", message);
        }
    }
    assert_eq!(steps(&mut rig), 62);
    for _ in 0..62 {
        assert_eq!(undo(&mut rig), "done");
    }
    assert_eq!(undo(&mut rig), "nothing");
    assert_eq!(rig.state()["faders"][&music]["color"], "#445566");
    rig.run(
        "message.act",
        json!({ "id": applied["id"], "button": "undo" }),
    );
    assert_ne!(rig.state()["faders"][&music]["color"], "#445566");
}

#[test]
fn AI還沒決定的改動超過20筆_沒有在編輯時刪除的場景仍可復原() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let pad = rig.run("pad.add", mute_pad(0, &music))["id"].clone();
    let ai = rig.ai();
    for number in 0..21 {
        accept(
            &mut rig,
            ai,
            "fader.update",
            json!({ "id": music, "name": format!("AI {number}") }),
        );
    }
    let undo = rig.run("pad.remove", json!({ "id": pad }));
    rig.run("changes.undo", undo);
    assert!(rig.state()["pads"][pad.as_str().unwrap()].is_object());
}

#[test]
fn 刪除的復原與逐步復原是同一筆_不能復原兩次() {
    let mut rig = ready();
    let music = rig.add("music", "main");
    rig.run("edit.begin", json!({}));
    act(
        &mut rig,
        "fader.update",
        json!({ "id": music, "name": "音樂" }),
    );
    rig.unlink("music>main");
    let removed = act(&mut rig, "fader.remove", json!({ "id": music }));
    rig.run("changes.undo", removed.clone());
    assert_eq!(steps(&mut rig), 1);
    assert_eq!(rig.state()["faders"][&music]["name"], "音樂");
    let window = rig.window;
    let error = rig.call(window, "changes.undo", removed).unwrap_err();
    assert_eq!(error.code, ErrorCode::NotFound);

    let removed = act(&mut rig, "fader.remove", json!({ "id": music }));
    undo(&mut rig);
    let error = rig.call(window, "changes.undo", removed).unwrap_err();
    assert_eq!(error.code, ErrorCode::NotFound);
}

#[test]
fn 復原新增後再新增_不沿用用過的識別碼() {
    let mut rig = editing();
    let music = rig.add("music", "main");
    let first = act(&mut rig, "pad.add", mute_pad(0, &music));
    undo(&mut rig);
    let second = act(&mut rig, "pad.add", mute_pad(0, &music));
    assert_ne!(first["id"], second["id"]);
}

#[test]
fn 離開編輯或重新載入畫面_步驟保留到程式關閉_再進編輯才能退回() {
    let mut rig = ready();
    let music = rig.add("music", "main");
    rig.run("edit.begin", json!({}));
    for name in ["音樂", "歌"] {
        act(
            &mut rig,
            "fader.update",
            json!({ "id": music, "name": name }),
        );
    }
    rig.run("edit.end", json!({}));
    assert_eq!(steps(&mut rig), 2);
    assert_eq!(undo(&mut rig), "nothing");
    // 沒有在編輯時的修改不算步驟
    rig.run("fader.update", json!({ "id": music, "color": "#112233" }));
    assert_eq!(steps(&mut rig), 2);

    rig.run("edit.begin", json!({}));
    assert_eq!(undo(&mut rig), "done");
    assert_eq!(rig.state()["faders"][&music]["name"], "音樂");
    let outputs = rig.api.disconnect(rig.window, rig.time);
    rig.perform(outputs);
    rig.window = rig.api.connect(Client::Window).unwrap();
    assert_eq!(undo(&mut rig), "nothing");
    rig.run("edit.begin", json!({}));
    assert_eq!(undo(&mut rig), "done");
    let fader = rig.state()["faders"][&music].clone();
    assert_eq!(fader["name"], Json::Null);
    assert_eq!(fader["color"], "#112233");
    // 只留在記憶體
    assert!(rig.session.undo.is_empty());
}

#[test]
fn 離開編輯後改過的部分_再進編輯復原時不覆蓋() {
    let mut rig = editing();
    let music = rig.add("music", "main");
    act(
        &mut rig,
        "fader.update",
        json!({ "id": music, "color": "#112233" }),
    );
    act(
        &mut rig,
        "fader.update",
        json!({ "id": music, "name": "音樂" }),
    );
    rig.run("edit.end", json!({}));
    rig.run("fader.update", json!({ "id": music, "name": "歌" }));
    rig.run("edit.begin", json!({}));
    // 名稱那一步已經沒有內容可以還原，退回更早的
    assert_eq!(undo(&mut rig), "done");
    let fader = rig.state()["faders"][&music].clone();
    assert_eq!(fader["name"], "歌");
    assert_ne!(fader["color"], "#112233");
}

#[test]
fn 離開編輯再進入_同一支推桿的修改分成不同步() {
    let mut rig = editing();
    let music = rig.add("music", "main");
    rig.run("fader.update", json!({ "id": music, "name": "音樂" }));
    let before = steps(&mut rig);
    rig.run("edit.end", json!({}));
    rig.run("edit.begin", json!({}));
    rig.run("fader.update", json!({ "id": music, "name": "歌" }));
    assert_eq!(steps(&mut rig), before + 1);
}

#[test]
fn 外部連線_不能復原編輯版面的步驟() {
    let mut rig = editing();
    rig.add("music", "main");
    let ai = rig.ai();
    let error = rig.call(ai, "edit.undo", json!({})).unwrap_err();
    assert_eq!(error.code, ErrorCode::LocalOnly);
}

#[test]
fn 修改來源的外觀_沒有自己設定的推桿一起改變_可以復原() {
    let mut rig = ready();
    let speakers = rig.add("music", "main");
    let phones = rig.add("music", "phones");
    let mic = rig.add("mic", "main");
    rig.run("fader.update", json!({ "id": phones, "name": "耳機音樂" }));
    let before = shown(&mut rig);
    rig.run("edit.begin", json!({}));
    let source = format!("{MIXER}/music");
    let look = json!({
        "id": source, "name": "音樂", "color": "#112233", "icon": "star", "title": "icon",
    });
    act(&mut rig, "source.update", look);

    let faders = rig.state()["faders"].clone();
    assert_eq!(faders[&speakers]["name"], "音樂");
    assert_eq!(faders[&phones]["name"], "耳機音樂");
    assert_eq!(faders[&mic]["name"], Json::Null);
    for id in [&speakers, &phones] {
        assert_eq!(faders[id]["color"], "#112233");
        assert_eq!(faders[id]["icon"], json!({ "builtin": "star" }));
        assert_eq!(faders[id]["title"], "icon");
    }

    assert_eq!(undo(&mut rig), "done");
    assert_eq!(shown(&mut rig), before);
}

#[test]
fn AI修改來源_說明列出原本與新的名稱_沒有的來源與錯的欄位拒絕() {
    let mut rig = ready();
    let music = rig.add("music", "main");
    let ai = rig.ai();
    let ops = json!({ "ops": [{
        "method": "source.update",
        "params": { "id": format!("{MIXER}/music"), "name": "音樂" },
    }]});
    let items = rig.call(ai, "changes.preview", ops).unwrap()["items"].clone();
    assert_eq!(
        items,
        json!([{
            "title": {
                "key": "change.source.update",
                "args": { "source": "music", "id": format!("{MIXER}/music") },
            },
            "body": [{ "key": "field.name", "args": { "value": "音樂" } }],
            "target": { "type": "fader", "id": music },
        }])
    );
    let window = rig.window;
    for (params, code) in [
        (
            json!({ "id": format!("{MIXER}/nothing"), "name": "x" }),
            ErrorCode::NotFound,
        ),
        (
            json!({ "id": format!("{MIXER}/music"), "hidden": true }),
            ErrorCode::InvalidParams,
        ),
        (
            json!({ "id": format!("{MIXER}/music"), "color": "red" }),
            ErrorCode::InvalidParams,
        ),
    ] {
        let error = rig.call(window, "source.update", params.clone());
        assert_eq!(error.unwrap_err().code, code, "{params}");
    }
}

#[test]
fn 取消自訂名稱_說明寫出之後看得到的名稱() {
    let mut rig = ready();
    let music = rig.add("music", "main");
    let state = rig.state();
    let master = state["groups"][&state["faders"][&music]["group"].as_str().unwrap()]["faders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|id| state["faders"][id.as_str().unwrap()]["master"] == true)
        .unwrap()
        .clone();
    let source = json!(format!("{MIXER}/music"));
    let ai = rig.ai();
    for (method, id, visible) in [
        ("source.update", &source, json!("music")),
        // 推桿沒有自己的名稱時，顯示來源的
        ("fader.update", &json!(music), json!("來源的名稱")),
        ("fader.update", &master, json!({ "key": "master" })),
    ] {
        rig.run(method, json!({ "id": id, "name": "自訂" }));
        let ops = json!({ "ops": [{ "method": method, "params": { "id": id, "name": null } }] });
        let items = rig.call(ai, "changes.preview", ops).unwrap()["items"].clone();
        assert_eq!(
            items[0]["body"],
            json!([{ "key": "field.name", "args": { "value": visible } }]),
            "{items}"
        );
        // 總推桿的標題是「輸出的總輸出」，沒有自己的名稱
        let is_named = items[0]["title"].to_string().contains("自訂");
        assert_eq!(is_named, *id != master, "{items}");
        rig.run(
            "source.update",
            json!({ "id": source, "name": "來源的名稱" }),
        );
    }
}
