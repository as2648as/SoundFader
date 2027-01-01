//! 系統匣小面板的視窗：貼著圖示那一側的工作區角落。焦點移走時要不要收起由 `desktop.rs` 決定。
//!
//! 視窗的大小固定是最大的高度。內容較矮時只用視窗的形狀去掉多餘的部分，不改變大小，
//! 收合與開啟選單時畫面才不會閃；去掉的地方也點得到後面的程式。

use std::sync::{Mutex, OnceLock, PoisonError};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateRectRgn, MONITOR_DEFAULTTONEAREST, MonitorFromRect, PtInRect, SetWindowRgn,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetActiveWindow, GetAsyncKeyState, SetActiveWindow, VK_LBUTTON, VK_RBUTTON,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetClientRect, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, STYLESTRUCT,
    SWP_NOACTIVATE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WA_INACTIVE, WM_ACTIVATE,
    WM_NCDESTROY, WM_STYLECHANGING, WS_EX_TOOLWINDOW,
};
use windows::core::Result;

use crate::window_frame;

/// 96 DPI 下的大小，以及離工作區邊緣多遠。
const WIDTH: i32 = 400;
const MAX_HEIGHT: i32 = 620;
const MARGIN: i32 = 4;
const SUBCLASS_ID: usize = 1;

/// 焦點離開兩個視窗之一時執行，內容是接著使用哪一個視窗。
static LEFT: OnceLock<Box<dyn Fn(HWND) + Send + Sync>> = OnceLock::new();
/// 圖示在桌面上的範圍。
static ICON: Mutex<RECT> = Mutex::new(RECT {
    left: 0,
    top: 0,
    right: 0,
    bottom: 0,
});

/// 視窗放在哪裡；單位是實際像素。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spot {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    /// 圖示在工作區的上半部，內容要貼著上緣
    is_top: bool,
}

/// 必須在建立視窗的執行緒呼叫。`left` 在焦點離開時執行，只有第一次呼叫有效。
pub fn apply(hwnd: HWND, left: impl Fn(HWND) + Send + Sync + 'static) -> Result<()> {
    let _ = LEFT.set(Box::new(left));
    // SAFETY: hwnd 是目前執行緒剛建立的視窗。
    unsafe { SetWindowSubclass(hwnd, Some(handle_message), SUBCLASS_ID, 0).ok()? };
    // 由下面的 WM_STYLECHANGING 加上樣式
    // SAFETY: 同上；寫回原本的樣式。
    unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, GetWindowLongPtrW(hwnd, GWL_EXSTYLE)) };
    Ok(())
}

/// 之後要放在這個圖示旁邊。
pub fn aim(icon: RECT) {
    *ICON.lock().unwrap_or_else(PoisonError::into_inner) = icon;
}

/// 移到圖示旁邊；回傳內容要不要貼著上緣。
pub fn place(hwnd: HWND) -> Result<bool> {
    let icon = *ICON.lock().unwrap_or_else(PoisonError::into_inner);
    // SAFETY: icon 與兩個輸出在呼叫期間有效；沒有螢幕時維持 96 DPI。
    let (area, dpi) = unsafe {
        let monitor = MonitorFromRect(&icon, MONITOR_DEFAULTTONEAREST);
        let (mut dpi, mut same) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
        (window_frame::work_area_of(monitor), dpi as i32)
    };
    let spot = spot(icon, area, dpi);
    let flags = SWP_NOACTIVATE | SWP_NOZORDER;
    // 移到縮放比例不同的螢幕時，系統會先改一次大小，所以要再放一次
    for _ in 0..2 {
        // SAFETY: 只改變視窗的位置與大小；視窗已經關閉時會失敗。
        unsafe {
            SetWindowPos(
                hwnd,
                None,
                spot.left,
                spot.top,
                spot.width,
                spot.height,
                flags,
            )?;
        }
    }
    Ok(spot.is_top)
}

/// 圖示靠哪一邊就貼哪一邊；工作列在上方或左邊時也一樣。
fn spot(icon: RECT, area: RECT, dpi: i32) -> Spot {
    let scaled = |length: i32| length * dpi / 96;
    let margin = scaled(MARGIN);
    let width = scaled(WIDTH).min(area.right - area.left - 2 * margin);
    let height = scaled(MAX_HEIGHT).min(area.bottom - area.top - 2 * margin);
    let is_left = icon.left + icon.right < area.left + area.right;
    let is_top = icon.top + icon.bottom < area.top + area.bottom;
    Spot {
        left: if is_left {
            area.left + margin
        } else {
            area.right - margin - width
        },
        top: if is_top {
            area.top + margin
        } else {
            area.bottom - margin - height
        },
        width,
        height,
        is_top,
    }
}

/// 只留下內容的高度 (96 DPI)，從貼著的那一側算起；`None` 是整個視窗。
pub fn cover(hwnd: HWND, height: Option<f64>, is_top: bool) {
    let mut area = RECT::default();
    // SAFETY: area 在呼叫期間有效；形狀交給系統後由它收回。
    unsafe {
        let shape = height.map(|height| {
            let _ = GetClientRect(hwnd, &mut area);
            let height = (height * f64::from(GetDpiForWindow(hwnd)) / 96.0).ceil() as i32;
            if is_top {
                CreateRectRgn(0, 0, area.right, height)
            } else {
                CreateRectRgn(0, area.bottom - height, area.right, area.bottom)
            }
        });
        SetWindowRgn(hwnd, shape, true);
    }
}

/// Tauri 顯示視窗時一定會把焦點交給它，所以顯示後還給原本的視窗。必須在視窗的執行緒呼叫。
pub fn keep_focus(show: impl FnOnce()) {
    // SAFETY: 只查詢與改變這個執行緒使用中的視窗。
    let before = unsafe { GetActiveWindow() };
    show();
    if !before.is_invalid() {
        // SAFETY: 同上；視窗已經關閉時會失敗，不影響其他事。
        let _ = unsafe { SetActiveWindow(before) };
    }
}

pub fn in_front() -> HWND {
    // SAFETY: 只查詢。
    unsafe { GetForegroundWindow() }
}

/// 小面板或主視窗收到 `WM_ACTIVATE` 時呼叫。
pub fn activation_changed(hwnd: HWND, wparam: WPARAM, lparam: LPARAM) {
    if wparam.0 as u32 & 0xffff != WA_INACTIVE || is_pressing_icon() {
        return;
    }
    if let Some(left) = LEFT.get() {
        let next = HWND(lparam.0 as _);
        // 系統沒有說是哪一個時自己查；查到的還是原本的視窗，就是換到其他程式
        let next = if next.is_invalid() { in_front() } else { next };
        left(if next == hwnd { HWND::default() } else { next });
    }
}

/// 正在按系統匣的圖示。這時也會失去焦點，但要由放開時的點擊決定收起，否則會收起又馬上打開。
fn is_pressing_icon() -> bool {
    let icon = *ICON.lock().unwrap_or_else(PoisonError::into_inner);
    let mut point = POINT::default();
    // SAFETY: point 在呼叫期間有效；其餘只查詢。
    unsafe {
        let is_over = GetCursorPos(&mut point).is_ok() && PtInRect(&icon, point).as_bool();
        is_over
            && [VK_LBUTTON, VK_RBUTTON]
                .iter()
                .any(|key| GetAsyncKeyState(key.0.into()) < 0)
    }
}

unsafe extern "system" fn handle_message(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match message {
        WM_ACTIVATE => activation_changed(hwnd, wparam, lparam),
        // 不出現在 Alt+Tab。Tauri 每次顯示與隱藏都會重新設定樣式，所以在這裡加上
        WM_STYLECHANGING if wparam.0 as i32 == GWL_EXSTYLE.0 => {
            // SAFETY: 這個訊息的 lparam 保證指向可寫入的 STYLESTRUCT。
            unsafe { (*(lparam.0 as *mut STYLESTRUCT)).styleNew |= WS_EX_TOOLWINDOW.0 };
        }
        // SAFETY: 由系統以有效的 hwnd 呼叫。
        WM_NCDESTROY => unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(handle_message), SUBCLASS_ID);
        },
        _ => {}
    }
    // SAFETY: 由系統以有效的 hwnd 呼叫。
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Graphics::Gdi::{DeleteObject, GetRgnBox, GetWindowRgn, RGN_ERROR};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP,
    };
    use windows::core::w;

    use super::*;

    #[test]
    fn 重新設定樣式後仍然是工具視窗_形狀跟著內容的高度() {
        // SAFETY: 視窗沒有 WS_VISIBLE，由這個執行緒建立、使用並銷毀。
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                None,
                WS_POPUP,
                0,
                0,
                400,
                620,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let is_tool =
                || GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW.0 as isize != 0;
            apply(hwnd, |_| {}).unwrap();
            assert!(is_tool());
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, 0);
            assert!(is_tool());

            // 內容變矮時只剩貼著的那一側，開選單時恢復整個視窗
            let shape = || {
                let region = CreateRectRgn(0, 0, 0, 0);
                let mut area = RECT::default();
                let is_whole = GetWindowRgn(hwnd, region) == RGN_ERROR;
                GetRgnBox(region, &mut area);
                let _ = DeleteObject(region.into());
                (!is_whole).then_some((area.top, area.bottom))
            };
            cover(hwnd, Some(200.0), false);
            assert_eq!(shape(), Some((420, 620)));
            cover(hwnd, Some(200.0), true);
            assert_eq!(shape(), Some((0, 200)));
            cover(hwnd, None, false);
            assert_eq!(shape(), None);
            DestroyWindow(hwnd).unwrap();
        }
    }

    const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn 工作列在四個方向_都貼著圖示那一側的角落() {
        for (what, icon, area, expected) in [
            (
                "下方",
                rect(1700, 1040, 1732, 1080),
                rect(0, 0, 1920, 1032),
                (1516, 408, false),
            ),
            (
                "上方",
                rect(1700, 0, 1732, 40),
                rect(0, 48, 1920, 1080),
                (1516, 52, true),
            ),
            (
                "左邊",
                rect(0, 1000, 60, 1030),
                rect(62, 0, 1920, 1080),
                (66, 456, false),
            ),
            (
                "左邊的第二個螢幕",
                rect(-200, 1040, -170, 1080),
                rect(-1920, 0, 0, 1032),
                (-404, 408, false),
            ),
        ] {
            let Spot {
                left,
                top,
                width,
                height,
                is_top,
            } = spot(icon, area, 96);
            assert_eq!((left, top, is_top), expected, "{what}");
            assert_eq!((width, height), (400, 620), "{what}");
        }
    }

    #[test]
    fn 縮放比例與矮螢幕_大小跟著放大但不超過工作區() {
        let icon = rect(2500, 1400, 2540, 1440);
        let spot = spot(icon, rect(0, 0, 2560, 800), 192);
        assert_eq!((spot.width, spot.height), (800, 784));
        assert_eq!((spot.left, spot.top), (2560 - 8 - 800, 8));
    }
}
