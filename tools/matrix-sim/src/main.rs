//! 開發時手動使用的假 Matrix：印出連接埠，再依輸入的指令改變狀態。

use std::io::{self, BufRead};
use std::time::Duration;

use sf_matrix_sim::{Matrix, Server};

const USAGE: &str = "\
加上 --large 啟動時，有 1,564 個交叉點。
可用的指令：
  offline、online          停止或恢復回應
  stop、start <插槽>       裝置停止或恢復，例如 stop WIN1.OUT
  limit、unlimit           開啟或關閉「Limit Remote Gain to 0dBfs」
  gain <輸入> <輸出> <dB>  在 Matrix 改音量，例如 gain VAIO1.IN[1] ASIO32.OUT[1] -12
  mute <輸入> <輸出>       切換靜音
  level <聲道> <dBFS>      改變電平，例如 level VAIO1.IN[1] -20
  lose <數量>              每幾個回覆遺失一個，0 是不遺失
  delay <毫秒>             多久才回覆，真的 Matrix 約 14 毫秒
  received                 列出收到的設定與指令，並清掉紀錄
  queries                  從上次到現在被查了幾次電平
  exit                     結束";

fn main() -> io::Result<()> {
    let matrix = if std::env::args().any(|argument| argument == "--large") {
        Matrix::large()
    } else {
        Matrix::default()
    };
    let server = Server::start(matrix)?;
    println!("假的 Matrix：127.0.0.1:{}\n{USAGE}", server.port());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut matrix = server.matrix();
        match *line.split_whitespace().collect::<Vec<_>>() {
            ["offline"] => matrix.offline = true,
            ["online"] => matrix.offline = false,
            ["stop", slot] if matrix.slots.contains_key(slot) => {
                matrix.stopped.insert(slot.to_owned());
            }
            ["start", slot] => {
                matrix.stopped.remove(slot);
            }
            ["limit"] => matrix.limited = true,
            ["unlimit"] => matrix.limited = false,
            ["gain", input, output, gain] if gain.parse::<f64>().is_ok() => {
                let (_, muted) = matrix.point(input, output);
                matrix.set_point(input, output, gain.parse().expect("上面確認過"), muted);
            }
            ["mute", input, output] => {
                let (gain, muted) = matrix.point(input, output);
                matrix.set_point(input, output, gain, !muted);
            }
            ["level", channel, level] if level.parse::<f64>().is_ok() => {
                matrix
                    .levels
                    .insert(channel.to_owned(), level.parse().expect("上面確認過"));
            }
            ["delay", delay] if delay.parse::<u64>().is_ok() => {
                matrix.delay = Duration::from_millis(delay.parse().expect("上面確認過"));
            }
            ["lose", every] if every.parse::<usize>().is_ok() => {
                matrix.lose_every = every.parse().expect("上面確認過");
            }
            ["received"] => {
                let commands = matrix.take_commands();
                println!("收到 {} 個", commands.len());
                for command in commands {
                    println!("  {command}");
                }
            }
            ["queries"] => println!("查詢電平 {} 次", matrix.take_level_queries()),
            ["exit"] => break,
            [] => {}
            _ => println!("{USAGE}"),
        }
    }
    Ok(())
}
