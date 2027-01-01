#![allow(non_snake_case)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sf_plugin_check::{Options, Outcome, Report, check};

/// 建立以指定模式執行的插件資料夾。
fn plugin_folder(test: &str, mode: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("check")
        .join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::hard_link(
        env!("CARGO_BIN_EXE_sf-plugin-check-sample"),
        dir.join("sample.exe"),
    )
    .unwrap();
    fs::create_dir_all(dir.join("locales")).unwrap();
    fs::write(dir.join("locales/en.json"), r#"{"unknown":"Unknown"}"#).unwrap();
    fs::write(
        dir.join("plugin.json"),
        format!(
            r#"{{"id":"test.{mode}","name":"測試","version":"1","protocol":"0.2","run":["sample.exe","{mode}"]}}"#
        ),
    )
    .unwrap();
    dir
}

fn options() -> Options {
    Options {
        wait: Duration::from_millis(300),
        quiet: Duration::from_millis(50),
        log_dir: Path::new(env!("CARGO_TARGET_TMPDIR")).join("check-logs"),
        ..Options::default()
    }
}

fn problems<'a>(report: &'a Report, name: &str) -> &'a [String] {
    match report.outcome(name) {
        Some(Outcome::Failed(problems)) => problems,
        _ => &[],
    }
}

#[tokio::test]
async fn 插件每一項都做錯_逐項列出不符合的地方() {
    let dir = plugin_folder("faulty", "faulty");
    fs::write(dir.join("locales/en.json"), r#"{"known":"{name}"}"#).unwrap();
    fs::write(dir.join("locales/ja.json"), r#"{"known":"","extra":""}"#).unwrap();
    let mut options = Options {
        builtin: true,
        ..options()
    };
    options.timing.shutdown_timeout = Duration::from_millis(50);
    let report = check(&dir, &options).await;

    let expected = [
        ("語言檔", "缺少 zh-TW.json"),
        ("語言檔", "ja.json「known」的參數和 en.json 不同"),
        ("語言檔", "en.json 缺少「extra」"),
        ("清單", "群組「same」重複"),
        ("清單", "推桿「lost」指向不存在的群組「nowhere」"),
        ("清單", "推桿「lost」的來源「gone」不在清單裡"),
        ("清單", "推桿「empty」沒有音量也沒有靜音"),
        ("清單", "群組「same」有多支總輸出"),
        ("清單", "音量「unreported」的範圍下限不低於上限"),
        ("清單", "電平「wrong-type」和可設定的項目用了相同代號"),
        ("清單", "選項「option」沒有項目"),
        ("清單", "選項「option」屬於不存在的群組、來源或推桿"),
        ("清單", "選項「option」有 main，只能屬於整個插件"),
        ("清單", "選項「option」有 main，但沒有項目寫明代表哪個群組"),
        (
            "清單",
            "選項「always」的項目「a」指向不存在的群組「same-group」",
        ),
        ("清單", "選項「always」有多個項目代表群組「same-group」"),
        (
            "項目的狀態",
            "「always」的項目「b」指向不存在的指令「gone」",
        ),
        ("項目的狀態", "「always」沒有項目「lost」"),
        ("文字代號", "預設語言沒有「missing.mark」"),
        ("路由", "有可以接的來源，但沒有可以接收來源的群組"),
        ("設定頁", "設定「split」的 auto 要寫成 1,2,3-4 這種格式"),
        ("圖示", "圖示「broken」：圖示內容和標示的格式不符"),
        ("回報目前的值", "沒有回報「unreported」目前的值"),
        ("回報目前的值", "「wrong-type」回報了不符合類型的值"),
        ("取消後停止電平", "watch 清空後仍持續送出電平"),
        ("設定後回報", "設定「wrong-type」後沒有用 state 回答"),
        ("不認得的要求", "執行不存在的指令要回覆錯誤"),
        ("不認得的要求", "設定不存在的項目要回答原因"),
        ("設定頁", "用按鈕開啟的設定要有標題"),
        ("設定頁", "設定「number」重複"),
        ("設定頁", "設定「number」的預設值不在可以選的範圍內"),
        ("設定頁", "不接受空的設定"),
        ("文字代號", "預設語言沒有「missing.field」"),
        ("提醒", "提醒「notice」超過兩個按鈕"),
        ("提醒", "提醒「notice」有多個主要按鈕"),
        ("提醒", "提醒「notice」的按鈕指向不存在的指令或選項"),
        ("提醒", "提醒「notice」指向不存在的群組、來源或推桿"),
        ("文字代號", "預設語言沒有「missing.button」"),
        ("文字代號", "「known」沒有提供參數 name"),
        ("訊息格式", "除錯文字"),
        ("正常結束", "收到 shutdown 後沒有在時限內結束"),
    ];
    for (name, problem) in expected {
        assert!(
            problems(&report, name)
                .iter()
                .any(|found| found.contains(problem)),
            "「{name}」沒有列出「{problem}」\n{report}"
        );
    }
}

#[tokio::test]
async fn 沒有要求改變數值_只寫回目前的值() {
    let dir = plugin_folder("same", "recorder");
    let report = check(&dir, &options()).await;
    assert!(report.passed(), "{report}");
    let sets = fs::read_to_string(dir.join("sets.txt")).unwrap();
    assert_eq!(
        sets.lines().collect::<Vec<_>>(),
        ["volume Level(Db(-10.0))", "mute Switch(false)"]
    );
}

#[tokio::test]
async fn 要求改變數值_只降低音量或靜音並恢復原值() {
    let dir = plugin_folder("change", "recorder");
    let options = Options {
        change_values: true,
        ..options()
    };
    let report = check(&dir, &options).await;
    assert!(report.passed(), "{report}");
    let sets = fs::read_to_string(dir.join("sets.txt")).unwrap();
    assert_eq!(
        sets.lines().skip(2).collect::<Vec<_>>(),
        [
            "volume Level(Db(-16.0))",
            "volume Level(Db(-10.0))",
            "mute Switch(true)",
            "mute Switch(false)",
        ]
    );
}

#[tokio::test]
async fn 沒有照設定改變又不說原因_列出是哪個項目() {
    let options = Options {
        change_values: true,
        ..options()
    };
    let report = check(&plugin_folder("stubborn", "stubborn"), &options).await;
    let found = problems(&report, "改變並恢復");
    assert_eq!(found.len(), 2, "{report}");
    assert!(
        found.iter().all(|it| it.contains("沒有附上原因")),
        "{report}"
    );
}

#[tokio::test]
async fn 插件的協定版本不符_說明版本並停止檢查() {
    let dir = plugin_folder("protocol", "recorder");
    let manifest = fs::read_to_string(dir.join("plugin.json")).unwrap();
    fs::write(
        dir.join("plugin.json"),
        manifest.replace(r#""protocol":"0.2""#, r#""protocol":"0.9""#),
    )
    .unwrap();
    let report = check(&dir, &options()).await;
    assert!(
        problems(&report, "plugin.json")[0].contains("0.9"),
        "{report}"
    );
}

#[test]
fn 文件中的schema_和目前的協定一致() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/plugin-protocol.schema.json");
    let file: serde_json::Value =
        serde_json::from_slice(&fs::read(path).unwrap_or_default()).unwrap_or_default();
    assert!(
        file == sf_protocol::schema(),
        "請執行 pnpm schema 更新 docs/plugin-protocol.schema.json"
    );
}
