//! 視窗在桌面上的行為：依設定調整、縮到系統匣、叫出視窗與小面板、畫面停住或結束後恢復，以及結束程式。

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use sf_api::{BackgroundSource, Request, Settings};
use soundfader_app::autostart::{Autostart, UserStartup};
use soundfader_app::backdrop;
use soundfader_app::page_watch::{ENDING, Next, Page, Round, TIMING, is_stuck_at_end, until_stuck};
use soundfader_app::report;
use soundfader_app::storage::WindowPlace;
use soundfader_app::tray_link::TrayLink;
use soundfader_app::update::restart_arguments;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Runtime, State, Webview, WebviewWindow, Window, Wry};
use tokio::sync::{Notify, watch};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SHUTTINGDOWN};

use crate::bridge::Bridge;
use crate::browser::{self, Trouble};
use crate::cover::Cover;
use crate::instance::Instance;
use crate::tray::{self, Actions, Shown, Tray};
use crate::updater::AppUpdater;
use crate::{build_window, failure, flyout, window_frame};

pub const MAIN: &str = "main";
/// 系統匣的小面板。和主視窗是兩個畫面，平常藏著。
pub const FLYOUT: &str = "flyout";

/// 通知畫面和視窗有關的事。
#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum WindowEvent {
    /// 第一次按下關閉，要先說明會留在系統匣
    Closing,
    /// 從小面板叫出主視窗，接著要做的事；內容由畫面決定
    Opening { opening: Json },
    /// 小面板的內容要不要貼著上緣
    Placed { top: bool },
    /// 小面板打開或收起了，通知主視窗
    Previewing { on: bool },
    /// 視窗內容左上角在桌面上的位置
    Moved { x: i32, y: i32 },
    /// 桌布或螢幕可能改變了
    Wallpaper,
    /// 確認畫面沒有停住，收到後馬上呼叫 [`page_alive`]
    Check,
    /// 程式要結束，把還沒送出的操作送完後呼叫 [`page_flushed`]
    Quitting,
}

/// 一個視窗的畫面。
struct Screen {
    label: &'static str,
    events: Mutex<Option<Channel<WindowEvent>>>,
    /// 畫面已經畫好，可以顯示視窗
    is_ready: AtomicBool,
    /// 畫好後要顯示視窗；以系統匣開啟時，使用者叫出後才要
    is_wanted: AtomicBool,
    flushed: Notify,
    /// 畫好後視窗看不看得到；最小化也算看不到
    is_visible: AtomicBool,
    /// WebView2 發現畫面沒有回應使用者的操作，還沒確認
    is_doubted: AtomicBool,
    /// 需要一直確認畫面有沒有停住
    needs_answer: watch::Sender<bool>,
    /// 畫面回覆的次數；重新載入時也會增加，先前問的就不算
    answers: watch::Sender<u64>,
}

impl Screen {
    fn new(label: &'static str, is_wanted: bool) -> Self {
        Self {
            label,
            events: Mutex::default(),
            is_ready: AtomicBool::new(false),
            is_wanted: AtomicBool::new(is_wanted),
            flushed: Notify::new(),
            is_visible: AtomicBool::new(false),
            is_doubted: AtomicBool::new(false),
            needs_answer: watch::Sender::new(false),
            answers: watch::Sender::new(0),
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

    /// 畫面還沒載入時回傳 false。
    fn notify(&self, event: WindowEvent) -> bool {
        let events = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        events
            .as_ref()
            .is_some_and(|channel| channel.send(event).is_ok())
    }

    /// 畫面不在了，之前問的也不會再回覆。
    fn lose(&self) {
        *self.events.lock().unwrap_or_else(PoisonError::into_inner) = None;
        self.answers.send_modify(|count| *count += 1);
    }
}

pub struct Desktop {
    main: Screen,
    flyout: Screen,
    cover: Cover,
    /// WebView2 的資料夾；沒有指定時用預設的
    webview: Option<PathBuf>,
    /// 上次關閉時是最大化，第一次顯示時要恢復；內容是取消最大化後的位置
    maximized: Mutex<Option<WindowPlace>>,
    /// 兩個畫面一起重新載入時進行到哪裡
    round: Mutex<Round>,
    /// 連續失敗太多次而不再自動恢復，等使用者叫出視窗
    given_up: Mutex<Option<Trouble>>,
    /// 小面板的內容貼著上緣
    is_flyout_top: AtomicBool,
    /// 主視窗正在調整小面板，焦點換到主視窗時要留著
    is_flyout_kept: AtomicBool,
}

impl Desktop {
    pub fn new(
        cover: Cover,
        is_wanted: bool,
        place: Option<WindowPlace>,
        webview: Option<PathBuf>,
    ) -> Self {
        Self {
            main: Screen::new(MAIN, is_wanted),
            flyout: Screen::new(FLYOUT, false),
            cover,
            webview,
            maximized: Mutex::new(place.filter(|place| place.maximized)),
            round: Mutex::default(),
            given_up: Mutex::default(),
            is_flyout_top: AtomicBool::new(false),
            is_flyout_kept: AtomicBool::new(false),
        }
    }

    /// WebView2 的資料夾；兩個視窗要用同一個，才會共用一個瀏覽器。
    pub fn webview_data(&self) -> Option<PathBuf> {
        self.webview.clone()
    }

    fn screen(&self, label: &str) -> &Screen {
        if label == FLYOUT {
            &self.flyout
        } else {
            &self.main
        }
    }

    fn screens(&self) -> [&Screen; 2] {
        [&self.main, &self.flyout]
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
        set_visible(window.app_handle(), &self.main, true);
    }
}

/// 畫面沒有停住。
#[tauri::command]
pub fn page_alive(window: WebviewWindow, desktop: State<'_, Desktop>) {
    let screen = desktop.screen(window.label());
    screen.answers.send_modify(|count| *count += 1);
    if screen.is_doubted.swap(false, Ordering::SeqCst) {
        update_needs_answer(window.app_handle());
    }
}

/// 畫面沒有處理的例外。
#[tauri::command]
pub fn page_error(text: String) {
    report::page_error(&text);
}

/// 畫面載入後開始接收 [`WindowEvent`]。
#[tauri::command]
pub fn window_events(
    window: WebviewWindow,
    desktop: State<'_, Desktop>,
    channel: Channel<WindowEvent>,
) {
    let screen = desktop.screen(window.label());
    let mut events = screen.events.lock().unwrap_or_else(PoisonError::into_inner);
    *events = Some(channel);
    drop(events);
    if screen.label == MAIN {
        // 重新載入後不在原本的那一頁
        keep_flyout(window.app_handle().clone(), desktop, false);
    }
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
    let app = window.app_handle();
    let mut round = desktop.round.lock().unwrap_or_else(PoisonError::into_inner);
    if round.answered(window.label(), app.webview_windows().len()) {
        app.state::<Bridge>().hub.page_answered();
    }
    drop(round);
    let screen = desktop.screen(window.label());
    // 重新載入時不必再顯示，視窗可能已經縮到系統匣
    if screen.is_ready.swap(true, Ordering::SeqCst) {
        return;
    }
    let is_wanted = screen.is_wanted.load(Ordering::SeqCst);
    if screen.label == FLYOUT {
        if is_wanted {
            show_flyout(app, true);
        }
        return;
    }
    if is_wanted {
        desktop.show(&window);
    }
    // 主畫面畫好後才建立，開啟才不會變慢
    if app.get_webview_window(FLYOUT).is_none() {
        let app = app.clone();
        // 在主執行緒建立會卡住
        thread::spawn(move || {
            if let Err(error) = create_flyout(&app) {
                report::error(&format!("無法建立系統匣的小面板：{error}"));
            }
        });
    }
}

/// 畫面的操作都已經送達。
#[tauri::command]
pub fn page_flushed(window: WebviewWindow, desktop: State<'_, Desktop>) {
    desktop.screen(window.label()).flushed.notify_one();
}

/// 從小面板叫出主視窗；`opening` 是接著要做的事。
#[tauri::command]
pub fn open_main(app: AppHandle, desktop: State<'_, Desktop>, opening: Option<Json>) {
    hide_flyout(&app);
    open(&app);
    if let Some(opening) = opening {
        desktop.main.notify(WindowEvent::Opening { opening });
    }
}

#[tauri::command]
pub fn close_flyout(app: AppHandle) {
    hide_flyout(&app);
}

/// 主視窗正在調整小面板時，使用主視窗不收起它；調整完就收起。
#[tauri::command]
pub fn keep_flyout(app: AppHandle, desktop: State<'_, Desktop>, keep: bool) {
    let was_kept = desktop.is_flyout_kept.swap(keep, Ordering::SeqCst);
    if was_kept && !keep {
        hide_flyout(&app);
    }
}

/// 從主視窗打開或收起小面板，焦點留在主視窗。
#[tauri::command]
pub fn preview_flyout(app: AppHandle, desktop: State<'_, Desktop>, on: bool) {
    if !on {
        hide_flyout(&app);
    } else if desktop.flyout.is_ready.load(Ordering::SeqCst) {
        if let Some(icon) = tray::place(&app) {
            flyout::aim(icon);
        }
        show_flyout(&app, false);
    }
}

/// 小面板的內容有多高 (px)；`None` 是要用到整個視窗，例如開著選單。
#[tauri::command]
pub fn cover_flyout(window: WebviewWindow, desktop: State<'_, Desktop>, height: Option<f64>) {
    if let Ok(hwnd) = window.hwnd() {
        let is_top = desktop.is_flyout_top.load(Ordering::SeqCst);
        flyout::cover(hwnd, height, is_top);
    }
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
        flyout: toggle_flyout,
        away: leave_icon,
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
            app.state::<Desktop>().main.notify(WindowEvent::Wallpaper);
        }
    };
    window_frame::on_display_change(notify(app.clone()));
    let hub = app.state::<Bridge>().hub.clone();
    window_frame::on_away(move || hub.release_pads());
    backdrop::watch(notify(app.clone()));

    update_needs_answer(app);
    for label in [MAIN, FLYOUT] {
        tauri::async_runtime::spawn(watch_page(app.clone(), label));
    }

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
    if let Some(connection) = bridge.connection(MAIN) {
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
    if !desktop.main.is_in_use() {
        open(app);
        return;
    }
    // 還在開啟時，畫好後也不顯示
    desktop.main.is_wanted.store(false, Ordering::SeqCst);
    desktop.cover.finish();
    if let Some(window) = app.get_webview_window(MAIN) {
        to_tray(&window.as_ref().window());
    }
}

/// 叫出視窗並帶到最上層。
pub fn open(app: &AppHandle) {
    let desktop = app.state::<Desktop>();
    desktop.main.is_wanted.store(true, Ordering::SeqCst);
    try_again(app);
    if !desktop.main.is_ready.load(Ordering::SeqCst) {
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

/// 已經不再自動恢復時，使用者叫出來就再試一次。
fn try_again(app: &AppHandle) {
    let given_up = app
        .state::<Desktop>()
        .given_up
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    if let Some(trouble) = given_up {
        recover(app, trouble, false);
    }
}

// ---- 系統匣的小面板 ----

/// 藏著的畫面會多用一些記憶體，但打開時馬上就看得到。
fn create_flyout(app: &AppHandle) -> Result<(), Box<dyn Error>> {
    let window = build_window(app, FLYOUT)?;
    browser::hide(window.as_ref())?;
    let handle = app.clone();
    let hwnd = window.hwnd()?.0 as isize;
    app.run_on_main_thread(move || {
        let app = handle.clone();
        if let Err(error) = flyout::apply(HWND(hwnd as _), move |next| focus_left(&app, next)) {
            report::error(&format!("無法調整小面板的視窗：{error}"));
        }
    })?;
    Ok(())
}

/// 點系統匣的圖示：打開或收起小面板。`icon` 是圖示在桌面上的範圍。
fn toggle_flyout(app: &AppHandle, icon: RECT) {
    let screen = &app.state::<Desktop>().flyout;
    if screen.is_in_use() {
        hide_flyout(app);
        return;
    }
    flyout::aim(icon);
    screen.is_wanted.store(true, Ordering::SeqCst);
    try_again(app);
    // 還在載入時，畫好後才顯示
    if screen.is_ready.load(Ordering::SeqCst) {
        show_flyout(app, true);
    } else {
        update_needs_answer(app);
    }
}

/// 焦點移到 `next` 時收起小面板。唯一的例外是主視窗說現在要留著。
fn focus_left(app: &AppHandle, next: HWND) {
    let desktop = app.state::<Desktop>();
    let is = |label: &str| {
        let window = app.get_webview_window(label);
        window.is_some_and(|window| window.hwnd().is_ok_and(|hwnd| hwnd == next))
    };
    let stays = is(FLYOUT) || (desktop.is_flyout_kept.load(Ordering::SeqCst) && is(MAIN));
    if !stays && desktop.flyout.is_visible.load(Ordering::SeqCst) {
        hide_flyout(app);
    }
}

fn show_flyout(app: &AppHandle, takes_focus: bool) {
    let desktop = app.state::<Desktop>();
    let Some(window) = app.get_webview_window(FLYOUT) else {
        return;
    };
    match window.hwnd().map(flyout::place) {
        Ok(Ok(top)) => {
            desktop.is_flyout_top.store(top, Ordering::SeqCst);
            desktop.flyout.notify(WindowEvent::Placed { top });
        }
        Ok(Err(error)) => report::error(&format!("無法移動小面板：{error}")),
        Err(_) => return,
    }
    set_visible(app, &desktop.flyout, true);
    let _ = browser::show(window.as_ref());
    if takes_focus {
        let _ = window.show();
        let _ = window.set_focus();
    } else {
        flyout::keep_focus(|| drop(window.show()));
    }
}

fn hide_flyout(app: &AppHandle) {
    let screen = &app.state::<Desktop>().flyout;
    screen.is_wanted.store(false, Ordering::SeqCst);
    // 隱藏時會失去焦點而再次執行，所以先改狀態
    if screen.is_visible.load(Ordering::SeqCst) {
        set_visible(app, screen, false);
        if let Some(window) = app.get_webview_window(FLYOUT) {
            let _ = window.hide();
            let _ = browser::hide(window.as_ref());
        }
    }
}

/// 滑鼠離開圖示，或按了右鍵：按著圖示時失去焦點的小面板還沒有收起，現在才收。
fn leave_icon(app: &AppHandle) {
    focus_left(app, flyout::in_front());
}

// ---- 關閉與隱藏 ----

/// 按下關閉：依設定縮到系統匣或結束。
pub fn close_requested(window: &Window) {
    let app = window.app_handle();
    if window.label() == FLYOUT {
        hide_flyout(app);
        return;
    }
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
        if !app.state::<Desktop>().main.notify(WindowEvent::Closing) {
            to_tray(window);
        }
    }
}

fn to_tray(window: &Window) {
    if let Some(main) = window.app_handle().get_webview_window(window.label()) {
        let _ = browser::hide(main.as_ref());
    }
    let _ = window.hide();
    let app = window.app_handle();
    set_visible(app, &app.state::<Desktop>().main, false);
}

fn set_visible(app: &AppHandle, screen: &Screen, is_visible: bool) {
    let was_visible = screen.is_visible.swap(is_visible, Ordering::SeqCst);
    if screen.label == FLYOUT && is_visible != was_visible {
        let main = &app.state::<Desktop>().main;
        main.notify(WindowEvent::Previewing { on: is_visible });
    }
    if screen.label == MAIN && was_visible && !is_visible {
        // 看不到主視窗時不可能還在調整
        let desktop = app.state::<Desktop>();
        if desktop.is_flyout_kept.load(Ordering::SeqCst) {
            hide_flyout(app);
        }
    }
    if screen.label == MAIN && is_visible && !was_visible {
        app.state::<Bridge>().hub.window_shown();
    }
    update_needs_answer(app);
}

/// 看不到視窗時一併隱藏網頁，並記住視窗的位置。
pub fn moved_or_resized(window: &Window) {
    if window.label() != MAIN {
        return;
    }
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
    set_visible(app, &app.state::<Desktop>().main, is_shown);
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
        app.state::<Desktop>()
            .main
            .notify(WindowEvent::Moved { x, y });
    }
}

// ---- 畫面停住或結束 ----

struct ScreenPage(AppHandle, &'static str);

impl Page for ScreenPage {
    fn ask(&self) -> bool {
        let desktop = self.0.state::<Desktop>();
        desktop.screen(self.1).notify(WindowEvent::Check)
    }

    async fn used(&self) -> Option<Duration> {
        browser::page_time(&self.0.get_webview_window(self.1)?).await
    }

    async fn hurry(&self) {
        if let Some(window) = self.0.get_webview_window(self.1) {
            browser::hurry_page(&window).await;
        }
    }
}

/// 看得到畫面，而且有外部的排法、樣式或小工具，或 WebView2 發現沒有回應時才需要詢問；其他時候完全不執行。
fn update_needs_answer<R: Runtime>(app: &AppHandle<R>) {
    let has_views = *app.state::<Bridge>().hub.has_views().borrow();
    for screen in app.state::<Desktop>().screens() {
        let has_cause = has_views || screen.is_doubted.load(Ordering::SeqCst);
        let needs = has_cause && screen.is_in_use();
        screen
            .needs_answer
            .send_if_modified(|current| std::mem::replace(current, needs) != needs);
    }
}

/// 畫面停住時結束它的程序，另一個視窗的也會一起結束；接著由 [`page_troubled`] 恢復。
async fn watch_page(app: AppHandle, label: &'static str) {
    let page = ScreenPage(app.clone(), label);
    let desktop = app.state::<Desktop>();
    let screen = desktop.screen(label);
    let mut needed = screen.needs_answer.subscribe();
    let mut answers = screen.answers.subscribe();
    loop {
        until_stuck(&page, &mut needed, &mut answers, &TIMING).await;
        if app.state::<Instance>().is_closing() {
            return;
        }
        report::error("畫面沒有回應，重新載入");
        let is_ended = match app.get_webview_window(label) {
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

/// 畫面不能用時，先當成連線中斷，再恢復畫面。兩個視窗的畫面一起重新載入。
pub fn page_troubled(app: &AppHandle, label: &'static str, trouble: Trouble) {
    if app.state::<Instance>().is_closing() {
        return;
    }
    let desktop = app.state::<Desktop>();
    let screen = desktop.screen(label);
    let is_doubted = trouble == Trouble::Unresponsive;
    screen.is_doubted.store(is_doubted, Ordering::SeqCst);
    update_needs_answer(app);
    if is_doubted {
        return;
    }
    let mut round = desktop.round.lock().unwrap_or_else(PoisonError::into_inner);
    let next = round.failed(label);
    drop(round);
    match next {
        Next::Wait => return,
        Next::Reload => return reload(app, label),
        Next::Recover => {}
    }
    for screen in desktop.screens() {
        screen.lose();
    }
    let bridge = app.state::<Bridge>();
    bridge.disconnect_all();
    let (app, hub) = (app.clone(), bridge.hub.clone());
    tauri::async_runtime::spawn(async move {
        let is_lost = trouble == Trouble::BrowserEnded;
        match hub.page_failed(is_lost).await {
            Some(true) => {
                let in_tray = !app.state::<Desktop>().main.is_in_use();
                recover(&app, trouble, in_tray);
            }
            Some(false) => give_up(&app, trouble),
            None => {}
        }
    });
}

fn recover(app: &AppHandle, trouble: Trouble, in_tray: bool) {
    if trouble == Trouble::BrowserEnded {
        finish(app, Ending::Reopen { in_tray });
        return;
    }
    let desktop = app.state::<Desktop>();
    let mut round = desktop.round.lock().unwrap_or_else(PoisonError::into_inner);
    round.reloaded();
    drop(round);
    for label in [MAIN, FLYOUT] {
        reload(app, label);
    }
}

fn reload(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label)
        && let Err(error) = window.reload()
    {
        report::error(&format!("無法重新載入畫面：{error}"));
    }
}

/// 不再自動恢復。使用者正在使用時要說明，不能只是留下空白的視窗。
fn give_up(app: &AppHandle, trouble: Trouble) {
    let desktop = app.state::<Desktop>();
    let is_in_use = desktop.screens().iter().any(|screen| screen.is_in_use());
    *desktop
        .given_up
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(trouble);
    hide_flyout(app);
    for screen in desktop.screens() {
        screen.is_wanted.store(false, Ordering::SeqCst);
        // 使用者再叫出來時，等畫好才顯示
        screen.is_ready.store(false, Ordering::SeqCst);
    }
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
    hide_flyout(app);
    // 核心開始結束後就不接受新的操作，所以要先問畫面。還沒載入時沒有操作
    let asked = desktop
        .screens()
        .map(|screen| screen.notify(WindowEvent::Quitting));
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let hub = app.state::<Bridge>().hub.clone();
        if asked.contains(&true) {
            let page = ScreenPage(app.clone(), MAIN);
            let may_wait = || !is_system_closing();
            let desktop = app.state::<Desktop>();
            let flushed = async {
                for (screen, is_asked) in desktop.screens().into_iter().zip(asked) {
                    if is_asked {
                        screen.flushed.notified().await;
                    }
                }
            };
            if is_stuck_at_end(&page, flushed, may_wait, &ENDING).await {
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
