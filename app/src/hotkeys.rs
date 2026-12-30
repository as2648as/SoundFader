//! 在其他程式中也有效的快捷鍵。
//!
//! 用 `RegisterHotKey` 登記，只收得到登記的那幾組，看不到使用者打的其他字。沒有要登記的時候不執行任何東西。
//!
//! 它只通知按下。按住期間才定時查那一組還有沒有按著，放開任何一個鍵就算放開。

use std::mem;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use sf_api::{Hotkey, HotkeyEvent, HotkeyProblem};
use sf_core::Keys;
use windows::Win32::Foundation::{ERROR_HOTKEY_ALREADY_REGISTERED, LPARAM, WPARAM};
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId, INFINITE};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, MAPVK_VSC_TO_VK_EX, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
    MapVirtualKeyW, RegisterHotKey, UnregisterHotKey, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU,
    VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, MSG, MWMO_INPUTAVAILABLE,
    MsgWaitForMultipleObjectsEx, PM_NOREMOVE, PM_REMOVE, PeekMessageW, PostThreadMessageW,
    QS_ALLINPUT, WM_APP, WM_HOTKEY,
};

/// 按住期間多久查一次。
const CHECK: Duration = Duration::from_millis(15);
/// Windows 保留給程式使用的編號上限。
const MAX_SLOT: i32 = 0xBFFF;

/// 登記快捷鍵與查詢按鍵；測試換成假的。建立後只在同一個執行緒使用。
pub trait Keyboard {
    fn register(&mut self, slot: i32, keys: Keys) -> Result<(), HotkeyProblem>;
    fn unregister(&mut self, slot: i32);
    /// 這一組的每個鍵都還按著。
    fn is_down(&self, keys: Keys) -> bool;
    /// 正在使用 SoundFader 的視窗。
    fn is_in_front(&self) -> bool;
    /// 等到按下登記的快捷鍵、被 [`Keyboard::waker`] 叫醒，或時間到。
    fn wait(&mut self, limit: Option<Duration>) -> Option<i32>;
    /// 從其他執行緒叫醒 [`Keyboard::wait`]；還沒開始等的時候叫，之後也要馬上醒來。
    fn waker(&self) -> Waker;
}

pub type Waker = Box<dyn Fn() + Send + Sync>;
pub type OpenKeyboard = Arc<dyn Fn() -> Box<dyn Keyboard> + Send + Sync>;

/// 目前登記的快捷鍵。丟棄時全部取消。
pub struct Hotkeys {
    /// 沒有時都不登記，並回報不能使用
    keyboard: Option<OpenKeyboard>,
    report: Arc<dyn Fn(HotkeyEvent) + Send + Sync>,
    running: Option<Running>,
}

/// 只有登記著快捷鍵時才有的執行緒。
struct Running {
    wanted: Sender<Vec<Hotkey>>,
    waker: Arc<OnceLock<Waker>>,
    thread: JoinHandle<()>,
}

impl Hotkeys {
    pub fn new(
        keyboard: Option<OpenKeyboard>,
        report: impl Fn(HotkeyEvent) + Send + Sync + 'static,
    ) -> Self {
        Self {
            keyboard,
            report: Arc::new(report),
            running: None,
        }
    }

    /// 換成這些快捷鍵。新增的登記結果與之後的按下、放開由 `report` 收到。
    pub fn set(&mut self, wanted: Vec<Hotkey>) {
        if wanted.is_empty() {
            return self.stop();
        }
        let Some(keyboard) = &self.keyboard else {
            let refused = wanted.into_iter();
            let refused = refused.map(|hotkey| (hotkey, Some(HotkeyProblem::Unavailable)));
            return (self.report)(HotkeyEvent::Registered(refused.collect()));
        };
        let running = self.running.get_or_insert_with(|| {
            let (keyboard, report) = (keyboard.clone(), self.report.clone());
            let (sender, received) = channel();
            let waker = Arc::new(OnceLock::new());
            let own = waker.clone();
            let thread = thread::spawn(move || {
                let keyboard = keyboard();
                // 先能被叫醒才讀取，之後送來的才不會漏掉
                let _ = own.set(keyboard.waker());
                Registry::new(keyboard, &*report).run(&received);
            });
            Running {
                wanted: sender,
                waker,
                thread,
            }
        });
        let _ = running.wanted.send(wanted);
        running.wake();
    }

    /// 取消後才返回，馬上重新登記同一組才不會失敗。
    fn stop(&mut self) {
        if let Some(running) = self.running.take() {
            let Running {
                wanted,
                waker,
                thread,
            } = running;
            drop(wanted);
            if let Some(wake) = waker.get() {
                wake();
            }
            let _ = thread.join();
        }
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Running {
    fn wake(&self) {
        if let Some(wake) = self.waker.get() {
            wake();
        }
    }
}

struct Registry<'a> {
    keyboard: Box<dyn Keyboard>,
    report: &'a dyn Fn(HotkeyEvent),
    /// 登記成功的編號與快捷鍵
    active: Vec<(i32, Hotkey)>,
    /// 按著還沒放開的編號
    held: Vec<i32>,
    last_slot: i32,
}

impl<'a> Registry<'a> {
    fn new(keyboard: Box<dyn Keyboard>, report: &'a dyn Fn(HotkeyEvent)) -> Self {
        Self {
            keyboard,
            report,
            active: Vec::new(),
            held: Vec::new(),
            last_slot: 0,
        }
    }

    fn run(mut self, wanted: &Receiver<Vec<Hotkey>>) {
        loop {
            match wanted.try_recv() {
                Ok(wanted) => {
                    self.change(wanted);
                    continue;
                }
                Err(TryRecvError::Disconnected) => return self.change(Vec::new()),
                Err(TryRecvError::Empty) => {}
            }
            let limit = (!self.held.is_empty()).then_some(CHECK);
            if let Some(slot) = self.keyboard.wait(limit) {
                self.press(slot);
            }
            let keyboard = &self.keyboard;
            let active = &self.active;
            let is_down = |slot: i32| {
                let mut active = active.iter();
                active.any(|(own, hotkey)| *own == slot && keyboard.is_down(hotkey.keys))
            };
            let released: Vec<i32> = self.held.extract_if(.., |slot| !is_down(*slot)).collect();
            for slot in released {
                self.report_release(slot);
            }
        }
    }

    fn press(&mut self, slot: i32) {
        // 沒有放開就不會再收到按下，所以前一次已經放開，只是還沒查到
        if self.held.extract_if(.., |held| *held == slot).count() > 0 {
            self.report_release(slot);
        }
        // 取消之前按下的不算
        let Some((_, hotkey)) = self.active.iter().find(|(own, _)| *own == slot) else {
            return;
        };
        (self.report)(HotkeyEvent::Pressed {
            id: hotkey.id.clone(),
            in_front: self.keyboard.is_in_front(),
        });
        self.held.push(slot);
    }

    fn report_release(&self, slot: i32) {
        if let Some((_, hotkey)) = self.active.iter().find(|(own, _)| *own == slot) {
            let id = hotkey.id.clone();
            (self.report)(HotkeyEvent::Released { id });
        }
    }

    fn change(&mut self, mut wanted: Vec<Hotkey>) {
        let (kept, removed): (Vec<_>, Vec<_>) = mem::take(&mut self.active)
            .into_iter()
            .partition(|(_, hotkey)| wanted.contains(hotkey));
        for (slot, hotkey) in removed {
            self.keyboard.unregister(slot);
            // 之後收不到放開
            if self.held.extract_if(.., |held| *held == slot).count() > 0 {
                (self.report)(HotkeyEvent::Released { id: hotkey.id });
            }
        }
        wanted.retain(|hotkey| kept.iter().all(|(_, own)| own != hotkey));
        self.active = kept;
        if wanted.is_empty() {
            return;
        }
        let mut results = Vec::with_capacity(wanted.len());
        for hotkey in wanted {
            let slot = self.free_slot();
            let problem = self.keyboard.register(slot, hotkey.keys).err();
            if problem.is_none() {
                self.active.push((slot, hotkey.clone()));
            }
            results.push((hotkey, problem));
        }
        (self.report)(HotkeyEvent::Registered(results));
    }

    /// 用過的編號最後才重用，已經排在佇列裡的按下才不會算到別的快捷鍵。
    fn free_slot(&mut self) -> i32 {
        loop {
            self.last_slot = self.last_slot % MAX_SLOT + 1;
            if self.active.iter().all(|(slot, _)| *slot != self.last_slot) {
                return self.last_slot;
            }
        }
    }
}

/// 真正的鍵盤。
pub fn system() -> OpenKeyboard {
    Arc::new(|| Box::new(System::new()))
}

struct System {
    thread: u32,
}

impl System {
    fn new() -> Self {
        // SAFETY: 只讀取這個執行緒的訊息；第一次呼叫時建立佇列，之後才收得到其他執行緒送來的。
        let thread = unsafe {
            let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE);
            GetCurrentThreadId()
        };
        Self { thread }
    }
}

impl Keyboard for System {
    fn register(&mut self, slot: i32, keys: Keys) -> Result<(), HotkeyProblem> {
        let key = virtual_key(keys.key).ok_or(HotkeyProblem::Unavailable)?;
        let mut modifiers = MOD_NOREPEAT;
        for (is_wanted, modifier) in [
            (keys.ctrl, MOD_CONTROL),
            (keys.alt, MOD_ALT),
            (keys.shift, MOD_SHIFT),
            (keys.win, MOD_WIN),
        ] {
            if is_wanted {
                modifiers |= modifier;
            }
        }
        // SAFETY: 不帶視窗，按下時通知這個執行緒；結束前由 `unregister` 取消。
        let registered = unsafe { RegisterHotKey(None, slot, modifiers, key.0.into()) };
        registered.map_err(|error| {
            if error.code() == ERROR_HOTKEY_ALREADY_REGISTERED.to_hresult() {
                HotkeyProblem::Taken
            } else {
                eprintln!("無法登記快捷鍵 {keys}：{error}");
                HotkeyProblem::Unavailable
            }
        })
    }

    fn unregister(&mut self, slot: i32) {
        // SAFETY: 只取消這個執行緒登記的。
        let _ = unsafe { UnregisterHotKey(None, slot) };
    }

    fn is_down(&self, keys: Keys) -> bool {
        // SAFETY: 只查詢目前的狀態。最高位是 1 代表按著。
        let is_down = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(key.0.into()) } < 0;
        virtual_key(keys.key).is_some_and(is_down)
            && (!keys.ctrl || is_down(VK_CONTROL))
            && (!keys.alt || is_down(VK_MENU))
            && (!keys.shift || is_down(VK_SHIFT))
            && (!keys.win || is_down(VK_LWIN) || is_down(VK_RWIN))
    }

    fn is_in_front(&self) -> bool {
        let mut process = 0;
        // SAFETY: 只查詢；process 在呼叫期間有效。沒有最上層視窗時不會寫入。
        unsafe {
            GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut process));
            process == GetCurrentProcessId()
        }
    }

    fn wait(&mut self, limit: Option<Duration>) -> Option<i32> {
        let limit = limit.map_or(INFINITE, |limit| limit.as_millis() as u32);
        let mut message = MSG::default();
        // SAFETY: 只等待並取出這個執行緒的訊息；message 在呼叫期間有效。
        unsafe {
            MsgWaitForMultipleObjectsEx(None, limit, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if message.message == WM_HOTKEY {
                    return Some(message.wParam.0 as i32);
                }
            }
        }
        None
    }

    fn waker(&self) -> Waker {
        let thread = self.thread;
        Box::new(move || {
            // SAFETY: 不帶指標；執行緒已經結束時只會失敗。
            let _ = unsafe { PostThreadMessageW(thread, WM_APP, WPARAM(0), LPARAM(0)) };
        })
    }
}

/// 這個位置的按鍵在目前的鍵盤配置是哪一個；[`sf_core::KEYS`] 以外的是 `None`。
fn virtual_key(key: &str) -> Option<VIRTUAL_KEY> {
    // 字母、數字與標點依位置查，其他的和配置無關
    let scan = SCAN_CODES.iter().find(|(name, _)| *name == key);
    if let Some((_, scan)) = scan {
        // SAFETY: 只查詢對照表。
        let key = unsafe { MapVirtualKeyW(*scan, MAPVK_VSC_TO_VK_EX) };
        return u16::try_from(key)
            .ok()
            .filter(|key| *key != 0)
            .map(VIRTUAL_KEY);
    }
    let number = |prefix: &str| key.strip_prefix(prefix)?.parse::<u16>().ok();
    if let Some(number) = number("F") {
        return Some(VIRTUAL_KEY(0x6F + number));
    }
    if let Some(number) = number("Numpad") {
        return Some(VIRTUAL_KEY(0x60 + number));
    }
    let found = OTHER_KEYS.iter().find(|(name, _)| *name == key);
    found.map(|(_, key)| VIRTUAL_KEY(*key))
}

/// 按鍵的位置 (scan code set 1)。
#[rustfmt::skip]
const SCAN_CODES: [(&str, u32); 50] = [
    ("Digit1", 0x02), ("Digit2", 0x03), ("Digit3", 0x04), ("Digit4", 0x05), ("Digit5", 0x06),
    ("Digit6", 0x07), ("Digit7", 0x08), ("Digit8", 0x09), ("Digit9", 0x0A), ("Digit0", 0x0B),
    ("Minus", 0x0C), ("Equal", 0x0D),
    ("KeyQ", 0x10), ("KeyW", 0x11), ("KeyE", 0x12), ("KeyR", 0x13), ("KeyT", 0x14),
    ("KeyY", 0x15), ("KeyU", 0x16), ("KeyI", 0x17), ("KeyO", 0x18), ("KeyP", 0x19),
    ("BracketLeft", 0x1A), ("BracketRight", 0x1B),
    ("KeyA", 0x1E), ("KeyS", 0x1F), ("KeyD", 0x20), ("KeyF", 0x21), ("KeyG", 0x22),
    ("KeyH", 0x23), ("KeyJ", 0x24), ("KeyK", 0x25), ("KeyL", 0x26),
    ("Semicolon", 0x27), ("Quote", 0x28), ("Backquote", 0x29), ("Backslash", 0x2B),
    ("KeyZ", 0x2C), ("KeyX", 0x2D), ("KeyC", 0x2E), ("KeyV", 0x2F), ("KeyB", 0x30),
    ("KeyN", 0x31), ("KeyM", 0x32),
    ("Comma", 0x33), ("Period", 0x34), ("Slash", 0x35), ("IntlBackslash", 0x56),
    // 只有日文鍵盤有
    ("IntlRo", 0x73), ("IntlYen", 0x7D),
];

/// 和鍵盤配置無關的按鍵。
#[rustfmt::skip]
const OTHER_KEYS: [(&str, u16); 29] = [
    ("NumpadMultiply", 0x6A), ("NumpadAdd", 0x6B), ("NumpadSubtract", 0x6D),
    ("NumpadDecimal", 0x6E), ("NumpadDivide", 0x6F), ("NumpadEnter", 0x0D),
    ("Backspace", 0x08), ("Tab", 0x09), ("Enter", 0x0D), ("Pause", 0x13), ("Escape", 0x1B),
    ("Space", 0x20), ("PageUp", 0x21), ("PageDown", 0x22), ("End", 0x23), ("Home", 0x24),
    ("ArrowLeft", 0x25), ("ArrowUp", 0x26), ("ArrowRight", 0x27), ("ArrowDown", 0x28),
    ("Insert", 0x2D), ("Delete", 0x2E),
    ("AudioVolumeMute", 0xAD), ("AudioVolumeDown", 0xAE), ("AudioVolumeUp", 0xAF),
    ("MediaTrackNext", 0xB0), ("MediaTrackPrevious", 0xB1), ("MediaStop", 0xB2),
    ("MediaPlayPause", 0xB3),
];

#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]

    use super::*;

    #[test]
    fn 可以使用的按鍵_都找得到Windows的按鍵() {
        // 這兩個位置只有日文鍵盤有，其他配置查不到
        let japanese = ["IntlRo", "IntlYen"];
        for key in sf_core::KEYS {
            if !japanese.contains(&key) {
                assert!(virtual_key(key).is_some(), "{key}");
            }
        }
        for (key, expected) in [
            ("F1", 0x70),
            ("F13", 0x7C),
            ("F24", 0x87),
            ("Numpad9", 0x69),
        ] {
            assert_eq!(virtual_key(key), Some(VIRTUAL_KEY(expected)), "{key}");
        }
    }

    #[test]
    fn 還沒開始等就叫醒_馬上醒來() {
        // 不登記任何快捷鍵
        let mut keyboard = System::new();
        let wake = keyboard.waker();
        thread::spawn(wake).join().unwrap();
        assert_eq!(keyboard.wait(Some(Duration::from_secs(60))), None);
    }
}
