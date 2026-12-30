//! 第一次開啟：用真的插件程式挑選推桿，沒選的之後仍然隱藏，也不寫入任何設定。
#![allow(non_snake_case)]

mod support;

use std::fs;

use serde_json::{Value as Json, json};
use sf_matrix_sim::{Device, Matrix, Slot};
use support::*;

const ROUTES: usize = 2;
const DAC: &str = "Studio DAC ASIO";
const SCREEN: &str = "Monitor (Display Audio)";
const SCREEN_SLOT: &str = "WIN1.OUT";
const IDLE_FRAMES: usize = 30;

fn setting(app: &App, name: &str) -> Json {
    app.state["settings"][name].clone()
}

/// 顯示在主畫面的 Matrix 推桿，不含總推桿。
fn routed(app: &App) -> Vec<String> {
    let faders = entries(&app.state, "faders").into_iter();
    let own = faders.filter(|fader| fader["plugin"] == MATRIX && fader["master"] == false);
    let routed = own.filter(|fader| fader["hidden"] == false);
    routed
        .map(|fader| fader["id"].as_str().unwrap().to_owned())
        .collect()
}

fn apps(app: &App) -> usize {
    let faders = entries(&app.state, "faders").into_iter();
    let own = faders.filter(|fader| fader["plugin"] == WINDOWS && fader["master"] == false);
    own.count()
}

fn idle(app: &mut App) {
    app.watch_meters();
    app.frames(IDLE_FRAMES);
}

/// 螢幕這個輸出接上一個來源。
fn connect_screen(matrix: &mut Matrix) {
    for side in 1..=2 {
        let (from, to) = (format!("VAIO1.IN[{side}]"), format!("WIN1.OUT[{side}]"));
        matrix.set_point(&from, &to, -4.0, false);
    }
}

fn unplug(world: &World) {
    let empty = Slot {
        inputs: 0,
        outputs: 0,
        max: 8,
        device: Device::Empty,
    };
    world
        .server
        .matrix()
        .slots
        .insert(SCREEN_SLOT.to_owned(), empty);
}

fn plug(world: &World) {
    let device = Matrix::default().slots.remove(SCREEN_SLOT).unwrap();
    world
        .server
        .matrix()
        .slots
        .insert(SCREEN_SLOT.to_owned(), device);
}

#[test]
fn 先不建立_找到的都隱藏_之後才接通的與Windows的程式仍自動出現() {
    let world = World::new("setup-later");
    let mut app = world.open();
    app.until_ready(ROUTES);
    app.until_searched();
    let params = json!({ "plugins": [MATRIX, WINDOWS], "faders": { (MATRIX): [] } });
    app.run("setup.finish", params);
    assert_eq!(routed(&app), [""; 0]);
    assert_eq!(setting(&app, "firstRun"), false);
    app.close();

    let mut app = world.open();
    app.until_ready(ROUTES);
    idle(&mut app);
    assert_eq!(routed(&app), [""; 0]);
    assert_eq!(apps(&app), 2);

    connect_screen(&mut world.server.matrix());
    app.until_ready(ROUTES + 1);
    assert_eq!(routed(&app), [app.fader("VAIO1.IN", SCREEN)]);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 只留下選的推桿_沒選的再次開啟不補回_沒選的插件停用() {
    let world = World::new("setup-pick");
    let mut app = world.open();
    app.until_ready(ROUTES);
    app.until_searched();
    let kept = app.fader("VAIO1.IN", DAC);
    app.run(
        "setup.finish",
        json!({ "plugins": [MATRIX], "faders": { (MATRIX): [kept] }, "names": { (&kept): "系統" } }),
    );
    app.until(|state| state["plugins"][WINDOWS]["state"] == "disabled");
    app.close();

    let mut app = world.open();
    app.until(|state| state["faders"][&kept]["enabled"] == true);
    app.until_searched();
    idle(&mut app);
    assert_eq!(routed(&app), std::slice::from_ref(&kept));
    assert_eq!(app.state["faders"][&kept]["name"], "系統");
    assert_eq!(app.state["plugins"][WINDOWS]["enabled"], false);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 還沒完成就關閉_再次開啟從頭開始且推桿都還可以選() {
    let world = World::new("setup-again");
    for forced in [true, false] {
        let mut app = world.open();
        app.until_ready(ROUTES);
        app.until_searched();
        assert_eq!(setting(&app, "firstRun"), true);
        assert_eq!(setting(&app, "tourSeen"), false);
        app.until(|_| world.dir.join("data/settings.json").exists());
        if forced {
            app.kill();
        } else {
            app.close();
        }
    }
    world.assert_no_writes();
}

#[test]
fn 完成後還沒存檔就被強制結束_從頭開始_後來上線的裝置仍會列出() {
    let world = World::new("setup-killed");
    connect_screen(&mut world.server.matrix());
    unplug(&world);
    let mut app = world.open();
    app.until_ready(ROUTES);
    app.until_searched();
    app.until(|_| world.dir.join("data/settings.json").exists());
    idle(&mut app);
    let params = json!({ "plugins": [MATRIX, WINDOWS], "faders": { (MATRIX): [] } });
    app.run("setup.finish", params);
    app.kill();
    plug(&world);

    let mut app = world.open();
    assert_eq!(setting(&app, "firstRun"), true);
    app.until_ready(ROUTES + 1);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 設定檔損壞且沒有備份_不出現第一次開啟_內建插件照常啟用() {
    let world = World::new("setup-damaged");
    fs::create_dir_all(world.dir.join("data")).unwrap();
    fs::write(world.dir.join("data/settings.json"), "{").unwrap();
    // 第二次開啟時，重設後的設定要已經存好
    for _ in 0..2 {
        let mut app = world.open();
        assert_eq!(setting(&app, "firstRun"), false);
        assert_eq!(setting(&app, "tourSeen"), true);
        app.until_ready(ROUTES);
        app.kill();
    }
}
