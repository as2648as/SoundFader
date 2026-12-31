//! 在其他程式中也有效的快捷鍵：用假的鍵盤確認登記、按下、放開與結束，不會登記真的快捷鍵。
#![allow(non_snake_case)]

mod support;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use serde_json::{Value as Json, json};
use support::*;

const ROUTES: usize = 2;
const DAC: &str = "Studio DAC ASIO";
const TALK: &str = "Ctrl+Alt+KeyT";

fn world(test: &str) -> (World, Arc<FakeKeyboard>) {
    let mut world = World::new(test);
    let keyboard = Arc::new(FakeKeyboard::default());
    world.keyboard = Some(keyboard.clone());
    (world, keyboard)
}

fn mic_muted(world: &World) -> bool {
    let matrix = world.server.matrix();
    matrix.point("VAIO1.IN[1]", "ASIO32.OUT[1]").1
}

/// 平常靜音的麥克風，以及按住才開的按鈕；回傳按鈕。
fn add_talk(world: &World, app: &mut App) -> String {
    let mic = app.fader("Matrix In 1", DAC);
    app.run("fader.mute", json!({ "id": mic, "mute": true }));
    app.until(|_| mic_muted(world));
    let pad = json!({
        "text": "說話", "x": 0, "y": 0, "w": 1, "h": 1,
        "function": { "type": "set", "until": "release", "items": [{ "faders": [mic], "mute": false }] },
    });
    let added = app.run("pad.add", pad);
    added["id"].as_str().unwrap().to_owned()
}

fn set_global(app: &mut App, id: &str, keys: &str) {
    let params = json!({ "id": id, "keys": keys, "global": true });
    app.run("shortcut.set", params);
}

fn feature<'a>(state: &'a Json, id: &str) -> &'a Json {
    let mut features = state["features"].as_array().unwrap().iter();
    features.find(|feature| feature["id"] == id).unwrap()
}

#[test]
fn 只在視窗內有效時_不登記也不執行任何東西_全部關閉後也停止() {
    let (world, keyboard) = world("hotkeys-idle");
    let mut app = world.open();
    app.run("shortcut.set", json!({ "id": "layout1", "keys": TALK }));
    assert!(!keyboard.is_in_use());
    set_global(&mut app, "layout1", TALK);
    app.until(|_| keyboard.registered() == [TALK]);
    app.run("shortcut.set", json!({ "id": "layout1", "global": false }));
    app.until(|_| keyboard.registered().is_empty() && !keyboard.is_in_use());
    app.close();
}

#[test]
fn 在其他程式中按住與放開_和用滑鼠按住按鈕相同() {
    let (world, keyboard) = world("hotkeys-hold");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let pad = add_talk(&world, &mut app);
    set_global(&mut app, &pad, TALK);
    app.until(|_| keyboard.registered() == [TALK]);
    for _ in 0..2 {
        keyboard.press(TALK);
        app.until(|_| !mic_muted(&world));
        keyboard.release();
        app.until(|_| mic_muted(&world));
    }
    app.close();
}

#[test]
fn 按住時鎖定_換按鍵_改回視窗內_刪除或結束程式_都會放開() {
    for (index, change) in ["lock", "keys", "local", "remove", "quit"]
        .iter()
        .enumerate()
    {
        let (world, keyboard) = world(&format!("hotkeys-release-{index}"));
        let mut app = world.open();
        app.until_ready(ROUTES);
        let pad = add_talk(&world, &mut app);
        set_global(&mut app, &pad, TALK);
        app.until(|_| keyboard.registered() == [TALK]);
        keyboard.press(TALK);
        app.until(|_| !mic_muted(&world));
        // 使用者還按著，沒有放開
        match *change {
            "lock" => app.leave_computer(),
            "keys" => set_global(&mut app, &pad, "F13"),
            "local" => drop(app.run("shortcut.set", json!({ "id": pad, "global": false }))),
            "remove" => drop(app.run("pad.remove", json!({ "id": pad }))),
            _ => {
                app.close();
                assert!(mic_muted(&world), "{change}");
                assert!(keyboard.registered().is_empty(), "{change}");
                continue;
            }
        }
        app.until(|_| mic_muted(&world));
        app.close();
    }
}

#[test]
fn 被其他程式使用的按鍵_說明沒有生效_其他的照常_換一組後恢復() {
    let (world, keyboard) = world("hotkeys-taken");
    keyboard.take("Ctrl+Alt+Digit1");
    let mut app = world.open();
    set_global(&mut app, "layout1", "Ctrl+Alt+Digit1");
    set_global(&mut app, "layout2", "Ctrl+Alt+Digit2");
    app.until(|state| feature(state, "layout1")["problem"] == "taken");
    app.until(|_| keyboard.registered() == ["Ctrl+Alt+Digit2"]);
    assert_eq!(feature(&app.state, "layout1")["global"], true);
    assert_eq!(feature(&app.state, "layout2")["problem"], Json::Null);
    set_global(&mut app, "layout1", "F14");
    app.until(|state| feature(state, "layout1")["problem"].is_null());
    app.until(|_| keyboard.registered() == ["Ctrl+Alt+Digit2", "F14"]);
    app.close();
}

#[test]
fn 測試用的副本_不登記並說明不能使用() {
    let world = World::new("hotkeys-isolated");
    let mut app = world.open();
    set_global(&mut app, "layout1", TALK);
    app.until(|state| feature(state, "layout1")["problem"] == "unavailable");
    app.close();
}

#[test]
fn 重新開啟程式_依存檔登記並執行功能_需要看畫面的先叫出視窗() {
    let (world, keyboard) = world("hotkeys-reopen");
    let mut app = world.open();
    set_global(&mut app, "layout2", TALK);
    set_global(&mut app, "settings", "F15");
    app.close();
    assert!(!keyboard.is_in_use());

    let mut app = world.open();
    app.until(|_| keyboard.registered() == [TALK, "F15"]);
    let press = |app: &mut App, keys: &str| {
        keyboard.press(keys);
        app.note("shortcut.run")
    };
    // 視窗縮在系統匣時，換排法不必叫出視窗
    let run = |id: &str, opens: bool| json!({ "id": id, "opens": opens });
    assert_eq!(press(&mut app, TALK), run("layout2", false));
    assert_eq!(world.shown.load(Ordering::SeqCst), 0);
    assert_eq!(press(&mut app, "F15"), run("settings", true));
    assert_eq!(world.shown.load(Ordering::SeqCst), 1);
    // 正在使用 SoundFader 時和視窗內的快捷鍵相同
    keyboard.set_in_front(true);
    assert_eq!(press(&mut app, "F15"), run("settings", false));
    assert_eq!(world.shown.load(Ordering::SeqCst), 1);
    app.close();
}

#[test]
fn 顯示或隱藏SoundFader_在其他程式與視窗內都由主程式執行_不經過畫面() {
    let (world, keyboard) = world("hotkeys-window");
    let mut app = world.open();
    set_global(&mut app, "window", TALK);
    app.until(|_| keyboard.registered() == [TALK]);
    app.run("window.toggle", json!({}));
    assert_eq!(world.toggled.load(Ordering::SeqCst), 1);
    keyboard.press(TALK);
    app.until(|_| world.toggled.load(Ordering::SeqCst) == 2);
    assert_eq!(world.shown.load(Ordering::SeqCst), 0);
    // 沒有請畫面執行
    assert!(app.notes.iter().all(|(name, _)| name != "shortcut.run"));
    app.close();
}

#[test]
fn 使用中換了鍵盤配置_同一個位置仍然執行原本的() {
    let (world, keyboard) = world("hotkeys-layout");
    let mut app = world.open();
    set_global(&mut app, "layout1", "Ctrl+Alt+KeyY");
    set_global(&mut app, "layout2", "Ctrl+Alt+KeyZ");
    app.until(|_| keyboard.registered().len() == 2);
    keyboard.set_german();
    // 兩組的按鍵剛好互換，要都重新登記
    app.until(|_| keyboard.follows_layout());
    for (keys, id) in [("Ctrl+Alt+KeyY", "layout1"), ("Ctrl+Alt+KeyZ", "layout2")] {
        keyboard.press(keys);
        assert_eq!(app.note("shortcut.run")["id"], id);
        keyboard.release();
    }
    app.until(|state| feature(state, "layout1")["problem"].is_null());
    app.close();
}

#[test]
fn 按住時換了鍵盤配置_放開按鈕() {
    let (world, keyboard) = world("hotkeys-layout-hold");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let pad = add_talk(&world, &mut app);
    set_global(&mut app, &pad, "Ctrl+Alt+KeyZ");
    app.until(|_| keyboard.registered().len() == 1);
    keyboard.press("Ctrl+Alt+KeyZ");
    app.until(|_| !mic_muted(&world));
    // 使用者還按著，但 Windows 已經把它當成別的按鍵
    keyboard.set_german();
    app.until(|_| mic_muted(&world));
    app.close();
}
