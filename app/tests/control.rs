//! 用真的插件程式確認主程式的操作：音量、靜音與獨奏雙向同步，離線後重新連線，
//! 結束時還原獨奏，以及即時音量的頻率。
#![allow(non_snake_case)]

mod support;

use std::fs;
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};
use sf_api::ErrorCode;
use sf_matrix_sim::Matrix;
use support::*;

const ROUTES: usize = 2;
const DAC: &str = "Studio DAC ASIO";

fn point(world: &World, input: &str, channel: usize) -> (f64, bool) {
    world.server.matrix().point(
        &format!("{input}.IN[{channel}]"),
        &format!("ASIO32.OUT[{channel}]"),
    )
}

#[test]
fn 推桿總推桿靜音與獨奏_都送到Matrix() {
    let world = World::new("control");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let master = app.master(DAC);
    let system = app.fader("Matrix In 1", DAC);
    let game = app.fader("Matrix In 2", DAC);

    app.run("fader.set", json!({ "id": system, "db": -9 }));
    app.until(|_| point(&world, "VAIO1", 1) == (-9.0, false));
    // 左右差 2 dB 的推桿一起移動，總推桿加到每一條路由
    app.run("fader.set", json!({ "id": game, "db": -3 }));
    app.run("fader.set", json!({ "id": master, "db": -10 }));
    app.until(|_| {
        point(&world, "VAIO1", 2) == (-19.0, false)
            && point(&world, "VAIO2", 1) == (-13.0, false)
            && point(&world, "VAIO2", 2) == (-15.0, false)
    });

    app.run("fader.mute", json!({ "id": system, "mute": true }));
    app.until(|_| point(&world, "VAIO1", 1).1);
    app.run("fader.mute", json!({ "id": system, "mute": false }));
    app.run("fader.solo", json!({ "id": game, "solo": true }));
    app.until(|_| point(&world, "VAIO1", 1).1 && !point(&world, "VAIO2", 1).1);
    app.run("fader.solo", json!({ "id": game, "solo": false }));
    app.until(|_| !point(&world, "VAIO1", 1).1 && !point(&world, "VAIO1", 2).1);
    app.close();
}

#[test]
fn 在Matrix改音量與靜音_半秒內更新面板() {
    let world = World::new("sync");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    // 平常開著時音量表也在更新
    app.watch_meters();
    app.frames(3);
    for (db, mute) in [(-12.0, false), (-12.0, true), (-3.5, false)] {
        let changed = Instant::now();
        for channel in 1..=2 {
            world.server.matrix().set_point(
                &format!("VAIO1.IN[{channel}]"),
                &format!("ASIO32.OUT[{channel}]"),
                db,
                mute,
            );
        }
        app.until(|state| {
            let fader = &state["faders"][&system];
            fader["db"] == db && fader["mute"] == mute
        });
        let elapsed = changed.elapsed();
        assert!(elapsed < Duration::from_millis(500), "{elapsed:?}");
    }
    assert_eq!(world.matrix_writes(), [""; 0]);
    app.close();
}

#[test]
fn 按住時電腦鎖定或睡眠_恢復原本的靜音() {
    let world = World::new("away");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    app.run("fader.mute", json!({ "id": system, "mute": true }));
    app.until(|_| point(&world, "VAIO1", 1).1);
    let pad = json!({
        "text": "說話", "x": 0, "y": 0, "w": 1, "h": 1,
        "function": { "type": "set", "until": "release", "items": [{ "faders": [system], "mute": false }] },
    });
    let pad = app.run("pad.add", pad)["id"].clone();
    app.run("pad.press", json!({ "id": pad }));
    app.until(|_| !point(&world, "VAIO1", 1).1);
    app.leave_computer();
    app.until(|_| point(&world, "VAIO1", 1).1);
    app.close();
}

#[test]
fn 獨奏中關閉_還原靜音且音量不變() {
    let world = World::new("close-solo");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    app.run("fader.solo", json!({ "id": system, "solo": true }));
    app.until(|_| point(&world, "VAIO2", 1).1 && point(&world, "VAIO2", 2).1);
    app.close();
    assert_eq!(point(&world, "VAIO1", 1), (0.0, false));
    assert_eq!(point(&world, "VAIO2", 1), (-6.0, false));
    assert_eq!(point(&world, "VAIO2", 2), (-8.0, false));
}

#[test]
fn 獨奏後馬上關閉_還沒確認的靜音也會還原() {
    let world = World::new("close-fast");
    // 回覆很慢時，關閉當下還有指令在路上
    world.server.matrix().delay = Duration::from_millis(60);
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    app.run("fader.solo", json!({ "id": system, "solo": true }));
    app.close();
    assert_eq!(point(&world, "VAIO2", 1), (-6.0, false));
    assert_eq!(point(&world, "VAIO2", 2), (-8.0, false));
}

#[test]
fn Matrix關閉再開啟_自動重新連線且不補送操作() {
    let world = World::new("reconnect");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    let browser = app.fader("browser", "Speakers");
    world.server.matrix().offline = true;
    app.until(|state| state["plugins"][MATRIX]["state"] == "offline");
    assert_eq!(app.state["faders"][&system]["enabled"], false);
    let refused = app.call("fader.set", json!({ "id": system, "db": -30 }));
    assert_eq!(refused.unwrap_err().code, ErrorCode::Offline);
    // 另一個插件照常使用
    app.run("fader.set", json!({ "id": browser, "db": -6 }));
    app.until(|_| world.windows_writes().len() == 1);

    {
        let mut matrix = world.server.matrix();
        matrix.take_commands();
        matrix.set_point("VAIO1.IN[1]", "ASIO32.OUT[1]", -15.0, false);
        matrix.set_point("VAIO1.IN[2]", "ASIO32.OUT[2]", -15.0, false);
        matrix.offline = false;
    }
    app.until_ready(ROUTES);
    assert_eq!(app.state["faders"][&system]["db"], -15.0);
    app.watch_meters();
    app.frames(15);
    assert_eq!(world.matrix_writes(), [""; 0]);
    app.close();
}

#[test]
fn 斷線期間關閉程式_獨奏的靜音留到下次連線才還原() {
    let world = World::new("offline-solo");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    app.run("fader.solo", json!({ "id": system, "solo": true }));
    app.until(|_| point(&world, "VAIO2", 1).1);
    app.until(|state| {
        state["faders"]
            .as_object()
            .unwrap()
            .values()
            .any(|f| f["silent"] == true)
    });
    world.server.matrix().offline = true;
    app.until(|state| state["plugins"][MATRIX]["state"] == "offline");
    app.close();
    assert!(point(&world, "VAIO2", 1).1);

    world.server.matrix().offline = false;
    let mut app = world.open();
    app.until_ready(ROUTES);
    app.until(|_| !point(&world, "VAIO2", 1).1 && !point(&world, "VAIO2", 2).1);
    app.close();
}

#[test]
fn 訂閱即時音量_每秒約30次且對應到推桿() {
    let mut matrix = Matrix::default();
    matrix.levels.insert("VAIO1.IN[1]".to_owned(), -20.0);
    matrix.levels.insert("ASIO32.OUT[2]".to_owned(), 1.5);
    let world = World::with("meters", matrix);
    let mut app = world.open();
    app.until_ready(ROUTES);
    let table = app.watch_meters();
    app.frames(10);
    let start = app.frames.len();
    app.frames(60);
    let (first, last) = (app.frames[start].0, app.frames.last().unwrap().0);
    let rate = 59.0 / (last - first).as_secs_f64();
    assert!((26.0..=34.0).contains(&rate), "每秒 {rate:.1} 次");

    let (_, frame) = app.frames.last().unwrap();
    let (version, levels) = frame.split_at(4);
    assert_eq!(
        json!(u32::from_le_bytes(version.try_into().unwrap())),
        table["version"]
    );
    let level = |id: &str, channel: u64| {
        let columns = table["columns"].as_array().unwrap();
        let at = columns
            .iter()
            .position(|column| column["id"] == id && column["channel"] == channel)
            .unwrap();
        f32::from_le_bytes(levels[at * 4..at * 4 + 4].try_into().unwrap())
    };
    assert_eq!(level(&app.fader("Matrix In 1", DAC), 0), -20.0);
    assert_eq!(level(&app.fader("Matrix In 2", DAC), 0), f32::NEG_INFINITY);
    assert_eq!(level(&app.master(DAC), 1), 1.5);
    app.close();
}

#[test]
fn 取消訂閱即時音量_不再送出也不再查詢() {
    let world = World::new("unwatch");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    app.watch_meters();
    app.frames(5);
    app.run("meters.unsubscribe", json!({}));
    // 送出前已經排進去的不算
    app.run("state.get", json!({}));
    let frames = app.frames.len();
    let set = |db: f64| {
        let mut matrix = world.server.matrix();
        matrix.set_point("VAIO1.IN[1]", "ASIO32.OUT[1]", db, false);
        matrix.set_point("VAIO1.IN[2]", "ASIO32.OUT[2]", db, false);
    };
    set(-5.0);
    app.until(|state| state["faders"][&system]["db"] == -5.0);
    world.server.matrix().take_level_queries();
    // 推桿仍會同步，但這段時間沒有查過電平
    for db in [-10.0, -20.0] {
        set(db);
        app.until(|state| state["faders"][&system]["db"] == db);
    }
    assert_eq!(world.server.matrix().take_level_queries(), 0);
    assert_eq!(app.frames.len(), frames);
    app.close();
}

#[test]
fn 停用插件_先還原獨奏再停止() {
    let world = World::new("disable");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    app.run("fader.solo", json!({ "id": system, "solo": true }));
    app.until(|_| point(&world, "VAIO2", 1).1 && point(&world, "VAIO2", 2).1);

    app.run("plugin.disable", json!({ "id": MATRIX }));
    assert_eq!(point(&world, "VAIO2", 1), (-6.0, false));
    assert_eq!(point(&world, "VAIO2", 2), (-8.0, false));
    app.until(|state| state["plugins"][MATRIX]["state"] == "disabled");
    app.run("plugin.enable", json!({ "id": MATRIX }));
    app.until_ready(ROUTES);
    app.close();
}

#[test]
fn 插件的文字與圖示_由主程式讀取() {
    let world = World::new("texts");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let texts = app.run(
        "plugin.texts",
        json!({ "plugin": MATRIX, "language": "zh-TW" }),
    );
    assert_ne!(texts["texts"]["command.restart"], Json::Null);
    let browser = app.fader("browser", "Speakers");
    let icon = app.state["faders"][&browser]["icon"]["id"].clone();
    let icon = app.run("plugin.icon", json!({ "plugin": WINDOWS, "icon": icon }));
    assert_eq!(icon["type"], "image/png");
    app.close();
}

#[test]
fn 重新載入畫面_獨奏與切換按鈕不變_按住的放開且恢復音量表() {
    let world = World::new("reload");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    let game = app.fader("Matrix In 2", DAC);
    let master = app.master(DAC);
    let mut pad = |x: u8, mode: &str, fader: &str| {
        let items = json!([{ "faders": [fader], "mute": true }]);
        let function = json!({ "type": "set", "until": mode, "items": items });
        let added = app.run(
            "pad.add",
            json!({ "x": x, "y": 0, "w": 1, "h": 1, "text": mode, "function": function }),
        );
        added["id"].as_str().unwrap().to_owned()
    };
    let toggle = pad(0, "press", &master);
    let hold = pad(1, "release", &game);
    app.run("fader.solo", json!({ "id": game, "solo": true }));
    app.run("pad.press", json!({ "id": toggle }));
    app.until(|state| point(&world, "VAIO1", 1).1 && state["pads"][&toggle]["lamp"] == "on");
    app.run("pad.press", json!({ "id": hold }));
    app.run("fader.hold", json!({ "id": game, "held": true }));
    app.until(|_| point(&world, "VAIO2", 1).1);
    let levels = [point(&world, "VAIO1", 1).0, point(&world, "VAIO2", 1).0];
    world.matrix_writes();

    app.reload();
    app.until(|state| {
        state["pads"][&hold]["lamp"] == "off" && state["faders"][&game]["mute"] == false
    });
    assert_eq!(app.state["faders"][&game]["heldBy"], Json::Null);
    assert_eq!(app.state["faders"][&game]["solo"], true);
    assert_eq!(app.state["faders"][&master]["mute"], true);
    assert_eq!(app.state["pads"][&toggle]["lamp"], "on");
    app.watch_meters();
    app.frames(2);

    assert_eq!(
        levels,
        [point(&world, "VAIO1", 1).0, point(&world, "VAIO2", 1).0]
    );
    // 只有放開按鈕時還原的靜音，沒有其他寫入
    let writes = world.matrix_writes();
    assert!(
        writes
            .iter()
            .all(|write| write.contains("VAIO2.IN") && write.contains("Mute")),
        "{writes:?}"
    );
    assert!(app.state["faders"][&system]["enabled"] == true);
    app.close();
}

/// 2 × 1 的 BMP。
const BITMAP: &[u8] = b"BM\x3e\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0\x02\0\0\0\x01\0\0\0\x01\0\x18\0\
\0\0\0\0\x08\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x10\x20\x30\x10\x20\x30\0\0";

#[test]
fn 選擇背景圖片_複製一份_只重設位置並保留其他調整() {
    let world = World::new("image");
    let mut app = world.open();
    let picture = world.dir.join("海邊.bmp");
    fs::write(&picture, BITMAP).unwrap();
    let look = json!({ "blur": 12.5, "dim": 40, "saturation": 150 });
    let change = json!({ "image": look, "place": { "zoom": 200, "x": 10.0, "fit": "contain" } });
    app.run("settings.update", json!({ "background": change }));

    // 取消時不變
    let cancelled = app.run("image.choose", json!({}));
    assert_eq!(cancelled["name"], Json::Null);
    assert_eq!(app.state["settings"]["background"]["place"]["zoom"], 200);

    *world.chosen.0.lock().unwrap() = Some(picture.clone());
    app.run("image.choose", json!({}));
    assert_eq!(app.state["remembered"]["image"]["name"], "海邊.bmp");
    let background = &app.state["settings"]["background"];
    let centered = json!({ "fit": "fill", "zoom": 100, "x": 50.0, "y": 50.0 });
    assert_eq!(background["place"], centered);
    assert_eq!(background["image"], look);
    // 原檔移走也不受影響
    fs::remove_file(&picture).unwrap();
    let copy = world.dir.join("data/background");
    assert_eq!(fs::read(&copy).unwrap(), BITMAP);

    // 打不開的檔案不會取代目前的背景
    let broken = world.dir.join("broken.png");
    fs::write(&broken, "不是圖片").unwrap();
    *world.chosen.0.lock().unwrap() = Some(broken);
    let refused = app.call("image.choose", json!({}));
    assert_eq!(refused.unwrap_err().code, ErrorCode::Failed);
    assert_eq!(app.state["remembered"]["image"]["name"], "海邊.bmp");
    assert_eq!(fs::read(&copy).unwrap(), BITMAP);
    app.close();

    // 檔案還在才算有圖片
    let app = world.open();
    assert_eq!(app.state["remembered"]["image"]["name"], "海邊.bmp");
    app.close();
    fs::remove_file(&copy).unwrap();
    let app = world.open();
    assert_eq!(app.state["remembered"]["image"], Json::Null);
    app.close();
}

/// 等 Matrix 插件把結果都回報完：之後送出的調整有結果時，先前的一定也有了。
fn settled(world: &World, app: &mut App, fader: &str) {
    app.run("fader.set", json!({ "id": fader, "db": -20 }));
    app.until(|_| point(world, "VAIO1", 1).0 == -20.0);
    app.run("state.get", json!({}));
}

#[test]
fn Matrix限制增益時調到0以上_只有Matrix的提醒_不另外說明失敗() {
    for (test, is_dragged) in [("limited", false), ("limited-drag", true)] {
        let world = World::with(
            test,
            Matrix {
                limited: true,
                ..Matrix::default()
            },
        );
        let mut app = world.open();
        app.until_ready(ROUTES);
        let system = app.fader("Matrix In 1", DAC);
        if is_dragged {
            app.run("fader.hold", json!({ "id": system, "held": true }));
        }
        app.run("fader.set", json!({ "id": system, "db": 6 }));
        app.until(|state| !entries(state, "messages").is_empty());
        if is_dragged {
            app.run("fader.hold", json!({ "id": system, "held": false }));
        }
        app.until(|state| state["faders"][&system]["db"] == 0.0);
        std::thread::sleep(Duration::from_millis(600));
        settled(&world, &mut app, &system);
        let kinds: Vec<_> = entries(&app.state, "messages")
            .iter()
            .map(|message| message["kind"].clone())
            .collect();
        assert_eq!(kinds, ["plugin.notice"], "{test}");
        app.close();
    }
}

#[test]
fn 調整總推桿時Matrix剛好重新啟動_最多說明一次() {
    let world = World::new("restart-while-adjusting");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let master = app.master(DAC);
    // 有風險，要再按一次才執行
    for _ in 0..2 {
        let command = format!("{MATRIX}/restart");
        let function = json!({ "type": "command", "command": command });
        app.send("function.run", json!({ "function": function }));
    }
    // 總推桿會連帶改變兩支推桿的四條路由
    for db in [-10, -11, -12] {
        app.send("fader.set", json!({ "id": master, "db": db }));
    }
    app.until(|state| state["plugins"][MATRIX]["state"] != "connected");
    app.until_ready(ROUTES);
    let failed = entries(&app.state, "messages")
        .into_iter()
        .filter(|message| message["kind"] == "fader.failed")
        .count();
    assert!(failed <= 1, "{failed}");
    app.close();
}
