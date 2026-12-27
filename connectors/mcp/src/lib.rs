//! 把控制接口轉成 AI 工具看得懂的 MCP。
//!
//! 權限由 SoundFader 判斷，這裡只負責流程：整理狀態、替按鈕找位置、等使用者同意，以及說明失敗的原因。

mod language;
mod link;
mod ops;
mod server;
mod summary;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use rmcp::ServiceExt;
use server::Server;

const USAGE: &str = "\
讓 AI 工具連到 SoundFader。平常由 AI 工具啟動，不必自己執行。

用法：
  soundfader-mcp [--data <資料夾>] [--approval-wait <秒>]
  soundfader-mcp check-plugin <插件資料夾>

  --data           SoundFader 的設定資料夾，預設是 %APPDATA%/SoundFader
  --approval-wait  每次最多等使用者同意多久，預設 50 秒；要比 AI 工具自己的時限短
  check-plugin     執行插件，並檢查它是否符合協定；只寫回目前的值";

/// 常見的 AI 工具把一次呼叫限制在 60 秒。
const APPROVAL_WAIT: Duration = Duration::from_secs(50);

enum Command {
    Serve { data: PathBuf, wait: Duration },
    CheckPlugin(PathBuf),
}

fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut data = None;
    let mut wait = APPROVAL_WAIT;
    let mut arguments = arguments.into_iter();
    while let Some(name) = arguments.next() {
        let mut value = || {
            let value = arguments.next().filter(|value| !value.is_empty());
            value.ok_or_else(|| format!("{name} 後面要有內容"))
        };
        match name.as_str() {
            "--data" => data = Some(PathBuf::from(value()?)),
            "--approval-wait" => {
                let seconds = value()?.parse();
                wait = Duration::from_secs(seconds.map_err(|_| "--approval-wait 要是秒數")?);
            }
            "check-plugin" => return Ok(Command::CheckPlugin(value()?.into())),
            _ => return Err(format!("不認得的參數 {name}")),
        }
    }
    let data = match data {
        Some(data) => data,
        None => {
            Path::new(&std::env::var_os("APPDATA").ok_or("找不到 %APPDATA%")?).join("SoundFader")
        }
    };
    Ok(Command::Serve { data, wait })
}

pub fn run(arguments: impl IntoIterator<Item = String>) -> ExitCode {
    let command = match parse(arguments) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("{error}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("無法啟動：{error}");
            return ExitCode::FAILURE;
        }
    };
    let result = runtime.block_on(async {
        match command {
            Command::Serve { data, wait } => serve(data, wait).await,
            Command::CheckPlugin(dir) => {
                let options = sf_plugin_check::Options::default();
                let report = sf_plugin_check::check(&dir, &options).await;
                println!("{report}");
                report.passed().then_some(()).ok_or_else(String::new)
            }
        }
    });
    // 標準輸入的讀取無法取消，等它會讓程式不結束
    runtime.shutdown_background();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// AI 工具關閉標準輸入時結束。
async fn serve(data: PathBuf, wait: Duration) -> Result<(), String> {
    let server = Server::new(data, wait);
    let running = server.serve(rmcp::transport::stdio()).await;
    let running = running.map_err(|error| error.to_string())?;
    running.waiting().await.map_err(|error| error.to_string())?;
    Ok(())
}
