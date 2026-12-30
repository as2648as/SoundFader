//! 對執行中的插件送出要求，並把回覆交還給等待的人。

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::value::RawValue;
use sf_protocol::wire::{self, EncodeError};
use sf_protocol::{Request, RpcError, Shutdown};
use tokio::io::{AsyncWrite, AsyncWriteExt};
use tokio::sync::{mpsc, oneshot};

use crate::supervisor::Failure;

/// 超過時要求會排隊等待，直到逾時。
const QUEUE_LENGTH: usize = 64;

/// 要求沒有得到結果。
#[derive(Debug)]
pub enum RequestError {
    /// 插件沒有在執行
    NotRunning,
    /// 等待回覆時插件結束
    Disconnected,
    Timeout,
    /// 要求本身無法送出
    Encode(EncodeError),
    /// 插件拒絕，可能附有顯示給使用者的原因
    Rejected(RpcError),
    /// 回覆的內容不符合協定
    InvalidReply(serde_json::Error),
}

impl fmt::Display for RequestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRunning => f.write_str("插件沒有在執行"),
            Self::Disconnected => f.write_str("插件在回覆前結束"),
            Self::Timeout => f.write_str("插件沒有在時限內回覆"),
            Self::Encode(error) => error.fmt(f),
            Self::Rejected(error) => write!(f, "插件拒絕：{error}"),
            Self::InvalidReply(error) => write!(f, "回覆不符合協定：{error}"),
        }
    }
}

impl std::error::Error for RequestError {}

type Reply = Result<Box<RawValue>, RpcError>;

/// 等待回覆的要求；插件結束後是 `None`，不再接受新的要求。
pub struct Pending(Mutex<Option<HashMap<u64, oneshot::Sender<Reply>>>>);

impl Pending {
    fn lock(&self) -> MutexGuard<'_, Option<HashMap<u64, oneshot::Sender<Reply>>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 交還回覆；沒有人在等時回傳 `false`。
    pub fn complete(&self, id: u64, result: Result<&RawValue, RpcError>) -> bool {
        let waiting = self.lock().as_mut().and_then(|waiting| waiting.remove(&id));
        waiting.is_some_and(|waiting| waiting.send(result.map(RawValue::to_owned)).is_ok())
    }

    fn is_waiting(&self, id: u64) -> bool {
        self.lock()
            .as_ref()
            .is_some_and(|waiting| waiting.contains_key(&id))
    }

    /// 讓所有等待的要求立刻失敗。
    pub fn close(&self) {
        *self.lock() = None;
    }
}

enum Outgoing {
    Request { id: u64, line: Vec<u8> },
    Shutdown,
}

pub struct Connection {
    pub process_id: u32,
    queue: mpsc::Sender<Outgoing>,
    pending: Arc<Pending>,
    next_id: AtomicU64,
    failures: mpsc::UnboundedSender<Failure>,
}

impl Connection {
    /// `first_id` 之前的編號已經用在版本交換。另外傳回從要求的結果發現的失敗，見 [`Connection::fail`]。
    pub fn open(
        process_id: u32,
        output: impl AsyncWrite + Send + Unpin + 'static,
        first_id: u64,
    ) -> (Self, mpsc::UnboundedReceiver<Failure>) {
        let (queue, receiver) = mpsc::channel(QUEUE_LENGTH);
        let (failures, failed) = mpsc::unbounded_channel();
        let pending = Arc::new(Pending(Mutex::new(Some(HashMap::new()))));
        tokio::spawn(write(output, receiver, pending.clone()));
        let connection = Self {
            process_id,
            queue,
            pending,
            next_id: AtomicU64::new(first_id),
            failures,
        };
        (connection, failed)
    }

    /// 程式還在執行，但已經不能使用：結束它並重新啟動。
    pub fn fail(&self, failure: Failure) {
        let _ = self.failures.send(failure);
    }

    pub fn pending(&self) -> Arc<Pending> {
        self.pending.clone()
    }

    pub async fn request<R: Request>(&self, params: &R) -> Result<R::Result, RequestError> {
        /// 逾時或取消時也要移除，否則會留在等待清單。
        struct Forget<'a>(&'a Pending, u64);

        impl Drop for Forget<'_> {
            fn drop(&mut self) {
                if let Some(waiting) = self.0.lock().as_mut() {
                    waiting.remove(&self.1);
                }
            }
        }

        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let line = wire::request(id, params).map_err(RequestError::Encode)?;
        let (sender, reply) = oneshot::channel();
        self.pending
            .lock()
            .as_mut()
            .ok_or(RequestError::Disconnected)?
            .insert(id, sender);
        let _forget = Forget(&self.pending, id);

        self.queue
            .send(Outgoing::Request { id, line })
            .await
            .map_err(|_| RequestError::Disconnected)?;
        let result = reply
            .await
            .map_err(|_| RequestError::Disconnected)?
            .map_err(RequestError::Rejected)?;
        serde_json::from_str(result.get()).map_err(RequestError::InvalidReply)
    }

    /// 排在已送出的要求之後，通知插件準備結束。
    pub async fn shutdown(&self) {
        let _ = self.queue.send(Outgoing::Shutdown).await;
    }
}

async fn write(
    mut output: impl AsyncWrite + Unpin,
    mut queue: mpsc::Receiver<Outgoing>,
    pending: Arc<Pending>,
) {
    while let Some(outgoing) = queue.recv().await {
        let (line, last) = match outgoing {
            // 已經逾時的要求不能再送：使用者的操作早已過期，補送會突然改變音量
            Outgoing::Request { id, .. } if !pending.is_waiting(id) => continue,
            Outgoing::Request { line, .. } => (Ok(line), false),
            Outgoing::Shutdown => (wire::notification(&Shutdown {}), true),
        };
        let Ok(line) = line else { return };
        if output.write_all(&line).await.is_err() || output.flush().await.is_err() || last {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use sf_protocol::Run;
    use tokio::io::{AsyncBufReadExt, BufReader};
    use tokio::time::timeout;

    use super::*;

    #[tokio::test]
    async fn 要求在送出前就逾時_不再送給插件() {
        // 緩衝比一則訊息小，插件不讀取時第一則就會卡住，後面的都在排隊
        let (output, input) = tokio::io::duplex(8);
        let (connection, _failed) = Connection::open(0, output, 0);
        let run = |command: &str| Run {
            command: command.to_owned(),
            ..Run::default()
        };
        let (first, second) = (run("first"), run("second"));
        let limit = Duration::from_millis(20);
        let (first, second) = tokio::join!(
            timeout(limit, connection.request(&first)),
            timeout(limit, connection.request(&second)),
        );
        assert!(first.is_err() && second.is_err());
        connection.shutdown().await;

        let mut lines = BufReader::new(input).lines();
        let mut received = String::new();
        while let Some(line) = lines.next_line().await.unwrap() {
            received.push_str(&line);
        }
        assert!(received.contains("first"));
        assert!(received.contains("shutdown"));
        assert!(!received.contains("second"), "{received}");
    }
}
