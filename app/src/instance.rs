//! 同一份設定只能開一個 SoundFader；重複開啟時叫出原本的視窗。
//!
//! 兩個程式同時控制會互相覆蓋音量與存檔。用不同 `--data` 開啟的互不影響。

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0,
};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent,
    WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use windows::core::{HSTRING, Result};

/// 上一個程式正在結束時，等它存完檔再開啟。
const CLOSING_LIMIT_MS: u32 = 10_000;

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

impl Instance {
    /// 已經有一個在執行時叫出它的視窗，並回傳 `None`。要在主執行緒呼叫。
    pub fn claim(data: &Path) -> Result<Option<Self>> {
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
            let mutex = CreateMutexW(None, true, &HSTRING::from(name))?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                if let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, &event_name) {
                    // 使用者剛點過這個程式，把帶到最上層的權利交給原本的視窗
                    let _ = AllowSetForegroundWindow(ASFW_ANY);
                    let _ = SetEvent(event);
                    let _ = CloseHandle(event);
                    return Ok(None);
                }
                let ended = WaitForSingleObject(mutex, CLOSING_LIMIT_MS);
                if ended != WAIT_OBJECT_0 && ended != WAIT_ABANDONED {
                    return Ok(None);
                }
            }
            Ok(Some(Self {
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

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn 重複開啟同一份設定_通知原本的程式並不再啟動() {
        let data = Path::new("C:/sf-instance-test/a");
        let first = Instance::claim(data).unwrap().unwrap();
        let (sender, shown) = mpsc::channel();
        first.on_open(move || sender.send(()).unwrap());

        // 大小寫與斜線不同仍是同一個資料夾
        let again = Path::new("c:\\SF-instance-test\\a");
        assert!(Instance::claim(again).unwrap().is_none());
        shown
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap();
        let other = Instance::claim(Path::new("C:/sf-instance-test/b")).unwrap();
        assert!(other.is_some());
    }
}
