use std::collections::HashMap;
use std::fmt;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use sf_protocol::{Catalog, KnownRoute, List, Request};
use tokio::sync::oneshot;
use tokio::task::{JoinHandle, JoinSet};

use crate::PluginPackage;
use crate::connection::{Connection, RequestError};
use crate::deadline::within;
use crate::log::PluginLog;
use crate::supervisor::{Failure, PluginEvents, Supervisor};

/// 各種時限；測試可以縮短，不必真的等待。
#[derive(Clone, Debug)]
pub struct Timing {
    pub startup_timeout: Duration,
    pub request_timeout: Duration,
    pub shutdown_timeout: Duration,
    /// 每次重啟前的等待時間，用完後沿用最後一個
    pub restart_delays: Vec<Duration>,
    /// 在這段時間內失敗 `max_failures` 次就不再重啟
    pub failure_window: Duration,
    pub max_failures: usize,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            startup_timeout: Duration::from_secs(5),
            request_timeout: Duration::from_secs(5),
            shutdown_timeout: Duration::from_secs(2),
            restart_delays: [1, 2, 5, 10, 30].map(Duration::from_secs).to_vec(),
            failure_window: Duration::from_secs(5 * 60),
            max_failures: 5,
        }
    }
}

/// 同一個識別碼的插件已經在執行。
#[derive(Debug)]
pub struct AlreadyRunning;

impl fmt::Display for AlreadyRunning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("相同識別碼的插件已經在執行")
    }
}

impl std::error::Error for AlreadyRunning {}

/// 管理所有插件，每個插件各自獨立。要在 tokio runtime 內使用。
///
/// 直接丟棄會立刻結束所有插件；要讓插件收尾，請先呼叫 [`PluginHost::shutdown`]。
pub struct PluginHost {
    log_dir: PathBuf,
    timing: Timing,
    running: HashMap<String, Running>,
}

struct Running {
    plugin: Plugin,
    stop: oneshot::Sender<()>,
    supervisor: JoinHandle<()>,
}

impl PluginHost {
    /// `log_dir` 專門放插件紀錄檔，超過 7 天的 `.log` 會自動刪除。
    pub fn new(log_dir: PathBuf, timing: Timing) -> io::Result<Self> {
        std::fs::create_dir_all(&log_dir)?;
        Ok(Self {
            log_dir,
            timing,
            running: HashMap::new(),
        })
    }

    /// 啟動插件。因失敗太多次而停止的插件，可以再次呼叫來重新啟動。
    pub fn start(
        &mut self,
        package: PluginPackage,
    ) -> Result<(Plugin, PluginEvents), AlreadyRunning> {
        let id = package.manifest.id.clone();
        if self
            .running
            .get(&id)
            .is_some_and(|running| !running.stop.is_closed())
        {
            return Err(AlreadyRunning);
        }
        let shared = Arc::new(Shared::default());
        let (stop, stopped) = oneshot::channel();
        let log = Arc::new(PluginLog::new(&self.log_dir, &id));
        let (supervisor, events) = Supervisor::new(
            package,
            self.timing.clone(),
            log.clone(),
            shared.clone(),
            stopped,
        );
        let plugin = Plugin {
            shared,
            log,
            request_timeout: self.timing.request_timeout,
        };
        let running = Running {
            plugin: plugin.clone(),
            stop,
            supervisor: tokio::spawn(supervisor.run()),
        };
        self.running.insert(id, running);
        Ok((plugin, events))
    }

    pub fn plugin(&self, id: &str) -> Option<&Plugin> {
        self.running.get(id).map(|running| &running.plugin)
    }

    /// 停止插件並等它結束；沒有在執行時不做任何事。
    pub async fn stop(&mut self, id: &str) {
        if let Some(running) = self.running.remove(id) {
            running.stop().await;
        }
    }

    /// 同時停止所有插件並等它們結束。
    pub async fn shutdown(self) {
        self.running
            .into_values()
            .map(Running::stop)
            .collect::<JoinSet<()>>()
            .join_all()
            .await;
    }
}

impl Running {
    async fn stop(self) {
        let _ = self.stop.send(());
        let _ = self.supervisor.await;
    }
}

/// 對一個插件送出要求。插件重啟後仍可繼續使用。
#[derive(Clone)]
pub struct Plugin {
    shared: Arc<Shared>,
    log: Arc<PluginLog>,
    request_timeout: Duration,
}

impl Plugin {
    /// 送出要求並等待回覆。
    ///
    /// 逾時代表插件卡住：要求已經收不回來，插件恢復後仍會執行，所以結束它並重新啟動。
    pub async fn request<R: Request>(&self, params: &R) -> Result<R::Result, RequestError> {
        self.ask(&*self.connection()?, params).await
    }

    /// 取得清單。沒有清單就不能使用，所以拒絕或內容不正確時，和當掉一樣重新啟動。
    pub async fn list(&self, known: Vec<KnownRoute>) -> Result<Catalog, RequestError> {
        let connection = self.connection()?;
        let result = self.ask(&connection, &List { known }).await;
        if let Err(error @ (RequestError::Rejected(_) | RequestError::InvalidReply(_))) = &result {
            connection.fail(Failure::NoCatalog(error.to_string()));
        }
        result
    }

    fn connection(&self) -> Result<Arc<Connection>, RequestError> {
        self.shared.connection().ok_or(RequestError::NotRunning)
    }

    async fn ask<R: Request>(
        &self,
        connection: &Connection,
        params: &R,
    ) -> Result<R::Result, RequestError> {
        let reply = connection.request(params);
        let result = within(self.request_timeout, connection.process_id, reply).await;
        let result = result.unwrap_or(Err(RequestError::Timeout));
        if let Err(error @ (RequestError::Timeout | RequestError::InvalidReply(_))) = &result {
            self.log.write("host", &format!("{}：{error}", R::METHOD));
        }
        if matches!(result, Err(RequestError::Timeout)) {
            connection.fail(Failure::Unresponsive);
        }
        result
    }
}

/// 目前的連線；插件沒有在執行時是空的。
#[derive(Default)]
pub struct Shared(Mutex<Option<Arc<Connection>>>);

impl Shared {
    fn connection(&self) -> Option<Arc<Connection>> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn connect(&self, connection: Option<Arc<Connection>>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = connection;
    }
}
