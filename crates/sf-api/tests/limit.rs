//! 最大音量：外部連線要使用者同意才能調高，超過時回覆實際使用的值。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use support::*;

fn limit(id: &str, max: Json) -> Json {
    json!({ "method": "fader.update", "params": { "id": id, "maxDb": max } })
}

#[test]
fn AI調高最大音量_要使用者同意_說明寫出新的值_可以復原() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let ai = rig.ai();
    let loud = |rig: &mut Rig| {
        let set = json!({ "id": music, "db": 40 });
        rig.call(ai, "fader.set", set).unwrap()["db"].clone()
    };
    assert_eq!(loud(&mut rig), 12.0);

    let ops = json!({ "ops": [limit(&music, json!(20))] });
    let pending = rig.call(ai, "changes.apply", ops).unwrap();
    assert_eq!(pending["status"], "pending");
    let state = rig.state();
    assert_eq!(state["faders"][&music]["maxDb"], Json::Null);
    let message = pending["message"].as_str().unwrap();
    let body = state["messages"][message]["items"].to_string();
    assert!(
        body.contains("field.maxDb") && body.contains("20"),
        "{body}"
    );
    // 還沒同意前仍是原本的上限
    assert_eq!(loud(&mut rig), 12.0);

    rig.run("message.act", json!({ "id": message, "button": "accept" }));
    let fader = rig.state()["faders"][&music].clone();
    assert_eq!(fader["maxDb"], 20.0);
    assert_eq!(fader["range"]["max"], 20.0);
    assert_eq!(fader["range"]["software"], 24.0);
    assert_eq!(fader["db"], 12.0);
    assert_eq!(loud(&mut rig), 20.0);
}

#[test]
fn 編輯版面時改最大音量_復原後恢復上限而音量不變() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    rig.run("fader.set", json!({ "id": music, "db": 10 }));
    rig.run("edit.begin", json!({}));
    rig.run("fader.update", json!({ "id": music, "maxDb": 0 }));
    let fader = rig.state()["faders"][&music].clone();
    assert_eq!(
        (&fader["db"], &fader["range"]["max"]),
        (&json!(10.0), &json!(0.0))
    );
    rig.run("edit.undo", json!({}));
    let fader = rig.state()["faders"][&music].clone();
    assert_eq!(fader["maxDb"], Json::Null);
    assert_eq!(
        (&fader["db"], &fader["range"]["max"]),
        (&json!(10.0), &json!(12.0))
    );
}

#[test]
fn 總輸出由SoundFader計算時_沒有軟體的上限() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    rig.add("music", "main");
    let state = rig.state();
    let mut faders = state["faders"].as_object().unwrap().values();
    let master = faders.find(|fader| fader["master"] == true).unwrap();
    assert_eq!(master["range"]["software"], Json::Null);
    assert_eq!(master["range"]["max"], 12.0);
}
