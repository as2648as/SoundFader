//! 沒有使用者操作時，不能寫入任何音量、靜音、路由、裝置或虛擬音效。
//!
//! 假的 Matrix 與假的 Windows 音效都記錄收到的每一次寫入。
#![allow(non_snake_case)]

mod support;

use std::fs;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value as Json, json};
use sf_matrix_sim::Matrix;
use support::*;

/// 假的 Matrix 預設有 2 組左右聲道的路由。
const ROUTES: usize = 2;
const DAC: &str = "Studio DAC ASIO";
/// 約 1 秒的即時音量，足夠讓插件重新查詢裝置與推桿好幾次。
const IDLE_FRAMES: usize = 30;

/// 等畫面準備好，再像平常一樣放著顯示音量表。
fn idle(app: &mut App, routes: usize) {
    app.until_ready(routes);
    app.watch_meters();
    app.frames(IDLE_FRAMES);
}

#[test]
fn 第一次開啟_閒置與關閉_不寫入任何設定() {
    let world = World::new("first");
    let mut app = world.open();
    idle(&mut app, ROUTES);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 調整後關閉再開啟_閒置與關閉_不寫入任何設定() {
    let world = World::new("second");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let master = app.master(DAC);
    let system = app.fader("Matrix In 1", DAC);
    let browser = app.fader("browser", "Speakers");
    app.run("fader.set", json!({ "id": master, "db": -6 }));
    app.run("fader.set", json!({ "id": system, "db": -3 }));
    app.run("fader.mute", json!({ "id": master, "mute": true }));
    app.run("fader.set", json!({ "id": browser, "db": -7.3 }));
    app.close();
    let windows = world.windows_writes().len();
    assert_eq!(windows, 1);
    world.matrix_writes();
    // 關閉期間在 Matrix 改了其中一支
    world
        .server
        .matrix()
        .set_point("VAIO2.IN[1]", "ASIO32.OUT[1]", -20.0, false);

    let mut app = world.open();
    idle(&mut app, ROUTES);
    // 總推桿與推桿的位置都和關閉前相同
    assert_eq!(app.state["faders"][&master]["db"], -6.0);
    assert_eq!(app.state["faders"][&system]["db"], -3.0);
    app.close();
    assert_eq!(world.matrix_writes(), [""; 0]);
    assert_eq!(world.windows_writes().len(), windows);
}

#[test]
fn 沒有獨奏時被強制結束_再開啟不寫入任何設定() {
    let world = World::new("killed");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    app.run("fader.set", json!({ "id": system, "db": -9 }));
    app.until(|state| state["faders"][&system]["db"] == -9.0);
    app.kill();
    world.matrix_writes();

    let mut app = world.open();
    idle(&mut app, ROUTES);
    app.close();
    world.assert_no_writes();
}

/// 0.1.0 獨奏中被強制結束後更新：接上軟體後只還原獨奏的靜音，其他都不寫入。
#[test]
fn 由0_1_0更新_第一次連線只還原獨奏改過的靜音() {
    let saved = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/saves/0.1.0");
    let layout: Json =
        serde_json::from_slice(&fs::read(saved.join("layout.json")).unwrap()).unwrap();
    let mut matrix = Matrix::default();
    let channel = |id: &str| format!("{}]", id.replace('/', "["));
    let faders = layout["faders"].as_object().unwrap().values();
    let routes = faders.filter_map(|fader| Some((fader, fader["origin"]["routes"].as_array()?)));
    for (fader, routes) in routes {
        let level = &fader["level"];
        for item in routes
            .iter()
            .flat_map(|route| route["fader"]["volumes"].as_array().unwrap())
        {
            let item = item.as_str().unwrap();
            let (from, to) = item[2..].split_once('>').unwrap();
            let offset = level["offsets"][item].as_f64().unwrap_or(0.0);
            let is_solo = from.starts_with("VAIO2") && to.starts_with("VAIO1.OUT");
            matrix.set_point(
                &channel(from),
                &channel(to),
                level["db"].as_f64().unwrap() + offset,
                level["mute"] == true || is_solo,
            );
        }
    }
    let world = World::with("upgraded", matrix);
    let data = world.dir.join("data");
    fs::create_dir_all(&data).unwrap();
    for file in ["layout.json", "session.json"] {
        fs::copy(saved.join(file), data.join(file)).unwrap();
    }
    let settings = r#"{"version":1,"settings":{},"plugins":["soundfader.matrix"]}"#;
    fs::write(data.join("settings.json"), settings).unwrap();

    let mut app = world.open();
    app.until_searched();
    app.watch_meters();
    app.frames(IDLE_FRAMES);
    app.kill();
    let restored =
        [1, 2].map(|jack| format!("Point(VAIO2.IN[{jack}],VAIO1.OUT[{jack}]).Mute = 0;"));
    assert_eq!(world.matrix_writes(), restored);
    assert_eq!(world.windows_writes(), [""; 0]);
}

#[test]
fn 獨奏中被強制結束_再開啟只還原自己改過的靜音() {
    let mut matrix = Matrix::default();
    matrix.set_point("VAIO3.IN[1]", "ASIO32.OUT[1]", -12.0, true);
    matrix.set_point("VAIO3.IN[2]", "ASIO32.OUT[2]", -12.0, true);
    matrix.set_point("VBAN1.IN[1]", "ASIO32.OUT[1]", -15.0, false);
    matrix.set_point("VBAN1.IN[2]", "ASIO32.OUT[2]", -15.0, false);
    let world = World::with("solo-killed", matrix);
    let mut app = world.open();
    app.until_ready(4);
    let solo = app.fader("Matrix In 1", DAC);
    app.run("fader.solo", json!({ "id": solo, "solo": true }));
    let muted = |input: &str| {
        world
            .server
            .matrix()
            .point(&format!("{input}.IN[1]"), "ASIO32.OUT[1]")
            .1
    };
    app.until(|_| muted("VAIO2") && muted("VBAN1"));
    app.kill();
    world.matrix_writes();
    assert!(muted("VAIO2"), "強制結束時沒有機會還原");
    // 使用者自己在 Matrix 解除其中一支，之後不能再動它
    for (input, output) in [
        ("VBAN1.IN[1]", "ASIO32.OUT[1]"),
        ("VBAN1.IN[2]", "ASIO32.OUT[2]"),
    ] {
        let mut matrix = world.server.matrix();
        matrix.set_point(input, output, -15.0, false);
    }

    let mut app = world.open();
    idle(&mut app, 4);
    app.close();
    let mut writes = world.matrix_writes();
    writes.sort();
    assert_eq!(
        writes,
        [
            "Point(VAIO2.IN[1],ASIO32.OUT[1]).Mute = 0;",
            "Point(VAIO2.IN[2],ASIO32.OUT[2]).Mute = 0;",
        ]
    );
    // 已經還原過，下一次就不再寫入
    let mut app = world.open();
    idle(&mut app, 4);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 關閉期間路由在Matrix移除_顯示成不存在且不重新建立() {
    let world = World::new("removed");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let mic = app.fader("Matrix In 2", DAC);
    app.close();
    for channel in 1..=2 {
        world.server.matrix().set_point(
            &format!("VAIO2.IN[{channel}]"),
            &format!("ASIO32.OUT[{channel}]"),
            f64::NEG_INFINITY,
            false,
        );
    }

    let mut app = world.open();
    idle(&mut app, 1);
    assert_eq!(app.state["faders"][&mic]["availability"], "unlinked");
    app.close();
    world.assert_no_writes();
}

#[test]
fn 第一次開啟_只列出已經接通的路由() {
    let mut matrix = Matrix::default();
    // 單聲道的麥克風接到左右兩邊
    matrix.set_point("ASIO64A.IN[1]", "WIN1.OUT[1]", -4.0, false);
    matrix.set_point("ASIO64A.IN[1]", "WIN1.OUT[2]", -4.0, false);
    let world = World::with("existing", matrix);
    let mut app = world.open();
    app.until_ready(ROUTES + 1);
    let listed: Vec<(&Json, &Json)> = entries(&app.state, "faders")
        .into_iter()
        .filter(|fader| fader["plugin"] == MATRIX && fader["master"] == false)
        .map(|fader| (&fader["defaultNames"][0], &fader["db"]))
        .collect();
    assert_eq!(listed.len(), ROUTES + 1, "{listed:?}");
    let mic = app.fader("Desk Microphone ASIO", "Monitor (Display Audio)");
    assert_eq!(app.state["faders"][&mic]["db"], -4.0);
    // 左右音量不同時顯示較大聲的
    let game = app.fader("Matrix In 2", DAC);
    assert_eq!(app.state["faders"][&game]["db"], -6.0);

    // 使用者隱藏後，下次開啟仍然隱藏
    app.finish_setup();
    app.run("fader.update", json!({ "id": mic, "hidden": true }));
    app.close();
    let mut app = world.open();
    idle(&mut app, ROUTES + 1);
    assert_eq!(app.state["faders"][&mic]["hidden"], true);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 還沒列完路由就被強制結束_再開啟時繼續() {
    let world = World::new("unlisted");
    // 回覆很慢，所以版面存檔時還沒找完
    world.server.matrix().delay = Duration::from_millis(80);
    let mut app = world.open();
    let layout = world.dir.join("data/layout.json");
    app.until(|state| {
        let is_saved = fs::read_to_string(&layout).is_ok_and(|text| text.contains("VAIO1.OUT"));
        is_saved && state["plugins"][MATRIX]["searching"] == true
    });
    app.kill();
    world.server.matrix().delay = Duration::ZERO;

    let mut app = world.open();
    app.until_ready(ROUTES);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 程式關閉後重新出現_不套用上次的音量與靜音() {
    let world = World::new("returns");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let chat = app.fader("chat", "Speakers");
    app.run("fader.set", json!({ "id": chat, "db": -20 }));
    app.run("fader.mute", json!({ "id": chat, "mute": true }));
    app.until(|_| world.windows_writes().len() == 2);
    world.windows_event(&["end", "20"]);
    app.until(|state| state["faders"][&chat]["availability"] == "absent");

    world.windows_event(&["start", SPEAKERS, "21", "chat.exe"]);
    app.until(|state| state["faders"][&chat]["enabled"] == true);
    let returned = &app.state["faders"][&chat];
    assert_eq!(
        (&returned["db"], &returned["mute"]),
        (&json!(0.0), &json!(false))
    );
    app.watch_meters();
    app.frames(IDLE_FRAMES);
    app.close();
    assert_eq!(world.windows_writes().len(), 2);
}

/// 使用者沒有操作時，唯一允許的寫入。
#[test]
fn 靜音中的程式新增聲音_只寫入新聲音的靜音() {
    let world = World::new("mixed");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let browser = app.fader("browser", "Speakers");
    app.run("fader.mute", json!({ "id": browser, "mute": true }));
    app.until(|_| world.windows_writes().len() == 1);
    idle(&mut app, ROUTES);
    app.close();

    // 重新開啟時已經是靜音，不必再按一次
    let mut app = world.open();
    idle(&mut app, ROUTES);
    assert_eq!(app.state["faders"][&browser]["mute"], true);
    assert_eq!(world.windows_writes().len(), 1);
    world.windows_event(&["start", SPEAKERS, "11", "browser.exe"]);
    app.until(|_| world.windows_writes().len() == 2);
    idle(&mut app, ROUTES);
    assert_eq!(app.state["faders"][&browser]["mute"], true);
    app.close();
    assert_eq!(world.windows_writes()[1], "session-mute\t3\ttrue");
    assert_eq!(world.matrix_writes(), [""; 0]);
}

#[test]
fn 裝置重建後程式重新連線_推桿的外觀與順序不變且不寫入() {
    let world = World::new("rebuilt");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let browser = app.fader("browser", "Speakers");
    let chat = app.fader("chat", "Speakers");
    app.run(
        "fader.update",
        json!({ "id": browser, "name": "瀏覽器", "color": "#123456" }),
    );
    app.run("fader.update", json!({ "id": chat, "hidden": true }));
    let look = |app: &App| {
        let group = app.group("Speakers");
        let order = app.state["groups"][&group]["faders"].clone();
        let of = |id: &String| {
            let fader = &app.state["faders"][id];
            ["name", "color", "hidden", "db", "mute", "enabled"].map(|field| fader[field].clone())
        };
        (order, of(&browser), of(&chat))
    };
    let before = look(&app);

    world.windows_event(&["rebuild", SPEAKERS]);
    world.windows_event(&["start", SPEAKERS, "10", "browser.exe"]);
    world.windows_event(&["start", SPEAKERS, "20", "chat.exe"]);
    idle(&mut app, ROUTES);
    app.frames(3 * IDLE_FRAMES);
    assert_eq!(look(&app), before);
    // 重新連線後仍能操作
    assert_eq!(world.windows_writes(), [""; 0]);
    app.run("fader.mute", json!({ "id": browser, "mute": true }));
    app.until(|_| world.windows_writes().len() == 1);
    app.close();
}

#[test]
fn 裝置重建途中開啟_重建完成後推桿都能操作且不寫入() {
    let world = World::new("rebuilding");
    world.windows_event(&["rebuild", SPEAKERS]);
    world.windows_event(&["start", SPEAKERS, "10", "browser.exe"]);
    world.windows_event(&["start", SPEAKERS, "20", "chat.exe"]);
    let mut app = world.open();
    idle(&mut app, ROUTES);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 插件內部發生錯誤_不用操作就重新啟動並恢復() {
    let world = World::new("crashed");
    let mut app = world.open();
    app.until_ready(ROUTES);
    world.windows_event(&["crash"]);
    app.until(|state| state["plugins"][WINDOWS]["state"] == "restarting");
    app.until_ready(ROUTES);
    app.close();
    world.assert_no_writes();
}

/// 卡住的插件恢復後仍會執行收到的操作，所以要結束它，不能只是不理會。
#[test]
fn 插件卡住超過時限_不用操作就重新啟動且不執行舊的操作() {
    let world = World::new("frozen");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let browser = app.fader("browser", "Speakers");
    world.windows_event(&["freeze", "8000"]);
    std::thread::sleep(Duration::from_millis(200));
    app.run("fader.set", json!({ "id": browser, "db": -30 }));
    app.until(|state| state["plugins"][WINDOWS]["state"] == "restarting");
    app.until_ready(ROUTES);
    assert_eq!(app.state["faders"][&browser]["db"], 0.0);
    // 原本會恢復並執行的時間也過了
    std::thread::sleep(Duration::from_millis(2500));
    app.close();
    world.assert_no_writes();
}

/// 開啟 App 可能比插件的時限更久，不能因此被當成卡住。
#[test]
fn 開啟App很久才失敗_期間照常操作且說明原因() {
    let world = World::new("slow-open");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let browser = app.fader("browser", "Speakers");
    world.windows_event(&["app", "Dolby Access", "6000"]);
    let command = format!("{WINDOWS}/open:Dolby Access");
    app.until(|state| state["commands"][&command].is_object());
    let function = json!({ "type": "command", "command": command });
    app.run("function.run", json!({ "function": function }));
    app.run("fader.set", json!({ "id": browser, "db": -20 }));
    app.until(|_| world.windows_writes().len() == 2);
    let explains = |state: &Json| {
        let messages = entries(state, "messages");
        messages.iter().any(|message| {
            message["kind"] == "plugin.notice" && message["title"]["key"] == "notice.open.title"
        })
    };
    assert!(!explains(&app.state));
    app.until(|state| state["plugins"][WINDOWS]["state"] != "connected" || explains(state));
    assert_eq!(app.state["plugins"][WINDOWS]["state"], "connected");
    app.until(|state| state["commands"][&command].is_null());
    app.close();
}

/// 換預設輸出時，跟著預設的程式會在新裝置重新建立連線，Windows 保留舊裝置上的靜音。
#[test]
fn 獨奏中把預設輸出換到耳機_兩個裝置都不留下獨奏的靜音() {
    let world = World::new("solo-default");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let browser = app.fader("browser", "Speakers");
    let chat = app.fader("chat", "Speakers");
    let source = app.state["faders"][&chat]["source"].clone();
    let look = json!({ "id": source, "name": "通話", "color": "#123456" });
    app.run("source.update", look);
    // 假的 Windows 依序替連線編號：喇叭上的瀏覽器是 1、聊天是 2，耳機上的是 3 與 4
    let muted = |session: &str| {
        let prefix = format!("session-mute\t{session}\t");
        let writes = world.windows_writes();
        let mut own = writes.iter().filter_map(|line| line.strip_prefix(&prefix));
        own.next_back() == Some("true")
    };
    app.run("fader.solo", json!({ "id": browser, "solo": true }));
    app.until(|_| muted("2"));
    let device = format!("{WINDOWS}/defaultDevice");
    let items = json!([{ "option": device, "item": HEADPHONES }]);
    let function = json!({ "type": "set", "items": items });
    app.run("function.run", json!({ "function": function }));
    world.windows_event(&["start", HEADPHONES, "10", "browser.exe"]);
    world.windows_event(&["start", HEADPHONES, "20", "chat.exe"]);
    let headphones = app.group("Headphones");
    // 每個裝置各有一支；名稱與顏色屬於程式，所以新的也有
    app.until(|state| {
        entries(state, "faders").iter().any(|it| {
            it["group"] == *headphones
                && it["source"] == source
                && it["enabled"] == true
                && it["mute"] == false
                && it["name"] == "通話"
                && it["color"] == "#123456"
        })
    });
    app.until(|_| !muted("4"));
    app.run("fader.solo", json!({ "id": browser, "solo": false }));
    app.until(|_| !muted("2"));
    app.close();
    assert!(!muted("2") && !muted("4"));
}

#[test]
fn 沒有開啟Matrix_程式照常開啟且Windows音效可以使用() {
    let matrix = Matrix {
        offline: true,
        ..Matrix::default()
    };
    let world = World::with("no-matrix", matrix);
    let mut app = world.open();
    app.until(|state| {
        state["plugins"][MATRIX]["state"] == "offline"
            && state["plugins"][WINDOWS]["state"] == "connected"
            && !entries(state, "faders").is_empty()
    });
    let browser = app.fader("browser", "Speakers");
    app.until(|state| state["faders"][&browser]["enabled"] == true);
    app.run("fader.set", json!({ "id": browser, "db": -6 }));
    app.until(|_| world.windows_writes().len() == 1);

    // 之後才開啟 Matrix，一樣只列出既有的路由
    world.server.matrix().offline = false;
    app.until_ready(ROUTES);
    // 不論哪個插件先連上，順序都和插件清單相同
    let first = app.state["groupOrder"][0].as_str().unwrap();
    assert_eq!(app.state["groups"][first]["plugin"], WINDOWS);
    app.close();
    assert_eq!(world.matrix_writes(), [""; 0]);
}

#[test]
fn 調整過輸出順序後啟用另一個插件_原本的順序不變且新的接在最後() {
    let world = World::new("order");
    let mut app = world.open();
    app.until_ready(ROUTES);
    app.run("setup.finish", json!({ "plugins": [MATRIX] }));
    let order = |app: &App| app.state["groupOrder"].as_array().unwrap().clone();
    app.until(|state| state["plugins"][WINDOWS]["state"] == "disabled");
    app.close();
    // 像從來沒有用過 Windows 插件
    let path = world.dir.join("data/layout.json");
    let mut layout: Json = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let is_matrix = |entry: &Json| entry["plugin"] == MATRIX;
    for kind in ["groups", "faders"] {
        let entries = layout[kind].as_object_mut().unwrap();
        entries.retain(|_, entry| is_matrix(entry));
    }
    let kept = layout["groups"].clone();
    let ids = layout["groupOrder"].as_array_mut().unwrap();
    ids.retain(|id| kept.get(id.as_str().unwrap()).is_some());
    fs::write(&path, layout.to_string()).unwrap();

    let mut app = world.open();
    app.until(|state| state["plugins"][MATRIX]["state"] == "connected");
    let before = order(&app);
    app.run("plugin.enable", json!({ "id": WINDOWS }));
    app.until_ready(ROUTES);
    let after = order(&app);
    assert_eq!(after[..before.len()], before);
    assert!(after.len() > before.len());
    app.close();
}

#[test]
fn 插件檔案遺失_顯示無法啟動且另一個照常使用() {
    for (name, broken, works) in [("matrix", MATRIX, WINDOWS), ("windows", WINDOWS, MATRIX)] {
        let world = World::new(&format!("missing-{name}"));
        fs::remove_dir_all(world.plugin(name)).unwrap();
        let mut app = world.open();
        app.until(|state| {
            state["plugins"][broken]["state"] == "failed"
                && state["plugins"][works]["state"] == "connected"
                && !entries(state, "faders").is_empty()
        });
        app.close();
        world.assert_no_writes();
    }
}

#[test]
fn 版面檔案損壞_告訴使用者並用備份開啟() {
    let world = World::new("damaged");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    app.run("fader.update", json!({ "id": system, "name": "系統" }));
    app.close();
    // 每次開啟時備份上一次的內容
    let mut app = world.open();
    app.until_ready(ROUTES);
    app.close();
    fs::write(world.dir.join("data/layout.json"), "{").unwrap();

    let mut app = world.open();
    idle(&mut app, ROUTES);
    assert_eq!(app.state["faders"][&system]["name"], "系統");
    let messages = entries(&app.state, "messages");
    let message = messages.iter().find(|m| m["kind"] == "file.damaged");
    assert_eq!(message.unwrap()["title"]["args"]["file"], "layout.json");
    app.close();
    world.assert_no_writes();
}
