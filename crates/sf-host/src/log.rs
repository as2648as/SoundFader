//! 紀錄檔。所有紀錄都從 [`Log::write`] 進來，由同一個執行緒寫入，所以寫的人不必等磁碟。
//!
//! 每個名稱一份，依日期分檔。同一個來源連續出現相同的內容時只寫第一次，換了內容、換日或
//! [`Logs::flush`] 時再補上總共幾次。個人內容在寫入前就拿掉，見 `private.rs`。

use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::SystemInformation::GetLocalTime;

use crate::private::Private;

const KEEP: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// 避免一直輸出錯誤的插件寫滿硬碟。
const MAX_BYTES_PER_DAY: u64 = 10 * 1024 * 1024;
/// 磁碟沒有回應時最多留幾則，再多就不記。
const MAX_WAITING: usize = 1000;
/// 寫不進去時隔多久再試。
const RETRY: Duration = Duration::from_secs(60);
/// 一則最多幾個字；補上次數時只列出開頭。
const MAX_TEXT: usize = 4000;
const MAX_REPEATED_TEXT: usize = 80;

/// 一個資料夾的所有紀錄檔。全部丟棄後，寫完剩下的就關閉檔案。
#[derive(Clone)]
pub struct Logs(Arc<Owner>);

struct Owner {
    dir: PathBuf,
    shared: Arc<Shared>,
}

/// 一份紀錄檔。
#[derive(Clone)]
pub struct Log {
    logs: Logs,
    name: Arc<str>,
}

#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
    private: Mutex<Private>,
    changed: Condvar,
    flushed: Condvar,
}

#[derive(Default)]
struct Queue {
    entries: Vec<Entry>,
    /// 排不進來而沒有記的
    dropped: u64,
    /// 要求過幾次 [`Logs::flush`]，以及完成到第幾次
    asked: u64,
    done: u64,
    is_closing: bool,
}

struct Entry {
    name: Arc<str>,
    source: String,
    text: String,
    time: SYSTEMTIME,
}

impl Logs {
    /// `dir` 專門放紀錄檔，超過 7 天的 `.log` 會自動刪除。有內容要寫時才建立。
    pub fn open(dir: PathBuf) -> Self {
        let shared = Arc::new(Shared {
            private: Mutex::new(Private::of_user()),
            ..Shared::default()
        });
        let (work, target) = (shared.clone(), dir.clone());
        thread::spawn(move || work.run(&target));
        Self(Arc::new(Owner { dir, shared }))
    }

    pub fn dir(&self) -> &Path {
        &self.0.dir
    }

    /// `name` 是檔名的開頭。
    pub fn log(&self, name: &str) -> Log {
        Log {
            logs: self.clone(),
            name: name.into(),
        }
    }

    /// 之後的紀錄都不寫出這段文字，例如使用者在插件設定填的內容。
    pub fn hide(&self, word: &str) {
        self.0.shared.private().hide(word);
    }

    /// 和寫進檔案時一樣，拿掉個人內容。
    pub fn clean(&self, text: &str) -> String {
        self.0.shared.private().clean(text)
    }

    /// 等到目前為止的紀錄都寫好，包含還沒寫出的次數。磁碟沒有回應時最多等 `limit`，回傳 `false`。
    pub fn flush(&self, limit: Duration) -> bool {
        let shared = &self.0.shared;
        let mut queue = shared.lock();
        queue.asked += 1;
        let asked = queue.asked;
        shared.changed.notify_one();
        let waited = shared
            .flushed
            .wait_timeout_while(queue, limit, |queue| queue.done < asked);
        !waited.unwrap_or_else(PoisonError::into_inner).1.timed_out()
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        self.shared.lock().is_closing = true;
        self.shared.changed.notify_one();
    }
}

impl Log {
    /// 記一則，立即返回。紀錄檔只是輔助，寫不進去時不影響其他事。
    pub fn write(&self, source: &str, text: &str) {
        // SAFETY: 沒有參數，只讀取目前時間。
        let time = unsafe { GetLocalTime() };
        let shared = &self.logs.0.shared;
        let mut queue = shared.lock();
        if queue.entries.len() >= MAX_WAITING {
            queue.dropped += 1;
            return;
        }
        queue.entries.push(Entry {
            name: self.name.clone(),
            source: source.to_owned(),
            text: text.trim_end().to_owned(),
            time,
        });
        drop(queue);
        shared.changed.notify_one();
    }

    /// 需要注意的問題，在檔案裡可以用「錯誤」找到。
    pub fn error(&self, source: &str, text: &str) {
        self.write(source, &format!("錯誤：{text}"));
    }

    /// 和 [`Logs::flush`] 相同。
    pub fn flush(&self, limit: Duration) -> bool {
        self.logs.flush(limit)
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn private(&self) -> MutexGuard<'_, Private> {
        self.private.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn run(&self, dir: &Path) {
        let mut files: HashMap<Arc<str>, DailyFile> = HashMap::new();
        loop {
            let idle = |queue: &mut Queue| {
                queue.entries.is_empty() && queue.asked == queue.done && !queue.is_closing
            };
            let waited = self.changed.wait_while(self.lock(), idle);
            let mut queue = waited.unwrap_or_else(PoisonError::into_inner);
            let entries = std::mem::take(&mut queue.entries);
            let mut dropped = std::mem::take(&mut queue.dropped);
            let (asked, is_closing) = (queue.asked, queue.is_closing);
            let is_flushing = asked != queue.done || is_closing;
            drop(queue);

            for mut entry in entries {
                // 先拿掉個人內容才截短，才不會留下切到一半的
                let text = self.private().clean(&entry.text);
                entry.text = shorten(&text, MAX_TEXT).replace('\n', "\n    ");
                let file = files.entry(entry.name.clone());
                let file = file.or_insert_with(|| DailyFile::new(dir, &entry.name));
                file.lost += std::mem::take(&mut dropped);
                file.add(entry);
            }
            if is_flushing {
                files.values_mut().for_each(DailyFile::settle);
            }
            self.lock().done = asked;
            self.flushed.notify_all();
            // 沒有人能再寫入
            if is_closing {
                return;
            }
        }
    }
}

/// 一個名稱今天的檔案。
struct DailyFile {
    dir: PathBuf,
    name: Arc<str>,
    date: String,
    /// 還沒開啟，或寫不進去時是 `None`
    file: Option<File>,
    size: u64,
    failed_at: Option<Instant>,
    /// 沒有寫進去的則數，恢復後說明
    lost: u64,
    /// 每個來源的最後一則
    last: BTreeMap<String, Repeat>,
}

struct Repeat {
    text: String,
    count: u64,
    /// 檔案裡已經說明到第幾次
    noted: u64,
    time: SYSTEMTIME,
}

impl DailyFile {
    fn new(dir: &Path, name: &Arc<str>) -> Self {
        Self {
            dir: dir.to_owned(),
            name: name.clone(),
            date: String::new(),
            file: None,
            size: 0,
            failed_at: None,
            lost: 0,
            last: BTreeMap::new(),
        }
    }

    fn add(&mut self, entry: Entry) {
        let Entry {
            source, text, time, ..
        } = entry;
        let date = format!("{:04}-{:02}-{:02}", time.wYear, time.wMonth, time.wDay);
        if date != self.date {
            self.settle();
            self.date = date;
            self.file = None;
            self.last.clear();
        }
        if let Some(last) = self.last.get_mut(&source) {
            if last.text == text {
                last.count += 1;
                last.time = time;
                return;
            }
            self.note_repeats(&source);
        }
        self.write(&time, &source, &text);
        let first = Repeat {
            text,
            count: 1,
            noted: 1,
            time,
        };
        self.last.insert(source, first);
    }

    /// 寫出還沒說明的次數。
    fn settle(&mut self) {
        for source in self.last.keys().cloned().collect::<Vec<_>>() {
            self.note_repeats(&source);
        }
    }

    fn note_repeats(&mut self, source: &str) {
        let Some(last) = self.last.get_mut(source) else {
            return;
        };
        if last.count == last.noted {
            return;
        }
        last.noted = last.count;
        let start = last.text.lines().next().unwrap_or_default();
        let text = format!(
            "相同的紀錄共 {} 次：{}",
            last.count,
            shorten(start, MAX_REPEATED_TEXT)
        );
        let time = last.time;
        self.write(&time, source, &text);
    }

    fn write(&mut self, time: &SYSTEMTIME, source: &str, text: &str) {
        if self.failed_at.is_some_and(|at| at.elapsed() < RETRY) {
            self.lost += 1;
            return;
        }
        let result = self.append(time, source, text);
        self.failed_at = result.is_err().then(Instant::now);
        if result.is_err() {
            self.file = None;
            self.lost += 1;
        }
    }

    fn append(&mut self, time: &SYSTEMTIME, source: &str, text: &str) -> io::Result<()> {
        let mut file = match self.file.take() {
            Some(file) => file,
            None => self.open()?,
        };
        if self.size < MAX_BYTES_PER_DAY {
            let mut lines = String::new();
            let stamp = format!(
                "{} {:02}:{:02}:{:02}.{:03}",
                self.date, time.wHour, time.wMinute, time.wSecond, time.wMilliseconds
            );
            if self.lost > 0 {
                lines += &format!("{stamp} [log] 有 {} 則紀錄沒有寫進去\n", self.lost);
            }
            lines += &format!("{stamp} [{source}] {text}\n");
            self.size += lines.len() as u64;
            if self.size >= MAX_BYTES_PER_DAY {
                lines += "已達 10 MB，今天不再記錄\n";
            }
            file.write_all(lines.as_bytes())?;
        }
        self.lost = 0;
        self.file = Some(file);
        Ok(())
    }

    fn open(&mut self) -> io::Result<File> {
        fs::create_dir_all(&self.dir)?;
        remove_old_logs(&self.dir);
        let path = self.dir.join(format!("{}.{}.log", self.name, self.date));
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        self.size = file.metadata()?.len();
        Ok(file)
    }
}

fn shorten(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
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
