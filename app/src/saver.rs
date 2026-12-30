//! 存檔流程：所有檔案都交給同一個執行緒，只寫最新的內容，寫完回報。
//!
//! 交出後不必等，磁碟很慢也不會停住操作。必須先存好才能做的事，等 [`Saved`] 才做。

use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use tokio::sync::oneshot;
use tokio::time::timeout_at;

use crate::storage::Content;

/// 存不進去時隔多久再試。
const RETRY: Duration = Duration::from_millis(500);
/// 結束程式時不能等太久，所以比較常試。
const CLOSING_RETRY: Duration = Duration::from_millis(100);

/// 每試過一個檔案就回報一次。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saved {
    /// 已經試過、最大的 [`Content::number`]。存不進去也算，才不會一直擋住操作
    pub number: u64,
    /// 還有檔案存不進去
    pub trouble: Option<Trouble>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    pub error: String,
    /// 隔一段時間再試仍然失敗。第一次可能只是剛好被別的程式占用
    pub is_lasting: bool,
}

pub struct Saver {
    shared: Arc<Shared>,
    /// 全部寫完後結束；太久沒有結束時不再等它
    thread: Option<JoinHandle<()>>,
    ended: oneshot::Receiver<()>,
}

#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
    changed: Condvar,
}

/// 同一個檔案只留最新的內容，所以不會越排越長。
#[derive(Default)]
struct Queue {
    /// 還沒寫的，依交出的順序
    waiting: Vec<Content>,
    /// 存不進去的，到 `retry_at` 再試
    failed: Vec<Content>,
    retry_at: Option<Instant>,
    is_closing: bool,
}

impl Saver {
    /// `write` 返回時內容要已經寫到磁碟。
    pub fn start(
        write: impl FnMut(&Content) -> io::Result<()> + Send + 'static,
        report: impl Fn(Saved) + Send + 'static,
    ) -> io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let (end, ended) = oneshot::channel();
        let work = shared.clone();
        let thread = thread::Builder::new()
            .name("saver".to_owned())
            .spawn(move || {
                work.run(write, report);
                let _ = end.send(());
            })?;
        Ok(Self {
            shared,
            thread: Some(thread),
            ended,
        })
    }

    /// 交出最新的內容。不同的檔案依交出的順序寫。
    pub fn save(&self, content: Content) {
        let mut queue = self.shared.lock();
        queue.waiting.retain(|other| other.name != content.name);
        queue.failed.retain(|other| other.name != content.name);
        queue.waiting.push(content);
        drop(queue);
        self.shared.changed.notify_one();
    }

    /// 等交出的內容全部寫完，最多等到 `limit`。
    pub async fn close(mut self, limit: tokio::time::Instant) {
        self.shared.begin_closing();
        if timeout_at(limit, &mut self.ended).await.is_err() {
            // 磁碟沒有回應時，等它結束會關不掉程式
            self.thread = None;
        }
    }
}

/// 沒有用 [`Saver::close`] 結束時，還沒寫的就不寫了，但正在寫的要寫完，才不會和下一次開啟同時寫。
impl Drop for Saver {
    fn drop(&mut self) {
        let mut queue = self.shared.lock();
        queue.waiting.clear();
        queue.failed.clear();
        drop(queue);
        self.shared.begin_closing();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 剩下的馬上再試，全部寫完就結束。
    fn begin_closing(&self) {
        let mut queue = self.lock();
        queue.is_closing = true;
        queue.retry_at = Some(Instant::now());
        drop(queue);
        self.changed.notify_one();
    }

    fn run(&self, mut write: impl FnMut(&Content) -> io::Result<()>, report: impl Fn(Saved)) {
        let mut number = 0;
        let mut errors: BTreeMap<&str, String> = BTreeMap::new();
        let mut failing_since = None;
        while let Some(batch) = self.next() {
            for content in batch {
                let result = write(&content);
                let now = Instant::now();
                number = number.max(content.number);
                match result {
                    Ok(()) => drop(errors.remove(content.name)),
                    Err(error) => {
                        errors.insert(content.name, error.to_string());
                        self.put_back(content, now);
                    }
                }
                let trouble = errors.values().next().map(|error| Trouble {
                    error: error.clone(),
                    is_lasting: now - *failing_since.get_or_insert(now) >= RETRY,
                });
                if trouble.is_none() {
                    failing_since = None;
                }
                report(Saved { number, trouble });
            }
        }
    }

    /// 等到有內容要寫；結束而且全部寫完時是 `None`。
    fn next(&self) -> Option<Vec<Content>> {
        let mut queue = self.lock();
        loop {
            let now = Instant::now();
            if queue.retry_at.is_some_and(|at| at <= now) {
                queue.retry_at = None;
                // 沒寫進去的比較早交出
                let newer = std::mem::take(&mut queue.waiting);
                queue.waiting = std::mem::take(&mut queue.failed);
                queue.waiting.extend(newer);
            }
            if !queue.waiting.is_empty() {
                return Some(std::mem::take(&mut queue.waiting));
            }
            if queue.is_closing && queue.failed.is_empty() {
                return None;
            }
            queue = match queue.retry_at {
                Some(at) => {
                    let waited = self.changed.wait_timeout(queue, at - now);
                    waited.unwrap_or_else(PoisonError::into_inner).0
                }
                None => {
                    let waited = self.changed.wait(queue);
                    waited.unwrap_or_else(PoisonError::into_inner)
                }
            };
        }
    }

    fn put_back(&self, content: Content, now: Instant) {
        let mut queue = self.lock();
        if queue.waiting.iter().all(|newer| newer.name != content.name) {
            queue.failed.push(content);
        }
        let delay = if queue.is_closing {
            CLOSING_RETRY
        } else {
            RETRY
        };
        queue.retry_at = Some(now + delay);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    const WATCHDOG: Duration = Duration::from_secs(20);

    fn content(name: &'static str, text: &str, number: u64) -> Content {
        Content {
            name,
            json: Arc::new(text.as_bytes().to_vec()),
            number,
        }
    }

    /// 每次寫入都停在這裡，由測試決定結果。
    struct Disk {
        started: mpsc::Receiver<String>,
        results: mpsc::Sender<io::Result<()>>,
        reports: mpsc::Receiver<Saved>,
        /// 丟棄時會等它寫完，所以排在 `results` 後面
        saver: Saver,
    }

    fn disk() -> Disk {
        let (start, started) = mpsc::channel();
        let (results, result) = mpsc::channel();
        let (report, reports) = mpsc::channel();
        let write = move |content: &Content| {
            let text = String::from_utf8(content.json.to_vec()).unwrap();
            let _ = start.send(format!("{} {text}", content.name));
            result.recv().unwrap_or(Ok(()))
        };
        let saver = Saver::start(write, move |saved| drop(report.send(saved)));
        Disk {
            started,
            results,
            reports,
            saver: saver.unwrap(),
        }
    }

    impl Disk {
        /// 開始寫的內容。
        fn started(&self) -> String {
            self.started.recv_timeout(WATCHDOG).unwrap()
        }

        fn finish(&self, result: io::Result<()>) -> Saved {
            self.results.send(result).unwrap();
            self.reports.recv_timeout(WATCHDOG).unwrap()
        }

        fn write(&self, result: io::Result<()>) -> (String, Saved) {
            (self.started(), self.finish(result))
        }
    }

    fn full() -> io::Result<()> {
        Err(io::ErrorKind::StorageFull.into())
    }

    fn saved(number: u64) -> Saved {
        Saved {
            number,
            trouble: None,
        }
    }

    #[test]
    fn 寫入時又交出很多次_只再寫每個檔案最新的內容() {
        let disk = disk();
        disk.saver.save(content("layout", "0", 0));
        assert_eq!(disk.started(), "layout 0");
        for step in 1..=100 {
            let text = step.to_string();
            disk.saver.save(content("session", &text, step));
            disk.saver.save(content("layout", &text, 0));
        }
        // 版面要早於依靠它的紀錄
        disk.saver.save(content("session", "最後", 101));
        assert_eq!(disk.finish(Ok(())), saved(0));
        assert_eq!(disk.write(Ok(())), ("layout 100".to_owned(), saved(0)));
        assert_eq!(disk.write(Ok(())), ("session 最後".to_owned(), saved(101)));
        disk.saver.save(content("settings", "a", 0));
        assert_eq!(disk.started(), "settings a");
        disk.finish(Ok(()));
    }

    #[test]
    fn 存不進去_不擋住等它的操作_隔一段時間補存最新的內容() {
        let disk = disk();
        disk.saver.save(content("session", "a", 1));
        let (_, first) = disk.write(full());
        assert_eq!(first.number, 1);
        assert!(!first.trouble.unwrap().is_lasting);
        // 馬上又失敗，不代表持續存不進去
        disk.saver.save(content("session", "b", 2));
        let (text, second) = disk.write(full());
        assert_eq!((text.as_str(), second.number), ("session b", 2));
        assert!(!second.trouble.unwrap().is_lasting);
        // 其他檔案寫得進去時，仍然要說明還有檔案沒存好
        disk.saver.save(content("layout", "c", 0));
        assert!(disk.write(Ok(())).1.trouble.is_some());

        let (text, third) = disk.write(full());
        assert_eq!(text, "session b");
        assert!(third.trouble.unwrap().is_lasting);
        assert_eq!(disk.write(Ok(())), ("session b".to_owned(), saved(2)));
    }

    #[tokio::test]
    async fn 結束時還有內容存不進去_再試到最新的內容寫好為止() {
        let disk = disk();
        disk.saver.save(content("layout", "a", 0));
        disk.write(full());
        disk.saver.save(content("layout", "b", 0));
        for result in [full(), full(), Ok(())] {
            disk.results.send(result).unwrap();
        }
        let limit = tokio::time::Instant::now() + WATCHDOG;
        disk.saver.close(limit).await;
        let written: Vec<_> = disk.started.try_iter().collect();
        assert_eq!(written, ["layout b"; 3]);
    }
}
