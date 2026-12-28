//! 開啟得太久時先顯示的底色視窗，位置和主視窗相同。
//!
//! 建立 WebView2 時主執行緒會停住，而透明的主視窗在畫面畫好之前看不到東西，
//! 所以用另一個執行緒的視窗。主視窗顯示後就關閉。

use std::cell::Cell;
use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use soundfader_app::storage::WindowPlace;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, IDC_ARROW,
    LoadCursorW, LoadIconW, MSG, PostMessageW, PostQuitMessage, RegisterClassW, SW_SHOW,
    SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, ShowWindow, WM_APP, WM_CLOSE, WM_DESTROY,
    WNDCLASSW, WS_EX_APPWINDOW, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
};
use windows::core::{PCWSTR, Result, w};

use crate::window_frame;

/// 這麼久還看不到主視窗，就先顯示底色。
const DELAY: Duration = Duration::from_secs(3);
/// 和介面的 `--bg` (#0d1017) 相同，順序是藍綠紅。
const COLOR: COLORREF = COLORREF(0x0017_100d);
/// 沒有記住位置時的大小，要和 `tauri.conf.json` 的 `width`、`height` 一致。
const SIZE: (i32, i32) = (1180, 800);
/// Tauri 放在執行檔裡的圖示編號。
const ICON: u16 = 32512;
const FINISH: u32 = WM_APP;

#[derive(Clone, Default)]
pub struct Cover(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    place: Option<WindowPlace>,
    phase: Phase,
}

#[derive(Default)]
enum Phase {
    #[default]
    Idle,
    Waiting,
    /// 視窗的 handle；指標不能跨執行緒，所以存成數字
    Shown(usize),
    Finished,
}

impl Cover {
    /// 開始計時。使用者自己關閉底色視窗時執行 `closed`。只有第一次呼叫有效。
    pub fn begin(&self, closed: impl FnOnce() + Send + 'static) {
        let mut state = self.lock();
        if !matches!(state.phase, Phase::Idle) {
            return;
        }
        state.phase = Phase::Waiting;
        drop(state);
        let cover = self.clone();
        thread::spawn(move || {
            thread::sleep(DELAY);
            match cover.show() {
                Ok(true) => closed(),
                Ok(false) => {}
                Err(error) => eprintln!("無法顯示底色視窗：{error}"),
            }
        });
    }

    /// 主視窗要顯示的位置。
    pub fn set_place(&self, place: Option<WindowPlace>) {
        self.lock().place = place;
    }

    /// 主視窗已經顯示，或不再開啟了。
    pub fn finish(&self) {
        let phase = mem::replace(&mut self.lock().phase, Phase::Finished);
        if let Phase::Shown(hwnd) = phase {
            // SAFETY: 只傳送訊息；視窗已經關閉時會失敗，不影響其他事。
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), FINISH, WPARAM(0), LPARAM(0)) };
        }
    }

    /// 顯示到視窗關閉為止。由使用者關閉時回傳 `true`。
    fn show(&self) -> Result<bool> {
        let hwnd = {
            let mut state = self.lock();
            if matches!(state.phase, Phase::Finished) {
                return Ok(false);
            }
            let hwnd = create(state.place)?;
            state.phase = Phase::Shown(hwnd.0 as usize);
            hwnd
        };
        let mut message = MSG::default();
        // SAFETY: 視窗與訊息迴圈都在這個執行緒。
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                DispatchMessageW(&message);
            }
        }
        self.lock().phase = Phase::Finished;
        Ok(IS_CLOSED.get())
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

thread_local! {
    /// 使用者關閉了這個執行緒的底色視窗
    static IS_CLOSED: Cell<bool> = const { Cell::new(false) };
}

/// 建立後還沒有顯示。
fn create(place: Option<WindowPlace>) -> Result<HWND> {
    // SAFETY: 名稱都是常數；類別、視窗與筆刷用到程式結束，或由系統一起收回。
    unsafe {
        let module = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(handle_message),
            hInstance: module,
            hIcon: LoadIconW(Some(module), PCWSTR(ICON as usize as _)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: CreateSolidBrush(COLOR),
            lpszClassName: w!("SoundFader Cover"),
            ..WNDCLASSW::default()
        };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class.lpszClassName,
            w!("SoundFader"),
            WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(module),
            None,
        )?;
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner).cast(),
            size_of_val(&corner) as u32,
        );
        if let Some(place) = place {
            window_frame::restore(hwnd, place)?;
        }
        if place.is_none_or(|place| place.maximized) {
            let RECT {
                left,
                top,
                right,
                bottom,
            } = work_area(hwnd);
            let (mut width, mut height) = (right - left, bottom - top);
            let (mut x, mut y) = (left, top);
            if place.is_none() {
                let dpi = GetDpiForWindow(hwnd) as i32;
                let size = (SIZE.0 * dpi / 96, SIZE.1 * dpi / 96);
                x += (width - size.0) / 2;
                y += (height - size.1) / 2;
                (width, height) = size;
            }
            SetWindowPos(
                hwnd,
                None,
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )?;
        }
        Ok(hwnd)
    }
}

/// 視窗所在的螢幕扣掉工作列的範圍。
fn work_area(hwnd: HWND) -> RECT {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: info 在呼叫期間有效，長度已填好。
    let _ =
        unsafe { GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) };
    info.rcWork
}

unsafe extern "system" fn handle_message(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: 由系統以有效的 hwnd 呼叫。
    unsafe {
        match message {
            WM_CLOSE | FINISH => {
                IS_CLOSED.set(message == WM_CLOSE);
                let _ = DestroyWindow(hwnd);
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
    LRESULT(0)
}
