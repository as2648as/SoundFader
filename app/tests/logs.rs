//! 紀錄檔的內容，以及寫不進去時不影響操作。
#![allow(non_snake_case)]

mod support;

use std::fs;

use serde_json::json;
use support::*;

const ROUTES: usize = 2;
const DAC: &str = "Studio DAC ASIO";

/// 某一份紀錄檔的內容；檔名是名稱加上日期。
fn read(world: &World, name: &str) -> String {
    let files = fs::read_dir(world.dir.join("data/logs")).unwrap().flatten();
    let own = files.filter(|file| {
        let file = file.file_name().into_string().unwrap();
        file.strip_prefix(name)
            .is_some_and(|rest| rest.starts_with(".2"))
    });
    own.map(|file| fs::read_to_string(file.path()).unwrap())
        .collect()
}

#[test]
fn 紀錄檔的磁碟沒有回應_仍能調整音量並正常結束() {
    let world = World::new("log-stalled");
    let app = world.open();
    app.close();
    let logs = fs::read_dir(world.dir.join("data/logs")).unwrap().flatten();
    let stalls: Vec<_> = logs.map(|log| Stall::on(&log.path())).collect();
    assert!(!stalls.is_empty());

    let mut app = world.open();
    app.until_ready(ROUTES);
    app.until(|_| stalls.iter().any(Stall::is_waiting));
    let system = app.fader("Matrix In 1", DAC);
    app.run("fader.set", json!({ "id": system, "db": -9 }));
    app.until(|_| {
        let matrix = world.server.matrix();
        matrix.point("VAIO1.IN[1]", "ASIO32.OUT[1]") == (-9.0, false)
    });
    app.close();
}

/// 紀錄檔裡的位置；要依序出現。
#[track_caller]
fn assert_in_order(text: &str, expected: &[&str]) {
    let mut rest = text;
    for part in expected {
        let found = rest.split_once(part);
        rest = found
            .unwrap_or_else(|| panic!("找不到「{part}」：\n{text}"))
            .1;
    }
}

#[test]
fn 每次開啟與結束_寫下語言與啟用的插件() {
    let world = World::new("log-start");
    world.open().close();
    let text = read(&world, "soundfader");
    assert_in_order(
        &text,
        &[
            "[start] 介面語言 system，啟用的插件：",
            "soundfader.matrix 0.1.0、",
            "soundfader.windows 0.1.0",
            "[app] 已結束\n",
        ],
    );
}

#[test]
fn 軟體離線後恢復_各記一行並附上中斷多久_正常調整不記() {
    let world = World::new("log-offline");
    let mut app = world.open();
    app.until_ready(ROUTES);
    world.server.matrix().offline = true;
    app.until(|state| state["plugins"][MATRIX]["state"] == "offline");
    world.server.matrix().offline = false;
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    app.run("fader.set", json!({ "id": system, "db": -9 }));
    app.until(|state| state["faders"][&system]["db"] == -9.0);
    app.close();
    let text = read(&world, "soundfader");
    let own = text
        .lines()
        .filter(|line| line.contains("[soundfader.matrix]"));
    let own: Vec<_> = own.map(|line| line.split_once("] ").unwrap().1).collect();
    assert_eq!(own.len(), 3, "{own:?}");
    assert_eq!(own[..2], ["已連線", "連線中斷，沒有連上軟體"]);
    assert!(own[2].starts_with("連線恢復，中斷了 "), "{own:?}");
}

#[test]
fn 插件當掉後恢復_記下原因與中斷多久() {
    let world = World::new("log-crash");
    let mut app = world.open();
    app.until_ready(ROUTES);
    world.windows_event(&["crash"]);
    app.until(|state| state["plugins"][WINDOWS]["state"] == "restarting");
    app.until_ready(ROUTES);
    app.close();
    assert_in_order(
        &read(&world, "soundfader"),
        &[
            "[soundfader.windows] 已連線",
            "[soundfader.windows] 錯誤：連線中斷，插件重新啟動：意外結束，結束代碼 ",
            "[soundfader.windows] 連線恢復，中斷了 ",
        ],
    );
    // 插件自己的紀錄有當掉的位置
    let own = read(&world, "soundfader.windows");
    assert!(own.contains("panicked at"), "{own}");
}
