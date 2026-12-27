use std::path::Path;
use std::process::ExitCode;

use sf_plugin_check::{Options, check};

const USAGE: &str = "\
檢查插件是否符合 SoundFader 插件協定

用法：
  sf-plugin-check <插件資料夾> [--change-values] [--builtin]
  sf-plugin-check --schema

  --change-values  試著降低音量與靜音，再恢復原本的值；沒加時只寫回目前的值
  --builtin        內建插件的要求：四種語言都要齊全
  --schema         輸出協定的 JSON Schema";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let mut options = Options::default();
    let mut folder = None;
    for argument in std::env::args().skip(1) {
        match argument.as_str() {
            "--schema" => {
                println!("{:#}", sf_protocol::schema());
                return ExitCode::SUCCESS;
            }
            "--change-values" => options.change_values = true,
            "--builtin" => options.builtin = true,
            _ if argument.starts_with('-') || folder.is_some() => return usage(),
            _ => folder = Some(argument),
        }
    }
    let Some(folder) = folder else {
        return usage();
    };

    let report = check(Path::new(&folder), &options).await;
    println!("{report}");
    println!("插件的紀錄檔：{}", options.log_dir.display());
    if report.passed() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}
