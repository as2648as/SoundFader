//! 由真的插件管理員執行 Matrix 插件，透過 UDP 連到假的 Matrix。
#![allow(non_snake_case)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sf_host::{
    Logs, Plugin, PluginEvent, PluginEvents, PluginHost, PluginMessage, PluginPackage, Timing,
};
use sf_matrix_sim::{Matrix, Server};
use sf_protocol::{Configure, Connection, Db, Set, SetItem, SettingValue, Value, Watch};

/// 只用來避免測試卡住，正常情況不會等到。
const WATCHDOG: Duration = Duration::from_secs(20);
const GAIN: &str = "g:VAIO1.IN/1>ASIO32.OUT/1";

/// 組成插件資料夾，並指定連到假的 Matrix。
fn plugin_folder(test: &str, port: u16) -> PathBuf {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("matrix")
        .join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("locales")).unwrap();
    fs::hard_link(
        env!("CARGO_BIN_EXE_soundfader-matrix"),
        dir.join("soundfader-matrix.exe"),
    )
    .unwrap();
    for locale in fs::read_dir(source.join("locales")).unwrap() {
        let locale = locale.unwrap();
        fs::copy(locale.path(), dir.join("locales").join(locale.file_name())).unwrap();
    }
    let manifest = fs::read_to_string(source.join("plugin.json")).unwrap();
    let run = format!(r#""soundfader-matrix.exe", "--port", "{port}""#);
    fs::write(
        dir.join("plugin.json"),
        manifest.replace(r#""soundfader-matrix.exe""#, &run),
    )
    .unwrap();
    dir
}

async fn start(test: &str, port: u16) -> (PluginHost, Plugin, PluginEvents) {
    let logs = Path::new(env!("CARGO_TARGET_TMPDIR")).join("matrix-logs");
    let mut host = PluginHost::new(Logs::open(logs), Timing::default());
    let package = PluginPackage::load(&plugin_folder(test, port)).unwrap();
    let (plugin, mut events) = host.start(package).unwrap();
    wait_until_running(&mut events).await;
    plugin.request(&Configure::default()).await.unwrap();
    wait_for_connection(&mut events, Connection::Connected).await;
    (host, plugin, events)
}

async fn wait_until_running(events: &mut PluginEvents) {
    let running =
        async { while !matches!(events.recv().await, Some(PluginEvent::Running { .. })) {} };
    tokio::time::timeout(WATCHDOG, running)
        .await
        .expect("插件沒有啟動");
}

async fn wait_for<T>(
    events: &mut PluginEvents,
    mut pick: impl FnMut(PluginMessage) -> Option<T>,
) -> T {
    tokio::time::timeout(WATCHDOG, async {
        loop {
            if let PluginEvent::Message(message) = events.recv().await.expect("插件提早結束")
                && let Some(value) = pick(message)
            {
                return value;
            }
        }
    })
    .await
    .expect("等不到預期的訊息")
}

async fn wait_for_connection(events: &mut PluginEvents, connection: Connection) {
    wait_for(events, |message| {
        matches!(message, PluginMessage::Status(status) if status.connection == connection)
            .then_some(())
    })
    .await;
}

async fn reported_gain(events: &mut PluginEvents) -> Value {
    wait_for(events, |message| match message {
        PluginMessage::State(state) => state
            .items
            .into_iter()
            .find(|item| item.id == GAIN)
            .and_then(|item| item.value),
        _ => None,
    })
    .await
}

fn set_gain(gain: f64) -> Set {
    Set {
        batch: 1,
        items: vec![SetItem {
            id: GAIN.to_owned(),
            value: Value::Level(Db(gain)),
            create: false,
        }],
    }
}

#[tokio::test]
async fn 雙向同步_離線與重連_透過真的UDP都正常() {
    let server = Server::start(Matrix::default()).unwrap();
    let (_host, plugin, mut events) = start("sync", server.port()).await;
    let watch = Watch {
        items: vec![GAIN.to_owned()],
        meters: vec![],
    };
    plugin.request(&watch).await.unwrap();
    assert_eq!(reported_gain(&mut events).await, Value::Level(Db(0.0)));

    plugin.request(&set_gain(-9.0)).await.unwrap();
    assert_eq!(reported_gain(&mut events).await, Value::Level(Db(-9.0)));
    let changed = Instant::now();
    server
        .matrix()
        .set_point("VAIO1.IN[1]", "ASIO32.OUT[1]", -15.0, false);
    assert_eq!(reported_gain(&mut events).await, Value::Level(Db(-15.0)));
    assert!(changed.elapsed() < Duration::from_millis(500));

    server.matrix().offline = true;
    wait_for_connection(&mut events, Connection::Offline).await;
    plugin.request(&set_gain(0.0)).await.unwrap();
    let reason = wait_for(&mut events, |event| match event {
        PluginMessage::State(state) => state.items.into_iter().next()?.reason,
        _ => None,
    });
    assert_eq!(reason.await.key, "error.offline");
    server.matrix().offline = false;
    wait_for_connection(&mut events, Connection::Connected).await;
    assert_eq!(reported_gain(&mut events).await, Value::Level(Db(-15.0)));
}

fn use_port(port: u16) -> Configure {
    Configure {
        values: [("port".to_owned(), SettingValue::Number(port.into()))].into(),
        ..Configure::default()
    }
}

#[tokio::test]
async fn 更改連接埠_改連到新的Matrix_不能接受時維持原本的() {
    let server = Server::start(Matrix::default()).unwrap();
    let mut other = Matrix::default();
    other.set_point("VAIO1.IN[1]", "ASIO32.OUT[1]", -21.0, false);
    let other = Server::start(other).unwrap();
    let (_host, plugin, mut events) = start("port", server.port()).await;
    let watch = Watch {
        items: vec![GAIN.to_owned()],
        meters: vec![],
    };
    plugin.request(&watch).await.unwrap();
    assert_eq!(reported_gain(&mut events).await, Value::Level(Db(0.0)));

    // 真的 Matrix 的連接埠
    assert!(plugin.request(&use_port(6980)).await.is_err());
    plugin.request(&set_gain(-3.0)).await.unwrap();
    assert_eq!(reported_gain(&mut events).await, Value::Level(Db(-3.0)));

    plugin.request(&use_port(other.port())).await.unwrap();
    wait_for_connection(&mut events, Connection::Connected).await;
    assert_eq!(reported_gain(&mut events).await, Value::Level(Db(-21.0)));
}

#[tokio::test]
async fn 用檢查工具執行_只略過圖示_提醒與項目狀態_其他都通過() {
    // 檢查工具會問第一個來源接到第一個群組；麥克風沒有接到那裡，才能檢查不擅自建立
    let mut matrix = Matrix::default();
    matrix.set_point("ASIO64A.IN[1]", "WIN1.OUT[1]", -3.0, false);
    let server = Server::start(matrix).unwrap();
    let options = sf_plugin_check::Options {
        change_values: true,
        builtin: true,
        ..sf_plugin_check::Options::default()
    };
    let report = sf_plugin_check::check(&plugin_folder("check", server.port()), &options).await;
    assert!(report.passed(), "{report}");
    // 沒有圖示，也沒有出現提醒與項目狀態
    assert_eq!(report.skipped(), 3, "{report}");
}
