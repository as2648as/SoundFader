//! 測試用的假插件：直接讀寫一行一行的文字，才能做出共用程式不允許的錯誤。

use std::io::Write;
use std::path::Path;
use std::process::{Command, exit};

use sf_host::{PluginEvent, PluginHost, PluginMessage, PluginPackage, Timing};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["host", plugin, logs] => host(Path::new(plugin), Path::new(logs)),
        ["silent"] => while read_line().is_some() {},
        ["protocol", version] => serve(version, |_| {}),
        ["normal"] => serve("0.2", |_| {}),
        ["refuse"] => {
            handshake("0.2");
            // 編號從 1 開始依序增加
            for id in 1.. {
                if read_line().is_none_or(|line| line.contains(r#""shutdown""#)) {
                    return;
                }
                send(&format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"error":{{"code":-32000,"message":"busy"}}}}"#
                ));
            }
        }
        ["stubborn"] => {
            serve("0.2", |_| {});
            // 已經收到 shutdown，但不結束
            loop {
                std::thread::park();
            }
        }
        ["crash"] => {
            handshake("0.2");
            eprintln!("找不到裝置");
            exit(3);
        }
        ["bad-messages"] => serve("0.2", |_| {
            send("{oops");
            send(r#"{"jsonrpc":"2.0","method":"dance"}"#);
            send(r#"{"jsonrpc":"2.0","method":"status","params":{"connection":"sleeping"}}"#);
            send(r#"{"jsonrpc":"2.0","method":"status","params":{"connection":"connected"}}"#);
        }),
        ["huge-message"] => serve("0.2", |_| {
            send(&format!(
                r#"{{"jsonrpc":"2.0","method":"withdraw","params":{{"id":"{}"}}}}"#,
                "a".repeat(1024 * 1024)
            ));
            send(r#"{"jsonrpc":"2.0","method":"status","params":{"connection":"connected"}}"#);
        }),
        ["flood"] => serve("0.2", |_| {
            loop {
                send(r#"{"jsonrpc":"2.0","method":"changed"}"#);
            }
        }),
        ["with-child"] => serve("0.2", |own_path| {
            let mut child = Command::new(own_path)
                .arg("stubborn-child")
                .spawn()
                .expect("無法開啟子程式");
            send_id(child.id());
            std::thread::spawn(move || child.wait());
        }),
        ["stubborn-child"] => loop {
            std::thread::park();
        },
        _ => panic!("不認得的模式 {args:?}"),
    }
}

/// 完成版本交換，再依指令行動，直到收到 `shutdown`。
fn serve(protocol: &str, started: impl FnOnce(&Path)) {
    handshake(protocol);
    started(&std::env::current_exe().expect("取得自己的路徑"));
    while let Some(line) = read_line() {
        if line.contains(r#""shutdown""#) {
            return;
        }
        if line.contains(r#""exit""#) {
            exit(3);
        }
    }
}

fn handshake(protocol: &str) {
    read_line();
    send(&format!(
        r#"{{"jsonrpc":"2.0","id":0,"result":{{"protocol":"{protocol}"}}}}"#
    ));
}

fn read_line() -> Option<String> {
    let mut line = String::new();
    (std::io::stdin().read_line(&mut line).ok()? > 0).then_some(line)
}

fn send(line: &str) {
    let mut output = std::io::stdout().lock();
    writeln!(output, "{line}")
        .and_then(|()| output.flush())
        .expect("寫入標準輸出");
}

/// 借用 `withdraw` 把程序編號交給測試。
fn send_id(process_id: u32) {
    send(&format!(
        r#"{{"jsonrpc":"2.0","method":"withdraw","params":{{"id":"{process_id}"}}}}"#
    ));
}

/// 扮演主程式：啟動插件、印出相關的程序編號，然後等著被強制結束。
#[tokio::main(flavor = "current_thread")]
async fn host(plugin: &Path, logs: &Path) {
    let mut host = PluginHost::new(logs.to_owned(), Timing::default()).expect("建立插件管理員");
    let package = PluginPackage::load(plugin).expect("讀取插件");
    let (_plugin, mut events) = host.start(package).expect("啟動插件");
    while let Some(event) = events.recv().await {
        match event {
            PluginEvent::Running { process_id } => println!("{process_id}"),
            PluginEvent::Message(PluginMessage::Withdraw(child)) => println!("{}", child.id),
            _ => {}
        }
    }
}
