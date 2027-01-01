//! 系統匣的按鈕與主要輸出：接到真的主程式與假的 Matrix，不必開視窗。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::Say;
use sf_protocol::Db;
use soundfader_app::tray_link::{Block, MainOutput, Pads, TrayLink};
use support::*;

const ROUTES: usize = 2;
const DAC: &str = "Studio DAC ASIO";

fn add_pad(app: &mut App, (x, y): (u8, u8), text: &str, function: Json) -> String {
    let pad = json!({ "text": text, "function": function, "x": x, "y": y, "w": 1, "h": 1 });
    app.run("pad.add", pad)["id"].as_str().unwrap().to_owned()
}

fn mute(fader: &str, until: &str) -> Json {
    json!({ "type": "set", "until": until, "items": [{ "faders": [fader], "mute": true }] })
}

fn restart() -> Json {
    json!({ "type": "command", "command": format!("{MATRIX}/restart") })
}

fn is_muted(world: &World) -> bool {
    let matrix = world.server.matrix();
    matrix.point("VAIO1.IN[1]", "ASIO32.OUT[1]").1
}

/// 主要輸出的名稱與總音量。
fn main_master(app: &App) -> (String, String) {
    let group = &app.state["groups"][app.state["main"]["group"].as_str().unwrap()];
    let name = group["defaultName"].as_str().unwrap().to_owned();
    let master = app.master(&name);
    (name, master)
}

fn main_of(tray: &TrayLink) -> Option<MainOutput> {
    tray.view().borrow().main.clone()
}

fn pads(tray: &TrayLink) -> Pads {
    tray.view().borrow().pads.clone()
}

#[test]
fn 系統匣的按鈕_依畫面位置列出_不能在這裡按的標出原因() {
    let world = World::new("tray-list");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let tray = app.tray();
    let system = app.fader("Matrix In 1", DAC);
    let mut asks = mute(&system, "press");
    asks["confirm"] = true.into();
    let choices = json!([
        { "name": "靜音", "function": mute(&system, "stay") },
        { "name": "重啟", "function": restart() },
    ]);
    let choose = json!({ "type": "choose", "choices": choices });
    add_pad(&mut app, (0, 1), "選單", choose);
    add_pad(&mut app, (1, 0), "按住", mute(&system, "release"));
    add_pad(&mut app, (0, 0), "切換", mute(&system, "press"));
    add_pad(&mut app, (2, 0), "確認", asks);
    add_pad(&mut app, (3, 0), "重啟", restart());

    app.until(|_| pads(&tray).items.len() == 5);
    let items = pads(&tray).items;
    let shown: Vec<_> = items
        .iter()
        .map(|item| (item.text.as_str(), item.block))
        .collect();
    let expected = [
        ("切換", None),
        ("按住", Some(Block::Hold)),
        ("確認", Some(Block::Window)),
        ("重啟", Some(Block::Window)),
        ("選單", None),
    ];
    assert_eq!(shown, expected);
    let picks: Vec<_> = items[4]
        .picks
        .iter()
        .map(|pick| (pick.text.as_str(), pick.block))
        .collect();
    assert_eq!(picks, [("靜音", None), ("重啟", Some(Block::Window))]);

    world.server.matrix().offline = true;
    app.until(|_| pads(&tray).items[0].block == Some(Block::Unavailable));
    app.close();
}

#[test]
fn 從系統匣按靜音的按鈕_軟體跟著靜音且圖示標示_再按一次恢復() {
    let world = World::new("tray-press");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let tray = app.tray();
    let system = app.fader("Matrix In 1", DAC);
    let mut asks = mute(&system, "press");
    asks["confirm"] = true.into();
    let pad = add_pad(&mut app, (0, 0), "安靜", mute(&system, "press"));
    assert!(!pads(&tray).is_muting);
    for is_on in [true, false] {
        tray.press(&pad, &[]);
        app.until(|_| is_muted(&world) == is_on && pads(&tray).is_muting == is_on);
        assert_eq!(pads(&tray).items[0].is_on, is_on);
    }

    // 開啟要在視窗確認，連按兩次也不行；已經開啟的可以從這裡關掉
    app.run("pad.update", json!({ "id": pad, "function": asks }));
    tray.press(&pad, &[]);
    tray.press(&pad, &[]);
    // 依序處理，所以收到這個回覆時前兩次已經處理完
    app.run("pad.press", json!({ "id": pad }));
    assert_eq!(app.state["pads"][&pad]["lamp"], "off");
    app.run("pad.press", json!({ "id": pad }));
    app.until(|_| is_muted(&world) && pads(&tray).items[0].block.is_none());
    tray.press(&pad, &[]);
    app.until(|_| !is_muted(&world));
    app.close();
}

#[test]
fn 從系統匣選多選一的一項_直接執行那一項() {
    let world = World::new("tray-pick");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let tray = app.tray();
    let system = app.fader("Matrix In 1", DAC);
    let unmute = json!({ "type": "set", "items": [{ "faders": [system], "mute": false }] });
    let choices = json!([
        { "name": "有聲", "function": unmute },
        { "name": "靜音", "function": mute(&system, "stay") },
    ]);
    let choose = json!({ "type": "choose", "choices": choices });
    let pad = add_pad(&mut app, (0, 0), "模式", choose);
    app.until(|_| pads(&tray).items.len() == 1);
    let pick = pads(&tray).items[0].picks[1].clone();
    assert_eq!((pick.pad.as_str(), pick.is_on), (pad.as_str(), false));

    tray.press(&pick.pad, &pick.at);
    app.until(|_| is_muted(&world) && pads(&tray).items[0].picks[1].is_on);
    app.close();
}

#[test]
fn 在圖示上滾動_每格調整主要輸出的總音量_連續滾動逐格累加() {
    let world = World::new("tray-wheel");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let tray = app.tray();
    let (name, master) = main_master(&app);
    app.run("fader.set", json!({ "id": master, "db": -3 }));
    app.run("fader.mute", json!({ "id": master, "mute": true }));
    let is_at = |tray: &TrayLink, db| main_of(tray).is_some_and(|main| main.db == Some(Db(db)));
    app.until(|_| is_at(&tray, -3.0) && main_of(&tray).unwrap().is_muted);
    assert_eq!(main_of(&tray).unwrap().name, Some(Say::Raw(name)));

    // 靜音時只改音量
    app.run("settings.update", json!({ "step": 1.5 }));
    tray.turn(-1);
    tray.turn(-1);
    app.until(|_| is_at(&tray, -6.0));
    assert!(main_of(&tray).unwrap().is_muted);
    tray.turn(2);
    app.until(|_| is_at(&tray, -3.0));
    app.close();
}

#[test]
fn 在圖示上往上滾_停在零_原本就超過的不再增加但可以往下() {
    let world = World::new("tray-top");
    let mut app = world.open();
    app.until_ready(ROUTES);
    // Windows 的音量最高就是 0
    app.run("plugin.disable", json!({ "id": WINDOWS }));
    let tray = app.tray();
    let (_, master) = main_master(&app);
    let at = |app: &App| app.state["faders"][&master]["db"].as_f64();
    app.run("fader.set", json!({ "id": master, "db": -0.5 }));
    tray.turn(3);
    app.until(|state| state["faders"][&master]["db"] == 0.0);

    app.run("fader.set", json!({ "id": master, "db": 4 }));
    app.until(|_| main_of(&tray).is_some_and(|main| main.db == Some(Db(4.0))));
    tray.turn(1);
    app.run("fader.mute", json!({ "id": master, "mute": true }));
    assert_eq!(at(&app), Some(4.0));
    tray.turn(-1);
    app.until(|state| state["faders"][&master]["db"] == 3.0);

    // 離線時沒有音量
    world.server.matrix().offline = true;
    app.until(|_| main_of(&tray).is_none_or(|main| main.db.is_none()));
    app.close();
}

#[test]
fn 主畫面隱藏預設輸出_滾輪仍調它_小面板隱藏後才改用下一個() {
    let world = World::new("tray-hidden");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let tray = app.tray();
    let (name, master) = main_master(&app);
    let group = app.group(&name);
    app.run("fader.set", json!({ "id": master, "db": -6 }));
    app.run("group.update", json!({ "id": group, "hidden": true }));
    app.until(|state| state["main"]["group"] != *group && state["faders"][&master]["db"] == -6.0);
    app.until(|_| main_of(&tray).is_some_and(|main| main.db == Some(Db(-6.0))));
    assert_eq!(main_of(&tray).unwrap().name, Some(Say::Raw(name.clone())));
    tray.turn(-1);
    app.until(|state| state["faders"][&master]["db"].as_f64() < Some(-6.0));

    let hide = json!({ "id": group, "hidden": true, "screen": "flyout" });
    app.run("group.update", hide);
    app.until(|_| main_of(&tray).is_some_and(|main| main.name != Some(Say::Raw(name.clone()))));
    app.close();
}
