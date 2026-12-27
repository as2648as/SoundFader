//! 用檢查工具執行接上假 Windows 音效的插件，不會改到電腦的設定。
#![allow(non_snake_case)]

use std::fs;
use std::path::{Path, PathBuf};

fn plugin_folder() -> PathBuf {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("windows-check");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("locales")).unwrap();
    // 換成假的執行檔；名稱不同，才不會誤用真的插件
    fs::hard_link(
        env!("CARGO_BIN_EXE_sf-plugin-windows-fake"),
        dir.join("fake.exe"),
    )
    .unwrap();
    for locale in fs::read_dir(source.join("locales")).unwrap() {
        let locale = locale.unwrap();
        fs::copy(locale.path(), dir.join("locales").join(locale.file_name())).unwrap();
    }
    let manifest = fs::read_to_string(source.join("plugin.json")).unwrap();
    assert!(manifest.contains("soundfader-windows.exe"));
    fs::write(
        dir.join("plugin.json"),
        manifest.replace("soundfader-windows.exe", "fake.exe"),
    )
    .unwrap();
    dir
}

#[tokio::test]
async fn 用檢查工具執行_只略過路由與提醒_其他都通過() {
    let options = sf_plugin_check::Options {
        change_values: true,
        builtin: true,
        ..sf_plugin_check::Options::default()
    };
    let report = sf_plugin_check::check(&plugin_folder(), &options).await;
    assert!(report.passed(), "{report}");
    // 沒有來源，所以沒有路由可以檢查，也不會建立路由
    assert_eq!(report.skipped(), 3, "{report}");
}
