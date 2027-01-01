//! 第一次開啟：直接使用 Windows 音效，偵測到 Matrix 才問要不要加入，也不寫入任何設定。
#![allow(non_snake_case)]

mod support;

use std::fs;

use serde_json::{Value as Json, json};
use support::*;

const ROUTES: usize = 2;
const RUNNING: [&str; 2] = ["explorer.exe", "VBAUDIOMatrixCoconut_x64.exe"];

fn run_matrix(world: &World) {
    *world.programs.lock().unwrap() = RUNNING.map(str::to_owned).to_vec();
}

fn prompts(state: &Json) -> Vec<&Json> {
    let messages = entries(state, "messages").into_iter();
    messages
        .filter(|message| message["kind"] == "plugin.detected")
        .collect()
}

fn until_windows(app: &mut App) {
    app.until(|state| {
        let plugin = &state["plugins"][WINDOWS];
        plugin["state"] == "connected" && plugin["listed"] == true
    });
}

/// 畫面先看到的提示，以及 Matrix 有沒有跟著啟動。
fn until_prompted(app: &mut App) -> String {
    app.until(|state| !prompts(state).is_empty());
    assert_eq!(app.state["plugins"][MATRIX]["enabled"], false);
    prompts(&app.state)[0]["id"].as_str().unwrap().to_owned()
}

#[test]
fn 第一次開啟_只用Windows_看完教學才提示Matrix_加入後接通的推桿直接出現() {
    let world = World::new("first-add");
    run_matrix(&world);
    let mut app = world.open_plain();
    until_windows(&mut app);
    app.hub().window_shown();
    assert_eq!(app.state["remembered"]["seen"], json!([]));
    assert_eq!(app.state["plugins"][MATRIX]["enabled"], false);
    assert!(prompts(&app.state).is_empty());

    app.run("page.seen", json!({ "guide": "tour" }));
    let message = until_prompted(&mut app);
    app.run(
        "message.act",
        json!({ "id": message, "button": "addPlugin" }),
    );
    app.until_ready(ROUTES);
    app.until_searched();
    let first = app.state["groupOrder"][0].as_str().unwrap();
    assert_eq!(app.state["groups"][first]["plugin"], WINDOWS);
    app.close();

    let mut app = world.open_plain();
    app.hub().window_shown();
    app.until_ready(ROUTES);
    assert!(prompts(&app.state).is_empty());
    app.close();
    world.assert_no_writes();
}

#[test]
fn 第一次開啟時Matrix沒有在執行_之後顯示視窗時在執行才提示() {
    let world = World::new("first-later");
    let mut app = world.open_plain();
    until_windows(&mut app);
    app.run("page.seen", json!({ "guide": "tour" }));
    app.close();

    run_matrix(&world);
    let mut app = world.open_plain();
    until_windows(&mut app);
    assert!(prompts(&app.state).is_empty());
    app.hub().window_shown();
    let message = until_prompted(&mut app);
    app.run(
        "message.act",
        json!({ "id": message, "button": "skipPlugin" }),
    );
    app.until(|state| prompts(state).is_empty());
    app.close();
    world.assert_no_writes();
}

#[test]
fn 設定檔損壞且沒有備份_不出現教學_Windows照常啟用_Matrix在執行時提示() {
    let world = World::new("first-damaged");
    fs::create_dir_all(world.dir.join("data")).unwrap();
    fs::write(world.dir.join("data/settings.json"), "{").unwrap();
    run_matrix(&world);
    // 第二次開啟時，重設後的設定要已經存好
    for _ in 0..2 {
        let mut app = world.open_plain();
        assert_eq!(app.state["remembered"]["seen"], json!(["tour"]));
        until_windows(&mut app);
        app.kill();
    }
    let mut app = world.open_plain();
    app.hub().window_shown();
    until_prompted(&mut app);
    app.close();
    world.assert_no_writes();
}
