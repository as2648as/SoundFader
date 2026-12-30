//! 假的更新：不連線，也不會真的安裝。

use std::sync::{Arc, Mutex};

use sf_api::{Release, UpdateProblem, UpdateSetup};
use soundfader_app::update::{Updater, Work};

/// 發布了 1.1.0 與測試版 1.2.0。
pub struct FakeUpdater {
    current: &'static str,
    /// `None` 是一直下載不完
    download: Option<Result<(), UpdateProblem>>,
    /// 要求重新啟動的次數
    pub restarts: Mutex<usize>,
    /// 下載在完成前被停止
    pub is_stopped: Arc<Mutex<bool>>,
}

struct Stopped(Arc<Mutex<bool>>);

impl Drop for Stopped {
    fn drop(&mut self) {
        *self.0.lock().unwrap() = true;
    }
}

impl FakeUpdater {
    pub fn new(current: &'static str, download: Option<Result<(), UpdateProblem>>) -> Arc<Self> {
        Arc::new(Self {
            current,
            download,
            restarts: Mutex::default(),
            is_stopped: Arc::default(),
        })
    }
}

impl Updater for FakeUpdater {
    fn setup(&self) -> UpdateSetup {
        UpdateSetup {
            version: self.current.to_owned(),
            can_install: true,
            automatic: false,
        }
    }

    fn check(&self, beta: bool) -> Work<Option<Release>> {
        Box::pin(async move {
            Ok(Some(Release {
                version: if beta { "1.2.0" } else { "1.1.0" }.to_owned(),
                notes: String::new(),
                beta,
            }))
        })
    }

    fn download(&self, progress: Box<dyn Fn(u8) + Send + Sync>) -> Work<()> {
        let (download, is_stopped) = (self.download, self.is_stopped.clone());
        Box::pin(async move {
            progress(50);
            match download {
                Some(result) => result,
                None => {
                    let _stopped = Stopped(is_stopped);
                    std::future::pending().await
                }
            }
        })
    }

    fn discard(&self) {}

    fn restart(&self, _quiet: bool) {
        *self.restarts.lock().unwrap() += 1;
    }

    fn open_page(&self) {}
}
