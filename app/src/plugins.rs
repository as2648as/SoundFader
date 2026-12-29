//! 內建插件的位置，以及插件管理員和核心之間的訊息轉換。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use sf_api::{PluginInfo, PluginRequest, SettingsFile};
use sf_core::{Phase, PluginEvent};
use sf_host::{
    End, PackageError, Plugin, PluginEvents, PluginHost, PluginMessage, PluginPackage, RequestError,
};
use sf_protocol::{Label, List, Manifest, Text};
use tokio::sync::{mpsc, oneshot};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

const MATRIX: &str = "soundfader.matrix";
const WINDOWS: &str = "soundfader.windows";
const LAYOUTS: &str = "soundfader.layouts";
const STYLES: &str = "soundfader.styles";

/// 識別碼、資料夾名稱，以及資料夾讀不到時顯示的名稱。輸出第一次出現時，依這裡的順序排列。
const BUILTIN: [(&str, &str, &str); 4] = [
    (MATRIX, "matrix", "Matrix"),
    (WINDOWS, "windows", "Windows"),
    (LAYOUTS, "layouts", "Layouts"),
    (STYLES, "styles", "Styles"),
];

/// 在設定的插件清單、總覽排法與推桿樣式裡的順序。
const LISTED: [&str; 4] = [WINDOWS, MATRIX, LAYOUTS, STYLES];

/// 0.1.0 的內建插件；那時的設定檔沒有記錄有哪些。
const FIRST: [&str; 2] = [MATRIX, WINDOWS];

/// 第一次開啟，或更新後多了內建插件時，自動啟用新的。使用者停用過的不會再啟用。
pub fn enable_new(settings: &mut SettingsFile, is_first_run: bool) {
    let known = settings.known.take().unwrap_or_else(|| {
        let first = FIRST.into_iter().filter(|_| !is_first_run);
        first.map(str::to_owned).collect::<BTreeSet<_>>()
    });
    let builtin = BUILTIN.into_iter().map(|(id, ..)| id.to_owned());
    settings
        .plugins
        .extend(builtin.filter(|id| !known.contains(id)));
}

/// 一個已安裝的插件。
pub struct Installed {
    pub info: PluginInfo,
    pub dir: PathBuf,
    /// 取代 `plugin.json` 的啟動參數
    arguments: Option<Vec<String>>,
}

impl Installed {
    /// 每次啟動時重新讀取，檔案修好後按「重新啟動」就能用。
    pub fn load(&self) -> Result<PluginPackage, PackageError> {
        PluginPackage::load(&self.dir).and_then(|package| self.adapt(package))
    }

    /// 確認是同一個插件，並換上啟動參數。
    pub fn adapt(&self, mut package: PluginPackage) -> Result<PluginPackage, PackageError> {
        if package.manifest.id != self.info.id {
            return Err(PackageError::Invalid(format!(
                "id 應該是 {}，不是 {}",
                self.info.id, package.manifest.id
            )));
        }
        if let Some(arguments) = &self.arguments
            && package.has_device()
        {
            package.manifest.run.truncate(1);
            package.manifest.run.extend(arguments.iter().cloned());
        }
        Ok(package)
    }

    /// 名稱、版本與能力；讀不出來時維持原樣。
    fn describe(mut self) -> Self {
        if let Ok(package) = self.load() {
            self.refresh(&package.manifest);
        }
        self
    }

    /// 開啟時讀不出來的插件，修好後才知道名稱與能力。
    pub fn refresh(&mut self, manifest: &Manifest) {
        self.info.provides = manifest.abilities().collect();
        self.info.name.clone_from(&manifest.name);
        self.info.version.clone_from(&manifest.version);
    }

    pub fn locales(&self) -> PathBuf {
        self.dir.join("locales")
    }

    pub fn default_locale(&self) -> String {
        self.load()
            .map_or_else(|_| "en".to_owned(), |package| package.manifest.locale)
    }
}

/// 內建插件。資料夾有問題時仍然列出，才能顯示成無法啟動。
pub fn builtin(dir: &Path, matrix_port: Option<u16>) -> Vec<Installed> {
    BUILTIN
        .into_iter()
        .map(|(id, folder, name)| {
            let arguments = matrix_port
                .filter(|_| id == MATRIX)
                .map(|port| vec!["--port".to_owned(), port.to_string()]);
            let installed = Installed {
                info: PluginInfo {
                    id: id.to_owned(),
                    name: name.into(),
                    version: String::new(),
                    builtin: true,
                    order: LISTED.iter().position(|other| *other == id).unwrap_or(0),
                    provides: Vec::new(),
                },
                dir: dir.join(folder),
                arguments,
            };
            installed.describe()
        })
        .collect()
}

/// 外部插件。讀不出來時仍然列出，使用者才能移除。
pub fn external(id: String, dir: PathBuf) -> Installed {
    let installed = Installed {
        info: PluginInfo {
            name: Label::Literal(id.clone()),
            id,
            version: String::new(),
            builtin: false,
            order: 0,
            provides: Vec::new(),
        },
        dir,
        arguments: None,
    };
    installed.describe()
}

pub fn is_builtin(id: &str) -> bool {
    BUILTIN.iter().any(|(builtin, ..)| *builtin == id)
}

/// 無法載入時顯示的狀態。
pub fn load_failure(error: &PackageError) -> PluginEvent {
    PluginEvent::Stopped(match error {
        PackageError::Incompatible { .. } => Phase::Incompatible,
        PackageError::Unreadable(_) | PackageError::Invalid(_) => Phase::Failed,
    })
}

/// 插件管理員送來的內容，依發生順序。
pub enum Arrived {
    /// 開始執行前先交出，之後用它送出要求
    Handle(Plugin),
    Event(sf_host::PluginEvent),
}

enum Order {
    Start(Box<PluginPackage>),
    Stop(String),
    /// 前面的插件都停止後才執行，例如刪除檔案
    Then(Box<dyn FnOnce() + Send>),
    Shutdown(oneshot::Sender<()>),
}

/// 依序啟動與停止插件。停止最多要等 2 秒，所以放在另外的 task，不擋住其他插件的操作。
pub struct Keeper(mpsc::UnboundedSender<Order>);

impl Keeper {
    pub fn new(mut host: PluginHost, arrived: mpsc::Sender<(String, Arrived)>) -> Self {
        let (orders, mut received) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Some(order) = received.recv().await {
                match order {
                    Order::Start(package) => {
                        let id = package.manifest.id.clone();
                        // 重新啟動時先結束舊的
                        host.stop(&id).await;
                        if let Ok((plugin, events)) = host.start(*package) {
                            tokio::spawn(forward(id, plugin, events, arrived.clone()));
                        }
                    }
                    Order::Stop(id) => host.stop(&id).await,
                    Order::Then(work) => {
                        let _ = tokio::task::spawn_blocking(work).await;
                    }
                    Order::Shutdown(done) => {
                        host.shutdown().await;
                        let _ = done.send(());
                        return;
                    }
                }
            }
        });
        Self(orders)
    }

    /// 啟動或重新啟動。
    pub fn start(&self, package: PluginPackage) {
        let _ = self.0.send(Order::Start(Box::new(package)));
    }

    pub fn stop(&self, id: String) {
        let _ = self.0.send(Order::Stop(id));
    }

    /// 等前面的停止完成後，在可以等待檔案的執行緒執行。
    pub fn then(&self, work: impl FnOnce() + Send + 'static) {
        let _ = self.0.send(Order::Then(Box::new(work)));
    }

    pub async fn shutdown(self) {
        let (done, finished) = oneshot::channel();
        let _ = self.0.send(Order::Shutdown(done));
        let _ = finished.await;
    }
}

/// 接收端來不及處理時在這裡等待，插件管理員就會暫停讀取這個插件。
async fn forward(
    id: String,
    plugin: Plugin,
    mut events: PluginEvents,
    arrived: mpsc::Sender<(String, Arrived)>,
) {
    let mut next = Some(Arrived::Handle(plugin));
    while let Some(content) = next {
        if arrived.send((id.clone(), content)).await.is_err() {
            return;
        }
        next = events.recv().await.map(Arrived::Event);
    }
}

/// 轉成核心的事件。電平不經過核心，由呼叫端先處理。
pub fn translate(event: sf_host::PluginEvent) -> Option<PluginEvent> {
    Some(match event {
        sf_host::PluginEvent::Starting => PluginEvent::Starting,
        sf_host::PluginEvent::Restarting { .. } => PluginEvent::Restarting,
        sf_host::PluginEvent::Ended(end) => PluginEvent::Stopped(match end {
            End::Stopped { .. } => Phase::Disabled,
            End::Incompatible { .. } => Phase::Incompatible,
            End::GaveUp(_) => Phase::Failed,
        }),
        sf_host::PluginEvent::Message(message) => match message {
            PluginMessage::State(state) => PluginEvent::State(state),
            PluginMessage::Status(status) => PluginEvent::Status(status),
            PluginMessage::Info(info) => PluginEvent::Info(info),
            PluginMessage::Form(form) => PluginEvent::Form(form),
            PluginMessage::Changed => PluginEvent::Changed,
            PluginMessage::Notice(notice) => PluginEvent::Notice(notice),
            PluginMessage::Withdraw(withdraw) => PluginEvent::Withdraw(withdraw),
            PluginMessage::Meter(_) => return None,
        },
        sf_host::PluginEvent::Running { .. } => PluginEvent::Running,
        sf_host::PluginEvent::Skipped { .. } => return None,
    })
}

/// 沒有得到回覆的原因。
enum NoAnswer {
    /// 插件已經結束；之後會收到插件管理員的事件
    Gone,
    TimedOut,
}

/// 送出要求並等待回覆，轉成要交給核心的事件。
pub async fn ask(plugin: Plugin, request: PluginRequest) -> Option<PluginEvent> {
    match answer(&plugin, request).await {
        Ok(event) => event,
        Err(NoAnswer::Gone) => None,
        Err(NoAnswer::TimedOut) => Some(PluginEvent::Unresponsive),
    }
}

async fn answer(plugin: &Plugin, request: PluginRequest) -> Result<Option<PluginEvent>, NoAnswer> {
    Ok(Some(match request {
        PluginRequest::List => PluginEvent::Listed(settle(plugin.request(&List {}).await)?),
        PluginRequest::Resolve { tag, request } => PluginEvent::Resolved {
            tag,
            result: settle(plugin.request(&request).await)?,
        },
        PluginRequest::Set { batch, request } => PluginEvent::SetDone {
            batch,
            result: settle(plugin.request(&request).await)?,
        },
        PluginRequest::Run { batch, request } => {
            allow_foreground();
            PluginEvent::RunDone {
                batch,
                result: settle(plugin.request(&request).await)?.map(|_| ()),
            }
        }
        PluginRequest::Configure { ticket, request } => PluginEvent::Answered {
            ticket,
            result: settle(plugin.request(&request).await)?.map(|_| ()),
        },
        PluginRequest::Open { ticket, request } => {
            allow_foreground();
            PluginEvent::Answered {
                ticket: Some(ticket),
                result: settle(plugin.request(&request).await)?.map(|_| ()),
            }
        }
        PluginRequest::Watch(request) => {
            // 被拒絕時沒有其他補救方法，插件管理員已經記錄原因
            let _ = settle(plugin.request(&request).await)?;
            return Ok(None);
        }
    }))
}

/// 使用者剛按過 SoundFader 的按鈕時，把帶到最上層的權利交給插件開啟的視窗。
fn allow_foreground() {
    // SAFETY: 沒有指標參數；失敗時視窗只是不會自動跳到前面。
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
}

/// 分成「有回覆」(包含拒絕與說明) 和「沒有回覆」。
fn settle<T>(result: Result<T, RequestError>) -> Result<Result<T, Option<Text>>, NoAnswer> {
    match result {
        Ok(value) => Ok(Ok(value)),
        Err(RequestError::Rejected(error)) => Ok(Err(error.data.and_then(|data| data.reason))),
        Err(RequestError::Encode(_) | RequestError::InvalidReply(_)) => Ok(Err(None)),
        Err(RequestError::Timeout) => Err(NoAnswer::TimedOut),
        Err(RequestError::NotRunning | RequestError::Disconnected) => Err(NoAnswer::Gone),
    }
}
