//! 存檔很慢或寫不進去時照常操作，恢復後補存，不會遺失變更。
#![allow(non_snake_case)]

mod support;

use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};
use support::*;

const ROUTES: usize = 2;
const DAC: &str = "Studio DAC ASIO";

/// 讓這個檔案寫不進去，和磁碟滿了的結果相同。刪除傳回的資料夾就恢復。
fn block(world: &World, name: &str) -> PathBuf {
    let draft = world.dir.join(format!("data/{name}.json.tmp"));
    // 剛好正在存檔時已經有同名的檔案，等它寫完
    while fs::create_dir(&draft).is_err() {
        thread::sleep(Duration::from_millis(5));
    }
    draft
}

fn is_muted(world: &World, input: &str) -> bool {
    let matrix = world.server.matrix();
    matrix.point(&format!("{input}.IN[1]"), "ASIO32.OUT[1]").1
}

fn level(world: &World, input: &str) -> f64 {
    let matrix = world.server.matrix();
    matrix.point(&format!("{input}.IN[1]"), "ASIO32.OUT[1]").0
}

fn saved(world: &World, name: &str) -> Json {
    let json = fs::read(world.dir.join(format!("data/{name}.json"))).unwrap();
    serde_json::from_slice(&json).unwrap()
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
    let system = app.fader("Matrix In 1", DAC);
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
    let system = app.fader("Matrix In 1", DAC);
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
    let system = app.fader("Matrix In 1", DAC);
    let is_muted = || {
        world
            .server
            .matrix()
            .point("VAIO1.IN[1]", "ASIO32.OUT[1]")
            .1
    };
    app.run("fader.mute", json!({ "id": system, "mute": true }));
    app.until(|_| is_muted());
    let function = json!({
        "type": "set", "until": "release", "items": [{ "faders": [system], "mute": false }],
    });
    let pad = json!({ "x": 0, "y": 0, "w": 1, "h": 1, "function": function });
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

#[test]
fn 存檔停住時_調整音量_切換排法與載入插件都照常() {
    let world = World::new("saving-stalled");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    let stall = Stall::new(&world, "layout");
    app.run("fader.update", json!({ "id": system, "name": "系統" }));
    app.until(|_| stall.is_waiting());

    app.run("fader.set", json!({ "id": system, "db": -9 }));
    app.run("fader.mute", json!({ "id": system, "mute": true }));
    app.until(|_| level(&world, "VAIO1") == -9.0 && is_muted(&world, "VAIO1"));
    app.run("settings.update", json!({ "layout": "test.views/grid" }));
    app.until(|state| state["settings"]["layout"] == "test.views/grid");
    app.run("plugin.disable", json!({ "id": WINDOWS }));
    app.until(|state| state["plugins"][WINDOWS]["state"] == "disabled");
    app.run("plugin.enable", json!({ "id": WINDOWS }));
    app.until_ready(ROUTES);
    assert!(stall.is_waiting());

    drop(stall);
    app.close();
    let layout = saved(&world, "layout");
    assert_eq!(layout["faders"][&system]["look"]["name"], "系統");
    let settings = saved(&world, "settings");
    assert_eq!(settings["settings"]["layout"], "test.views/grid");
}

#[test]
fn 存檔停住時連續調整_恢復後存的是最後的內容() {
    let world = World::new("saving-latest");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    let stall = Stall::new(&world, "layout");
    for step in 1..=20 {
        app.run("fader.set", json!({ "id": system, "db": -step }));
        // 超過存檔的間隔，停住的期間會交出好幾次
        thread::sleep(Duration::from_millis(80));
    }
    app.until(|_| stall.is_waiting() && level(&world, "VAIO1") == -20.0);
    drop(stall);
    let path = world.dir.join("data/layout.json");
    app.until(|_| {
        // 還沒存過時沒有這個檔案
        let Ok(text) = fs::read(&path) else {
            return false;
        };
        let layout: Json = serde_json::from_slice(&text).unwrap();
        layout["faders"][&system]["level"]["db"] == -20.0
    });
    app.close();
}

#[test]
fn 還原紀錄還沒存好_獨奏先不送出_其他調整照常() {
    let world = World::new("saving-first");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    let game = app.fader("Matrix In 2", DAC);
    let stall = Stall::new(&world, "session");
    app.run("fader.solo", json!({ "id": system, "solo": true }));
    app.until(|_| stall.is_waiting());
    for db in [-20.0, -21.0, -22.0] {
        app.run("fader.set", json!({ "id": game, "db": db }));
        app.until(|_| level(&world, "VAIO2") == db);
    }
    assert!(!is_muted(&world, "VAIO2"));

    drop(stall);
    app.until(|_| is_muted(&world, "VAIO2"));
    let restore = &saved(&world, "session")["core"]["restore"];
    assert!(!restore.as_array().unwrap().is_empty());
    app.close();
    assert!(!is_muted(&world, "VAIO2"));
}

/// 過了 `time` 才放開。
fn release_after(stall: Stall, time: Duration) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        thread::sleep(time);
        drop(stall);
    })
}

#[test]
fn 結束時存檔還沒寫完_等內容寫好才結束() {
    let world = World::new("saving-slow-quit");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    let stall = Stall::new(&world, "layout");
    app.run("fader.update", json!({ "id": system, "name": "系統" }));
    app.until(|_| stall.is_waiting());
    app.run("fader.update", json!({ "id": system, "name": "最後" }));
    let released = release_after(stall, Duration::from_secs(2));
    app.close();
    let layout = saved(&world, "layout");
    assert_eq!(layout["faders"][&system]["look"]["name"], "最後");
    released.join().unwrap();
}

#[test]
fn 磁碟一直沒有回應_仍會在時限內結束() {
    let world = World::new("saving-stuck-quit");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    let stall = Stall::new(&world, "layout");
    app.run("fader.update", json!({ "id": system, "name": "系統" }));
    app.until(|_| stall.is_waiting());
    // 停在這裡代表關不掉，過了很久才放開，測試才不會一直等
    let released = release_after(stall, Duration::from_secs(12));
    let started = Instant::now();
    app.close();
    assert!(started.elapsed() < Duration::from_secs(9));
    released.join().unwrap();
}

/// 開始獨奏，接著讓還原紀錄 2 秒後才存得進去。沒存好就不能解除，所以等待插件的時限要從存好後才開始計算。
fn solo_then_stall(world: &World, app: &mut App) -> thread::JoinHandle<()> {
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    app.run("fader.solo", json!({ "id": system, "solo": true }));
    app.until(|_| is_muted(world, "VAIO2"));
    release_after(Stall::new(world, "session"), Duration::from_secs(2))
}

#[test]
fn 獨奏中停用插件_還原紀錄很慢才存好_仍會解除靜音() {
    let world = World::new("saving-slow-disable");
    let mut app = world.open();
    let released = solo_then_stall(&world, &mut app);
    app.run("plugin.disable", json!({ "id": MATRIX }));
    assert!(!is_muted(&world, "VAIO2"));
    released.join().unwrap();
    app.close();
}

#[test]
fn 獨奏中結束_還原紀錄很慢才存好_仍會解除靜音() {
    let world = World::new("saving-slow-release");
    let mut app = world.open();
    let released = solo_then_stall(&world, &mut app);
    app.close();
    assert!(!is_muted(&world, "VAIO2"));
    released.join().unwrap();
}

#[test]
fn 正在結束時Windows接著關機_一樣等到還原與存檔完成() {
    let world = World::new("saving-quit-twice");
    let mut app = world.open();
    let released = solo_then_stall(&world, &mut app);
    app.close_twice(|| {
        assert!(!is_muted(&world, "VAIO2"));
        assert_eq!(saved(&world, "session")["core"]["restore"], json!([]));
    });
    released.join().unwrap();
}
