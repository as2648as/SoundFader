//! 讀取插件資料夾時的檢查。
#![allow(non_snake_case)]

use std::fs;
use std::path::{Path, PathBuf};

use sf_host::{PackageError, PluginPackage};

/// 建立只有 `plugin.json` 與一個執行檔的資料夾，旁邊另有一個不屬於它的執行檔。
fn folder(test: &str, protocol: &str, run: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("package")
        .join(test);
    let _ = fs::remove_dir_all(&root);
    let dir = root.join("plugin");
    fs::create_dir_all(dir.join("bin")).unwrap();
    fs::write(dir.join("bin/own.exe"), "").unwrap();
    fs::write(root.join("other.exe"), "").unwrap();
    fs::write(
        dir.join("plugin.json"),
        format!(
            r#"{{"id":"test.package","name":"a","version":"1","protocol":"{protocol}","run":["{run}"]}}"#
        ),
    )
    .unwrap();
    dir
}

/// 只有排法的插件；`file` 是 `plugin.json` 寫的檔案，`more` 是其他欄位。
fn layouts(test: &str, file: &str, more: &str) -> Result<PluginPackage, PackageError> {
    let dir = folder(test, "0.2", "");
    fs::write(dir.join("layouts.js"), "").unwrap();
    fs::write(dir.join("../outside.js"), "").unwrap();
    let json =
        format!(r#"{{"id":"test.package","name":"a","version":"1","layouts":"{file}"{more}}}"#);
    fs::write(dir.join("plugin.json"), json).unwrap();
    PluginPackage::load(&dir)
}

#[test]
fn 只有排法的插件_檔案在資料夾內才能載入() {
    let package = layouts("layouts", "./layouts.js", "").unwrap();
    assert!(!package.has_device());
    for (test, file) in [
        ("layouts-parent", "../outside.js"),
        ("layouts-missing", "none.js"),
        ("layouts-folder", "bin"),
    ] {
        let result = layouts(test, file, "");
        assert!(matches!(result, Err(PackageError::Invalid(_))), "{file}");
    }
}

#[test]
fn 執行檔在插件資料夾內_可以載入() {
    assert!(PluginPackage::load(&folder("inside", "0.2", "bin/own.exe")).is_ok());
}

#[test]
fn 執行檔在插件資料夾外_拒絕() {
    let absolute = std::env::current_exe()
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/");
    for (test, run) in [("parent", "../other.exe"), ("absolute", &absolute)] {
        let result = PluginPackage::load(&folder(test, "0.2", run));
        assert!(matches!(result, Err(PackageError::Invalid(_))), "{run}");
    }
}

#[test]
fn 找不到執行檔_拒絕() {
    let result = PluginPackage::load(&folder("missing", "0.2", "none.exe"));
    assert!(matches!(result, Err(PackageError::Invalid(_))));
}

#[test]
fn 沒有執行檔的插件_不看協定版本() {
    for (test, protocol) in [
        ("layouts-same", r#","protocol":"0.2""#),
        ("layouts-newer", r#","protocol":"9.0""#),
    ] {
        assert!(layouts(test, "layouts.js", protocol).is_ok(), "{protocol}");
    }
}

#[test]
fn 協定版本不相容_說明插件使用的版本() {
    let result = PluginPackage::load(&folder("protocol", "0.9", "bin/own.exe"));
    assert!(
        matches!(result, Err(PackageError::Incompatible { ref protocol }) if protocol == "0.9")
    );
}
