//! 視窗外框：Tauri 沒有提供的圓角、最小尺寸與記住位置。

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use soundfader_app::storage::WindowPlace;
use tauri::WebviewWindow;
use tauri::window::{Effect, EffectsBuilder};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromWindow,
};
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GetForegroundWindow, GetWindowPlacement, IsIconic, PBT_APMSUSPEND,
    PostMessageW, SHOW_WINDOW_CMD, SW_HIDE, SW_SHOWMAXIMIZED, SWP_NOACTIVATE, SWP_NOSIZE,
    SWP_NOZORDER, SetWindowPlacement, SetWindowPos, ShowWindow, WINDOWPLACEMENT, WINDOWPOS,
    WM_ACTIVATE, WM_DISPLAYCHANGE, WM_NCACTIVATE, WM_NCDESTROY, WM_POWERBROADCAST,
    WM_WINDOWPOSCHANGING, WM_WTSSESSION_CHANGE,
};
use windows::core::Result;

use crate::flyout;

/// 96 DPI 下的最小寬高，要和 `tauri.conf.json` 的 `minWidth`、`minHeight` 一致。
const MIN_WIDTH: i32 = 400;
const MIN_HEIGHT: i32 = 428;

const SUBCLASS_ID: usize = 1;

static IS_ACRYLIC: AtomicBool = AtomicBool::new(false);
static DISPLAY_CHANGED: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static AWAY: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// 必須在建立視窗的執行緒呼叫。
pub fn apply(hwnd: HWND) -> Result<()> {
    let corner = DWMWCP_ROUND;
    // Tauri 的深色主題不影響系統背景的明暗，要另外設定
    let dark = 1_i32;
    // SAFETY: hwnd 是目前執行緒剛建立的視窗；corner 在呼叫期間有效，長度與型別相符。
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner).cast(),
            size_of_val(&corner) as u32,
        )?;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark).cast(),
            size_of_val(&dark) as u32,
        )?;
        // 收不到鎖定的通知時，其他功能照常使用
        let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        SetWindowSubclass(hwnd, Some(handle_message), SUBCLASS_ID, 0).ok()
    }
}

/// 使用或取消系統的壓克力背景。
pub fn set_acrylic(window: &WebviewWindow, on: bool) -> tauri::Result<()> {
    IS_ACRYLIC.store(on, Ordering::Relaxed);
    window.set_effects(on.then(|| EffectsBuilder::new().effect(Effect::Acrylic).build()))?;
    let hwnd = window.hwnd()?;
    // SAFETY: 只傳送訊息；視窗已經關閉時會失敗，不影響其他事。
    unsafe {
        // 重新套用外框的使用中狀態，切換後才會馬上生效
        let is_active = WPARAM((GetForegroundWindow() == hwnd).into());
        let _ = PostMessageW(Some(hwnd), WM_NCACTIVATE, is_active, LPARAM(-1));
    }
    Ok(())
}

/// 螢幕數量、解析度或排列改變時執行；只有第一次呼叫有效。
pub fn on_display_change(changed: impl Fn() + Send + Sync + 'static) {
    let _ = DISPLAY_CHANGED.set(Box::new(changed));
}

/// 電腦鎖定、切換使用者或進入睡眠時執行，這之後收不到按鍵放開；只有第一次呼叫有效。
pub fn on_away(away: impl Fn() + Send + Sync + 'static) {
    let _ = AWAY.set(Box::new(away));
}

/// 視窗內容左上角在桌面上的位置，單位是實際像素。
pub fn origin(hwnd: HWND) -> (i32, i32) {
    let mut point = POINT::default();
    // SAFETY: point 在呼叫期間有效；失敗時維持 (0, 0)。
    let _ = unsafe { ClientToScreen(hwnd, &mut point) };
    (point.x, point.y)
}

/// 目前的位置。最大化時是還原後的位置。
pub fn place(hwnd: HWND) -> Result<WindowPlace> {
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..WINDOWPLACEMENT::default()
    };
    // SAFETY: placement 在呼叫期間有效，長度已填好。
    unsafe { GetWindowPlacement(hwnd, &mut placement)? };
    let RECT {
        left,
        top,
        right,
        bottom,
    } = placement.rcNormalPosition;
    Ok(WindowPlace {
        left,
        top,
        right,
        bottom,
        maximized: placement.showCmd == SW_SHOWMAXIMIZED.0 as u32,
    })
}

/// 回到上次的位置，視窗維持隱藏。上次的螢幕不在時，系統會移到看得到的地方。
///
/// 上次是最大化時先調成最大化後的大小，內容才會用那個大小畫好；要用 [`show_maximized`] 顯示。
pub fn restore(hwnd: HWND, place: WindowPlace) -> Result<()> {
    set_placement(hwnd, place, SW_HIDE)?;
    if place.maximized {
        let RECT {
            left,
            top,
            right,
            bottom,
        } = work_area(hwnd);
        let flags = SWP_NOACTIVATE | SWP_NOZORDER;
        // SAFETY: 只改變視窗的位置；視窗已經關閉時會失敗。
        unsafe { SetWindowPos(hwnd, None, left, top, right - left, bottom - top, flags)? };
    }
    Ok(())
}

/// 以最大化顯示，取消最大化時回到 `place`。
pub fn show_maximized(hwnd: HWND, place: WindowPlace) -> Result<()> {
    // SAFETY: 只改變視窗的狀態；視窗已經關閉時會失敗，不影響其他事。
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWMAXIMIZED) };
    // 隱藏時設定的話，系統會先把視窗改成還原後的大小，內容又要重畫一次
    set_placement(hwnd, place, SW_SHOWMAXIMIZED)
}

/// 視窗所在的螢幕扣掉工作列的範圍。
pub fn work_area(hwnd: HWND) -> RECT {
    // SAFETY: 只查詢；視窗已經關閉時是最近的螢幕。
    work_area_of(unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) })
}

pub fn work_area_of(monitor: HMONITOR) -> RECT {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: info 在呼叫期間有效，長度已填好。
    let _ = unsafe { GetMonitorInfoW(monitor, &mut info) };
    info.rcWork
}

fn set_placement(hwnd: HWND, place: WindowPlace, show: SHOW_WINDOW_CMD) -> Result<()> {
    let placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        showCmd: show.0 as u32,
        rcNormalPosition: RECT {
            left: place.left,
            top: place.top,
            right: place.right,
            bottom: place.bottom,
        },
        ..WINDOWPLACEMENT::default()
    };
    // SAFETY: placement 在呼叫期間有效，長度已填好。
    unsafe { SetWindowPlacement(hwnd, &placement) }
}

unsafe extern "system" fn handle_message(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    // SAFETY: 由系統以有效的 hwnd 呼叫；WM_WINDOWPOSCHANGING 的 lparam 保證指向可寫入的 WINDOWPOS。
    unsafe {
        match message {
            // 系統的壓克力在視窗失去焦點時會變成純灰，讓外框維持使用中的外觀
            WM_NCACTIVATE if IS_ACRYLIC.load(Ordering::Relaxed) => {
                let result = DefSubclassProc(hwnd, message, wparam, lparam);
                DefWindowProcW(hwnd, WM_NCACTIVATE, WPARAM(1), LPARAM(-1));
                return result;
            }
            // 看著主視窗調整小面板時，焦點換到其他程式也要收起它
            WM_ACTIVATE => flyout::activation_changed(hwnd, wparam, lparam),
            WM_DISPLAYCHANGE => {
                if let Some(changed) = DISPLAY_CHANGED.get() {
                    changed();
                }
            }
            // Tauri 的最小尺寸只在使用者拖曳邊框時生效；其他程式直接指定大小時，由這裡補上
            WM_WINDOWPOSCHANGING if !IsIconic(hwnd).as_bool() => {
                let position = &mut *(lparam.0 as *mut WINDOWPOS);
                if !position.flags.contains(SWP_NOSIZE) {
                    let dpi = GetDpiForWindow(hwnd) as i32;
                    position.cx = position.cx.max(MIN_WIDTH * dpi / 96);
                    position.cy = position.cy.max(MIN_HEIGHT * dpi / 96);
                }
            }
            // 解鎖與登入時沒有按住的按鈕，所以不必分辨
            WM_WTSSESSION_CHANGE => tell_away(),
            WM_POWERBROADCAST if wparam.0 == PBT_APMSUSPEND as usize => tell_away(),
            WM_NCDESTROY => {
                let _ = WTSUnRegisterSessionNotification(hwnd);
                let _ = RemoveWindowSubclass(hwnd, Some(handle_message), SUBCLASS_ID);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
    }
}

fn tell_away() {
    if let Some(away) = AWAY.get() {
        away();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONULL;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetWindowRect, IsWindowVisible, PBT_APMPOWERSTATUSCHANGE,
        SWP_NOMOVE, SendMessageW, WINDOW_EX_STYLE, WS_POPUP, WTS_SESSION_LOCK,
    };
    use windows::core::w;

    use super::*;

    /// 視窗沒有 WS_VISIBLE，測試時不會出現在桌面，也不會取得焦點。
    fn hidden_window() -> HWND {
        // SAFETY: 所有參數都是常數；呼叫的測試負責銷毀。
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                None,
                WS_POPUP,
                0,
                0,
                1180,
                800,
                None,
                None,
                None,
                None,
            )
            .unwrap()
        }
    }

    #[test]
    fn 上次的螢幕已經拔除_視窗移到看得到的地方() {
        let hwnd = hidden_window();
        let lost = WindowPlace {
            left: -30_000,
            top: -30_000,
            right: -28_800,
            bottom: -29_200,
            maximized: false,
        };
        restore(hwnd, lost).unwrap();
        // SAFETY: 視窗由這個執行緒建立、使用並銷毀。
        unsafe {
            assert!(!MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL).is_invalid());
            DestroyWindow(hwnd).unwrap();
        }
    }

    #[test]
    fn 記住位置後還原_回到同樣的位置與大小() {
        let hwnd = hidden_window();
        let place = WindowPlace {
            left: 60,
            top: 50,
            right: 960,
            bottom: 750,
            maximized: false,
        };
        restore(hwnd, place).unwrap();
        assert_eq!(super::place(hwnd).unwrap(), place);
        // SAFETY: 視窗由這個執行緒建立、使用並銷毀。
        unsafe { DestroyWindow(hwnd).unwrap() };
    }

    #[test]
    fn 上次是最大化_隱藏時就調成最大化的大小() {
        let hwnd = hidden_window();
        let place = WindowPlace {
            left: 60,
            top: 50,
            right: 960,
            bottom: 750,
            maximized: true,
        };
        restore(hwnd, place).unwrap();
        let mut rect = RECT::default();
        // SAFETY: 視窗由這個執行緒建立、使用並銷毀；rect 在呼叫期間有效。
        unsafe {
            GetWindowRect(hwnd, &mut rect).unwrap();
            assert_eq!(rect, work_area(hwnd));
            assert!(!IsWindowVisible(hwnd).as_bool());
            DestroyWindow(hwnd).unwrap();
        }
    }

    #[test]
    fn 電腦鎖定或進入睡眠_通知一次() {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        on_away(|| {
            COUNT.fetch_add(1, Ordering::SeqCst);
        });
        let hwnd = hidden_window();
        apply(hwnd).unwrap();
        let told = |message, reason: u32| {
            let before = COUNT.load(Ordering::SeqCst);
            // SAFETY: 只送給這個執行緒自己建立的視窗。
            unsafe { SendMessageW(hwnd, message, Some(WPARAM(reason as usize)), None) };
            COUNT.load(Ordering::SeqCst) - before
        };
        assert_eq!(told(WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK), 1);
        assert_eq!(told(WM_POWERBROADCAST, PBT_APMSUSPEND), 1);
        // 接上或拔除電源也用同一種訊息
        assert_eq!(told(WM_POWERBROADCAST, PBT_APMPOWERSTATUSCHANGE), 0);
        // SAFETY: 視窗由這個執行緒建立、使用並銷毀。
        unsafe { DestroyWindow(hwnd).unwrap() };
    }

    #[test]
    fn 其他程式把視窗縮得太小_維持最小尺寸() {
        let mut rect = RECT::default();
        // SAFETY: 視窗由這個執行緒建立、使用並銷毀；rect 在呼叫期間有效。
        unsafe {
            let hwnd = hidden_window();
            apply(hwnd).unwrap();

            let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(hwnd, None, 0, 0, 100, 100, flags).unwrap();

            GetWindowRect(hwnd, &mut rect).unwrap();
            DestroyWindow(hwnd).unwrap();
        }
        // 測試程式沒有宣告支援高 DPI，系統固定以 96 DPI 計算
        assert_eq!((rect.right, rect.bottom), (400, 428));
    }
}
