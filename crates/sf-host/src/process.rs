//! 一個執行中的插件程式，以及從它讀取一行一行的內容。

use std::io;
use std::process::Stdio;
use std::time::Duration;

use sf_protocol::wire::{Line, LineDecoder};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};
use tokio::time::timeout;
use windows::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};

use crate::PluginPackage;
use crate::job::Job;

/// 丟棄時，插件和它開啟的程式都會一起結束。
pub struct Process {
    pub id: u32,
    child: Child,
    job: Job,
}

pub struct Pipes {
    pub stdin: ChildStdin,
    pub stdout: ChildStdout,
    pub stderr: ChildStderr,
}

impl Process {
    pub fn spawn(package: &PluginPackage) -> io::Result<(Self, Pipes)> {
        let program = package.program.as_ref();
        let program = program.ok_or_else(|| io::Error::other("插件沒有要執行的程式"))?;
        let job = Job::new()?;
        let mut child = Command::new(program)
            .args(&package.manifest.run[1..])
            .current_dir(&package.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW.0 | CREATE_SUSPENDED.0)
            // 加入 Job Object 之前失敗時，不能留下暫停中的程式
            .kill_on_drop(true)
            .spawn()?;
        let missing = || io::Error::other("插件一啟動就結束");
        let id = child.id().ok_or_else(missing)?;
        job.adopt(child.raw_handle().ok_or_else(missing)?, id)?;
        let pipes = Pipes {
            stdin: child.stdin.take().ok_or_else(missing)?,
            stdout: child.stdout.take().ok_or_else(missing)?,
            stderr: child.stderr.take().ok_or_else(missing)?,
        };
        Ok((Self { id, child, job }, pipes))
    }

    /// 等它自己結束，回傳結束代碼；可以重複呼叫。
    pub async fn wait(&mut self) -> Option<i32> {
        self.child
            .wait()
            .await
            .ok()
            .and_then(|status| status.code())
    }

    /// 在時限內自己結束時回傳結束代碼。
    pub async fn wait_for(&mut self, limit: Duration) -> Option<Option<i32>> {
        timeout(limit, self.wait()).await.ok()
    }

    /// 強制結束插件和它開啟的程式。
    pub async fn kill(mut self) {
        self.job.kill();
        self.wait().await;
    }
}

pub struct LineReader<R> {
    input: BufReader<R>,
    decoder: LineDecoder,
}

impl<R: AsyncRead + Unpin> LineReader<R> {
    pub fn new(input: R, limit: usize) -> Self {
        Self {
            input: BufReader::new(input),
            decoder: LineDecoder::new(limit),
        }
    }

    /// 讀取下一行；插件關閉輸出時回傳 `None`。
    pub async fn next(&mut self) -> Option<Line> {
        loop {
            // 讀取錯誤代表插件已經結束，和正常關閉相同處理
            let available = self.input.fill_buf().await.unwrap_or_default();
            if available.is_empty() {
                return self.decoder.finish();
            }
            let (used, line) = self.decoder.decode(available);
            self.input.consume(used);
            if line.is_some() {
                return line;
            }
        }
    }
}
