//! 外部插件：加入、啟用、控制、停用與移除。用範例插件當成別人寫的插件。
#![allow(non_snake_case)]

mod support;

use std::fs;
use std::process::Command;

use serde_json::{Value as Json, json};
use sf_api::ErrorCode;
use support::*;

const DEMO: &str = "soundfader.demo";
const ROUTES: usize = 2;
const DAC: &str = "Studio DAC ASIO";

/// 使用者下載的插件資料夾。執行檔名稱各自不同，強制結束時才不會影響其他測試。
fn download(world: &World, program: &str) {
    world.install("demo", program, &[]);
    let folder = world.dir.join("下載");
    fs::rename(world.plugin("demo"), &folder).unwrap();
    *world.chosen.0.lock().unwrap() = Some(folder);
}

fn state_of(state: &Json) -> &Json {
    &state["plugins"][DEMO]["state"]
}

/// 加入並啟用，等到範例插件的推桿可以操作。
fn add_and_enable(app: &mut App) -> String {
    let added = app.run("plugin.add", json!({}));
    assert_eq!(added["id"], DEMO);
    app.run("plugin.enable", json!({ "id": DEMO }));
    app.until(|state| demo_fader(state).is_some());
    demo_fader(&app.state).unwrap()
}

/// 範例插件中可以操作的一支推桿，不含總推桿。
fn demo_fader(state: &Json) -> Option<String> {
    let faders = entries(state, "faders");
    let fader = faders.iter().find(|fader| {
        fader["plugin"] == DEMO && fader["master"] == false && fader["enabled"] == true
    });
    Some(fader?["id"].as_str()?.to_owned())
}

fn is_running(program: &str) -> bool {
    let list = Command::new("tasklist")
        .args(["/NH", "/FI", &format!("IMAGENAME eq {program}")])
        .output();
    String::from_utf8_lossy(&list.unwrap().stdout).contains(program)
}

#[test]
fn 加入外部插件_同意前不執行_之後可以控制與停用() {
    let world = World::new("external");
    download(&world, "sf-test-external.exe");
    let mut app = world.open();
    app.until_ready(ROUTES);

    app.run("plugin.add", json!({}));
    assert_eq!(app.state["plugins"][DEMO]["enabled"], false);
    assert_eq!(app.state["plugins"][DEMO]["builtin"], false);
    assert_eq!(demo_fader(&app.state), None);
    assert!(!is_running("sf-test-external.exe"));
    // 原本的資料夾可以刪除
    fs::remove_dir_all(world.dir.join("下載")).unwrap();

    app.run("plugin.enable", json!({ "id": DEMO }));
    app.until(|state| demo_fader(state).is_some());
    let fader = demo_fader(&app.state).unwrap();
    app.run("fader.set", json!({ "id": fader, "db": -17.5 }));
    app.until(|state| state["faders"][&fader]["db"] == -17.5);

    app.run("plugin.disable", json!({ "id": DEMO }));
    app.until(|state| state_of(state) == "disabled");
    // 推桿不再列出，程式也真的結束
    assert_eq!(app.state["faders"][&fader], Json::Null);
    app.until(|_| !is_running("sf-test-external.exe"));
    app.close();

    // 停用後重開仍是停用
    let mut app = world.open();
    app.until_ready(ROUTES);
    assert_eq!(app.state["plugins"][DEMO]["enabled"], false);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 強制結束外部插件_其他插件照常使用_並自動恢復() {
    let world = World::new("external-killed");
    download(&world, "sf-test-killed.exe");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let fader = add_and_enable(&mut app);

    let killed = Command::new("taskkill")
        .args(["/F", "/IM", "sf-test-killed.exe"])
        .output()
        .unwrap();
    assert!(killed.status.success());
    app.until(|state| state_of(state) == "restarting");
    // 還在重啟時，另外兩個插件都能操作
    assert_eq!(app.state["plugins"][MATRIX]["state"], "connected");
    let system = app.fader("Matrix In 1", DAC);
    let browser = app.fader("browser", "Speakers");
    app.run("fader.set", json!({ "id": system, "db": -9 }));
    app.run("fader.set", json!({ "id": browser, "db": -6 }));
    app.until(|_| {
        let point = world.server.matrix().point("VAIO1.IN[1]", "ASIO32.OUT[1]");
        point == (-9.0, false) && world.windows_writes().len() == 1
    });

    app.until(|state| state["faders"][&fader]["enabled"] == true);
    app.close();
}

#[test]
fn 同時有裝置與排法_一邊失敗不影響另一邊_重新啟動只處理壞掉的() {
    let world = World::new("external-both");
    download(&world, "sf-test-both.exe");
    let folder = world.dir.join("下載");
    let manifest = folder.join("plugin.json");
    let mut json: Json = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    json["layouts"] = json!("layouts.js");
    fs::write(&manifest, json.to_string()).unwrap();
    fs::write(folder.join("layouts.js"), "both").unwrap();
    let mut app = world.open();
    app.until_ready(ROUTES);
    let fader = add_and_enable(&mut app);
    let load = |app: &App| app.state["plugins"][DEMO]["layouts"]["load"].clone();
    let first = load(&app);
    assert!(app.module(DEMO, "layouts", &first).is_some());

    // 裝置當掉時，排法仍在原本的網址
    let killed = Command::new("taskkill")
        .args(["/F", "/IM", "sf-test-both.exe"])
        .output();
    assert!(killed.unwrap().status.success());
    app.until(|state| state_of(state) == "restarting");
    assert_eq!(load(&app), first);
    assert!(app.module(DEMO, "layouts", &first).is_some());
    app.until(|state| state["faders"][&fader]["enabled"] == true);

    // 排法不能用時，裝置照常運作；重新啟動也不會中斷它
    let failed = json!({ "plugin": DEMO, "ability": "layouts", "load": first, "items": null });
    app.run("page.module", failed);
    assert_eq!(app.state["plugins"][DEMO]["layouts"]["state"], "failed");
    assert_eq!(state_of(&app.state), "connected");
    app.run("plugin.restart", json!({ "id": DEMO }));
    assert_ne!(load(&app), first);
    assert_eq!(state_of(&app.state), "connected");
    assert_eq!(app.state["faders"][&fader]["enabled"], true);
    app.close();
}

#[test]
fn 啟用後檔案改變_不執行並要求重新同意() {
    let world = World::new("external-changed");
    download(&world, "sf-test-changed.exe");
    let mut app = world.open();
    app.until_ready(ROUTES);
    add_and_enable(&mut app);
    app.close();

    // 內容相同時，重開後直接執行
    let mut app = world.open();
    app.until(|state| demo_fader(state).is_some());
    app.close();

    fs::write(
        world.dir.join(format!("data/plugins/{DEMO}/extra.dll")),
        "x",
    )
    .unwrap();
    let mut app = world.open();
    app.until_ready(ROUTES);
    app.until(|state| state["plugins"][DEMO]["enabled"] == false);
    assert_eq!(demo_fader(&app.state), None);
    let messages = entries(&app.state, "messages");
    assert!(
        messages
            .iter()
            .any(|message| message["kind"] == "plugin.changed")
    );

    app.run("plugin.enable", json!({ "id": DEMO }));
    app.until(|state| demo_fader(state).is_some());
    app.close();
}

#[test]
fn 移除使用中的外部插件_停止後刪除檔案() {
    let world = World::new("external-removed");
    download(&world, "sf-test-removed.exe");
    let mut app = world.open();
    app.until_ready(ROUTES);
    add_and_enable(&mut app);

    // 使用中不能換成別的版本
    let refused = app.call("plugin.add", json!({}));
    assert_eq!(refused.unwrap_err().code, ErrorCode::Conflict);
    app.run("plugin.remove", json!({ "id": DEMO }));
    assert_eq!(app.state["plugins"][DEMO], Json::Null);
    assert!(!world.dir.join("data/plugins").join(DEMO).exists());
    let refused = app.call("plugin.remove", json!({ "id": MATRIX }));
    assert_eq!(refused.unwrap_err().code, ErrorCode::Unsupported);
    app.close();
}

/// 設定頁上某個設定目前的值。
fn setting<'a>(state: &'a Json, plugin: &str, id: &str) -> &'a Json {
    let groups = state["plugins"][plugin]["settings"].as_array();
    let fields = groups.into_iter().flatten();
    let mut fields = fields.flat_map(|group| group["fields"].as_array().unwrap());
    let field = fields.find(|field| field["id"] == id);
    field.map_or(&Json::Null, |field| &field["value"])
}

#[test]
fn 更改插件的設定_存檔並在重開後送給插件_拒絕時說明原因() {
    let world = World::new("external-settings");
    download(&world, "sf-test-settings.exe");
    let mut app = world.open();
    app.until_ready(ROUTES);
    add_and_enable(&mut app);
    let software = |state: &Json| state["plugins"][DEMO]["software"].clone();
    assert_eq!(software(&app.state), "Demo Engine");

    let change = json!({ "id": DEMO, "values": { "name": "Mine", "buffer": 128 } });
    assert_eq!(app.run("plugin.configure", change)["status"], "done");
    app.until(|state| software(state) == "Mine");
    // 只改一個，其他的保留
    let change = json!({ "id": DEMO, "values": { "speed": "fast" } });
    app.run("plugin.configure", change);
    assert_eq!(setting(&app.state, DEMO, "buffer"), 128.0);
    let change = json!({ "id": DEMO, "values": { "name": " " } });
    let refused = app.run("plugin.configure", change);
    assert_eq!(refused["status"], "refused");
    assert_eq!(refused["reason"]["key"], "error.name");
    assert_eq!(setting(&app.state, DEMO, "name"), "Mine");
    app.close();

    let mut app = world.open();
    app.until(|state| software(state) == "Mine");
    assert_eq!(setting(&app.state, DEMO, "speed"), "fast");
    app.close();
}

#[test]
fn 更改Matrix的連接埠_改連過去並存檔() {
    let world = World::new("matrix-port");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let mut matrix = sf_matrix_sim::Matrix::default();
    matrix.set_point("VAIO1.IN[1]", "ASIO32.OUT[1]", -21.0, false);
    matrix.set_point("VAIO1.IN[2]", "ASIO32.OUT[2]", -21.0, false);
    let other = sf_matrix_sim::Server::start(matrix).unwrap();

    // 測試用的插件不能改連到真的 Matrix
    let real = json!({ "id": MATRIX, "values": { "port": 6980 } });
    assert_eq!(app.run("plugin.configure", real)["status"], "refused");
    let change = json!({ "id": MATRIX, "values": { "port": other.port() } });
    app.run("plugin.configure", change);
    let system = app.fader("Matrix In 1", DAC);
    app.until(|state| state["faders"][&system]["db"] == -21.0);
    app.close();

    let mut app = world.open();
    app.until(|state| state["faders"][&system]["enabled"] == true);
    assert_eq!(app.state["faders"][&system]["db"], -21.0);
    assert_eq!(setting(&app.state, MATRIX, "port"), f64::from(other.port()));
    app.close();
    world.assert_no_writes();
    assert_eq!(other.matrix().take_commands(), [""; 0]);
}

#[test]
fn 套用插件的設定後馬上結束_重新開啟後仍是新的設定() {
    let world = World::new("configure-quit");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let other = sf_matrix_sim::Server::start(sf_matrix_sim::Matrix::default()).unwrap();
    let change = json!({ "id": MATRIX, "values": { "port": other.port() } });
    app.send("plugin.configure", change);
    app.close();

    let mut app = world.open();
    app.until_ready(ROUTES);
    assert_eq!(setting(&app.state, MATRIX, "port"), f64::from(other.port()));
    app.close();
}

#[test]
fn 調整後移除外部插件並馬上結束_檔案一併刪除且不再列出() {
    let world = World::new("remove-quit");
    download(&world, "sf-test-remove-quit.exe");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let fader = add_and_enable(&mut app);
    // 音量還沒確認前，插件不會停止
    app.send("fader.set", json!({ "id": fader, "db": -9 }));
    app.send("plugin.remove", json!({ "id": DEMO }));
    app.close();

    assert!(!world.dir.join("data/plugins").join(DEMO).exists());
    let mut app = world.open();
    app.until_ready(ROUTES);
    assert_eq!(app.state["plugins"][DEMO], Json::Null);
    app.close();
}

#[test]
fn 選到不能用的資料夾_不加入任何東西() {
    let world = World::new("external-invalid");
    download(&world, "sf-test-invalid.exe");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let manifest = world.dir.join("下載/plugin.json");
    let original: Json = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    for (field, value, code) in [
        // 冒充內建插件就不必經過同意
        ("id", json!(MATRIX), ErrorCode::InvalidParams),
        ("protocol", json!("9.0"), ErrorCode::Unsupported),
        ("run", json!(["../other.exe"]), ErrorCode::InvalidParams),
    ] {
        let mut changed = original.clone();
        changed[field] = value;
        fs::write(&manifest, changed.to_string()).unwrap();
        let refused = app.call("plugin.add", json!({}));
        assert_eq!(refused.unwrap_err().code, code, "{field}");
    }
    fs::remove_file(&manifest).unwrap();
    let refused = app.call("plugin.add", json!({}));
    assert_eq!(refused.unwrap_err().code, ErrorCode::InvalidParams);
    // 取消選擇
    *world.chosen.0.lock().unwrap() = None;
    assert_eq!(app.run("plugin.add", json!({}))["id"], Json::Null);
    assert_eq!(entries(&app.state, "plugins").len(), 4);
    assert_eq!(app.state["plugins"][MATRIX]["state"], "connected");
    app.close();
}
