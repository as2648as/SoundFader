//! 視窗在桌面上的行為：依設定調整、縮到系統匣、叫出視窗、畫面停住或結束後恢復，以及結束程式。

use std::error::Error;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sf_api::{BackgroundSource, Request, Settings};
use soundfader_app::autostart::{Autostart, UserStartup};
use soundfader_app::backdrop;
use soundfader_app::page_watch::{ENDING, Page, TIMING, is_stuck_at_end, until_stuck};
use soundfader_app::report;
use soundfader_app::storage::WindowPlace;
use soundfader_app::tray_link::TrayLink;
use soundfader_app::update::restart_arguments;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Runtime, State, Webview, WebviewWindow, Window, Wry};
use tokio::sync::{Notify, watch};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SHUTTINGDOWN};

use crate::bridge::Bridge;
use crate::browser::{self, Trouble};
use crate::cover::Cover;
use crate::instance::Instance;
use crate::tray::{Actions, Shown, Tray};
use crate::updater::AppUpdater;
use crate::{failure, window_frame};

pub const MAIN: &str = "main";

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
    /// 確認畫面沒有停住，收到後馬上呼叫 [`page_alive`]
    Check,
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
    /// 畫好後視窗看不看得到；最小化也算看不到
    is_visible: AtomicBool,
    /// WebView2 發現畫面沒有回應使用者的操作，還沒確認
    is_doubted: AtomicBool,
    /// 需要一直確認畫面有沒有停住
    needs_answer: watch::Sender<bool>,
    /// 畫面回覆的次數；重新載入時也會增加，先前問的就不算
    answers: watch::Sender<u64>,
    /// 連續失敗太多次而不再自動恢復，等使用者叫出視窗
    given_up: Mutex<Option<Trouble>>,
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
            is_visible: AtomicBool::new(false),
            is_doubted: AtomicBool::new(false),
            needs_answer: watch::Sender::new(false),
            answers: watch::Sender::new(0),
            given_up: Mutex::default(),
        }
    }

    /// 使用者看得到畫面，或正在等它畫好。
    fn is_in_use(&self) -> bool {
        if self.is_ready.load(Ordering::SeqCst) {
            self.is_visible.load(Ordering::SeqCst)
        } else {
            self.is_wanted.load(Ordering::SeqCst)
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
                report::error(&format!("無法恢復最大化前的位置：{error}"));
            }
            // 顯示的當下記到的位置還沒補上，要再記一次
            window.state::<Bridge>().hub.window_moved(place);
        }
        let _ = window.show();
        let _ = browser::show(window.as_ref());
        self.cover.finish();
        set_visible(window.app_handle(), true);
    }

    /// 畫面還沒載入時回傳 false。
    fn notify(&self, event: WindowEvent) -> bool {
        let events = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        events
            .as_ref()
            .is_some_and(|channel| channel.send(event).is_ok())
    }
}

/// 畫面沒有停住。
#[tauri::command]
pub fn page_alive(app: AppHandle, desktop: State<'_, Desktop>) {
    desktop.answers.send_modify(|count| *count += 1);
    if desktop.is_doubted.swap(false, Ordering::SeqCst) {
        update_needs_answer(&app);
    }
}

/// 畫面沒有處理的例外。
#[tauri::command]
pub fn page_error(text: String) {
    report::page_error(&text);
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
    window.state::<Bridge>().hub.page_answered();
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
    let mut has_views = app.state::<Bridge>().hub.has_views();
    // 這裡只等核心接受連線，不等插件
    let link = tauri::async_runtime::block_on(TrayLink::connect(&app.state::<Bridge>().hub))?;
    let mut view = link.view();
    app.manage(link);
    let shown = Shown {
        language: current.language,
        has_views: *has_views.borrow_and_update(),
        view: view.borrow_and_update().clone(),
    };
    let actions = Actions {
        toggle,
        press: |app, pad, at| app.state::<TrayLink>().press(pad, at),
        turn: |app, notches| app.state::<TrayLink>().turn(notches),
        reopen_plain,
        quit,
    };
    let mut tray = Tray::new(app, shown, actions)?;
    let mut autostart =
        program.map(|program| Autostart::new(UserStartup, program, current.start_with_windows));
    if let Some(window) = app.get_webview_window(MAIN) {
        window.set_always_on_top(current.always_on_top)?;
        window_frame::set_acrylic(
            &window,
            current.background.source == BackgroundSource::Acrylic,
        )?;
    }
    let notify = |app: AppHandle| {
        move || {
            app.state::<Desktop>().notify(WindowEvent::Wallpaper);
        }
    };
    window_frame::on_display_change(notify(app.clone()));
    let hub = app.state::<Bridge>().hub.clone();
    window_frame::on_away(move || hub.release_pads());
    backdrop::watch(notify(app.clone()));

    update_needs_answer(app);
    tauri::async_runtime::spawn(watch_page(app.clone()));

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let changed = tokio::select! {
                changed = settings.changed() => changed,
                changed = has_views.changed() => changed,
                changed = view.changed() => changed,
            };
            if changed.is_err() {
                return;
            }
            let next = settings.borrow_and_update().clone();
            let shown = Shown {
                language: next.language,
                has_views: *has_views.borrow_and_update(),
                view: view.borrow_and_update().clone(),
            };
            let _ = tray.update(shown);
            update_needs_answer(&app);
            if next == current {
                continue;
            }
            if let Some(window) = app.get_webview_window(MAIN) {
                if next.always_on_top != current.always_on_top {
                    let _ = window.set_always_on_top(next.always_on_top);
                }
                if next.background.source != current.background.source {
                    let is_acrylic = next.background.source == BackgroundSource::Acrylic;
                    let _ = window_frame::set_acrylic(&window, is_acrylic);
                }
            }
            if let Some(autostart) = &mut autostart
                && let Err(error) = autostart.set(next.start_with_windows)
            {
                report::error(&format!("無法更改開機啟動：{error}"));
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

/// 顯示或隱藏視窗。開著就收起，不管是不是被其他程式蓋住；最小化時看不到，所以是叫出。
pub fn toggle(app: &AppHandle) {
    let desktop = app.state::<Desktop>();
    if !desktop.is_in_use() {
        open(app);
        return;
    }
    // 還在開啟時，畫好後也不顯示
    desktop.is_wanted.store(false, Ordering::SeqCst);
    desktop.cover.finish();
    if let Some(window) = app.get_webview_window(MAIN) {
        to_tray(&window.as_ref().window());
    }
}

/// 叫出視窗並帶到最上層。
pub fn open(app: &AppHandle) {
    let desktop = app.state::<Desktop>();
    desktop.is_wanted.store(true, Ordering::SeqCst);
    let given_up = desktop
        .given_up
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    if let Some(trouble) = given_up {
        recover(app, trouble, false);
    }
    if !desktop.is_ready.load(Ordering::SeqCst) {
        update_needs_answer(app);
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
    let bridge = app.state::<Bridge>();
    let closes_to_tray = bridge.hub.settings().borrow().close_to_tray;
    let knows_tray = bridge.hub.remembered().borrow().knows_tray();
    if !closes_to_tray {
        quit(app);
    } else if knows_tray {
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

fn to_tray<R: Runtime>(window: &Window<R>) {
    if let Some(main) = window.app_handle().get_webview_window(window.label()) {
        let _ = browser::hide::<R>(main.as_ref());
    }
    let _ = window.hide();
    set_visible(window.app_handle(), false);
}

fn set_visible<R: Runtime>(app: &AppHandle<R>, is_visible: bool) {
    let desktop = app.state::<Desktop>();
    if !desktop.is_visible.swap(is_visible, Ordering::SeqCst) && is_visible {
        app.state::<Bridge>().hub.window_shown();
    }
    update_needs_answer(app);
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
        browser::show(webview)
    } else {
        browser::hide(webview)
    };
    set_visible(app, is_shown);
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
    if bridge.hub.settings().borrow().background.source == BackgroundSource::Mica {
        let (x, y) = window_frame::origin(hwnd);
        app.state::<Desktop>().notify(WindowEvent::Moved { x, y });
    }
}

// ---- 畫面停住或結束 ----

struct MainPage(AppHandle);

impl Page for MainPage {
    fn ask(&self) -> bool {
        self.0.state::<Desktop>().notify(WindowEvent::Check)
    }

    async fn used(&self) -> Option<Duration> {
        browser::page_time(&self.0.get_webview_window(MAIN)?).await
    }

    async fn hurry(&self) {
        if let Some(window) = self.0.get_webview_window(MAIN) {
            browser::hurry_page(&window).await;
        }
    }
}

/// 看得到畫面，而且有外部的排法、樣式或小工具，或 WebView2 發現沒有回應時才需要詢問；其他時候完全不執行。
fn update_needs_answer<R: Runtime>(app: &AppHandle<R>) {
    let desktop = app.state::<Desktop>();
    let has_cause = desktop.is_doubted.load(Ordering::SeqCst)
        || *app.state::<Bridge>().hub.has_views().borrow();
    let needs = has_cause && desktop.is_in_use();
    desktop
        .needs_answer
        .send_if_modified(|current| std::mem::replace(current, needs) != needs);
}

/// 畫面停住時結束它的程序，接著由 [`page_troubled`] 恢復。
async fn watch_page(app: AppHandle) {
    let page = MainPage(app.clone());
    let desktop = app.state::<Desktop>();
    let mut needed = desktop.needs_answer.subscribe();
    let mut answers = desktop.answers.subscribe();
    loop {
        until_stuck(&page, &mut needed, &mut answers, &TIMING).await;
        if app.state::<Instance>().is_closing() {
            return;
        }
        report::error("畫面沒有回應，重新載入");
        let is_ended = match app.get_webview_window(MAIN) {
            Some(window) => browser::end_page(&window).await,
            None => false,
        };
        if !is_ended {
            app.state::<Bridge>().hub.page_stuck();
            finish(&app, Ending::Reopen { in_tray: false });
            return;
        }
    }
}

/// 畫面不能用時，先當成連線中斷，再恢復畫面。
pub fn page_troubled(app: &AppHandle, trouble: Trouble) {
    if app.state::<Instance>().is_closing() {
        return;
    }
    let desktop = app.state::<Desktop>();
    let is_doubted = trouble == Trouble::Unresponsive;
    desktop.is_doubted.store(is_doubted, Ordering::SeqCst);
    update_needs_answer(app);
    if is_doubted {
        return;
    }
    *desktop
        .events
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = None;
    desktop.answers.send_modify(|count| *count += 1);
    let bridge = app.state::<Bridge>();
    bridge.disconnect();
    let (app, hub) = (app.clone(), bridge.hub.clone());
    tauri::async_runtime::spawn(async move {
        let is_lost = trouble == Trouble::BrowserEnded;
        match hub.page_failed(is_lost).await {
            Some(true) => recover(&app, trouble, !app.state::<Desktop>().is_in_use()),
            Some(false) => give_up(&app, trouble),
            None => {}
        }
    });
}

fn recover(app: &AppHandle, trouble: Trouble, in_tray: bool) {
    if trouble == Trouble::BrowserEnded {
        finish(app, Ending::Reopen { in_tray });
    } else if let Some(window) = app.get_webview_window(MAIN)
        && let Err(error) = window.reload()
    {
        report::error(&format!("無法重新載入畫面：{error}"));
    }
}

/// 不再自動恢復。使用者正在使用時要說明，不能只是留下空白的視窗。
fn give_up(app: &AppHandle, trouble: Trouble) {
    let desktop = app.state::<Desktop>();
    let is_in_use = desktop.is_in_use();
    *desktop
        .given_up
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(trouble);
    desktop.is_wanted.store(false, Ordering::SeqCst);
    // 使用者再叫出來時，等畫好才顯示
    desktop.is_ready.store(false, Ordering::SeqCst);
    desktop.cover.finish();
    if let Some(window) = app.get_webview_window(MAIN) {
        to_tray(&window.as_ref().window());
    }
    if is_in_use {
        let language = app.state::<Bridge>().hub.settings().borrow().language;
        thread::spawn(move || failure::show_page(language));
    }
}

// ---- 結束 ----

/// 結束後接著做的事。
#[derive(Clone, Copy)]
enum Ending {
    Quit,
    /// 安裝更新後重新開啟；`quiet` 時不顯示安裝進度
    Update {
        quiet: bool,
    },
    Reopen {
        in_tray: bool,
    },
}

/// 視窗先消失，再等畫面送完操作、獨奏還原與存檔完成才結束。有等著安裝的更新時，最後才執行安裝檔。
pub fn quit(app: &AppHandle) {
    finish(app, Ending::Quit);
}

/// 和 [`quit`] 相同，但安裝更新後重新開啟。
pub fn quit_to_update(app: &AppHandle, quiet: bool) {
    finish(app, Ending::Update { quiet });
}

/// 不使用外部的排法、樣式與小工具重新開啟，畫面被蓋住或停住時也能用。
fn reopen_plain(app: &AppHandle) {
    if !app.state::<Instance>().is_closing() {
        app.state::<Bridge>().hub.skip_views();
        finish(app, Ending::Reopen { in_tray: false });
    }
}

fn finish(app: &AppHandle, ending: Ending) {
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
        let hub = app.state::<Bridge>().hub.clone();
        if is_asked {
            let page = MainPage(app.clone());
            let may_wait = || !is_system_closing();
            if is_stuck_at_end(&page, flushed.notified(), may_wait, &ENDING).await {
                hub.page_stuck();
            }
        }
        let may_install = !is_system_closing();
        if let Ending::Reopen { in_tray } = ending {
            hub.shutdown(false).await;
            if may_install {
                start_again(in_tray);
            }
        } else if hub.shutdown(may_install).await {
            install(&app, ending, is_hidden);
        } else if may_install && matches!(ending, Ending::Update { .. }) {
            // 更新在結束期間作廢了，仍要重新開啟
            start_again(is_hidden);
        }
        if window.is_none() {
            // 主執行緒還停在建立視窗，收不到一般的結束要求
            std::process::exit(0);
        }
        app.exit(0);
    });
}

/// 開啟的程式會等我們結束。
fn start_again(in_tray: bool) {
    if let Ok(program) = std::env::current_exe() {
        let arguments = restart_arguments(std::env::args().skip(1), in_tray);
        let _ = Command::new(program).args(arguments).spawn();
    }
}

fn install(app: &AppHandle, ending: Ending, is_hidden: bool) {
    let updater = app.state::<Arc<AppUpdater<Wry>>>();
    let Ending::Update { quiet } = ending else {
        let _ = updater.install(false, None);
        return;
    };
    let arguments = restart_arguments(std::env::args().skip(1), is_hidden);
    if updater.install(quiet, Some(&arguments)).is_err() {
        // 安裝檔沒有執行，重新開啟目前的版本，使用者才不會覺得程式不見了
        start_again(is_hidden);
    }
}

/// 關機或登出時不能開始安裝，否則會裝到一半就中斷。
fn is_system_closing() -> bool {
    // SAFETY: 只讀取系統狀態。
    unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 }
}
