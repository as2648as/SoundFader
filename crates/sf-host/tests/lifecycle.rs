//! 用真的子程序確認插件的生命週期。
#![allow(non_snake_case)]

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use sf_host::{
    End, Failure, Logs, Plugin, PluginEvent, PluginEvents, PluginHost, PluginMessage,
    PluginPackage, RequestError, Timing,
};
use sf_protocol::{Connection, Run, Status};
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::Debug::{
    DebugActiveProcess, DebugActiveProcessStop, DebugSetProcessKillOnExit,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
};
use windows::core::Owned;

const FAKE_PLUGIN: &str = env!("CARGO_BIN_EXE_sf-host-fake-plugin");
/// 只用來避免測試卡住，正常情況不會等到。
const WATCHDOG: Duration = Duration::from_secs(20);

/// 每個測試各自的資料夾。
fn workspace(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("lifecycle")
        .join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("plugin")).unwrap();
    dir
}

/// 建立一個以指定模式執行的假插件。
fn fake_plugin(workspace: &Path, mode: &[&str]) -> PluginPackage {
    let dir = workspace.join("plugin");
    // 複製出來的新執行檔會被防毒軟體重新掃描，用連結比較快
    fs::hard_link(FAKE_PLUGIN, dir.join("fake.exe")).unwrap();
    let run: Vec<String> = ["fake.exe"]
        .iter()
        .chain(mode)
        .map(|part| format!("\"{part}\""))
        .collect();
    fs::write(
        dir.join("plugin.json"),
        format!(
            r#"{{"id":"test.fake","name":"假插件","version":"1","protocol":"0.2","run":[{}]}}"#,
            run.join(",")
        ),
    )
    .unwrap();
    PluginPackage::load(&dir).unwrap()
}

fn start(workspace: &Path, mode: &[&str], timing: Timing) -> (PluginHost, Plugin, PluginEvents) {
    let mut host = PluginHost::new(Logs::open(workspace.join("logs")), timing);
    let (plugin, events) = host.start(fake_plugin(workspace, mode)).unwrap();
    (host, plugin, events)
}

fn quick_restart() -> Timing {
    Timing {
        restart_delays: vec![Duration::from_millis(1)],
        ..Timing::default()
    }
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

async fn wait_for_failure(events: &mut PluginEvents) -> Failure {
    wait_for(events, |event| match event {
        PluginEvent::Restarting { failure, .. } => Some(failure),
        _ => None,
    })
    .await
}

async fn wait_for_end(events: &mut PluginEvents) -> End {
    wait_for(events, |event| match event {
        PluginEvent::Ended(end) => Some(end),
        _ => None,
    })
    .await
}

/// 讀取假插件唯一的紀錄檔。
fn read_log(host: &PluginHost, workspace: &Path) -> String {
    assert!(host.logs().flush(WATCHDOG));
    let logs: Vec<_> = fs::read_dir(workspace.join("logs"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(logs.len(), 1);
    let name = logs[0].file_name().unwrap().to_string_lossy();
    assert!(name.starts_with("test.fake."), "{name}");
    fs::read_to_string(&logs[0]).unwrap()
}

fn run(command: &str) -> Run {
    Run {
        command: command.to_owned(),
        ..Run::default()
    }
}

/// 要在程式還活著時建立，之後編號被重複使用也不會認錯。
struct Watched(Owned<HANDLE>);

impl Watched {
    fn open(process_id: u32) -> Self {
        // SAFETY: 傳回的 handle 由 Owned 關閉。
        unsafe {
            Self(Owned::new(
                OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, process_id)
                    .expect("程式應該還在執行"),
            ))
        }
    }

    fn ends(&self) -> bool {
        // SAFETY: handle 由 self 持有。
        unsafe { WaitForSingleObject(*self.0, WATCHDOG.as_millis() as u32) == WAIT_OBJECT_0 }
    }
}

/// 測試失敗時程式還活著，要結束它，才不會卡住測試或留在背景。
impl Drop for Watched {
    fn drop(&mut self) {
        // SAFETY: handle 由 self 持有。已經結束的程式會回傳錯誤，不需要處理。
        let _ = unsafe { TerminateProcess(*self.0, 1) };
    }
}

async fn wait_for_child(events: &mut PluginEvents) -> Watched {
    let process_id = wait_for(events, |event| match event {
        PluginEvent::Message(PluginMessage::Withdraw(child)) => Some(child.id.parse().unwrap()),
        _ => None,
    })
    .await;
    Watched::open(process_id)
}

#[tokio::test]
async fn 插件沒有回應initialize_逾時後重新啟動() {
    let timing = Timing {
        startup_timeout: Duration::from_millis(50),
        ..quick_restart()
    };
    let (_host, _, mut events) = start(&workspace("silent"), &["silent"], timing);
    assert_eq!(wait_for_failure(&mut events).await, Failure::StartupTimeout);
    wait_for(&mut events, |event| {
        matches!(event, PluginEvent::Starting).then_some(())
    })
    .await;
}

#[tokio::test]
async fn 插件回報不相容的版本_停止且不重啟() {
    let (_host, _, mut events) = start(
        &workspace("protocol"),
        &["protocol", "0.9"],
        quick_restart(),
    );
    assert_eq!(
        wait_for_end(&mut events).await,
        End::Incompatible {
            protocol: "0.9".to_owned()
        }
    );
}

/// 收集略過的訊息，直到插件回報已連線。
async fn skipped_before_connected(mode: &str) -> Vec<String> {
    let (_host, _, mut events) = start(&workspace(mode), &[mode], Timing::default());
    let mut skipped = Vec::new();
    wait_for(&mut events, |event| match event {
        PluginEvent::Skipped { reason } => {
            skipped.push(reason);
            None
        }
        PluginEvent::Message(PluginMessage::Status(Status {
            connection: Connection::Connected,
            ..
        })) => Some(()),
        PluginEvent::Restarting { failure, .. } => panic!("不應該重啟：{failure}"),
        _ => None,
    })
    .await;
    skipped
}

#[tokio::test]
async fn 插件送出壞訊息_逐則略過並繼續接收() {
    let skipped = skipped_before_connected("bad-messages").await;
    assert_eq!(skipped.len(), 3, "{skipped:?}");
}

#[tokio::test]
async fn 插件送出超過1MB的訊息_略過並繼續接收() {
    let skipped = skipped_before_connected("huge-message").await;
    assert_eq!(skipped.len(), 1, "{skipped:?}");
}

#[tokio::test]
async fn 插件連續失敗5次_不再重啟() {
    let (_host, _, mut events) = start(&workspace("crash"), &["crash"], quick_restart());
    let mut starts = 0;
    let end = wait_for(&mut events, |event| match event {
        PluginEvent::Starting => {
            starts += 1;
            None
        }
        PluginEvent::Ended(end) => Some(end),
        _ => None,
    })
    .await;
    assert_eq!((end, starts), (End::GaveUp(Failure::Exited(Some(3))), 5));
}

#[tokio::test]
async fn 插件的錯誤輸出_寫進它自己的紀錄檔() {
    let workspace = workspace("log");
    let timing = Timing {
        max_failures: 1,
        ..Timing::default()
    };
    let (host, _, mut events) = start(&workspace, &["crash"], timing);
    wait_for_end(&mut events).await;

    let text = read_log(&host, &workspace);
    assert!(text.contains("找不到裝置"), "{text}");
}

#[tokio::test]
async fn 超過7天的紀錄檔_啟動插件時刪除() {
    let workspace = workspace("old-log");
    let logs = workspace.join("logs");
    fs::create_dir_all(&logs).unwrap();
    let days_ago = |name: &str, days: u64| {
        let path = logs.join(name);
        let file = fs::File::create(&path).unwrap();
        file.set_modified(std::time::SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60))
            .unwrap();
        path
    };
    let old = days_ago("removed.plugin.2026-01-01.log", 8);
    let recent = days_ago("removed.plugin.2026-01-03.log", 6);

    let timing = Timing {
        max_failures: 1,
        ..Timing::default()
    };
    let (host, _, mut events) = start(&workspace, &["crash"], timing);
    wait_for_end(&mut events).await;
    assert!(host.logs().flush(WATCHDOG));
    assert!(!old.exists());
    assert!(recent.exists());
}

#[tokio::test]
async fn 等待回覆時插件當掉_要求立刻失敗() {
    let (_host, plugin, mut events) = start(&workspace("exit"), &["normal"], Timing::default());
    wait_until_running(&mut events).await;
    let result = tokio::time::timeout(Duration::from_secs(4), plugin.request(&run("exit"))).await;
    assert!(
        matches!(result, Ok(Err(RequestError::Disconnected))),
        "{result:?}"
    );
}

/// 已經送進插件的要求收不回來，插件恢復後會突然改變音量，所以不能等它恢復。
#[tokio::test]
async fn 插件不回覆要求_寫進紀錄檔並結束後重新啟動() {
    let workspace = workspace("no-reply");
    let timing = Timing {
        request_timeout: Duration::from_millis(50),
        ..quick_restart()
    };
    let (host, plugin, mut events) = start(&workspace, &["normal"], timing);
    let stuck = Watched::open(wait_until_running(&mut events).await);
    let result = plugin.request(&run("wait")).await;
    assert!(matches!(result, Err(RequestError::Timeout)), "{result:?}");
    let text = read_log(&host, &workspace);
    assert!(text.contains("run"), "{text}");
    assert_eq!(wait_for_failure(&mut events).await, Failure::Unresponsive);
    assert!(stuck.ends());
    wait_until_running(&mut events).await;
}

#[tokio::test]
async fn 插件一直不回覆_重新啟動5次後停止() {
    let timing = Timing {
        request_timeout: Duration::from_millis(50),
        ..quick_restart()
    };
    let (_host, plugin, mut events) = start(&workspace("stuck"), &["normal"], timing);
    for _ in 0..5 {
        wait_until_running(&mut events).await;
        let _ = plugin.request(&run("wait")).await;
    }
    assert_eq!(
        wait_for_end(&mut events).await,
        End::GaveUp(Failure::Unresponsive)
    );
}

#[tokio::test]
async fn 插件拒絕提供清單_重新啟動() {
    let (_host, plugin, mut events) = start(&workspace("no-list"), &["refuse"], quick_restart());
    wait_until_running(&mut events).await;
    let result = plugin.list(Vec::new()).await;
    assert!(
        matches!(result, Err(RequestError::Rejected(_))),
        "{result:?}"
    );
    let failure = wait_for_failure(&mut events).await;
    assert!(matches!(failure, Failure::NoCatalog(_)), "{failure}");
}

/// 其他要求被拒絕是正常的回覆，例如軟體做不到。
#[tokio::test]
async fn 插件拒絕執行指令_繼續使用同一個程式() {
    let (_host, plugin, mut events) = start(&workspace("refuse"), &["refuse"], quick_restart());
    wait_until_running(&mut events).await;
    for _ in 0..2 {
        let result = plugin.request(&run("wait")).await;
        assert!(
            matches!(result, Err(RequestError::Rejected(_))),
            "{result:?}"
        );
    }
}

/// 停在中斷點時不會回覆；結束插件的話就不能偵錯。
#[tokio::test]
async fn 插件停在偵錯工具裡_不算逾時() {
    let timing = Timing {
        request_timeout: Duration::from_millis(50),
        ..quick_restart()
    };
    let (_host, plugin, mut events) = start(&workspace("debugged"), &["normal"], timing);
    let process_id = wait_until_running(&mut events).await;
    // SAFETY: 只附加到這個測試啟動的插件，並在同一個執行緒解除。
    unsafe {
        DebugActiveProcess(process_id).unwrap();
        DebugSetProcessKillOnExit(false).unwrap();
    }
    let request = run("wait");
    let reply = plugin.request(&request);
    tokio::pin!(reply);
    let waited = tokio::time::timeout(Duration::from_secs(1), &mut reply).await;
    // SAFETY: 同上。
    unsafe { DebugActiveProcessStop(process_id).unwrap() };
    assert!(waited.is_err(), "{waited:?}");
    assert!(matches!(reply.await, Err(RequestError::Timeout)));
    assert_eq!(wait_for_failure(&mut events).await, Failure::Unresponsive);
}

#[tokio::test]
async fn 插件一直送訊息但沒有人接收_暫停讀取且仍可停止() {
    let timing = Timing {
        shutdown_timeout: Duration::from_millis(50),
        ..Timing::default()
    };
    let (mut host, _, mut events) = start(&workspace("flood"), &["flood"], timing);
    wait_until_running(&mut events).await;
    host.stop("test.fake").await;

    let mut waiting = 0;
    wait_for(&mut events, |event| {
        waiting += usize::from(matches!(event, PluginEvent::Message(_)));
        matches!(event, PluginEvent::Ended(_)).then_some(())
    })
    .await;
    assert!(waiting <= 256, "{waiting}");
}

#[tokio::test]
async fn 要求停止但插件不結束_時限後強制結束() {
    let timing = Timing {
        shutdown_timeout: Duration::from_millis(50),
        ..Timing::default()
    };
    let (mut host, _, mut events) = start(&workspace("stubborn"), &["stubborn"], timing);
    let process = Watched::open(wait_until_running(&mut events).await);
    host.stop("test.fake").await;
    assert_eq!(
        wait_for_end(&mut events).await,
        End::Stopped { forced: true }
    );
    assert!(process.ends());
}

#[tokio::test]
async fn 插件當掉_它開啟的程式一起結束() {
    let (_host, plugin, mut events) =
        start(&workspace("with-child"), &["with-child"], Timing::default());
    let child = wait_for_child(&mut events).await;
    let _ = plugin.request(&run("exit")).await;
    assert!(child.ends());
}

#[test]
fn 主程式被強制結束_插件和它開啟的程式都不殘留() {
    let workspace = workspace("host-killed");
    let package = fake_plugin(&workspace, &["with-child"]);
    let mut host = Command::new(FAKE_PLUGIN)
        .arg("host")
        .arg(&package.dir)
        .arg(workspace.join("logs"))
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(host.stdout.take().unwrap()).lines();
    let mut next = || Watched::open(lines.next().unwrap().unwrap().parse().unwrap());
    let (plugin, child) = (next(), next());

    host.kill().unwrap();
    host.wait().unwrap();
    assert!(plugin.ends());
    assert!(child.ends());
}

#[tokio::test]
async fn 插件失敗太多次而停止_可以再次啟動() {
    let workspace = workspace("start-again");
    let timing = Timing {
        max_failures: 1,
        ..Timing::default()
    };
    let (mut host, _, mut events) = start(&workspace, &["crash"], timing);
    wait_for_end(&mut events).await;
    let package = PluginPackage::load(&workspace.join("plugin")).unwrap();
    let (_, mut events) = host.start(package).unwrap();
    wait_until_running(&mut events).await;
}

#[tokio::test]
async fn 相同識別碼的插件正在執行_不重複啟動() {
    let workspace = workspace("duplicate");
    let (mut host, _, mut events) = start(&workspace, &["normal"], Timing::default());
    wait_until_running(&mut events).await;
    let package = PluginPackage::load(&workspace.join("plugin")).unwrap();
    assert!(host.start(package.clone()).is_err());

    host.stop("test.fake").await;
    let (_, mut events) = host.start(package).unwrap();
    wait_until_running(&mut events).await;
}
