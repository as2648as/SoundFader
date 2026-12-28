//! 插件自己的視窗。SoundFader 不接受插件的網頁或程式碼，需要特殊畫面時由插件的程序開啟。
//!
//! 這裡用系統的訊息視窗示範，實際的插件可以使用任何介面工具。

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

const SET_FOREGROUND: u32 = 0x0001_0000;

static IS_OPEN: AtomicBool = AtomicBool::new(false);

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(owner: *mut c_void, text: *const u16, title: *const u16, style: u32) -> i32;
}

/// 馬上返回，視窗在另一個執行緒；已經開著時不再開第二個。
pub fn open() {
    if IS_OPEN.swap(true, Ordering::AcqRel) {
        return;
    }
    thread::spawn(|| {
        let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<_>>();
        let (text, title) = (
            wide("This window belongs to the plugin."),
            wide("SoundFader Demo"),
        );
        // SAFETY: 兩段文字都以 0 結尾，在呼叫期間有效。
        unsafe {
            MessageBoxW(
                ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                SET_FOREGROUND,
            )
        };
        IS_OPEN.store(false, Ordering::Release);
    });
}
