//! 視窗外框：Tauri 沒有提供的圓角與最小尺寸處理。

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    IsIconic, SWP_NOSIZE, WINDOWPOS, WM_NCDESTROY, WM_WINDOWPOSCHANGING,
};
use windows::core::Result;

/// 96 DPI 下的最小寬高，要和 `tauri.conf.json` 的 `minWidth`、`minHeight` 一致。
const MIN_WIDTH: i32 = 400;
const MIN_HEIGHT: i32 = 520;

const SUBCLASS_ID: usize = 1;

/// 必須在建立視窗的執行緒呼叫。
pub fn apply(hwnd: HWND) -> Result<()> {
    let corner = DWMWCP_ROUND;
    // SAFETY: hwnd 是目前執行緒剛建立的視窗；corner 在呼叫期間有效，長度與型別相符。
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner).cast(),
            size_of_val(&corner) as u32,
        )?;
        SetWindowSubclass(hwnd, Some(enforce_min_size), SUBCLASS_ID, 0).ok()
    }
}

/// Tauri 的最小尺寸只在使用者拖曳邊框時生效；其他程式直接指定大小時，由這裡補上。
unsafe extern "system" fn enforce_min_size(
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
            WM_WINDOWPOSCHANGING if !IsIconic(hwnd).as_bool() => {
                let position = &mut *(lparam.0 as *mut WINDOWPOS);
                if !position.flags.contains(SWP_NOSIZE) {
                    let dpi = GetDpiForWindow(hwnd) as i32;
                    position.cx = position.cx.max(MIN_WIDTH * dpi / 96);
                    position.cy = position.cy.max(MIN_HEIGHT * dpi / 96);
                }
            }
            WM_NCDESTROY => {
                let _ = RemoveWindowSubclass(hwnd, Some(enforce_min_size), SUBCLASS_ID);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetWindowRect, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER,
        SetWindowPos, WINDOW_EX_STYLE, WS_POPUP,
    };
    use windows::core::w;

    use super::*;

    /// 視窗沒有 WS_VISIBLE，測試時不會出現在桌面，也不會取得焦點。
    #[test]
    fn 其他程式把視窗縮得太小_維持最小尺寸() {
        let mut rect = RECT::default();
        // SAFETY: 視窗由這個執行緒建立、使用並銷毀；rect 在呼叫期間有效。
        unsafe {
            let hwnd = CreateWindowExW(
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
            .unwrap();
            apply(hwnd).unwrap();

            let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(hwnd, None, 0, 0, 100, 100, flags).unwrap();

            GetWindowRect(hwnd, &mut rect).unwrap();
            DestroyWindow(hwnd).unwrap();
        }
        // 測試程式沒有宣告支援高 DPI，系統固定以 96 DPI 計算
        assert_eq!((rect.right, rect.bottom), (400, 520));
    }
}
