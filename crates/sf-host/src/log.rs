//! 每個插件一份紀錄檔，依日期分檔。

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::SystemInformation::GetLocalTime;

const KEEP: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// 避免一直輸出錯誤的插件寫滿硬碟。
const MAX_BYTES_PER_DAY: u64 = 10 * 1024 * 1024;

/// 主程式自己的紀錄也用它，`plugin_id` 就是檔名的開頭。
pub struct PluginLog {
    dir: PathBuf,
    plugin_id: String,
    today: Mutex<Option<Today>>,
}

struct Today {
    date: String,
    file: File,
    size: u64,
}

impl PluginLog {
    pub fn new(dir: &Path, plugin_id: &str) -> Self {
        Self {
            dir: dir.to_owned(),
            plugin_id: plugin_id.to_owned(),
            today: Mutex::new(None),
        }
    }

    /// 寫入一行。紀錄檔只是輔助，寫不進去時不影響插件運作。
    pub fn write(&self, source: &str, text: &str) {
        // SAFETY: 沒有參數，只讀取目前時間。
        let now = unsafe { GetLocalTime() };
        let date = format!("{:04}-{:02}-{:02}", now.wYear, now.wMonth, now.wDay);
        let mut today = self.today.lock().unwrap_or_else(PoisonError::into_inner);
        if today.as_ref().is_none_or(|today| today.date != date) {
            *today = self.open(date).ok();
        }
        if let Some(today) = today.as_mut() {
            today.write(&now, source, text);
        }
    }

    fn open(&self, date: String) -> std::io::Result<Today> {
        remove_old_logs(&self.dir);
        let path = self.dir.join(format!("{}.{date}.log", self.plugin_id));
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let size = file.metadata()?.len();
        Ok(Today { date, file, size })
    }
}

impl Today {
    fn write(&mut self, now: &SYSTEMTIME, source: &str, text: &str) {
        if self.size >= MAX_BYTES_PER_DAY {
            return;
        }
        let mut line = format!(
            "{} {:02}:{:02}:{:02}.{:03} [{source}] {text}\n",
            self.date, now.wHour, now.wMinute, now.wSecond, now.wMilliseconds
        );
        self.size += line.len() as u64;
        if self.size >= MAX_BYTES_PER_DAY {
            line.push_str("已達 10 MB，今天不再記錄\n");
        }
        let _ = self.file.write_all(line.as_bytes());
    }
}

fn remove_old_logs(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let path = entry.path();
        let expired = path.extension().is_some_and(|extension| extension == "log")
            && entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .is_ok_and(|modified| now.duration_since(modified).is_ok_and(|age| age > KEEP));
        if expired {
            let _ = fs::remove_file(path);
        }
    }
}
