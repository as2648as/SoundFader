//! 單一插件的生命週期：啟動、版本交換、監看、重啟與結束。

use std::fmt;
use std::ops::ControlFlow;
use std::sync::Arc;
use std::time::Instant;

use sf_protocol::wire::{self, Incoming, Line, MAX_MESSAGE_BYTES};
use sf_protocol::{
    Changed, Form, HostInfo, Info, Initialize, Initialized, Meter, Notice, Notification,
    PROTOCOL_VERSION, RpcError, State, Status, Withdraw, is_compatible,
};
use tokio::io::{AsyncRead, AsyncWriteExt};
use tokio::process::{ChildStdin, ChildStdout};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, oneshot};
use tokio::time::{sleep, timeout};

use crate::PluginPackage;
use crate::connection::{Connection, Pending};
use crate::deadline::within;
use crate::host::{Shared, Timing};
use crate::log::PluginLog;
use crate::process::{LineReader, Pipes, Process};
use crate::restart::RestartPolicy;

/// 還沒被取走的插件訊息上限；超過時暫停讀取這個插件，不影響其他插件。
const MAX_WAITING_MESSAGES: usize = 256;
const MAX_ERROR_LINE_BYTES: usize = 64 * 1024;
const INITIALIZE_ID: u64 = 0;

/// 插件發生的事，依發生順序送達。
#[derive(Clone, Debug)]
pub enum PluginEvent {
    Starting,
    /// 完成版本交換，可以開始送出要求。重啟後要重新 `list`、`resolve` 與 `watch`
    Running {
        process_id: u32,
    },
    /// 無法啟動、意外結束或不能繼續使用，等待 `delay` 後重啟。插件先前的狀態與提醒都失效
    Restarting {
        failure: Failure,
        delay: std::time::Duration,
    },
    Message(PluginMessage),
    /// 略過一則不符合協定的訊息，已寫入紀錄檔
    Skipped {
        reason: String,
    },
    /// 最後一個事件，之後不會再重啟
    Ended(End),
}

/// 插件主動送來的訊息。
#[derive(Clone, Debug)]
pub enum PluginMessage {
    State(State),
    Meter(Meter),
    Status(Status),
    Info(Info),
    Form(Form),
    Changed,
    Notice(Notice),
    Withdraw(Withdraw),
}

#[derive(Clone, Debug, PartialEq)]
pub enum End {
    /// 依要求停止；`forced` 代表它沒有在時限內自己結束
    Stopped { forced: bool },
    /// 協定版本不相容，要更新插件
    Incompatible { protocol: String },
    /// 短時間內失敗太多次
    GaveUp(Failure),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    /// 執行檔無法啟動
    Spawn(String),
    /// 沒有在時限內完成 `initialize`
    StartupTimeout,
    /// `initialize` 的回覆不正確或被拒絕
    Initialize(String),
    /// 意外結束，附結束代碼
    Exited(Option<i32>),
    /// 程式還在執行，但關閉了標準輸出
    OutputClosed,
    /// 沒有在時限內回覆要求
    Unresponsive,
    /// 拒絕提供清單，或清單的內容不正確
    NoCatalog(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn(error) => write!(f, "無法啟動：{error}"),
            Self::StartupTimeout => f.write_str("沒有在時限內完成 initialize"),
            Self::Initialize(reason) => write!(f, "initialize 失敗：{reason}"),
            Self::Exited(Some(code)) => write!(f, "意外結束，結束代碼 {code}"),
            Self::Exited(None) => f.write_str("意外結束"),
            Self::OutputClosed => f.write_str("關閉了標準輸出"),
            Self::Unresponsive => f.write_str("沒有在時限內回覆要求"),
            Self::NoCatalog(reason) => write!(f, "沒有提供清單：{reason}"),
        }
    }
}

/// 接收一個插件的事件。
///
/// 要持續接收：累積太多訊息時會暫停讀取該插件，連回覆也收不到。
/// 所以不要在處理事件的同一個 task 裡等待要求的結果。
pub struct PluginEvents(mpsc::UnboundedReceiver<(PluginEvent, Option<OwnedSemaphorePermit>)>);

impl PluginEvents {
    /// 插件停止且事件都取完後回傳 `None`。
    pub async fn recv(&mut self) -> Option<PluginEvent> {
        self.0.recv().await.map(|(event, _)| event)
    }
}

/// 生命週期事件一定送得出去；只有插件自己的訊息受數量限制。
#[derive(Clone)]
struct EventSender {
    queue: mpsc::UnboundedSender<(PluginEvent, Option<OwnedSemaphorePermit>)>,
    room: Arc<Semaphore>,
}

impl EventSender {
    fn send(&self, event: PluginEvent) {
        let _ = self.queue.send((event, None));
    }

    async fn send_when_room(&self, event: PluginEvent) {
        let permit = self.room.clone().acquire_owned().await.ok();
        let _ = self.queue.send((event, permit));
    }
}

pub struct Supervisor {
    package: PluginPackage,
    timing: Timing,
    log: Arc<PluginLog>,
    shared: Arc<Shared>,
    events: EventSender,
    /// 收到內容是正常停止；另一端直接消失時立刻結束插件
    stop: oneshot::Receiver<()>,
}

impl Supervisor {
    pub fn new(
        package: PluginPackage,
        timing: Timing,
        log: Arc<PluginLog>,
        shared: Arc<Shared>,
        stop: oneshot::Receiver<()>,
    ) -> (Self, PluginEvents) {
        let (queue, receiver) = mpsc::unbounded_channel();
        let supervisor = Self {
            package,
            timing,
            log,
            shared,
            events: EventSender {
                queue,
                room: Arc::new(Semaphore::new(MAX_WAITING_MESSAGES)),
            },
            stop,
        };
        (supervisor, PluginEvents(receiver))
    }

    pub async fn run(mut self) {
        let mut policy = RestartPolicy::new(&self.timing);
        let end = loop {
            self.events.send(PluginEvent::Starting);
            let failure = match self.run_once().await {
                Ok(end) => break end,
                Err(failure) => failure,
            };
            let Some(delay) = policy.record_failure(Instant::now()) else {
                self.log("失敗太多次，不再重啟", &failure);
                break End::GaveUp(failure);
            };
            self.log(&format!("{} 秒後重啟", delay.as_secs_f32()), &failure);
            self.events.send(PluginEvent::Restarting { failure, delay });
            tokio::select! {
                _ = &mut self.stop => break End::Stopped { forced: false },
                () = sleep(delay) => {}
            }
        };
        // 收到 Ended 的人可能馬上再次啟動，所以先讓管理員知道已經停止
        let Self { stop, events, .. } = self;
        drop(stop);
        events.send(PluginEvent::Ended(end));
    }

    fn log(&self, what: &str, failure: &Failure) {
        self.log.write("host", &format!("{failure}；{what}"));
    }

    /// 執行一次，直到停止或失敗。返回時程式一定已經結束，訊息也都讀完。
    async fn run_once(&mut self) -> Result<End, Failure> {
        let (mut process, pipes) =
            Process::spawn(&self.package).map_err(|error| Failure::Spawn(error.to_string()))?;
        let Pipes {
            mut stdin,
            stdout,
            stderr,
        } = pipes;
        let stderr = tokio::spawn(copy_errors(stderr, self.log.clone()));
        let mut stdout = LineReader::new(stdout, MAX_MESSAGE_BYTES);

        let handshake = within(
            self.timing.startup_timeout,
            process.id,
            initialize(&mut stdin, &mut stdout, &self.log, &self.events),
        );
        let ready = tokio::select! {
            _ = &mut self.stop => ControlFlow::Break(Ok(End::Stopped { forced: true })),
            result = handshake => match result.ok_or(Failure::StartupTimeout) {
                Err(failure) => ControlFlow::Break(Err(failure)),
                Ok(Ok(protocol)) if !is_compatible(&protocol) => {
                    self.log.write("host", &format!("協定 {protocol} 不相容，不再啟動"));
                    ControlFlow::Break(Ok(End::Incompatible { protocol }))
                }
                Ok(Ok(_)) => ControlFlow::Continue(()),
                Ok(Err(InitializeError::Invalid(reason))) => {
                    ControlFlow::Break(Err(Failure::Initialize(reason)))
                }
                Ok(Err(InitializeError::Closed)) => {
                    ControlFlow::Break(Err(self.why_closed(&mut process).await))
                }
            },
        };
        let result = match ready {
            ControlFlow::Continue(()) => self.serve(process, stdin, stdout).await,
            ControlFlow::Break(result) => {
                process.kill().await;
                result
            }
        };
        // 錯誤輸出通常寫著當掉的原因，要等它寫完
        let _ = timeout(self.timing.shutdown_timeout, stderr).await;
        result
    }

    async fn serve(
        &mut self,
        mut process: Process,
        stdin: ChildStdin,
        stdout: LineReader<ChildStdout>,
    ) -> Result<End, Failure> {
        let (connection, mut failed) = Connection::open(process.id, stdin, INITIALIZE_ID + 1);
        let connection = Arc::new(connection);
        let pending = connection.pending();
        let mut reader = tokio::spawn(read_messages(
            stdout,
            pending.clone(),
            self.log.clone(),
            self.events.clone(),
        ));
        self.shared.connect(Some(connection.clone()));
        self.events.send(PluginEvent::Running {
            process_id: process.id,
        });

        let result = tokio::select! {
            code = process.wait() => Err(Failure::Exited(code)),
            _ = &mut reader => Err(self.why_closed(&mut process).await),
            Some(failure) = failed.recv() => Err(failure),
            stop = &mut self.stop => {
                self.shared.connect(None);
                let limit = self.timing.shutdown_timeout;
                let graceful = stop.is_ok() && timeout(limit, async {
                    connection.shutdown().await;
                    process.wait().await;
                }).await.is_ok();
                Ok(End::Stopped { forced: !graceful })
            }
        };

        self.shared.connect(None);
        process.kill().await;
        // 結束前送出的訊息還在管線裡；沒有人接收事件時不能一直等
        if !reader.is_finished()
            && timeout(self.timing.shutdown_timeout, &mut reader)
                .await
                .is_err()
        {
            reader.abort();
        }
        pending.close();
        result
    }

    /// 標準輸出通常比程式早一點關閉，稍等才能取得結束代碼。
    async fn why_closed(&self, process: &mut Process) -> Failure {
        match process.wait_for(self.timing.shutdown_timeout).await {
            Some(code) => Failure::Exited(code),
            None => Failure::OutputClosed,
        }
    }
}

enum InitializeError {
    Closed,
    Invalid(String),
}

/// 交換版本，回傳插件使用的協定版本。
async fn initialize(
    stdin: &mut ChildStdin,
    stdout: &mut LineReader<ChildStdout>,
    log: &PluginLog,
    events: &EventSender,
) -> Result<String, InitializeError> {
    let request = Initialize {
        protocol: PROTOCOL_VERSION.to_owned(),
        host: HostInfo {
            name: "SoundFader".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
        },
    };
    let line = wire::request(INITIALIZE_ID, &request)
        .map_err(|error| InitializeError::Invalid(error.to_string()))?;
    // 寫入失敗代表插件已經結束，讀取端會得到相同的結論
    let _ = stdin.write_all(&line).await;
    let _ = stdin.flush().await;

    while let Some(line) = stdout.next().await {
        let reason = match &line {
            Line::Text(text) => match wire::parse(text) {
                Ok(Incoming::Reply {
                    id: INITIALIZE_ID,
                    result,
                }) => {
                    let result = result.map_err(|error: RpcError| error.to_string());
                    return result
                        .and_then(|raw| {
                            serde_json::from_str(raw.get()).map_err(|error| error.to_string())
                        })
                        .map(|Initialized { protocol }| protocol)
                        .map_err(InitializeError::Invalid);
                }
                Ok(_) => "initialize 完成前不能送其他訊息".to_owned(),
                Err(error) => error,
            },
            Line::TooLong(_) => String::new(),
        };
        skip(&line, reason, log, events).await;
    }
    Err(InitializeError::Closed)
}

async fn read_messages(
    mut stdout: LineReader<ChildStdout>,
    pending: Arc<Pending>,
    log: Arc<PluginLog>,
    events: EventSender,
) {
    while let Some(line) = stdout.next().await {
        let result = match &line {
            Line::Text(text) if text.trim_ascii().is_empty() => continue,
            Line::Text(text) => read_message(text, &pending),
            Line::TooLong(_) => Err(String::new()),
        };
        match result {
            Ok(Some(message)) => events.send_when_room(PluginEvent::Message(message)).await,
            Ok(None) => {}
            Err(reason) => skip(&line, reason, &log, &events).await,
        }
    }
}

/// 回覆直接交還給等待的人，只回傳主動送來的訊息。
fn read_message(line: &[u8], pending: &Pending) -> Result<Option<PluginMessage>, String> {
    let (method, params) = match wire::parse(line)? {
        Incoming::Reply { id, result } => {
            return if pending.complete(id, result) {
                Ok(None)
            } else {
                Err(format!("沒有要求在等編號 {id} 的回覆"))
            };
        }
        Incoming::Call { id: Some(_), .. } => return Err("插件不能送出要求".to_owned()),
        Incoming::Call { method, params, .. } => (method, params),
    };
    let message = match &*method {
        State::METHOD => wire::params(params).map(PluginMessage::State),
        Meter::METHOD => wire::params(params).map(PluginMessage::Meter),
        Status::METHOD => wire::params(params).map(PluginMessage::Status),
        Info::METHOD => wire::params(params).map(PluginMessage::Info),
        Form::METHOD => wire::params(params).map(PluginMessage::Form),
        Changed::METHOD => wire::params(params).map(|Changed {}| PluginMessage::Changed),
        Notice::METHOD => wire::params(params).map(PluginMessage::Notice),
        Withdraw::METHOD => wire::params(params).map(PluginMessage::Withdraw),
        _ => return Err(format!("不認得的方法 {method}")),
    };
    message
        .map(Some)
        .map_err(|error| format!("{method} 的參數不正確：{error}"))
}

async fn skip(line: &Line, reason: String, log: &PluginLog, events: &EventSender) {
    let reason = match line {
        Line::Text(text) => {
            let start: String = String::from_utf8_lossy(text).chars().take(200).collect();
            format!("略過訊息，{reason}：{start}")
        }
        Line::TooLong(length) => format!("略過訊息，{length} bytes 超過 1 MB"),
    };
    log.write("host", &reason);
    events.send_when_room(PluginEvent::Skipped { reason }).await;
}

async fn copy_errors(stderr: impl AsyncRead + Unpin, log: Arc<PluginLog>) {
    let mut lines = LineReader::new(stderr, MAX_ERROR_LINE_BYTES);
    while let Some(line) = lines.next().await {
        match line {
            Line::Text(text) => {
                log.write("plugin", String::from_utf8_lossy(&text).trim_end());
            }
            Line::TooLong(length) => log.write("host", &format!("略過 {length} bytes 的錯誤輸出")),
        }
    }
}
