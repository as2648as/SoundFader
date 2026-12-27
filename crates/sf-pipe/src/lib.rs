//! 本機連線：同一台電腦的程式透過具名管道使用控制接口，不開網路連接埠。
//!
//! 只允許同一位 Windows 使用者連線。能做什麼由控制接口依權限等級決定，不在這裡判斷。
//!
//! 每一行是一則 JSON。連線後先送 [`Hello`]，收到 [`Welcome`] 才能送出操作；之後的內容和控制接口相同。

mod security;

use std::io;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::windows::named_pipe::{
    ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions,
};
use tokio::time::{Instant, sleep};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY};

use security::Security;

/// 打招呼與每行一則 JSON 的格式。改變時加一。
pub const PROTOCOL: u32 = 1;

/// 所有連線都有人在用時，等多久才放棄。
const BUSY_LIMIT: Duration = Duration::from_secs(2);

/// 連線後的第一行。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hello {
    /// 權限依這個名稱設定，例如 `ai`
    pub client: String,
    pub protocol: u32,
}

/// 對 [`Hello`] 的回覆；有 `error` 時接著就會中斷連線。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Welcome {
    pub protocol: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<Refusal>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refusal {
    /// 和控制接口的錯誤代號相同，例如 `denied`
    pub code: String,
    pub message: String,
}

/// 管道名稱依設定資料夾決定，測試用的程式才不會連到使用中的 SoundFader。
pub fn pipe_name(data: &Path) -> String {
    let path = std::path::absolute(data).unwrap_or_else(|_| data.to_owned());
    let path = path.to_string_lossy().to_lowercase().replace('/', "\\");
    // 兩個程式分開建置也要算出相同的名稱，所以不用標準函式庫沒有保證結果的雜湊 (這是 FNV-1a)
    let hash = path
        .trim_end_matches('\\')
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    format!(r"\\.\pipe\SoundFader-{hash:016x}")
}

/// SoundFader 這一端，等待其他程式連線。
pub struct Listener {
    name: String,
    security: Security,
    waiting: NamedPipeServer,
}

impl Listener {
    /// 名稱已經被別的程式占用時失敗，避免和它共用同一個管道。
    pub fn bind(data: &Path) -> io::Result<Self> {
        let name = pipe_name(data);
        let security = Security::current_user_only()?;
        let waiting = create(&name, &security, true)?;
        Ok(Self {
            name,
            security,
            waiting,
        })
    }

    pub async fn accept(&mut self) -> io::Result<NamedPipeServer> {
        // 先準備好下一個，之後的程式才不會誤以為 SoundFader 沒有開
        let accepted = match self.waiting.connect().await {
            Ok(()) => create(&self.name, &self.security, false),
            Err(error) => Err(error),
        };
        match accepted {
            Ok(next) => Ok(std::mem::replace(&mut self.waiting, next)),
            Err(error) => {
                let _ = self.waiting.disconnect();
                Err(error)
            }
        }
    }
}

fn create(name: &str, security: &Security, is_first: bool) -> io::Result<NamedPipeServer> {
    let mut attributes = security.attributes();
    // SAFETY: attributes 指向的安全性描述元由 security 持有，呼叫期間有效。
    unsafe {
        ServerOptions::new()
            .first_pipe_instance(is_first)
            .reject_remote_clients(true)
            .create_with_security_attributes_raw(name, (&raw mut attributes).cast())
    }
}

#[derive(Debug)]
pub enum ConnectError {
    /// SoundFader 沒有開啟
    NotRunning,
    /// SoundFader 拒絕連線，例如使用者沒有開放
    Refused(Refusal),
    Io(io::Error),
}

impl From<io::Error> for ConnectError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// 連到使用 `data` 這個設定資料夾的 SoundFader。
pub async fn connect(
    data: &Path,
    client: &str,
) -> Result<tokio::io::BufReader<NamedPipeClient>, ConnectError> {
    let pipe = open(&pipe_name(data)).await?;
    // 其他使用者可以搶先建立同名的管道，假裝是 SoundFader
    if !security::is_owned_by_current_user(&pipe)? {
        return Err(ConnectError::NotRunning);
    }
    let mut pipe = tokio::io::BufReader::new(pipe);
    let hello = Hello {
        client: client.to_owned(),
        protocol: PROTOCOL,
    };
    write_line(&mut pipe, &hello).await?;
    let line = read_line(&mut pipe, 64 * 1024).await?;
    let line = line
        .ok_or(io::ErrorKind::UnexpectedEof)
        .map_err(io::Error::from)?;
    let welcome: Welcome = serde_json::from_slice(&line).map_err(io::Error::from)?;
    match welcome.error {
        Some(refusal) => Err(ConnectError::Refused(refusal)),
        None => Ok(pipe),
    }
}

async fn open(name: &str) -> Result<NamedPipeClient, ConnectError> {
    let limit = Instant::now() + BUSY_LIMIT;
    loop {
        let error = match ClientOptions::new().open(name) {
            Ok(pipe) => return Ok(pipe),
            Err(error) => error,
        };
        match error.raw_os_error().map(|code| code as u32) {
            Some(code) if code == ERROR_FILE_NOT_FOUND.0 => return Err(ConnectError::NotRunning),
            Some(code) if code == ERROR_PIPE_BUSY.0 && Instant::now() < limit => {
                sleep(Duration::from_millis(20)).await;
            }
            _ => return Err(error.into()),
        }
    }
}

/// 讀一行，不含換行；對方結束連線時是 `None`。超過 `limit` 位元組時失敗，不會一直占用記憶體。
pub async fn read_line(
    reader: &mut (impl AsyncBufRead + Unpin),
    limit: usize,
) -> io::Result<Option<Vec<u8>>> {
    let mut line = Vec::new();
    let mut limited = reader.take(limit as u64 + 1);
    match limited.read_until(b'\n', &mut line).await {
        // 對方直接結束程式時，Windows 回報管道已經中斷
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => return Ok(None),
        result => result?,
    };
    if line.pop_if(|last| *last == b'\n').is_some() {
        Ok(Some(line))
    } else if line.len() > limit {
        Err(io::Error::new(io::ErrorKind::InvalidData, "一行的內容太長"))
    } else {
        Ok(None)
    }
}

pub async fn write_line(
    writer: &mut (impl AsyncWrite + Unpin),
    message: &impl Serialize,
) -> io::Result<()> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    writer.write_all(&line).await?;
    writer.flush().await
}
