//! 讓同一台電腦的其他程式 (例如 AI 工具) 使用控制接口。
//!
//! 這裡只負責收送與中斷連線。能不能連線、能做什麼，都由控制接口依使用者設定的權限決定。

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value as Json, json};
use sf_api::{ApiError, Client, ErrorCode, Request};
use sf_host::PluginLog;
use sf_pipe::{Hello, Listener, PROTOCOL, Refusal, Welcome, pipe_name, read_line, write_line};
use tokio::io::{AsyncBufRead, AsyncWriteExt, BufReader, split};
use tokio::net::windows::named_pipe::NamedPipeServer;
use tokio::sync::{Notify, Semaphore, mpsc};
use tokio::time::{sleep, timeout};

use crate::hub::{Hub, Port};

const MAX_CONNECTIONS: usize = 16;
const MAX_LINE: usize = 1024 * 1024;
/// 還沒回覆的操作上限；超過時暫停讀取，一個連線才不會占住所有人。
const MAX_REQUESTS: usize = 32;
/// 對方一直不讀取時，最多留多少則；超過就中斷。
const MAX_UNREAD: usize = 1024;
const HELLO_LIMIT: Duration = Duration::from_secs(5);
const RETRY: Duration = Duration::from_secs(1);

/// AI 工具要啟動的程式與參數，使用者會貼到 AI 工具的設定。
pub fn setup(data: &Path) -> Result<Json, String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let command = program.with_file_name("soundfader-mcp.exe");
    if !command.is_file() {
        return Err(format!("找不到 {}", command.display()));
    }
    let usual = std::env::var_os("APPDATA").map(|dir| Path::new(&dir).join("SoundFader"));
    // 用別的設定資料夾開啟時，連線程式也要用同一個才連得到
    let args = if usual.is_some_and(|usual| pipe_name(&usual) == pipe_name(data)) {
        Vec::new()
    } else {
        let data = std::path::absolute(data).map_err(|error| error.to_string())?;
        vec!["--data".to_owned(), data.to_string_lossy().into_owned()]
    };
    Ok(json!({ "command": command, "args": args }))
}

/// 開始等待連線。要在 tokio runtime 內呼叫。失敗時只有其他程式不能連線，視窗照常使用。
pub fn start(hub: &Hub, data: &Path) {
    let log = Arc::new(PluginLog::new(&data.join("logs"), "connections"));
    match Listener::bind(data) {
        Ok(listener) => {
            tokio::spawn(serve(listener, hub.clone(), log));
        }
        Err(error) => log.write("pipe", &format!("其他程式不能連線：{error}")),
    }
}

async fn serve(mut listener: Listener, hub: Hub, log: Arc<PluginLog>) {
    let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    loop {
        let pipe = match listener.accept().await {
            Ok(pipe) => pipe,
            Err(error) => {
                log.write("pipe", &format!("無法接受連線：{error}"));
                sleep(RETRY).await;
                continue;
            }
        };
        // 連線太多時直接中斷；正常使用不會有這麼多
        let Ok(slot) = slots.clone().try_acquire_owned() else {
            continue;
        };
        let (hub, log) = (hub.clone(), log.clone());
        tokio::spawn(async move {
            talk(pipe, &hub, &log).await;
            drop(slot);
        });
    }
}

/// 一條連線從開始到結束。
async fn talk(pipe: NamedPipeServer, hub: &Hub, log: &PluginLog) {
    let (reader, mut writer) = split(pipe);
    let mut reader = BufReader::new(reader);
    let Ok(Ok(Some(line))) = timeout(HELLO_LIMIT, read_line(&mut reader, MAX_LINE)).await else {
        return;
    };
    let (messages, mut waiting) = mpsc::channel(MAX_UNREAD);
    let requests = Arc::new(Semaphore::new(MAX_REQUESTS));
    let overflow = Arc::new(Notify::new());
    // 控制接口中斷連線時會丟掉 `PipePort`，`waiting` 才會結束，所以這裡只留弱參照
    let own = messages.downgrade();
    let port = PipePort {
        messages,
        requests: requests.clone(),
        overflow: overflow.clone(),
    };
    let mut name = String::new();
    let connected = match serde_json::from_slice::<Hello>(&line) {
        Ok(hello) if hello.protocol == PROTOCOL => {
            name.clone_from(&hello.client);
            hub.connect(Client::External(hello.client), Box::new(port))
                .await
        }
        Ok(_) => Err(ApiError::new(
            ErrorCode::Unsupported,
            "連線程式和 SoundFader 的版本不同",
        )),
        Err(error) => Err(ApiError::new(ErrorCode::InvalidParams, error.to_string())),
    };
    let welcome = Welcome {
        protocol: PROTOCOL,
        error: connected.as_ref().err().map(|error| Refusal {
            code: json!(error.code).as_str().unwrap_or_default().to_owned(),
            message: error.message.clone(),
        }),
    };
    let is_welcomed = write_line(&mut writer, &welcome).await.is_ok();
    let Ok(connection) = connected else {
        return;
    };
    log.write("pipe", &format!("{name} 已連線"));
    let mut is_stuck = false;
    if is_welcomed {
        tokio::select! {
            () = receive(&mut reader, hub, connection, &own, &requests) => {}
            () = async {
                while let Some(line) = waiting.recv().await {
                    if writer.write_all(&line).await.is_err() || writer.flush().await.is_err() {
                        break;
                    }
                }
            } => {}
            () = overflow.notified() => is_stuck = true,
        }
    }
    if is_stuck {
        log.write("pipe", &format!("{name} 沒有讀取，強制中斷"));
        // 還有寫不完的內容時，只關閉不會真的中斷；平常不能這樣做，會丟掉對方還沒讀的內容
        let _ = reader.into_inner().unsplit(writer).disconnect();
    }
    // 放開它按住的按鈕與拖曳中的推桿
    hub.disconnect(connection);
    log.write("pipe", &format!("{name} 已中斷"));
}

/// 對方結束連線，或送來太長的內容時返回。
async fn receive(
    reader: &mut (impl AsyncBufRead + Unpin),
    hub: &Hub,
    connection: sf_api::ConnectionId,
    messages: &mpsc::WeakSender<Vec<u8>>,
    requests: &Semaphore,
) {
    while let Ok(Some(line)) = read_line(reader, MAX_LINE).await {
        let refused = match serde_json::from_slice::<Request>(&line) {
            Ok(request) if is_binary(&request) => {
                let error = ApiError::new(ErrorCode::Unsupported, "這個連線只能用 JSON 格式");
                json!({ "id": request.id, "error": error })
            }
            Ok(request) => {
                let Ok(permit) = requests.acquire().await else {
                    return;
                };
                // 由 `PipePort::reply` 歸還
                permit.forget();
                hub.request(connection, request);
                continue;
            }
            Err(error) => {
                let error = ApiError::new(ErrorCode::InvalidParams, error.to_string());
                json!({ "id": null, "error": error })
            }
        };
        if let Some(messages) = messages.upgrade() {
            let _ = messages.send(to_line(&refused)).await;
        }
    }
}

/// 二進位的即時音量沒有換行，會打亂每行一則的格式。
fn is_binary(request: &Request) -> bool {
    let format = request
        .params
        .as_ref()
        .and_then(|params| params.get("format"));
    format.is_some_and(|format| format == "binary")
}

fn to_line(message: &Json) -> Vec<u8> {
    let mut line = message.to_string().into_bytes();
    line.push(b'\n');
    line
}

struct PipePort {
    messages: mpsc::Sender<Vec<u8>>,
    requests: Arc<Semaphore>,
    overflow: Arc<Notify>,
}

impl PipePort {
    fn send(&self, message: &Json) {
        // 不能在這裡等待，否則一個不讀取的程式會讓所有人停住
        if let Err(mpsc::error::TrySendError::Full(_)) = self.messages.try_send(to_line(message)) {
            self.overflow.notify_one();
        }
    }
}

impl Port for PipePort {
    fn reply(&self, id: u64, result: Result<Json, ApiError>) {
        self.requests.add_permits(1);
        self.send(&match result {
            Ok(result) => json!({ "id": id, "result": result }),
            Err(error) => json!({ "id": id, "error": error }),
        });
    }

    fn notify(&self, method: &str, params: Json) {
        self.send(&json!({ "method": method, "params": params }));
    }

    fn meters(&self, _frame: &[u8]) {}
}
