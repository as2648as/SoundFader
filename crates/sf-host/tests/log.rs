//! 紀錄檔的內容、上限，以及寫不進去時的行為。
#![allow(non_snake_case)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sf_host::Logs;

/// 只用來避免測試卡住，正常情況不會等到。
const WATCHDOG: Duration = Duration::from_secs(20);

fn folder(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("log")
        .join(test);
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_file(&dir);
    fs::create_dir_all(dir.parent().unwrap()).unwrap();
    dir
}

/// 唯一的紀錄檔。
fn file(dir: &Path) -> PathBuf {
    let files: Vec<_> = fs::read_dir(dir).unwrap().flatten().collect();
    assert_eq!(files.len(), 1, "{files:?}");
    files[0].path()
}

/// 每一行去掉時間。
fn lines(dir: &Path) -> Vec<String> {
    let text = fs::read_to_string(file(dir)).unwrap();
    let start = "2026-12-30 08:00:00.000 ".len();
    text.lines().map(|line| line[start..].to_owned()).collect()
}

#[test]
fn 相同的紀錄連續出現_只寫第一次與總次數_中間不同的都留著() {
    let dir = folder("repeats");
    let logs = Logs::open(dir.clone());
    let log = logs.log("app");
    for _ in 0..3 {
        log.write("check", "連不上");
    }
    log.write("check", "找不到");
    log.write("check", "連不上");
    log.write("check", "連不上");
    log.write("check", "好了");
    assert!(logs.flush(WATCHDOG));
    assert_eq!(
        lines(&dir),
        [
            "[check] 連不上",
            "[check] 相同的紀錄共 3 次：連不上",
            "[check] 找不到",
            "[check] 連不上",
            "[check] 相同的紀錄共 2 次：連不上",
            "[check] 好了",
        ]
    );
}

#[test]
fn 不同來源穿插_各自合併且都沒有遺漏() {
    let dir = folder("sources");
    let logs = Logs::open(dir.clone());
    let log = logs.log("app");
    for _ in 0..2 {
        log.write("a", "相同");
        log.write("b", "相同");
    }
    log.write("b", "不同");
    assert!(logs.flush(WATCHDOG));
    assert_eq!(
        lines(&dir),
        [
            "[a] 相同",
            "[b] 相同",
            "[b] 相同的紀錄共 2 次：相同",
            "[b] 不同",
            "[a] 相同的紀錄共 2 次：相同",
        ]
    );
}

#[test]
fn 結束時還有沒寫出的次數_補寫一次_再出現時寫新的總數() {
    let dir = folder("flush");
    let logs = Logs::open(dir.clone());
    let log = logs.log("app");
    log.write("check", "連不上");
    log.write("check", "連不上");
    assert!(logs.flush(WATCHDOG));
    assert!(logs.flush(WATCHDOG));
    log.write("check", "連不上");
    assert!(logs.flush(WATCHDOG));
    assert_eq!(
        lines(&dir),
        [
            "[check] 連不上",
            "[check] 相同的紀錄共 2 次：連不上",
            "[check] 相同的紀錄共 3 次：連不上",
        ]
    );
}

#[test]
fn 內容有很多行_後面的行縮排_不會看成另一則() {
    let dir = folder("lines");
    let logs = Logs::open(dir.clone());
    logs.log("app").error("page", "壞了\n第 2 行\n");
    assert!(logs.flush(WATCHDOG));
    let text = fs::read_to_string(file(&dir)).unwrap();
    assert!(
        text.ends_with(" [page] 錯誤：壞了\n    第 2 行\n"),
        "{text}"
    );
}

#[test]
fn 檔案達到10MB_說明後今天不再記錄_重新開啟也一樣() {
    let dir = folder("full");
    let logs = Logs::open(dir.clone());
    logs.log("app").write("a", "第一則");
    assert!(logs.flush(WATCHDOG));
    drop(logs);
    let path = file(&dir);
    let nearly = 10 * 1024 * 1024 - 10;
    let existing = fs::OpenOptions::new().write(true).open(&path).unwrap();
    existing.set_len(nearly).unwrap();

    for _ in 0..2 {
        let logs = Logs::open(dir.clone());
        let log = logs.log("app");
        log.write("a", "剛好寫滿");
        log.write("a", "不再記錄");
        assert!(logs.flush(WATCHDOG));
    }
    let content = fs::read(&path).unwrap();
    let added = String::from_utf8_lossy(&content[nearly as usize..]).into_owned();
    assert!(
        added.ends_with("[a] 剛好寫滿\n已達 10 MB，今天不再記錄\n"),
        "{added}"
    );
    assert_eq!(added.lines().count(), 2, "{added}");
}

#[test]
fn 寫不進去_馬上返回且不反覆重試() {
    let dir = folder("blocked");
    // 該是資料夾的位置有一個檔案，所以不能建立紀錄檔
    fs::write(&dir, "").unwrap();
    let logs = Logs::open(dir.clone());
    let log = logs.log("app");
    log.write("a", "第一則");
    assert!(logs.flush(WATCHDOG));
    fs::remove_file(&dir).unwrap();
    log.write("a", "第二則");
    assert!(logs.flush(WATCHDOG));
    assert!(!dir.exists(), "一分鐘後才再試");
}

#[test]
fn 個人內容_寫進檔案前就拿掉_截短時也不留下一部分() {
    let dir = folder("private");
    let logs = Logs::open(dir.clone());
    logs.hide("我的工作室");
    let log = logs.log("app");
    let home = std::env::var("USERPROFILE").unwrap();
    let user = std::env::var("USERNAME").unwrap();
    log.write(
        "save",
        &format!("無法寫入 {home}\\設定\\layout.json：我的工作室"),
    );
    log.write("save", &format!("{user} 的耳機"));
    // 截短的位置剛好在要隱藏的文字中間
    log.write("long", &format!("{}我的工作室", "長".repeat(3998)));
    assert!(logs.flush(WATCHDOG));
    let lines = lines(&dir);
    assert_eq!(lines[0], "[save] 無法寫入 …\\layout.json：***");
    assert_eq!(lines[1], "[save] *** 的耳機");
    assert!(!lines[2].contains('我'), "{}", lines[2]);
}
