//! 視窗在桌面上的行為：依設定調整、縮到系統匣、叫出視窗與結束。

use std::error::Error;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::json;
use sf_api::{Request, Settings};
use soundfader_app::autostart::{Autostart, UserStartup};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Runtime, State, Webview, WebviewWindow, Window};

use crate::bridge::Bridge;
use crate::instance::Instance;
use crate::tray::Tray;
use crate::window_frame;

pub const MAIN: &str = "main";

/// 通知畫面和視窗有關的事。
#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum WindowEvent {
    /// 第一次按下關閉，要先說明會留在系統匣
    Closing,
}

#[derive(Default)]
pub struct Desktop {
    events: Mutex<Option<Channel<WindowEvent>>>,
}

impl Desktop {
    /// 畫面還沒載入時回傳 false。
    fn notify(&self, event: WindowEvent) -> bool {
        let events = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        events
            .as_ref()
            .is_some_and(|channel| channel.send(event).is_ok())
    }
}

/// 畫面載入後開始接收 [`WindowEvent`]。
#[tauri::command]
pub fn window_events(desktop: State<'_, Desktop>, channel: Channel<WindowEvent>) {
    let mut events = desktop
        .events
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    *events = Some(channel);
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Leave {
    Tray,
    Quit,
}

/// 使用者在說明視窗的選擇。
#[tauri::command]
pub fn leave(window: WebviewWindow, how: Leave) {
    match how {
        Leave::Tray => to_tray(&window.as_ref().window()),
        Leave::Quit => quit(window.app_handle()),
    }
}

/// 建立系統匣，並在設定改變時調整視窗。`program` 是 `None` 時不更改開機啟動。
pub fn follow_settings(app: &AppHandle, program: Option<&Path>) -> Result<(), Box<dyn Error>> {
    let mut settings = app.state::<Bridge>().hub.settings();
    let mut current = settings.borrow_and_update().clone();
    let tray = Tray::new(app, current.language, open, quit)?;
    let mut autostart =
        program.map(|program| Autostart::new(UserStartup, program, current.start_with_windows));
    if let Some(window) = app.get_webview_window(MAIN) {
        window.set_always_on_top(current.always_on_top)?;
    }

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while settings.changed().await.is_ok() {
            let next = settings.borrow_and_update().clone();
            if next.language != current.language {
                let _ = tray.set_language(next.language);
            }
            if next.always_on_top != current.always_on_top
                && let Some(window) = app.get_webview_window(MAIN)
            {
                let _ = window.set_always_on_top(next.always_on_top);
            }
            if let Some(autostart) = &mut autostart
                && let Err(error) = autostart.set(next.start_with_windows)
            {
                eprintln!("無法更改開機啟動：{error}");
                undo_autostart(&app, &current);
            }
            current = next;
        }
    });
    Ok(())
}

/// 寫入失敗時把設定改回去，畫面才不會顯示成已經打開。
fn undo_autostart(app: &AppHandle, before: &Settings) {
    let bridge = app.state::<Bridge>();
    if let Some(connection) = bridge.connection() {
        let request = Request {
            // 畫面的編號從 1 開始，所以不會收到這個回覆
            id: 0,
            method: "settings.update".to_owned(),
            params: Some(json!({ "startWithWindows": before.start_with_windows })),
        };
        bridge.hub.request(connection, request);
    }
}

/// 叫出視窗並帶到最上層。
pub fn open(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MAIN) else {
        return;
    };
    let _ = window.show();
    let _ = window.unminimize();
    let webview: &Webview = window.as_ref();
    let _ = webview.show();
    let _ = window.set_focus();
}

/// 按下關閉：依設定縮到系統匣或結束。
pub fn close_requested(window: &Window) {
    let app = window.app_handle();
    let settings = app.state::<Bridge>().hub.settings().borrow().clone();
    if !settings.close_to_tray {
        quit(app);
    } else if settings.tray_notice_shown {
        to_tray(window);
    } else {
        // 從工作列關閉最小化的視窗時，要看得到說明
        if window.is_minimized().unwrap_or(false) {
            open(app);
        }
        if !app.state::<Desktop>().notify(WindowEvent::Closing) {
            to_tray(window);
        }
    }
}

/// 網頁也要隱藏，音量表才會停止；WebView2 不會自己處理。
fn to_tray<R: Runtime>(window: &Window<R>) {
    if let Some(main) = window.app_handle().get_webview_window(window.label()) {
        let webview: &Webview<R> = main.as_ref();
        let _ = webview.hide();
    }
    let _ = window.hide();
}

/// 看不到視窗時一併隱藏網頁，並記住視窗的位置。
pub fn moved_or_resized(window: &Window) {
    let app = window.app_handle();
    let Some(main) = app.get_webview_window(window.label()) else {
        return;
    };
    let is_shown = window.is_visible().unwrap_or(true) && !window.is_minimized().unwrap_or(false);
    let webview: &Webview = main.as_ref();
    let _ = if is_shown {
        webview.show()
    } else {
        webview.hide()
    };
    if is_shown
        && let Ok(hwnd) = window.hwnd()
        && let Ok(place) = window_frame::place(hwnd)
        && let Some(bridge) = app.try_state::<Bridge>()
    {
        bridge.hub.window_moved(place);
    }
}

/// 視窗先消失，再等獨奏還原與存檔完成才結束。
pub fn quit(app: &AppHandle) {
    if !app.state::<Instance>().close() {
        // 還在還原與存檔，第二次關閉不能讓程式提早結束
        return;
    }
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.hide();
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let hub = app.state::<Bridge>().hub.clone();
        hub.shutdown().await;
        app.exit(0);
    });
}
