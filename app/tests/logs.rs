//! 紀錄檔的內容，以及寫不進去時不影響操作。
#![allow(non_snake_case)]

mod support;

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};
use sf_api::{ErrorCode, Settings};
use sf_host::Logs;
use soundfader_app::usage;
use support::*;
use tokio::sync::watch;
use tokio::time::sleep;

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

/// 用 Windows 內建的程式解開，確認別的程式也讀得懂；檔名 → 內容。
///
/// 它用系統的字碼頁讀路徑，英文 Windows 開不了中文的，所以先複製到英文的工作目錄，只傳相對的檔名。
fn unpack(world: &World, archive: &Path) -> BTreeMap<String, String> {
    let work = world.dir.join("unpack");
    let dir = work.join("files");
    fs::create_dir_all(&dir).unwrap();
    fs::copy(archive, work.join("archive.zip")).unwrap();
    let tar = Path::new(&std::env::var("SystemRoot").unwrap()).join("System32/tar.exe");
    let mut command = Command::new(tar);
    command.args(["-xf", "archive.zip", "-C", "files"]);
    command.current_dir(&work);
    assert!(command.status().unwrap().success());
    let mut found = BTreeMap::new();
    for (prefix, folder) in [("", dir.clone()), ("logs/", dir.join("logs"))] {
        for file in fs::read_dir(folder).unwrap().flatten() {
            if file.path().is_file() {
                let name = format!("{prefix}{}", file.file_name().to_str().unwrap());
                found.insert(name, fs::read_to_string(file.path()).unwrap());
            }
        }
    }
    found
}

const DEMO: &str = "soundfader.demo";

#[test]
fn 匯出診斷資料_包含環境_設定摘要與所有紀錄_沒有個人內容() {
    let mut world = World::new("export");
    let home = std::env::var("USERPROFILE").unwrap();
    let user = std::env::var("USERNAME").unwrap();
    world.environment = format!("SoundFader 0.0.0\n{home}\\環境");
    world.install("demo", "sf-test-export.exe", &[]);
    let folder = world.dir.join("下載");
    fs::rename(world.plugin("demo"), &folder).unwrap();
    // 更新前的版本留下的紀錄，還沒有拿掉個人內容
    fs::create_dir_all(world.dir.join("data/logs")).unwrap();
    let old = format!("無法讀取 {home}\\secret\\a.txt；{user} 的耳機；引擎叫做 My Studio\n");
    fs::write(world.dir.join("data/logs/old.2026-01-01.log"), old).unwrap();

    let mut app = world.open();
    app.until_ready(ROUTES);
    *world.chosen.0.lock().unwrap() = Some(folder);
    app.run("plugin.add", json!({}));
    app.run("plugin.enable", json!({ "id": DEMO }));
    app.until(|state| state["plugins"][DEMO]["settings"][0].is_object());
    let values = json!({ "name": "My Studio", "speed": "fast" });
    app.run("plugin.configure", json!({ "id": DEMO, "values": values }));

    let archive = world.dir.join("診斷.zip");
    *world.chosen.0.lock().unwrap() = Some(archive.clone());
    assert_eq!(app.run("logs.export", json!({})), json!({ "saved": true }));
    app.close();

    let files = unpack(&world, &archive);
    assert_eq!(files["environment.txt"], "SoundFader 0.0.0\n…\\環境");
    assert_eq!(
        files["logs/old.2026-01-01.log"],
        "無法讀取 …\\a.txt；*** 的耳機；引擎叫做 ***\n"
    );
    let own = |(name, _): &(&String, &String)| name.starts_with("logs/soundfader.2");
    let (_, own) = files.iter().find(own).unwrap();
    assert!(own.contains("[soundfader.matrix] 已連線"), "{own}");
    let settings: Json = serde_json::from_str(&files["settings.json"]).unwrap();
    let demo = settings["plugins"].as_array().unwrap().iter();
    let demo = demo.clone().find(|plugin| plugin["id"] == DEMO).unwrap();
    // 選單的項目看得到，使用者填的文字看不到
    assert_eq!(
        demo["settings"],
        json!({ "name": "(文字)", "speed": "fast" })
    );
    assert_eq!(settings["settings"]["logUsage"], false);
    for (name, text) in &files {
        let text = text.to_lowercase();
        for hidden in [&user, "my studio", ":\\", ":/"] {
            assert!(!text.contains(&hidden.to_lowercase()), "{name} 有 {hidden}");
        }
    }
}

#[test]
fn 匯出診斷資料_取消或失敗時不留下檔案_原本的檔案不變() {
    let world = World::new("export-failed");
    let mut app = world.open();
    let cancelled = app.run("logs.export", json!({}));
    assert_eq!(cancelled, json!({ "saved": false }));

    let place = world.dir.join("匯出");
    fs::create_dir_all(&place).unwrap();
    let archive = place.join("a.zip");
    fs::write(&archive, "原本的").unwrap();
    *world.chosen.0.lock().unwrap() = Some(archive.clone());
    // 寫到一半時，有一份紀錄讀不到
    let mut alone = OpenOptions::new();
    alone.create(true).write(true).share_mode(0);
    let locked = alone.open(world.dir.join("data/logs/z.log")).unwrap();
    let failed = app.call("logs.export", json!({})).unwrap_err();
    assert_eq!(failed.code, ErrorCode::Failed);
    assert!(!failed.message.is_empty());
    assert_eq!(fs::read_to_string(&archive).unwrap(), "原本的");
    assert_eq!(fs::read_dir(&place).unwrap().count(), 1);

    // 可以再試一次，並取代原本的
    drop(locked);
    assert_eq!(app.run("logs.export", json!({})), json!({ "saved": true }));
    assert!(unpack(&world, &archive).contains_key("environment.txt"));
    app.close();
}

#[test]
fn 開啟紀錄資料夾_還沒寫出的次數先寫好() {
    let world = World::new("log-folder");
    let mut app = world.open();
    for _ in 0..3 {
        app.logs.log("soundfader").write("test", "一樣的");
    }
    app.run("logs.open", json!({}));
    let shown = world.chosen.0.lock().unwrap().clone().unwrap();
    assert_eq!(shown, world.dir.join("data/logs"));
    let text = read(&world, "soundfader");
    assert!(text.contains("相同的紀錄共 3 次：一樣的"), "{text}");
    app.close();
}

#[tokio::test]
async fn 記錄用量_打開後才定時寫入_關閉後停止() {
    const INTERVAL: Duration = Duration::from_millis(10);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("usage");
    let _ = fs::remove_dir_all(&dir);
    let logs = Logs::open(dir.clone());
    let written = || {
        assert!(logs.flush(Duration::from_secs(20)));
        let files = fs::read_dir(&dir).into_iter().flatten().flatten();
        files
            .map(|file| fs::read_to_string(file.path()).unwrap())
            .collect::<String>()
    };
    let settings = watch::Sender::new(Settings::default());
    let work = usage::follow(settings.subscribe(), logs.log("usage"), INTERVAL);
    let work = tokio::spawn(work);
    sleep(INTERVAL * 10).await;
    assert_eq!(written(), "");

    settings.send_modify(|settings| settings.log_usage = true);
    let limit = Instant::now() + Duration::from_secs(20);
    while written().is_empty() {
        assert!(Instant::now() < limit);
        sleep(INTERVAL).await;
    }
    let text = written();
    let line = text.lines().next().unwrap().split_once("[usage] ").unwrap();
    let program = std::env::current_exe().unwrap();
    let program = program.file_name().unwrap().to_str().unwrap();
    let own = line.1.split('，').find(|one| one.starts_with(program));
    let numbers = own.unwrap()[program.len()..].trim();
    let (memory, cpu) = numbers.split_once(" MB ").unwrap();
    assert!(memory.parse::<f64>().unwrap() > 0.0, "{numbers}");
    let cpu: f64 = cpu.trim_end_matches('%').parse().unwrap();
    assert!((0.0..=100.0).contains(&cpu), "{numbers}");

    settings.send_modify(|settings| settings.log_usage = false);
    sleep(INTERVAL * 5).await;
    let stopped = written();
    sleep(INTERVAL * 10).await;
    assert_eq!(written(), stopped);

    drop(settings);
    work.await.unwrap();
}

#[test]
fn 裝置的音訊重建_只記一行並寫明影響幾條_沒有重新取得才算錯誤() {
    let world = World::new("log-rebuild");
    let mut app = world.open();
    app.until_ready(ROUTES);
    world.windows_event(&["start", HEADPHONES, "30", "music.exe"]);
    app.until(|state| {
        entries(state, "faders")
            .iter()
            .any(|fader| fader["defaultNames"][0] == "music")
    });
    world.windows_event(&["rebuild", SPEAKERS]);
    world.windows_event(&["lose", HEADPHONES]);
    // 不能用的裝置最後不再列出
    app.until(|state| {
        let groups = entries(state, "groups");
        let own = groups.iter().filter(|group| group["plugin"] == WINDOWS);
        own.filter(|group| group["listed"] == true).count() == 1
    });
    app.close();
    let text = read(&world, "soundfader.windows");
    let own = text.lines().filter(|line| line.contains("[plugin] "));
    let mut own: Vec<_> = own
        .map(|line| line.split_once("[plugin] ").unwrap().1)
        .collect();
    own.sort_unstable();
    assert_eq!(
        own,
        [
            "Speakers 的音訊重建了，影響 2 條連線，2 條沒有再連線",
            "錯誤：無法重新取得裝置 Headphones，不再列出，等下一次通知再試",
        ]
    );
}
