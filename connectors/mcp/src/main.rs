//! 由 AI 工具啟動的程式：用標準輸入輸出講 MCP，再透過具名管道連到 SoundFader。

use std::process::ExitCode;

fn main() -> ExitCode {
    sf_mcp::run(std::env::args().skip(1))
}
