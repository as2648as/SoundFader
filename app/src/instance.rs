//! 同一份設定只能開一個 SoundFader；重複開啟時叫出原本的視窗。
//!
//! 兩個程式同時控制會互相覆蓋音量與存檔。用不同 `--data` 開啟的互不影響。

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0,
    WAIT_TIMEOUT,
};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent,
    WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use windows::core::{HSTRING, Result};

/// 等待上一個程式時，多久確認一次它是不是其實正在開啟。
const CHECK_MS: u32 = 100;

pub struct Instance {
    /// 有人重複開啟時會收到通知
    opened: Handle,
    is_closing: Arc<AtomicBool>,
}

#[derive(Clone, Copy)]
struct Handle(HANDLE);

// SAFETY: 事件的 handle 可以在任何執行緒使用，而且到程式結束前都有效。
unsafe impl Send for Handle {}
// SAFETY: 同上。
unsafe impl Sync for Handle {}

pub enum Claim {
    Owned(Instance),
    /// 另一個程式會顯示視窗，這個程式要直接結束
    AlreadyOpen,
    /// 上一個程式一直沒有結束
    StillClosing,
}

impl Instance {
    /// 已經有一個在執行時叫出它的視窗。上一個正在結束時，等它存完檔，最多等 `limit`。
    /// 要在主執行緒呼叫。
    pub fn claim(data: &Path, limit: Duration) -> Result<Claim> {
        let mut hasher = DefaultHasher::new();
        let path = std::path::absolute(data).unwrap_or_else(|_| data.to_owned());
        path.to_string_lossy()
            .to_lowercase()
            .replace('/', "\\")
            .hash(&mut hasher);
        let name = format!("Local\\SoundFader-{:016x}", hasher.finish());
        let event_name = HSTRING::from(format!("{name}-open"));
        // SAFETY: 名稱在呼叫期間有效；handle 不關閉，由系統在程式結束時收回。
        unsafe {
            let mutex = CreateMutexW(None, true, &HSTRING::from(name.as_str()))?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                if show_existing(&event_name) {
                    return Ok(Claim::AlreadyOpen);
                }
                // 只留一個等待，連按兩次時才不會各自顯示底色視窗
                let waiting = CreateMutexW(None, false, &HSTRING::from(format!("{name}-next")))?;
                let is_first = GetLastError() != ERROR_ALREADY_EXISTS;
                let ended = is_first.then(|| wait(mutex, &event_name, limit));
                let _ = CloseHandle(waiting);
                match ended {
                    Some(Waited::Ended) => {}
                    Some(Waited::TimedOut) => return Ok(Claim::StillClosing),
                    Some(Waited::Shown) | None => return Ok(Claim::AlreadyOpen),
                }
            }
            Ok(Claim::Owned(Self {
                opened: Handle(CreateEventW(None, false, false, &event_name)?),
                is_closing: Arc::new(AtomicBool::new(false)),
            }))
        }
    }

    /// 重複開啟時執行 `show`。
    pub fn on_open(&self, show: impl Fn() + Send + 'static) {
        let (opened, is_closing) = (self.opened, self.is_closing.clone());
        thread::spawn(move || {
            let event = opened;
            loop {
                // SAFETY: 這個 handle 只在下面關閉，關閉後就不再使用。
                unsafe { WaitForSingleObject(event.0, INFINITE) };
                if is_closing.load(Ordering::Acquire) {
                    // SAFETY: 同上。之後開啟的程式找不到這個事件，會改為等我們結束。
                    let _ = unsafe { CloseHandle(event.0) };
                    return;
                }
                show();
            }
        });
    }

    /// 已經開始結束程式。
    pub fn is_closing(&self) -> bool {
        self.is_closing.load(Ordering::Acquire)
    }

    /// 開始結束程式；之後再開啟的程式會等我們存完檔。已經在結束時回傳 `false`。
    pub fn close(&self) -> bool {
        let is_first = !self.is_closing.swap(true, Ordering::AcqRel);
        if is_first {
            // SAFETY: 等待的執行緒收到通知後才會關閉 handle。
            let _ = unsafe { SetEvent(self.opened.0) };
        }
        is_first
    }
}

/// 叫出正在執行的視窗。它正在結束時回傳 `false`。
fn show_existing(event_name: &HSTRING) -> bool {
    // SAFETY: 名稱在呼叫期間有效；handle 只在這裡使用並關閉。
    unsafe {
        let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, event_name) else {
            return false;
        };
        // 使用者剛點過這個程式，把帶到最上層的權利交給原本的視窗
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let _ = SetEvent(event);
        let _ = CloseHandle(event);
    }
    true
}

enum Waited {
    Ended,
    /// 其實是剛開啟，已經叫出它的視窗
    Shown,
    TimedOut,
}

fn wait(mutex: HANDLE, event_name: &HSTRING, limit: Duration) -> Waited {
    let start = Instant::now();
    loop {
        // SAFETY: 呼叫的人保證 mutex 有效。
        let result = unsafe { WaitForSingleObject(mutex, CHECK_MS) };
        if result == WAIT_OBJECT_0 || result == WAIT_ABANDONED {
            return Waited::Ended;
        }
        if show_existing(event_name) {
            return Waited::Shown;
        }
        if result != WAIT_TIMEOUT || start.elapsed() >= limit {
            return Waited::TimedOut;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    const LIMIT: Duration = Duration::from_secs(10);

    /// 開啟後正在結束；放開回傳的 sender 才會真的結束。
    fn closing(data: &'static str) -> mpsc::Sender<()> {
        let (end, ended) = mpsc::channel::<()>();
        let (sender, closed) = mpsc::channel();
        thread::spawn(move || {
            let Ok(Claim::Owned(instance)) = Instance::claim(Path::new(data), LIMIT) else {
                panic!("應該要能開啟")
            };
            // SAFETY: 事件在這之後就不再使用。
            unsafe { CloseHandle(instance.opened.0).unwrap() };
            sender.send(()).unwrap();
            let _ = ended.recv();
        });
        closed.recv().unwrap();
        end
    }

    #[test]
    fn 上一個程式正在結束時連按兩次_只有一個等它結束後開啟() {
        const DATA: &str = "C:/sf-instance-test/closing";
        let end = closing(DATA);
        let (sender, results) = mpsc::channel();
        for _ in 0..2 {
            let sender = sender.clone();
            thread::spawn(move || {
                let claim = Instance::claim(Path::new(DATA), LIMIT).unwrap();
                let is_owned = matches!(claim, Claim::Owned(_));
                sender.send(is_owned).unwrap();
                // 執行緒結束會放開名稱，要等另一個也確認完
                thread::sleep(Duration::from_secs(1));
            });
        }
        // 上一個還沒結束，先回來的一定是不開啟的那一個
        assert!(!results.recv_timeout(LIMIT).unwrap());
        drop(end);
        assert!(results.recv_timeout(LIMIT).unwrap());
    }

    #[test]
    fn 上一個程式一直沒有結束_回報還在結束() {
        const DATA: &str = "C:/sf-instance-test/stuck";
        let _end = closing(DATA);
        let claim = Instance::claim(Path::new(DATA), Duration::from_millis(200)).unwrap();
        assert!(matches!(claim, Claim::StillClosing));
    }

    #[test]
    fn 重複開啟同一份設定_通知原本的程式並不再啟動() {
        let data = Path::new("C:/sf-instance-test/a");
        let Claim::Owned(first) = Instance::claim(data, LIMIT).unwrap() else {
            panic!("應該要能開啟")
        };
        let (sender, shown) = mpsc::channel();
        first.on_open(move || sender.send(()).unwrap());

        // 大小寫與斜線不同仍是同一個資料夾
        let again = Path::new("c:\\SF-instance-test\\a");
        assert!(matches!(
            Instance::claim(again, LIMIT).unwrap(),
            Claim::AlreadyOpen
        ));
        shown
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap();
        let other = Instance::claim(Path::new("C:/sf-instance-test/b"), LIMIT).unwrap();
        assert!(matches!(other, Claim::Owned(_)));
    }
}
