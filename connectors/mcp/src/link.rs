//! 和 SoundFader 的連線。第一次使用時才連，中斷後下一次使用時重新連。

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value as Json, json};
use sf_pipe::{ConnectError, read_line, write_line};
use tokio::io::{BufReader, ReadHalf, WriteHalf, split};
use tokio::sync::{broadcast, oneshot, watch};

use crate::ops;

type Pipe = BufReader<tokio::net::windows::named_pipe::NamedPipeClient>;

/// 狀態快照可能很大，但不會到這麼大。
const MAX_LINE: usize = 64 * 1024 * 1024;
/// 每秒約 30 筆；來不及處理時丟掉舊的。
const MAX_METERS: usize = 256;

/// 告訴 AI 為什麼不行、接下來怎麼做。
#[derive(Clone, Debug)]
pub struct Problem {
    pub code: String,
    pub message: String,
    /// `ops` 的第幾項有問題，從 0 開始
    pub op: Option<usize>,
    /// 有問題的操作要怎麼寫
    pub help: Option<String>,
    /// 已經執行，但沒有生效的部分
    pub failed: Vec<Json>,
}

impl Problem {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_owned(),
            message: message.into(),
            op: None,
            help: None,
            failed: Vec::new(),
        }
    }

    fn lost() -> Self {
        Self::new(
            "failed",
            "和 SoundFader 的連線中斷了，請確認它還開著再試一次。",
        )
    }

    pub fn json(&self) -> Json {
        let mut json = json!({ "error": self.code, "message": self.message });
        if let Some(op) = self.op {
            json["op"] = op.into();
        }
        if let Some(help) = &self.help {
            json["help"] = help.as_str().into();
        }
        if !self.failed.is_empty() {
            json["failed"] = self.failed.as_slice().into();
        }
        json
    }

    fn from_reply(error: &Json) -> Self {
        let code = error["code"].as_str().unwrap_or("failed");
        let detail = error["message"].as_str().unwrap_or_default();
        let message = match code {
            "denied" => format!("{detail}。請使用者在 SoundFader 的「設定 → AI 工具」調整權限。"),
            "localOnly" => "這件事只能由使用者在 SoundFader 視窗操作，請使用者自己按。".to_owned(),
            "offline" => format!("{detail}。對應的軟體沒有開啟，或裝置不在。"),
            _ => detail.to_owned(),
        };
        Self::new(code, message)
    }
}

impl From<ConnectError> for Problem {
    fn from(error: ConnectError) -> Self {
        match error {
            ConnectError::NotRunning => Self::new(
                "notRunning",
                "SoundFader 沒有開啟。請使用者開啟 SoundFader 後再試一次。",
            ),
            ConnectError::Refused(refusal) if refusal.code == "denied" => Self::new(
                "denied",
                "SoundFader 沒有開放 AI 連線。請使用者在 SoundFader 的「設定 → AI 工具」，\
                 把「AI 工具 (MCP)」從「關閉」改成需要的等級。",
            ),
            ConnectError::Refused(refusal) => Self::new(&refusal.code, refusal.message),
            ConnectError::Io(error) => Self::new("failed", format!("無法連到 SoundFader：{error}")),
        }
    }
}

type Waiting = Mutex<HashMap<u64, oneshot::Sender<Result<Json, Problem>>>>;

pub struct Link {
    writer: tokio::sync::Mutex<WriteHalf<Pipe>>,
    last_id: AtomicU64,
    shared: Arc<Shared>,
}

struct Shared {
    /// 連線結束時是 `None`，之後的要求才不會一直等
    waiting: Mutex<Option<Waiting>>,
    /// 提案的結果；連線結束後不再更新，送出端會關閉
    decisions: Mutex<Option<watch::Sender<BTreeMap<String, Json>>>>,
    decided: watch::Receiver<BTreeMap<String, Json>>,
    meters: broadcast::Sender<Json>,
}

impl Link {
    pub async fn open(data: &Path) -> Result<Self, Problem> {
        let pipe = sf_pipe::connect(data, "ai").await?;
        let (reader, writer) = split(pipe);
        let (decisions, decided) = watch::channel(BTreeMap::new());
        let shared = Arc::new(Shared {
            waiting: Mutex::new(Some(Waiting::default())),
            decisions: Mutex::new(Some(decisions)),
            decided,
            meters: broadcast::channel(MAX_METERS).0,
        });
        tokio::spawn(receive(reader, shared.clone()));
        Ok(Self {
            writer: tokio::sync::Mutex::new(writer),
            last_id: AtomicU64::new(0),
            shared,
        })
    }

    pub fn is_open(&self) -> bool {
        lock(&self.shared.waiting).is_some()
    }

    pub async fn call(&self, method: &str, params: Json) -> Result<Json, Problem> {
        let id = self.last_id.fetch_add(1, Ordering::Relaxed);
        let (reply, answer) = oneshot::channel();
        match lock(&self.shared.waiting).as_ref() {
            Some(waiting) => lock(waiting).insert(id, reply),
            None => return Err(Problem::lost()),
        };
        let request = json!({ "id": id, "method": method, "params": params });
        let written = write_line(&mut *self.writer.lock().await, &request).await;
        written.map_err(|_| Problem::lost())?;
        answer.await.unwrap_or_else(|_| Err(Problem::lost()))
    }

    /// 使用者決定後的結果；連線中斷時失敗。
    pub async fn decision(&self, message: &str) -> Result<Json, Problem> {
        let mut decided = self.shared.decided.clone();
        let result = decided.wait_for(|all| all.contains_key(message)).await;
        result
            .map(|all| all[message].clone())
            .map_err(|_| Problem::lost())
    }

    pub fn meters(&self) -> broadcast::Receiver<Json> {
        self.shared.meters.subscribe()
    }
}

/// 依序分送收到的內容，直到連線結束。
async fn receive(mut reader: ReadHalf<Pipe>, shared: Arc<Shared>) {
    let mut reader = BufReader::new(&mut reader);
    while let Ok(Some(line)) = read_line(&mut reader, MAX_LINE).await {
        let Ok(message) = serde_json::from_slice::<Json>(&line) else {
            break;
        };
        match message["method"].as_str() {
            Some("proposal.decided") => {
                let params = message["params"].clone();
                if let (Some(id), Some(decisions)) =
                    (params["message"].as_str(), lock(&shared.decisions).as_ref())
                {
                    let id = id.to_owned();
                    decisions.send_modify(|all| {
                        all.insert(id, params);
                    });
                }
            }
            Some("meters" | "meters.table") => {
                // 沒有人在量測時不必保留
                let _ = shared.meters.send(message);
            }
            Some(_) => {}
            None => {
                let reply = message["id"].as_u64().and_then(|id| {
                    let waiting = lock(&shared.waiting);
                    lock(waiting.as_ref()?).remove(&id)
                });
                if let Some(reply) = reply {
                    let _ = reply.send(match message.get("error") {
                        Some(error) => Err(ops::locate(Problem::from_reply(error), error)),
                        None => Ok(message["result"].clone()),
                    });
                }
            }
        }
    }
    lock(&shared.waiting).take();
    lock(&shared.decisions).take();
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
