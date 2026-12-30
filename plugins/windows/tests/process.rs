//! 由檢查工具與真的插件管理員執行接上假 Windows 音效的插件，不會改到電腦的設定。
#![allow(non_snake_case)]

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use sf_host::{Logs, PluginEvent, PluginHost, PluginMessage, PluginPackage, Timing};
use sf_protocol::{Configure, Db, Set, SetItem, Value, Watch};
use tokio::time::sleep;

/// 組成插件資料夾；`arguments` 是額外的啟動參數。
fn plugin_folder(test: &str, arguments: &[&str]) -> PathBuf {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("windows")
        .join(test);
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
    let program = r#""soundfader-windows.exe""#;
    assert!(manifest.contains(program));
    let run = [&["fake.exe"], arguments].concat();
    let run = serde_json::to_string(&run).unwrap();
    let run = run.trim_matches(['[', ']']);
    fs::write(dir.join("plugin.json"), manifest.replace(program, run)).unwrap();
    dir
}

#[tokio::test]
async fn 用檢查工具執行_只略過路由_提醒與項目狀態_其他都通過() {
    let options = sf_plugin_check::Options {
        change_values: true,
        builtin: true,
        ..sf_plugin_check::Options::default()
    };
    let report = sf_plugin_check::check(&plugin_folder("check", &[]), &options).await;
    assert!(report.passed(), "{report}");
    // 沒有來源，所以沒有路由可以檢查，也不會建立路由
    assert_eq!(report.skipped(), 4, "{report}");
}

/// 讀一次音量表要 100 毫秒，比間隔的 33 毫秒慢；累積的次數不能擋住其他要求。
#[tokio::test]
async fn 讀音量表比間隔慢_設定與監看仍很快回覆_恢復後音量表繼續更新() {
    let journal = Path::new(env!("CARGO_TARGET_TMPDIR")).join("windows-slow-meters.txt");
    fs::write(&journal, "event\tmeters\t100\n").unwrap();
    let dir = plugin_folder("slow-meters", &["--journal", journal.to_str().unwrap()]);
    let logs = Path::new(env!("CARGO_TARGET_TMPDIR")).join("windows-logs");
    let mut host = PluginHost::new(Logs::open(logs), Timing::default());
    let (plugin, mut events) = host.start(PluginPackage::load(&dir).unwrap()).unwrap();
    while !matches!(events.recv().await, Some(PluginEvent::Running { .. })) {}
    let meters = Arc::new(AtomicUsize::new(0));
    tokio::spawn({
        let meters = meters.clone();
        async move {
            while let Some(event) = events.recv().await {
                if matches!(event, PluginEvent::Message(PluginMessage::Meter(_))) {
                    meters.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    });
    plugin.request(&Configure::default()).await.unwrap();
    let mut faders = plugin.list(Vec::new()).await.unwrap().faders.into_iter();
    let speakers = faders.find(|fader| fader.source.is_none());
    let speakers = speakers.expect("裝置要有總音量");
    let volume = speakers.volumes[0].clone();
    let watch = Watch {
        items: vec![volume.clone()],
        meters: speakers.meters,
    };
    plugin.request(&watch).await.unwrap();

    for db in [-20.0, -21.0, -22.0] {
        sleep(Duration::from_secs(1)).await;
        let asked = Instant::now();
        let set = Set {
            batch: 1,
            items: vec![SetItem {
                id: volume.clone(),
                value: Value::Level(Db(db)),
                create: false,
            }],
        };
        plugin.request(&set).await.unwrap();
        plugin.request(&watch).await.unwrap();
        let time = asked.elapsed();
        assert!(time < Duration::from_millis(700), "{db}：{time:?}");
    }

    let mut file = OpenOptions::new().append(true).open(&journal).unwrap();
    file.write_all(b"event\tmeters\t0\n").unwrap();
    sleep(Duration::from_millis(300)).await;
    let before = meters.load(Ordering::Relaxed);
    sleep(Duration::from_secs(1)).await;
    let updated = meters.load(Ordering::Relaxed) - before;
    assert!(updated > 10, "{updated}");
    host.shutdown().await;
}
