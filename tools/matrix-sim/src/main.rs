//! 開發時手動使用的假 Matrix：印出連接埠，再依輸入的指令改變狀態。

use std::io::{self, BufRead};

use sf_matrix_sim::{Matrix, Server};

const USAGE: &str = "\
可用的指令：
  offline、online          停止或恢復回應
  limit、unlimit           開啟或關閉「Limit Remote Gain to 0dBfs」
  gain <輸入> <輸出> <dB>  在 Matrix 改音量，例如 gain VAIO1.IN[1] ASIO32.OUT[1] -12
  mute <輸入> <輸出>       切換靜音
  level <聲道> <dB>        改變電平，例如 level VAIO1.IN[1] -20
  exit                     結束";

fn main() -> io::Result<()> {
    let server = Server::start(Matrix::default())?;
    println!("假的 Matrix：127.0.0.1:{}\n{USAGE}", server.port());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut matrix = server.matrix();
        match *line.split_whitespace().collect::<Vec<_>>() {
            ["offline"] => matrix.offline = true,
            ["online"] => matrix.offline = false,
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
            ["exit"] => break,
            [] => {}
            _ => println!("{USAGE}"),
        }
    }
    Ok(())
}
