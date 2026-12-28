//! 視窗在桌面上的行為：依設定調整、縮到系統匣、叫出視窗與結束。

use std::error::Error;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sf_api::{Background, Request, Settings};
use soundfader_app::autostart::{Autostart, UserStartup};
use soundfader_app::backdrop;
use soundfader_app::storage::WindowPlace;
use soundfader_app::update::restart_arguments;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Runtime, State, Webview, WebviewWindow, Window, Wry};
use tokio::sync::Notify;
use tokio::time::timeout;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SHUTTINGDOWN};

use crate::bridge::Bridge;
use crate::cover::Cover;
use crate::instance::Instance;
use crate::tray::Tray;
use crate::updater::AppUpdater;
use crate::window_frame;

pub const MAIN: &str = "main";

/// 結束前最多等多久讓畫面送出剩下的操作；沒有反應時不能卡住。
const FLUSH_LIMIT: Duration = Duration::from_secs(2);

/// 通知畫面和視窗有關的事。
#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum WindowEvent {
    /// 第一次按下關閉，要先說明會留在系統匣
    Closing,
    /// 視窗內容左上角在桌面上的位置
    Moved { x: i32, y: i32 },
    /// 桌布或螢幕可能改變了
    Wallpaper,
    /// 程式要結束，把還沒送出的操作送完後呼叫 [`page_flushed`]
    Quitting,
}

pub struct Desktop {
    events: Mutex<Option<Channel<WindowEvent>>>,
    cover: Cover,
    /// 畫面已經畫好，可以顯示視窗
    is_ready: AtomicBool,
    /// 畫好後要顯示視窗；以系統匣開啟時，使用者叫出後才要
    is_wanted: AtomicBool,
    /// 上次關閉時是最大化，第一次顯示時要恢復；內容是取消最大化後的位置
    maximized: Mutex<Option<WindowPlace>>,
    flushed: Arc<Notify>,
}

impl Desktop {
    pub fn new(cover: Cover, is_wanted: bool, place: Option<WindowPlace>) -> Self {
        Self {
            events: Mutex::default(),
            cover,
            is_ready: AtomicBool::new(false),
            is_wanted: AtomicBool::new(is_wanted),
            maximized: Mutex::new(place.filter(|place| place.maximized)),
            flushed: Arc::default(),
        }
    }

    fn show(&self, window: &WebviewWindow) {
        // 顯示時要等視窗的執行緒，所以不能還拿著鎖
        let maximized = self
            .maximized
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let (Some(place), Ok(hwnd)) = (maximized, window.hwnd()) {
            if let Err(error) = window_frame::show_maximized(hwnd, place) {
                eprintln!("無法恢復最大化前的位置：{error}");
            }
            // 顯示的當下記到的位置還沒補上，要再記一次
            window.state::<Bridge>().hub.window_moved(place);
        }
        let _ = window.show();
        let webview: &Webview = window.as_ref();
        let _ = webview.show();
        self.cover.finish();
    }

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

/// 視窗是不是最大化；還沒顯示時是顯示後的狀態，那時網頁的大小不會再變，不能等顯示後才更新。
#[tauri::command]
pub fn is_maximized(window: WebviewWindow, desktop: State<'_, Desktop>) -> bool {
    let maximized = desktop
        .maximized
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    maximized.is_some() || window.is_maximized().unwrap_or(false)
}

/// 畫面與背景都畫好了。透明視窗在這之前看不到東西，所以現在才顯示。
#[tauri::command]
pub fn page_ready(window: WebviewWindow, desktop: State<'_, Desktop>) {
    // 重新載入時不必再顯示，視窗可能已經縮到系統匣
    if desktop.is_ready.swap(true, Ordering::SeqCst) {
        return;
    }
    if desktop.is_wanted.load(Ordering::SeqCst) {
        desktop.show(&window);
    }
}

/// 畫面的操作都已經送達。
#[tauri::command]
pub fn page_flushed(desktop: State<'_, Desktop>) {
    desktop.flushed.notify_one();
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
        window_frame::set_acrylic(&window, current.background == Background::Acrylic)?;
    }
    let notify = |app: AppHandle| {
        move || {
            app.state::<Desktop>().notify(WindowEvent::Wallpaper);
        }
    };
    window_frame::on_display_change(notify(app.clone()));
    backdrop::watch(notify(app.clone()));

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while settings.changed().await.is_ok() {
            let next = settings.borrow_and_update().clone();
            if next.language != current.language {
                let _ = tray.set_language(next.language);
            }
            if let Some(window) = app.get_webview_window(MAIN) {
                if next.always_on_top != current.always_on_top {
                    let _ = window.set_always_on_top(next.always_on_top);
                }
                if next.background != current.background {
                    let is_acrylic = next.background == Background::Acrylic;
                    let _ = window_frame::set_acrylic(&window, is_acrylic);
                }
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
    let desktop = app.state::<Desktop>();
    desktop.is_wanted.store(true, Ordering::SeqCst);
    if !desktop.is_ready.load(Ordering::SeqCst) {
        let closing = app.clone();
        desktop.cover.begin(move || quit(&closing));
        return;
    }
    let Some(window) = app.get_webview_window(MAIN) else {
        return;
    };
    desktop.show(&window);
    let _ = window.unminimize();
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
    if !is_shown {
        return;
    }
    let (Ok(hwnd), Some(bridge)) = (window.hwnd(), app.try_state::<Bridge>()) else {
        return;
    };
    if let Ok(place) = window_frame::place(hwnd) {
        bridge.hub.window_moved(place);
    }
    // 只有背景要對齊桌布時才需要位置
    if bridge.hub.settings().borrow().background == Background::Mica {
        let (x, y) = window_frame::origin(hwnd);
        app.state::<Desktop>().notify(WindowEvent::Moved { x, y });
    }
}

/// 視窗先消失，再等畫面送完操作、獨奏還原與存檔完成才結束。有等著安裝的更新時，最後才執行安裝檔。
pub fn quit(app: &AppHandle) {
    finish(app, None);
}

/// 和 [`quit`] 相同，但安裝更新後重新開啟。`quiet` 時不顯示安裝進度。
pub fn quit_to_update(app: &AppHandle, quiet: bool) {
    finish(app, Some(quiet));
}

fn finish(app: &AppHandle, restart: Option<bool>) {
    if !app.state::<Instance>().close() {
        // 還在還原與存檔，第二次關閉不能讓程式提早結束
        return;
    }
    let desktop = app.state::<Desktop>();
    desktop.cover.finish();
    let window = app.get_webview_window(MAIN);
    // 最小化的也留在系統匣，更新後才不會突然跳出視窗
    let is_hidden = window.as_ref().is_none_or(|window| {
        !window.is_visible().unwrap_or(true) || window.is_minimized().unwrap_or(false)
    });
    if let Some(window) = &window {
        let _ = window.hide();
    }
    // 核心開始結束後就不接受新的操作，所以要先問畫面。還沒載入時沒有操作
    let is_asked = desktop.notify(WindowEvent::Quitting);
    let flushed = desktop.flushed.clone();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if is_asked && timeout(FLUSH_LIMIT, flushed.notified()).await.is_err() {
            eprintln!("畫面沒有回報操作已經送完");
        }
        let hub = app.state::<Bridge>().hub.clone();
        if hub.shutdown(!is_system_closing()).await {
            install(&app, restart, is_hidden);
        }
        if window.is_none() {
            // 主執行緒還停在建立視窗，收不到一般的結束要求
            std::process::exit(0);
        }
        app.exit(0);
    });
}

fn install(app: &AppHandle, restart: Option<bool>, is_hidden: bool) {
    let updater = app.state::<Arc<AppUpdater<Wry>>>();
    let Some(quiet) = restart else {
        let _ = updater.install(false, None);
        return;
    };
    let arguments = restart_arguments(std::env::args().skip(1), is_hidden);
    if updater.install(quiet, Some(&arguments)).is_err()
        && let Ok(program) = std::env::current_exe()
    {
        // 安裝檔沒有執行，重新開啟目前的版本，使用者才不會覺得程式不見了
        let _ = Command::new(program).args(arguments).spawn();
    }
}

/// 關機或登出時不能開始安裝，否則會裝到一半就中斷。
fn is_system_closing() -> bool {
    // SAFETY: 只讀取系統狀態。
    unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 }
}
