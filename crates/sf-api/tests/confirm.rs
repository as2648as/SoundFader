//! 外部連線的調整等插件確認後才回報，沒有生效時說明是哪幾項與原因。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::{ConnectionId, ErrorCode, Output, PluginRequest, Request};
use sf_core::PluginEvent;
use sf_protocol::Connection;
use support::{core, *};

const LEFT: &str = "music>main.left";

fn level(id: &str, db: f64) -> Json {
    json!({ "method": "fader.set", "params": { "id": id, "db": db } })
}

fn mute(id: &str) -> Json {
    json!({ "method": "fader.mute", "params": { "id": id, "mute": true } })
}

fn choose(item: &str) -> Json {
    let id = format!("{APPS}/effect");
    let items = json!([{ "option": id, "item": item }]);
    let function = json!({ "type": "set", "items": items });
    json!({ "method": "function.run", "params": { "function": function } })
}

fn rename(id: &str, name: &str) -> Json {
    json!({ "method": "fader.update", "params": { "id": id, "name": name } })
}

fn apply(rig: &mut Rig, ai: ConnectionId, ops: Json) -> Option<Json> {
    let result = rig.send(ai, "changes.apply", json!({ "ops": ops }));
    result.map(Result::unwrap)
}

fn late(rig: &mut Rig) -> Option<Json> {
    rig.late_reply().map(Result::unwrap)
}

fn accept(rig: &mut Rig, message: &Json) {
    let act = json!({ "id": message, "button": "accept" });
    rig.run("message.act", act);
}

/// 音樂與麥克風的推桿，以及 AI 的連線。
fn panel() -> (Rig, String, String, ConnectionId) {
    let mut rig = Rig::new();
    rig.start(MIXER);
    rig.start(APPS);
    let music = rig.add("music", "main");
    let mic = rig.add("mic", "main");
    let ai = rig.ai();
    (rig, music, mic, ai)
}

fn refuse(rig: &mut Rig, sides: [&str; 2]) {
    let software = rig.software.get_mut(MIXER).unwrap();
    software.refused = sides.map(str::to_owned).into();
}

#[test]
fn 插件確認音量_靜音與選項後_才回報已套用() {
    let (mut rig, music, mic, ai) = panel();
    for plugin in [MIXER, APPS] {
        rig.pause(plugin);
    }
    let ops = json!([level(&music, -20.0), mute(&mic), choose("hall")]);
    assert_eq!(apply(&mut rig, ai, ops), None);
    rig.resume(MIXER);
    assert_eq!(late(&mut rig), None);
    rig.resume(APPS);
    let applied = late(&mut rig).unwrap();
    assert_eq!(applied["status"], "applied");
    assert_eq!(applied["failed"], Json::Null);

    let undo = json!({ "undo": applied["undo"] });
    assert_eq!(
        rig.call(ai, "changes.undo", undo),
        Ok(json!({ "status": "done" }))
    );
    assert_eq!(rig.software[MIXER].values[LEFT], core::db(-6.0));
}

#[test]
fn 插件沒有回覆而重新啟動_回報沒有生效_恢復後維持原本的音量() {
    let (mut rig, music, _, ai) = panel();
    rig.pause(MIXER);
    assert_eq!(apply(&mut rig, ai, json!([level(&music, -20.0)])), None);
    rig.restart(MIXER);
    let failed = late(&mut rig).unwrap();
    assert_eq!(failed["status"], "failed");
    assert_eq!(failed["undo"], Json::Null);
    let item = &failed["failed"][0];
    assert_eq!(
        (&item["op"], &item["target"], &item["code"]),
        (&json!(0), &json!(music), &json!("offline"))
    );
    assert_eq!(rig.state()["faders"][&music]["db"], -6.0);
    rig.start(MIXER);
    assert_eq!(rig.state()["faders"][&music]["db"], -6.0);
    assert_eq!(rig.software[MIXER].values[LEFT], core::db(-6.0));
}

#[test]
fn 插件離線或重新啟動時調整_馬上回報是第幾項且都不改變() {
    for connection in [Connection::Offline, Connection::Restarting] {
        let (mut rig, music, _, ai) = panel();
        rig.status(MIXER, connection);
        let ops = json!({ "ops": [choose("hall"), level(&music, -20.0)] });
        let error = rig.call(ai, "changes.apply", ops).unwrap_err();
        assert_eq!(error.code, ErrorCode::Offline);
        assert_eq!(error.target.as_deref(), Some("1"));
        assert_eq!(rig.state()["faders"][&music]["db"], -6.0);
        assert_eq!(rig.software[APPS].values["effect"], core::choice("off"));
    }
}

#[test]
fn 一部分被插件拒絕_列出那一項與原因_其他的可以復原() {
    let (mut rig, music, mic, ai) = panel();
    refuse(&mut rig, [LEFT, "music>main.right"]);
    let ops = json!([level(&mic, -20.0), level(&music, -20.0)]);
    let result = apply(&mut rig, ai, ops).unwrap();
    assert_eq!(result["status"], "failed");
    let failed = result["failed"].as_array().unwrap();
    assert_eq!(failed.len(), 1, "{result}");
    assert_eq!(failed[0]["op"], 1);
    assert_eq!(failed[0]["target"], json!(music));
    assert_eq!(failed[0]["code"], "failed");
    assert_eq!(
        failed[0]["reason"],
        json!({ "key": "error.refused", "plugin": MIXER })
    );
    let state = rig.state();
    assert_eq!(state["faders"][&mic]["db"], -20.0);
    assert_eq!(state["faders"][&music]["db"], -6.0);

    rig.call(ai, "changes.undo", json!({ "undo": result["undo"] }))
        .unwrap();
    assert_eq!(rig.state()["faders"][&mic]["db"], -12.0);
}

#[test]
fn 全部沒有生效_下次復原的是先前成功的改動() {
    let (mut rig, music, mic, ai) = panel();
    apply(&mut rig, ai, json!([level(&mic, -20.0)])).unwrap();
    refuse(&mut rig, [LEFT, "music>main.right"]);
    let failed = apply(&mut rig, ai, json!([level(&music, -20.0)])).unwrap();
    assert_eq!(failed["undo"], Json::Null);
    rig.call(ai, "changes.undo", json!({})).unwrap();
    assert_eq!(rig.state()["faders"][&mic]["db"], -12.0);
}

#[test]
fn 插件一直不回答_等候後回報沒有生效() {
    let (mut rig, music, _, ai) = panel();
    let software = rig.software.get_mut(MIXER).unwrap();
    software.stuck = [LEFT, "music>main.right", "music>main.mute"]
        .map(str::to_owned)
        .into();
    for op in [level(&music, -20.0), mute(&music)] {
        assert_eq!(apply(&mut rig, ai, json!([op])), None);
        rig.wait(5_000);
        let failed = late(&mut rig).unwrap();
        assert_eq!(failed["failed"][0]["code"], "failed", "{failed}");
        assert_eq!(failed["failed"][0]["reason"], Json::Null);
    }
}

#[test]
fn 確認前使用者調整同一支推桿_回報被改掉() {
    let (mut rig, music, _, ai) = panel();
    rig.pause(MIXER);
    apply(&mut rig, ai, json!([level(&music, -20.0)]));
    rig.run("fader.set", json!({ "id": music, "db": -3 }));
    assert_eq!(late(&mut rig).unwrap()["failed"][0]["code"], "conflict");
    rig.resume(MIXER);
    assert_eq!(rig.state()["faders"][&music]["db"], -3.0);
}

#[test]
fn 同一批後面的操作改掉前面的_只看最後的值() {
    let (mut rig, music, _, ai) = panel();
    let ops = json!([level(&music, -20.0), level(&music, -30.0)]);
    assert_eq!(apply(&mut rig, ai, ops).unwrap()["status"], "applied");
    assert_eq!(rig.state()["faders"][&music]["db"], -30.0);
}

#[test]
fn 音量已經是要求的值_不必等插件() {
    let (mut rig, music, _, ai) = panel();
    rig.pause(MIXER);
    let applied = apply(&mut rig, ai, json!([level(&music, -6.0)])).unwrap();
    assert_eq!(applied["status"], "applied");
}

#[test]
fn 套用場景時有軟體離線_列出沒有套用的推桿() {
    let (mut rig, music, _, ai) = panel();
    let state = rig.state();
    let faders = state["faders"].as_object().unwrap();
    let browser = faders
        .values()
        .find(|it| it["defaultNames"][0] == "browser");
    let browser = browser.unwrap()["id"].as_str().unwrap().to_owned();
    let scene = rig.capture();
    rig.run("fader.set", json!({ "id": music, "db": -30 }));
    rig.status(APPS, Connection::Offline);
    let ops = json!([{ "method": "function.run", "params": { "function": scene } }]);
    let result = apply(&mut rig, ai, ops).unwrap();
    assert_eq!(result["status"], "failed");
    let failed = result["failed"].as_array().unwrap();
    assert!(failed.iter().any(|item| item["target"] == *browser));
    assert!(failed.iter().all(|item| item["target"] != *music));
    assert_eq!(rig.state()["faders"][&music]["db"], -6.0);
}

#[test]
fn 套用場景時程式沒有開啟_不算沒有生效() {
    let (mut rig, music, _, ai) = panel();
    let scene = rig.capture();
    rig.run("fader.set", json!({ "id": music, "db": -30 }));
    let software = rig.software.get_mut(APPS).unwrap();
    software
        .catalog
        .faders
        .retain(|fader| fader.id != "browser");
    rig.event(APPS, PluginEvent::Changed);
    let ops = json!([{ "method": "function.run", "params": { "function": scene } }]);
    assert_eq!(apply(&mut rig, ai, ops).unwrap()["status"], "applied");
}

#[test]
fn 復原沒有送到_回報失敗且可以再復原一次() {
    let (mut rig, music, _, ai) = panel();
    let undo = apply(&mut rig, ai, json!([level(&music, -20.0)])).unwrap()["undo"].clone();
    let undo = json!({ "undo": undo });
    rig.pause(MIXER);
    assert_eq!(rig.send(ai, "changes.undo", undo.clone()), None);
    rig.restart(MIXER);
    let failed = late(&mut rig).unwrap();
    assert_eq!(failed["status"], "failed");
    assert_eq!(failed["failed"][0]["target"], json!(music));

    // 還沒恢復連線時也不能說已經復原
    let failed = rig.call(ai, "changes.undo", undo.clone()).unwrap();
    assert_eq!(failed["failed"][0]["code"], "offline");
    rig.start(MIXER);
    assert_eq!(rig.state()["faders"][&music]["db"], -20.0);
    let done = rig.call(ai, "changes.undo", undo).unwrap();
    assert_eq!(done, json!({ "status": "done" }));
    assert_eq!(rig.state()["faders"][&music]["db"], -6.0);
}

#[test]
fn 使用者同意含有音量的提案_視窗馬上回覆_插件確認後才通知AI() {
    let (mut rig, music, mic, ai) = panel();
    refuse(&mut rig, [LEFT, "music>main.right"]);
    rig.pause(MIXER);
    let ops = json!([
        rename(&music, "音樂"),
        level(&music, -20.0),
        level(&mic, -20.0)
    ]);
    let pending = apply(&mut rig, ai, ops).unwrap();
    rig.notes.clear();
    accept(&mut rig, &pending["message"]);
    assert_eq!(rig.state()["faders"][&music]["name"], "音樂");
    assert!(rig.messages("change.proposal").is_empty());
    assert!(rig.notes.is_empty());

    rig.resume(MIXER);
    let (to, method, decided) = rig.notes.pop().unwrap();
    assert_eq!((to, method), (ai, "proposal.decided"));
    assert_eq!(decided["accepted"], true);
    assert_eq!(decided["failed"].as_array().unwrap().len(), 1);
    assert_eq!(decided["failed"][0]["op"], 1);
}

#[test]
fn 使用者同意只改版面的提案_插件沒有回覆也馬上通知() {
    let (mut rig, music, _, ai) = panel();
    rig.pause(MIXER);
    let pending = apply(&mut rig, ai, json!([rename(&music, "音樂")])).unwrap();
    rig.notes.clear();
    accept(&mut rig, &pending["message"]);
    let (_, _, decided) = rig.notes.pop().unwrap();
    assert_eq!(decided["accepted"], true);
    assert_eq!(decided["failed"], Json::Null);
}

#[test]
fn 視窗的調整與整批_不等插件就回覆() {
    let (mut rig, music, _, _) = panel();
    rig.pause(MIXER);
    let set = rig.run("fader.set", json!({ "id": music, "db": -20 }));
    assert_eq!(set["db"], -20.0);
    let ops = json!({ "ops": [level(&music, -30.0)] });
    assert_eq!(rig.run("changes.apply", ops)["status"], "applied");
}

#[test]
fn 訂閱狀態的外部連線調整_先收到變更再收到結果() {
    let (mut rig, music, _, ai) = panel();
    rig.call(ai, "state.subscribe", json!({})).unwrap();
    let request = Request {
        id: 99,
        method: "changes.apply".to_owned(),
        params: Some(json!({ "ops": [level(&music, -20.0)] })),
    };
    let set = rig.api.handle(ai, request, rig.time);
    let batch = set.iter().find_map(|output| match output {
        Output::Plugin {
            request: PluginRequest::Set(set),
            ..
        } => Some(set.batch),
        _ => None,
    });
    let failed = PluginEvent::SetDone {
        batch: batch.unwrap(),
        result: Err(None),
    };
    let outputs = rig.api.plugin(MIXER, failed, rig.time);
    let at = |wanted: fn(&Output) -> bool| outputs.iter().position(wanted).unwrap();
    let changed = at(|output| matches!(output, Output::Notify { .. }));
    let reply = at(|output| matches!(output, Output::Reply { id: 99, .. }));
    assert!(changed < reply, "{outputs:?}");
}

#[test]
fn 等不到插件確認就結束程式_重新開啟後總推桿與推桿維持原本的音量() {
    let (mut rig, music, _, _) = panel();
    let main = rig.master("main");
    rig.pause(MIXER);
    rig.run("fader.set", json!({ "id": main, "db": -20 }));
    let outputs = rig.api.shutdown(rig.time);
    rig.perform(outputs);
    let outputs = rig.api.abandon(rig.time);
    rig.perform(outputs);

    let mut rig = rig.reopen();
    rig.software.get_mut(MIXER).unwrap().paused = false;
    rig.start(MIXER);
    let state = rig.state();
    assert_eq!(state["faders"][&main]["db"], 0.0);
    assert_eq!(state["faders"][&music]["db"], -6.0);
}
