//! 主程式當掉時寫進紀錄檔。要更換整個程式的 panic 處理，所以自己一個測試檔。
#![allow(non_snake_case)]

use std::fs;
use std::path::Path;
use std::thread;

use sf_host::Logs;
use soundfader_app::report;

#[test]
fn 程式當掉_寫下位置與原因_結束前都寫進檔案() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("report");
    let _ = fs::remove_dir_all(&dir);
    let logs = Logs::open(dir.clone());
    report::begin(logs.log("soundfader"));
    for _ in 0..3 {
        report::error("無法重新載入畫面");
    }
    report::page_error("TypeError: x\n    at http://tauri.localhost/assets/index.js:1:2");
    let line = line!() + 1;
    let crashed = thread::spawn(|| panic!("少了一支推桿"));
    assert!(crashed.join().is_err());

    // 沒有另外要求寫完，次數也已經補上
    let file = fs::read_dir(&dir).unwrap().flatten().next().unwrap();
    let text = fs::read_to_string(file.path()).unwrap();
    for expected in [
        "[app] 錯誤：無法重新載入畫面\n",
        "[app] 相同的紀錄共 3 次：錯誤：無法重新載入畫面\n",
        "[page] 錯誤：TypeError: x\n        at http://tauri.localhost/assets/index.js:1:2\n",
        "少了一支推桿",
        &format!("report.rs:{line}:"),
    ] {
        assert!(text.contains(expected), "找不到「{expected}」：\n{text}");
    }
}
