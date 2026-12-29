//! 關閉內嵌瀏覽器自己的選單、快捷鍵與換頁，畫面才像一般的桌面程式；也負責顯示與隱藏畫面，
//! 以及得知畫面程序結束或停住。
//!
//! Ctrl+R 重新載入畫面由介面自己處理，見 `ui/Main.svelte`。

use std::time::Duration;

use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Runtime, Url, Webview, WebviewWindow, WebviewWindowBuilder, Wry};
use tokio::sync::oneshot;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, COREWEBVIEW2_PROCESS_FAILED_KIND,
    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE, COREWEBVIEW2_PROCESS_KIND,
    COREWEBVIEW2_PROCESS_KIND_RENDERER, ICoreWebView2_11, ICoreWebView2_19,
    ICoreWebView2ContextMenuRequestedEventArgs, ICoreWebView2Controller, ICoreWebView2Environment,
    ICoreWebView2Environment8,
};
use webview2_com::{ContextMenuRequestedEventHandler, ProcessFailedEventHandler, take_pwstr};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_TERMINATE, TerminateProcess,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{BOOL, Interface, PCWSTR, PWSTR, Result, w};

/// 文字輸入框的右鍵選單只留這些；名稱由 WebView2 定義，不會翻譯。
const EDITING: [&str; 7] = [
    "undo",
    "redo",
    "cut",
    "copy",
    "paste",
    "pasteAndMatchStyle",
    "selectAll",
];

/// 開發版保留開發人員工具，包含 F12 與選單的「檢查」。
const IS_DEV: bool = cfg!(debug_assertions);

/// 固定的網址，不使用更新資料提供的，才不會被帶到別的地方。
const DOWNLOADS: PCWSTR = w!("https://github.com/as2648as/SoundFader/releases/latest");

/// 縮放與左右滑動換頁在 Tauri 預設就是關閉的；拖曳檔案進來由 Tauri 攔截。
pub fn restrict<'a>(
    builder: WebviewWindowBuilder<'a, Wry, AppHandle>,
) -> WebviewWindowBuilder<'a, Wry, AppHandle> {
    builder
        .browser_accelerator_keys(IS_DEV)
        .on_navigation(is_own_page)
        .on_new_window(|_, _| NewWindowResponse::Deny)
}

/// 用使用者的瀏覽器開啟下載頁。
pub fn open_downloads() {
    // SAFETY: 文字都是常數。
    let result = unsafe { ShellExecuteW(None, w!("open"), DOWNLOADS, None, None, SW_SHOWNORMAL) };
    // 32 以下是錯誤代號
    if result.0 as usize <= 32 {
        eprintln!("無法開啟下載頁：{}", result.0 as usize);
    }
}

fn is_own_page(url: &Url) -> bool {
    match url.host_str() {
        Some("tauri.localhost") => true,
        Some("localhost") => tauri::is_dev(),
        _ => false,
    }
}

/// 顯示畫面，並讓 WebView2 恢復正常使用記憶體。
pub fn show<R: Runtime>(webview: &Webview<R>) -> tauri::Result<()> {
    target_memory(webview, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL)?;
    webview.show()
}

/// 隱藏畫面，音量表才會停止，並請 WebView2 釋放用不到的記憶體。視窗隱藏時 WebView2 不會自己處理。
pub fn hide<R: Runtime>(webview: &Webview<R>) -> tauri::Result<()> {
    webview.hide()?;
    target_memory(webview, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW)
}

fn target_memory<R: Runtime>(
    webview: &Webview<R>,
    level: COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL,
) -> tauri::Result<()> {
    webview.with_webview(move |webview| {
        // 舊版 WebView2 沒有這個功能，只是多用一些記憶體
        let _ = set_memory_target(&webview.controller(), level);
    })
}

fn set_memory_target(
    controller: &ICoreWebView2Controller,
    level: COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL,
) -> Result<()> {
    let mut current = COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL::default();
    // SAFETY: with_webview 保證在建立 WebView2 的執行緒執行；current 在呼叫期間有效。
    unsafe {
        let webview: ICoreWebView2_19 = controller.CoreWebView2()?.cast()?;
        webview.MemoryUsageTargetLevel(&mut current)?;
        // 拖曳視窗時會連續要求顯示，沒有改變就不必再設定
        if current != level {
            webview.SetMemoryUsageTargetLevel(level)?;
        }
    }
    Ok(())
}

/// 沒有自訂選單的地方按右鍵沒有反應；文字輸入框只留編輯項目。
pub fn limit_context_menu(window: &WebviewWindow) -> tauri::Result<()> {
    window.with_webview(|webview| {
        if let Err(error) = watch_context_menu(&webview.controller()) {
            eprintln!("無法關閉瀏覽器的右鍵選單：{error}");
        }
    })
}

fn watch_context_menu(controller: &ICoreWebView2Controller) -> Result<()> {
    let handler = ContextMenuRequestedEventHandler::create(Box::new(|_, args| match args {
        Some(args) => keep_allowed_items(&args),
        None => Ok(()),
    }));
    let mut token = 0;
    // SAFETY: with_webview 保證在建立 WebView2 的執行緒執行；token 在呼叫期間有效。
    unsafe {
        let webview: ICoreWebView2_11 = controller.CoreWebView2()?.cast()?;
        webview.add_ContextMenuRequested(&handler, &mut token)
    }
}

fn keep_allowed_items(args: &ICoreWebView2ContextMenuRequestedEventArgs) -> Result<()> {
    // SAFETY: WebView2 在同一個執行緒呼叫，args 在處理期間有效；輸出的指標都指向區域變數。
    unsafe {
        let mut is_editable = BOOL::default();
        args.ContextMenuTarget()?.IsEditable(&mut is_editable)?;
        let items = args.MenuItems()?;
        let mut count = 0;
        items.Count(&mut count)?;
        let mut kept = 0;
        for index in (0..count).rev() {
            let mut name = PWSTR::null();
            items.GetValueAtIndex(index)?.Name(&mut name)?;
            if is_allowed(&take_pwstr(name), is_editable.as_bool()) {
                kept += 1;
            } else {
                items.RemoveValueAtIndex(index)?;
            }
        }
        if kept == 0 {
            args.SetHandled(true)?;
        }
    }
    Ok(())
}

fn is_allowed(item: &str, is_editable: bool) -> bool {
    (is_editable && EDITING.contains(&item)) || (IS_DEV && item == "inspectElement")
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn 處理器時間_只有執行時才增加() {
        let id = std::process::id();
        let used = || {
            let process = Process::open(id, PROCESS_QUERY_LIMITED_INFORMATION);
            process.unwrap().used().unwrap()
        };
        let before = used();
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(200) {}
        let spent = used() - before;
        assert!(spent >= Duration::from_millis(100), "{spent:?}");
        assert!(spent < Duration::from_secs(30), "{spent:?}");
    }

    #[test]
    fn 右鍵選單_輸入框只留編輯項目_其他地方都不留() {
        for item in ["cut", "copy", "paste", "selectAll"] {
            assert!(is_allowed(item, true), "{item}");
            assert!(!is_allowed(item, false), "{item}");
        }
        for item in [
            "reload", "saveAs", "print", "back", "forward", "share", "other", "",
        ] {
            assert!(!is_allowed(item, true), "{item}");
        }
    }

    #[test]
    fn 換頁_只能停在自己的畫面() {
        let allowed = |url: &str| is_own_page(&Url::parse(url).unwrap());
        assert!(allowed("http://tauri.localhost/index.html"));
        assert!(!allowed("https://example.com/"));
        assert!(!allowed("file:///C:/picture.png"));
    }
}
