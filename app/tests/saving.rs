//! 設定資料夾暫時寫不進去：告訴使用者，恢復後補存，不會遺失變更。
#![allow(non_snake_case)]

mod support;

use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use serde_json::{Value as Json, json};
use support::*;

const ROUTES: usize = 2;
const DAC: &str = "Studio DAC ASIO";

/// 讓這個檔案寫不進去，和磁碟滿了的結果相同。刪除傳回的資料夾就恢復。
fn block(world: &World, name: &str) -> PathBuf {
    let draft = world.dir.join(format!("data/{name}.json.tmp"));
    fs::create_dir_all(&draft).unwrap();
    draft
}

fn is_warned(state: &Json) -> bool {
    entries(state, "messages")
        .iter()
        .any(|message| message["kind"] == "file.unsaved" && message["attention"] == true)
}

#[test]
fn 版面存不進去_告訴使用者並在恢復後補存() {
    let world = World::new("saving-layout");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("VAIO1.IN", DAC);
    let blocked = block(&world, "layout");
    app.run("fader.update", json!({ "id": system, "name": "系統" }));
    app.until(is_warned);
    fs::remove_dir(blocked).unwrap();
    app.until(|state| !is_warned(state));
    app.kill();

    let app = world.open();
    assert_eq!(app.state["faders"][&system]["name"], "系統");
    app.close();
}

#[test]
fn 結束時版面剛好寫不進去_恢復後仍存得到() {
    let world = World::new("saving-quit");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("VAIO1.IN", DAC);
    let blocked = block(&world, "layout");
    app.run("fader.update", json!({ "id": system, "name": "系統" }));
    let recover = thread::spawn(move || {
        thread::sleep(Duration::from_millis(700));
        fs::remove_dir(blocked).unwrap();
    });
    app.close();
    recover.join().unwrap();

    let app = world.open();
    assert_eq!(app.state["faders"][&system]["name"], "系統");
    app.close();
}

#[test]
fn 還原紀錄存不進去時按住說話_恢復後補存_強制結束仍會恢復靜音() {
    let world = World::new("saving-session");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("VAIO1.IN", DAC);
    let is_muted = || {
        world
            .server
            .matrix()
            .point("VAIO1.IN[1]", "ASIO32.OUT[1]")
            .1
    };
    app.run("fader.mute", json!({ "id": system, "mute": true }));
    app.until(|_| is_muted());
    let action = json!({
        "type": "mute", "target": { "type": "faders", "ids": [system] }, "value": "off",
    });
    let pad = json!({ "x": 0, "y": 0, "w": 1, "h": 1, "mode": "hold", "actions": [action] });
    let pad = app.run("pad.add", pad)["id"].clone();

    let blocked = block(&world, "session");
    app.run("pad.press", json!({ "id": pad }));
    // 存不進去也不擋住操作
    app.until(|state| !is_muted() && is_warned(state));
    fs::remove_dir(blocked).unwrap();
    app.until(|state| !is_warned(state));
    app.kill();
    assert!(!is_muted());

    let mut app = world.open();
    app.until(|_| is_muted());
    app.close();
}
