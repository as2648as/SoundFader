//! 由真的插件管理員執行範例插件，確認從外面看得到的行為。
#![allow(non_snake_case)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use sf_host::{
    End, Logs, Plugin, PluginEvent, PluginEvents, PluginHost, PluginMessage, PluginPackage, Timing,
};
use sf_protocol::{
    Availability, Configure, Db, KnownRoute, Label, List, Run, RunEvent, Scope, Set, SetItem,
    SettingValue, State, StateItem, Value, Watch,
};

/// 只用來避免測試卡住，正常情況不會等到。
const WATCHDOG: Duration = Duration::from_secs(20);

/// 組成一個完整的插件資料夾；可以換識別碼，讓同一個插件執行兩份。
fn plugin_folder(test: &str, id: &str) -> PathBuf {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("demo")
        .join(test)
        .join(id);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("locales")).unwrap();
    fs::hard_link(
        env!("CARGO_BIN_EXE_soundfader-demo"),
        dir.join("soundfader-demo.exe"),
    )
    .unwrap();
    for locale in fs::read_dir(source.join("locales")).unwrap() {
        let locale = locale.unwrap();
        fs::copy(locale.path(), dir.join("locales").join(locale.file_name())).unwrap();
    }
    for file in ["layouts.js", "styles.js"] {
        fs::write(dir.join(file), "export default []").unwrap();
    }
    let manifest = fs::read_to_string(source.join("plugin.json")).unwrap();
    fs::write(
        dir.join("plugin.json"),
        manifest.replace("soundfader.demo", id),
    )
    .unwrap();
    dir
}

fn host(test: &str) -> PluginHost {
    let logs = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("demo")
        .join(test)
        .join("logs");
    let timing = Timing {
        restart_delays: vec![Duration::from_millis(1)],
        ..Timing::default()
    };
    PluginHost::new(Logs::open(logs), timing)
}

/// 啟動一份範例插件，等到可以送出要求。
async fn start(host: &mut PluginHost, test: &str, id: &str) -> (Plugin, PluginEvents, u32) {
    let package = PluginPackage::load(&plugin_folder(test, id)).unwrap();
    let (plugin, mut events) = host.start(package).unwrap();
    let process_id = wait_until_running(&mut events).await;
    (plugin, events, process_id)
}

async fn wait_for<T>(
    events: &mut PluginEvents,
    mut pick: impl FnMut(PluginEvent) -> Option<T>,
) -> T {
    tokio::time::timeout(WATCHDOG, async {
        loop {
            let event = events.recv().await.expect("還沒等到就沒有事件了");
            if let Some(value) = pick(event) {
                return value;
            }
        }
    })
    .await
    .expect("等不到預期的事件")
}

async fn wait_until_running(events: &mut PluginEvents) -> u32 {
    wait_for(events, |event| match event {
        PluginEvent::Running { process_id } => Some(process_id),
        _ => None,
    })
    .await
}

/// 等插件回報某個項目的值。
async fn reported(events: &mut PluginEvents, id: &str) -> Value {
    wait_for(events, |event| match event {
        PluginEvent::Message(PluginMessage::State(State { items, .. })) => items
            .into_iter()
            .find(|item| item.id == id)
            .and_then(|item| item.value),
        _ => None,
    })
    .await
}

/// 下一個設定的回答。
async fn answer(events: &mut PluginEvents) -> StateItem {
    wait_for(events, |event| match event {
        PluginEvent::Message(PluginMessage::State(State { items, .. })) => {
            items.into_iter().find(|item| item.batch.is_some())
        }
        _ => None,
    })
    .await
}

fn set(id: &str, value: Value, create: bool) -> Set {
    Set {
        batch: 7,
        items: vec![SetItem {
            id: id.to_owned(),
            value,
            create,
        }],
    }
}

fn watch(id: &str) -> Watch {
    Watch {
        items: vec![id.to_owned()],
        meters: Vec::new(),
    }
}

fn run(command: &str) -> Run {
    Run {
        command: command.to_owned(),
        ..Run::default()
    }
}

#[tokio::test]
async fn 設定音量_回報實際的值() {
    let mut host = host("set");
    let (plugin, mut events, _) = start(&mut host, "set", "test.demo").await;
    let volume = set("browser.volume", Value::Level(Db(-20.0)), false);
    plugin.request(&volume).await.unwrap();
    let answer = answer(&mut events).await;
    assert_eq!(answer.value, Some(Value::Level(Db(-20.0))));
    assert_eq!((answer.batch, answer.reason), (Some(7), None));
}

#[tokio::test]
async fn 強制結束插件_自動恢復且其他插件不受影響() {
    let mut host = host("killed");
    let (plugin, mut events, process_id) = start(&mut host, "killed", "test.killed").await;
    let (other, mut other_events, _) = start(&mut host, "killed", "test.other").await;
    let volume = set("browser.volume", Value::Level(Db(-20.0)), false);
    other.request(&volume).await.unwrap();

    let killed = Command::new("taskkill")
        .args(["/F", "/PID", &process_id.to_string()])
        .output()
        .unwrap();
    assert!(killed.status.success());

    let new_process_id = wait_until_running(&mut events).await;
    assert_ne!(new_process_id, process_id);
    assert!(
        !plugin
            .request(&List::default())
            .await
            .unwrap()
            .faders
            .is_empty()
    );

    // 另一個插件沒有重啟過：仍記得剛才的音量，事件中也沒有出現重啟
    other.request(&watch("browser.volume")).await.unwrap();
    host.stop("test.other").await;
    let mut values = Vec::new();
    let end = wait_for(&mut other_events, |event| match event {
        PluginEvent::Message(PluginMessage::State(state)) => {
            values.extend(state.items.into_iter().filter_map(|item| item.value));
            None
        }
        PluginEvent::Restarting { failure, .. } => panic!("不應該重啟：{failure}"),
        PluginEvent::Ended(end) => Some(end),
        _ => None,
    })
    .await;
    assert_eq!(end, End::Stopped { forced: false });
    assert_eq!(values, vec![Value::Level(Db(-20.0)); 2]);
}

#[tokio::test]
async fn 路由還沒建立_明確要求時才先靜音再建立() {
    let mut host = host("route");
    let (plugin, mut events, _) = start(&mut host, "route", "test.demo").await;
    let route = async || {
        let known = vec![KnownRoute {
            source: "guitar".to_owned(),
            group: "stream".to_owned(),
        }];
        let catalog = plugin.request(&List { known }).await.unwrap();
        let mut faders = catalog.faders.into_iter();
        faders
            .find(|fader| fader.source.as_deref() == Some("guitar"))
            .unwrap()
    };
    let guitar = route().await;
    let volume = &guitar.volumes[0];
    assert_eq!(guitar.availability, Availability::Unlinked);

    let level = Value::Level(Db(-6.0));
    let set_only = set(volume, level.clone(), false);
    plugin.request(&set_only).await.unwrap();
    assert!(answer(&mut events).await.reason.is_some());
    assert_eq!(route().await, guitar);

    let create = set(volume, level, true);
    plugin.request(&create).await.unwrap();
    assert_eq!(answer(&mut events).await.reason, None);
    assert_eq!(route().await.availability, Availability::Active);
    let mute = &guitar.mutes[0];
    plugin.request(&watch(mute)).await.unwrap();
    assert_eq!(reported(&mut events, mute).await, Value::Switch(true));
}

#[tokio::test]
async fn 改變會移動推桿的選項_推桿換到另一組() {
    let mut host = host("move");
    let (plugin, mut events, _) = start(&mut host, "move", "test.demo").await;
    let output = Value::Choice("stream".to_owned());
    plugin
        .request(&set("music.output", output, false))
        .await
        .unwrap();
    wait_for(&mut events, |event| {
        matches!(event, PluginEvent::Message(PluginMessage::Changed)).then_some(())
    })
    .await;
    let catalog = plugin.request(&List::default()).await.unwrap();
    let music = catalog
        .faders
        .iter()
        .find(|fader| fader.source.as_deref() == Some("music"));
    let music = music.unwrap();
    assert_eq!(
        (music.group.as_str(), music.id.as_str()),
        ("stream", "music@stream")
    );
}

#[tokio::test]
async fn 限制增益_提醒並降低上限_解除後收回() {
    let mut host = host("limit");
    let (plugin, mut events, _) = start(&mut host, "limit", "test.demo").await;
    async fn max(plugin: &Plugin) -> Db {
        let faders = plugin.request(&List::default()).await.unwrap().faders;
        let mut faders = faders.iter();
        let music = faders.find(|fader| fader.source.as_deref() == Some("music"));
        music.unwrap().range.max
    }

    plugin.request(&run("limit")).await.unwrap();
    let notice = wait_for(&mut events, |event| match event {
        PluginEvent::Message(PluginMessage::Notice(notice)) => Some(notice),
        _ => None,
    })
    .await;
    assert_eq!(notice.scope, Scope::Plugin);
    assert_eq!(max(&plugin).await, Db(0.0));

    plugin.request(&run("unlimit")).await.unwrap();
    let withdrawn = wait_for(&mut events, |event| match event {
        PluginEvent::Message(PluginMessage::Withdraw(withdraw)) => Some(withdraw.id),
        _ => None,
    })
    .await;
    assert_eq!(withdrawn, notice.id);
    assert_eq!(max(&plugin).await, Db(12.0));
}

#[tokio::test]
async fn 按住對講_先回報亮著再回覆_放開後變暗() {
    let mut host = host("talk");
    let (plugin, mut events, _) = start(&mut host, "talk", "test.demo").await;
    for (event, is_lit) in [(RunEvent::Start, true), (RunEvent::Release, false)] {
        let command = "talkback".to_owned();
        plugin.request(&Run { command, event }).await.unwrap();
        let lit = wait_for(&mut events, |event| match event {
            PluginEvent::Message(PluginMessage::State(state)) => Some(state.commands.first()?.lit),
            _ => None,
        });
        assert_eq!(lit.await, is_lit);
    }
}

#[tokio::test]
async fn 套用設定_更新資訊_不能接受時說明原因並維持原本的() {
    let mut host = host("configure");
    let (plugin, mut events, _) = start(&mut host, "configure", "test.demo").await;
    let configure = |name: &str, buffer: f64| Configure {
        values: [
            ("name".to_owned(), SettingValue::Text(name.to_owned())),
            ("buffer".to_owned(), SettingValue::Number(buffer)),
        ]
        .into(),
        ..Configure::default()
    };
    async fn software(events: &mut PluginEvents) -> Option<Label> {
        wait_for(events, |event| match event {
            PluginEvent::Message(PluginMessage::Info(info)) => Some(info.software),
            _ => None,
        })
        .await
    }

    assert_eq!(software(&mut events).await, Some("Demo Engine".into()));
    plugin.request(&configure("Mine", 128.0)).await.unwrap();
    assert_eq!(software(&mut events).await, Some("Mine".into()));
    let refused = plugin.request(&configure(" ", 256.0)).await;
    assert!(
        refused
            .unwrap_err()
            .to_string()
            .contains("invalid settings")
    );
    // 沒寫的設定恢復預設值
    plugin.request(&Configure::default()).await.unwrap();
    assert_eq!(software(&mut events).await, Some("Demo Engine".into()));
}

#[tokio::test]
async fn 用檢查工具執行_只略過沒有出現的提醒與項目狀態_其他都通過() {
    let options = sf_plugin_check::Options {
        change_values: true,
        builtin: true,
        ..sf_plugin_check::Options::default()
    };
    let report = sf_plugin_check::check(&plugin_folder("check", "test.demo"), &options).await;
    assert!(report.passed(), "{report}");
    assert_eq!(report.skipped(), 2, "{report}");
}
