//! 裝置在使用中上線與離線：補列已經接通的路由，而且不寫入任何設定。
#![allow(non_snake_case)]

mod support;

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value as Json, json};
use sf_matrix_sim::{Device, Matrix, Slot};
use support::*;

/// 假的 Matrix 預設有 2 組左右聲道的路由，都接到 [`DAC`]。
const ROUTES: usize = 2;
const DAC: &str = "Studio DAC ASIO";
const SCREEN: &str = "Monitor (Display Audio)";
const SCREEN_SLOT: &str = "WIN1.OUT";
const MIC: &str = "Desk Microphone ASIO";
const MIC_SLOT: &str = "ASIO64A";
const IDLE_FRAMES: usize = 30;
const ASKED_FIELD: &str = "queried";

fn connect(matrix: &mut Matrix, input: &str, output: &str, first: usize) {
    for side in 0..2 {
        let from = format!("{input}.IN[{}]", first + side);
        matrix.set_point(&from, &format!("{output}.OUT[{}]", 1 + side), -4.0, false);
    }
}

/// 螢幕有兩個來源，加上單聲道的麥克風。
fn connect_screen(matrix: &mut Matrix) {
    connect(matrix, "VAIO1", "WIN1", 1);
    connect(matrix, "VAIO2", "WIN1", 1);
    matrix.set_point("ASIO64A.IN[1]", "WIN1.OUT[1]", -4.0, false);
    matrix.set_point("ASIO64A.IN[1]", "WIN1.OUT[2]", -4.0, false);
}
const SCREEN_ROUTES: usize = 3;

/// 使用者在 Matrix 清掉這個插槽的裝置，路由仍留在 Matrix。
fn unplug(world: &World, slot: &str) {
    let empty = Slot {
        inputs: 0,
        outputs: 0,
        max: 8,
        device: Device::Empty,
    };
    world.server.matrix().slots.insert(slot.to_owned(), empty);
}

/// 重新選回原本的裝置。
fn plug(world: &World, slot: &str) {
    let device = Matrix::default().slots.remove(slot).unwrap();
    world.server.matrix().slots.insert(slot.to_owned(), device);
}

/// 裝置停止，但 Matrix 仍列出它與聲道數。
fn stop(world: &World, slot: &str) {
    world.server.matrix().stopped.insert(slot.to_owned());
}

fn start(world: &World, slot: &str) {
    world.server.matrix().stopped.remove(slot);
}

fn session_path(world: &World) -> PathBuf {
    world.dir.join("data/session.json")
}

fn session(world: &World) -> Json {
    serde_json::from_slice(&fs::read(session_path(world)).unwrap()).unwrap()
}

/// 存檔是否記錄這個組合已經查過。
fn is_asked(world: &World, group: &str, source: &str) -> bool {
    if !session_path(world).exists() {
        return false;
    }
    let session = session(world);
    let sources = session[ASKED_FIELD]["asked"][MATRIX][group].as_array();
    sources.is_some_and(|sources| sources.iter().any(|other| other == source))
}

/// 群組裡的來源名稱，不含總推桿。
fn listed(app: &App, group: &str) -> Vec<Json> {
    let group = app.group(group);
    entries(&app.state, "faders")
        .into_iter()
        .filter(|fader| fader["group"] == *group && fader["master"] == false)
        .map(|fader| fader["defaultNames"][0].clone())
        .collect()
}

fn until_gone(app: &mut App, group: &str) {
    let id = app.group(group);
    app.until(|state| state["faders"][&id]["enabled"] == false);
}

/// 像平常一樣放著顯示音量表。
fn idle(app: &mut App) {
    app.watch_meters();
    app.frames(IDLE_FRAMES);
}

#[test]
fn 開啟時裝置不在線_上線後列出已經接通的路由() {
    let world = World::new("screen-late");
    connect_screen(&mut world.server.matrix());
    unplug(&world, SCREEN_SLOT);
    let mut app = world.open();
    app.until_ready(ROUTES);
    idle(&mut app);

    plug(&world, SCREEN_SLOT);
    app.until_ready(ROUTES + SCREEN_ROUTES);
    assert_eq!(listed(&app, SCREEN).len(), SCREEN_ROUTES);
    let mic = app.fader(MIC, SCREEN);
    assert_eq!(app.state["faders"][&mic]["db"], -4.0);
    assert_eq!(
        app.state["faders"][&mic]["routes"][0]["channels"],
        json!([{ "from": "1", "to": "1" }, { "from": "1", "to": "2" }])
    );

    // 之後再離線與上線，仍是同一支推桿與原本的值
    unplug(&world, SCREEN_SLOT);
    until_gone(&mut app, SCREEN);
    idle(&mut app);
    plug(&world, SCREEN_SLOT);
    app.until_ready(ROUTES + SCREEN_ROUTES);
    assert_eq!(app.fader(MIC, SCREEN), mic);
    app.until(|state| state["faders"][&mic]["db"] == -4.0);
    idle(&mut app);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 開啟時來源不在線_上線後列出它接通的路由() {
    let mut matrix = Matrix::default();
    matrix.set_point("ASIO64A.IN[1]", "ASIO32.OUT[1]", -4.0, false);
    matrix.set_point("ASIO64A.IN[1]", "ASIO32.OUT[2]", -4.0, false);
    let world = World::with("mic-late", matrix);
    unplug(&world, MIC_SLOT);
    let mut app = world.open();
    app.until_ready(ROUTES);

    plug(&world, MIC_SLOT);
    app.until_ready(ROUTES + 1);
    let mic = app.fader(MIC, DAC);
    assert_eq!(app.state["faders"][&mic]["db"], -4.0);
    app.close();
    world.assert_no_writes();
}

/// 真機的漏列：螢幕停止時仍在清單中，路由全部讀到沒有接通。
#[test]
fn 開啟時輸出停止_恢復後列出已經接通的路由() {
    let mut world = World::new("screen-stopped");
    world.recheck = Duration::ZERO;
    connect_screen(&mut world.server.matrix());
    stop(&world, SCREEN_SLOT);
    let mut app = world.open();
    app.until(|_| is_asked(&world, "ASIO32.OUT", "VBAN1.IN"));
    idle(&mut app);

    start(&world, SCREEN_SLOT);
    app.until_ready(ROUTES + SCREEN_ROUTES);
    assert_eq!(listed(&app, SCREEN).len(), SCREEN_ROUTES);
    let mic = app.fader(MIC, SCREEN);
    assert_eq!(app.state["faders"][&mic]["db"], -4.0);
    app.until(|_| is_asked(&world, SCREEN_SLOT, "VAIO1.IN"));

    // 之後再停止與恢復，仍是同一支推桿與原本的值
    stop(&world, SCREEN_SLOT);
    until_gone(&mut app, SCREEN);
    app.until(|state| state["faders"][&mic]["availability"] == "absent");
    idle(&mut app);
    start(&world, SCREEN_SLOT);
    app.until_ready(ROUTES + SCREEN_ROUTES);
    assert_eq!(app.fader(MIC, SCREEN), mic);
    app.until(|state| state["faders"][&mic]["db"] == -4.0);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 開啟時來源停止_恢復後列出它接通的路由() {
    let mut matrix = Matrix::default();
    matrix.set_point("ASIO64A.IN[1]", "ASIO32.OUT[1]", -4.0, false);
    matrix.set_point("ASIO64A.IN[1]", "ASIO32.OUT[2]", -4.0, false);
    let mut world = World::with("mic-stopped", matrix);
    world.recheck = Duration::ZERO;
    stop(&world, MIC_SLOT);
    let mut app = world.open();
    app.until(|_| is_asked(&world, "ASIO32.OUT", "VBAN1.IN"));
    idle(&mut app);

    start(&world, MIC_SLOT);
    app.until_ready(ROUTES + 1);
    let mic = app.fader(MIC, DAC);
    assert_eq!(app.state["faders"][&mic]["db"], -4.0);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 停止的輸出_顯示離線且操作不會送出() {
    let world = World::new("screen-locked");
    connect_screen(&mut world.server.matrix());
    let mut app = world.open();
    app.until_ready(ROUTES + SCREEN_ROUTES);
    let screen = app.group(SCREEN);
    let game = app.fader("VAIO2.IN", SCREEN);

    stop(&world, SCREEN_SLOT);
    until_gone(&mut app, SCREEN);
    assert_eq!(app.state["groups"][&screen]["availability"], "absent");
    app.until(|state| state["faders"][&game]["availability"] == "absent");
    for (method, params) in [
        ("fader.set", json!({ "id": screen, "db": -6 })),
        ("fader.mute", json!({ "id": screen, "mute": true })),
        ("fader.set", json!({ "id": game, "db": -6 })),
        ("fader.mute", json!({ "id": game, "mute": true })),
        ("fader.solo", json!({ "id": game, "solo": true })),
    ] {
        let refused = app.call(method, params);
        assert!(refused.is_err(), "{method} {refused:?}");
    }
    let route = json!({ "group": screen, "routes": [{ "source": format!("{MATRIX}/VBAN1.IN") }] });
    let refused = app.call("fader.add", route);
    assert!(refused.is_err(), "{refused:?}");
    idle(&mut app);
    start(&world, SCREEN_SLOT);
    app.until_ready(ROUTES + SCREEN_ROUTES);
    idle(&mut app);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 列到一半裝置停止_恢復後補齊() {
    let mut matrix = Matrix::default();
    // 第一個查的來源，以及最後才查到的聲道
    connect(&mut matrix, "VAIO1", "WIN1", 1);
    connect(&mut matrix, "VBAN1", "WIN1", 7);
    matrix.delay = Duration::from_millis(5);
    // 只留兩個輸出，在插件發現離線之前就會查完一輪
    let used = ["ASIO32", "WIN1.OUT", "VAIO1", "VAIO2", "VBAN1"];
    matrix.slots.retain(|id, _| used.contains(&id.as_str()));
    for id in ["VAIO1", "VAIO2", "VBAN1"] {
        matrix.slots.get_mut(id).unwrap().outputs = 0;
    }
    let world = World::with("screen-flaky", matrix);
    stop(&world, SCREEN_SLOT);
    let mut app = world.open();
    app.until_ready(ROUTES);
    // 其他裝置都查過一輪
    idle(&mut app);

    start(&world, SCREEN_SLOT);
    let is_shown = |state: &Json| {
        let groups = entries(state, "groups");
        let screen = groups.iter().find(|group| group["defaultName"] == SCREEN);
        screen.is_some_and(|screen| screen["availability"] == "active")
    };
    app.until(is_shown);
    // Matrix 插件每 2 秒才檢查一次裝置，這段時間查到的都像沒有接通
    stop(&world, SCREEN_SLOT);
    until_gone(&mut app, SCREEN);

    start(&world, SCREEN_SLOT);
    app.until_ready(ROUTES + 2);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 裝置恢復與再次開啟_刪除與隱藏的推桿不再出現() {
    let world = World::new("screen-removed");
    connect_screen(&mut world.server.matrix());
    let mut app = world.open();
    app.until_ready(ROUTES + SCREEN_ROUTES);
    app.finish_setup();
    let removed = app.fader("VAIO1.IN", SCREEN);
    let hidden = app.fader("VAIO2.IN", SCREEN);
    app.run("fader.remove", json!({ "id": removed }));
    app.run("fader.update", json!({ "id": hidden, "hidden": true }));
    let left = [json!("VAIO2.IN"), json!(MIC)];

    stop(&world, SCREEN_SLOT);
    until_gone(&mut app, SCREEN);
    start(&world, SCREEN_SLOT);
    app.until_ready(ROUTES + SCREEN_ROUTES - 1);
    idle(&mut app);
    for _ in 0..2 {
        let mut names = listed(&app, SCREEN);
        names.sort_by_key(|name| *name == *MIC);
        assert_eq!(names, left);
        assert_eq!(app.state["faders"][&hidden]["hidden"], true);
        app.close();
        app = world.open();
        app.until_ready(ROUTES + SCREEN_ROUTES - 1);
        idle(&mut app);
    }
    app.close();
    world.assert_no_writes();
}

/// 停止時軟體仍列出裝置；清掉插槽才是真的移除。
#[test]
fn 裝置移除後接回與再次開啟_群組維持折疊與排列的內容() {
    let world = World::new("screen-folded");
    connect_screen(&mut world.server.matrix());
    let mut app = world.open();
    app.until_ready(ROUTES + SCREEN_ROUTES);
    let screen = app.group(SCREEN);
    let kept = |app: &App| {
        let group = &app.state["groups"][&screen];
        json!([group["folded"], group["layoutData"]])
    };
    assert_eq!(kept(&app), json!([false, {}]));
    app.run("group.update", json!({ "id": screen, "folded": true }));
    let place = json!({ "layout": "test.layouts/demo", "data": { &screen: { "x": 4 } } });
    app.run("group.arrange", place);
    let expected = json!([true, { "test.layouts/demo": { "x": 4 } }]);

    unplug(&world, SCREEN_SLOT);
    app.until(|state| state["groups"][&screen]["availability"] == "absent");
    plug(&world, SCREEN_SLOT);
    app.until_ready(ROUTES + SCREEN_ROUTES);
    assert_eq!(kept(&app), expected);
    app.close();

    let mut app = world.open();
    app.until_ready(ROUTES + SCREEN_ROUTES);
    assert_eq!(kept(&app), expected);
    app.close();
    world.assert_no_writes();
}

/// 舊版只記錄「這個插件列完了」。螢幕上線後，版面有它的群組但沒有推桿。
#[test]
fn 舊版存檔漏掉的裝置_更新後直接補列() {
    let world = World::new("screen-old");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let game = app.fader("VAIO2.IN", DAC);
    app.run("fader.update", json!({ "id": game, "hidden": true }));
    app.close();
    let path = session_path(&world);
    let session = fs::read(&path).unwrap_or_else(|_| b"{\"version\":1}".to_vec());
    let mut session: Json = serde_json::from_slice(&session).unwrap();
    session.as_object_mut().unwrap().remove(ASKED_FIELD);
    session["listing"] = json!([]);
    fs::write(&path, session.to_string()).unwrap();
    connect_screen(&mut world.server.matrix());

    let mut app = world.open();
    app.until_ready(ROUTES + SCREEN_ROUTES);
    assert_eq!(listed(&app, DAC).len(), ROUTES);
    assert_eq!(app.state["faders"][&game]["hidden"], true);
    app.close();
    world.assert_no_writes();
}

/// 上一版把停止的裝置記成查過：版面有螢幕的群組但沒有推桿，紀錄卻是全部列完。
#[test]
fn 上一版把停止的裝置誤記成查過_更新後恢復時補列() {
    let mut world = World::new("screen-mistaken");
    world.recheck = Duration::ZERO;
    connect(&mut world.server.matrix(), "VAIO3", "ASIO32", 1);
    let mut app = world.open();
    app.until_ready(ROUTES + 1);
    app.finish_setup();
    let removed = app.fader("VAIO3.IN", DAC);
    let hidden = app.fader("VAIO2.IN", DAC);
    app.until(|_| is_asked(&world, SCREEN_SLOT, "VBAN1.IN"));
    app.run("fader.remove", json!({ "id": removed }));
    app.run("fader.update", json!({ "id": hidden, "hidden": true }));
    app.close();
    let mut old = session(&world);
    let asked = old.as_object_mut().unwrap().remove(ASKED_FIELD);
    old["listed"] = asked.unwrap();
    fs::write(session_path(&world), old.to_string()).unwrap();
    connect_screen(&mut world.server.matrix());
    stop(&world, SCREEN_SLOT);

    // 還沒恢復就關閉，下次開啟仍要記得還沒查過
    let mut app = world.open();
    app.until_ready(ROUTES);
    idle(&mut app);
    app.close();
    let mut app = world.open();
    app.until_ready(ROUTES);
    start(&world, SCREEN_SLOT);
    app.until_ready(ROUTES + SCREEN_ROUTES);
    idle(&mut app);
    assert_eq!(listed(&app, SCREEN).len(), SCREEN_ROUTES);
    assert_eq!(listed(&app, DAC).len(), ROUTES);
    assert_eq!(app.state["faders"][&hidden]["hidden"], true);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 列完後才在Matrix接通的路由_裝置恢復與再次開啟都不自動加入() {
    let mut world = World::new("screen-listed");
    world.recheck = Duration::ZERO;
    let mut app = world.open();
    app.until_ready(ROUTES);
    app.finish_setup();
    app.until(|_| is_asked(&world, SCREEN_SLOT, "VBAN1.IN"));
    connect_screen(&mut world.server.matrix());

    stop(&world, SCREEN_SLOT);
    until_gone(&mut app, SCREEN);
    start(&world, SCREEN_SLOT);
    app.until_ready(ROUTES);
    idle(&mut app);
    assert_eq!(listed(&app, SCREEN).len(), 0);
    app.close();
    let mut app = world.open();
    app.until_ready(ROUTES);
    idle(&mut app);
    assert_eq!(listed(&app, SCREEN).len(), 0);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 調整過的裝置停止再恢復_音量與靜音不變且不寫入() {
    let world = World::new("screen-adjusted");
    connect_screen(&mut world.server.matrix());
    let mut app = world.open();
    app.until_ready(ROUTES + SCREEN_ROUTES);
    let master = app.group(SCREEN);
    let system = app.fader("VAIO1.IN", SCREEN);
    let game = app.fader("VAIO2.IN", SCREEN);
    app.run("fader.set", json!({ "id": master, "db": -6 }));
    app.run("fader.mute", json!({ "id": game, "mute": true }));
    app.run("fader.mute", json!({ "id": master, "mute": true }));
    let point = |input: &str| world.server.matrix().point(input, "WIN1.OUT[1]");
    app.until(|_| point("VAIO1.IN[1]") == (-10.0, true) && point("VAIO2.IN[1]") == (-10.0, true));
    idle(&mut app);
    world.matrix_writes();

    stop(&world, SCREEN_SLOT);
    until_gone(&mut app, SCREEN);
    idle(&mut app);
    start(&world, SCREEN_SLOT);
    app.until_ready(ROUTES + SCREEN_ROUTES);
    idle(&mut app);
    for (id, db, mute) in [
        (&master, -6.0, true),
        (&system, -4.0, false),
        (&game, -4.0, true),
    ] {
        let fader = &app.state["faders"][id];
        assert_eq!(
            (&fader["db"], &fader["mute"]),
            (&json!(db), &json!(mute)),
            "{id}"
        );
    }
    app.close();
    world.assert_no_writes();
}
