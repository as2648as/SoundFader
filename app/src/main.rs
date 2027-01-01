//! SoundFader 主程式：建立視窗，並把視窗接到 [`soundfader_app::hub`]。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod browser;
mod cover;
mod desktop;
mod dialogs;
mod environment;
mod failure;
mod flyout;
mod icon_wheel;
mod instance;
mod scenery;
mod tray;
mod updater;
mod window_frame;

use std::error::Error;
use std::path::PathBuf;
use std::process::{self, ExitCode};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use sf_api::Language;
use sf_host::{Logs, Timing};
use soundfader_app::autostart::UserStartup;
use soundfader_app::hotkeys;
use soundfader_app::hub::{Config, Hub};
use soundfader_app::options::{Options, USAGE};
use soundfader_app::{modules, pipe, plugins, report, running, usage};
use tauri::http::{Request, Response, StatusCode, header};
use tauri::{App, AppHandle, Manager, RunEvent, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

use crate::bridge::Bridge;
use crate::cover::Cover;
use crate::desktop::Desktop;
use crate::dialogs::SystemPicker;
use crate::failure::StillClosing;
use crate::instance::{Claim, Instance};
use crate::scenery::Scenery;
use crate::updater::AppUpdater;

/// 上一次開啟的程式與它的 WebView2 各等多久。
const CLOSING_LIMIT: Duration = Duration::from_secs(20);
const RETRY: Duration = Duration::from_millis(200);

fn main() -> ExitCode {
    let (options, logs) = match read_options() {
        Ok(read) => read,
        Err(error) => {
            eprintln!("{error}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    // Tauri 之後也會設定，但底色視窗可能更早建立
    // SAFETY: 這時還沒有任何視窗。
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let cover = Cover::default();
    let running = Arc::new(OnceLock::<AppHandle>::new());
    // 要先知道會不會隱藏，才不會閃出底色視窗。只讀一個檔案，不會變慢
    let is_hidden = options.is_hidden();
    if !is_hidden {
        let running = running.clone();
        cover.begin(move || match running.get() {
            Some(app) => desktop::quit(app),
            None => process::exit(0),
        });
    }
    let fail = |error: &(dyn Error + 'static)| {
        cover.finish();
        failure::show(Language::System, error);
        ExitCode::FAILURE
    };
    let instance = match Instance::claim(&options.data, CLOSING_LIMIT) {
        Ok(Claim::Owned(instance)) => instance,
        Ok(Claim::AlreadyOpen) => return ExitCode::SUCCESS,
        Ok(Claim::StillClosing) => return fail(&StillClosing("SoundFader.exe".to_owned())),
        Err(error) => return fail(&error),
    };
    let opening = cover.clone();
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            bridge::connect,
            bridge::send,
            desktop::window_events,
            desktop::is_maximized,
            desktop::leave,
            desktop::page_ready,
            desktop::page_alive,
            desktop::page_error,
            desktop::page_flushed,
            desktop::open_main,
            desktop::close_flyout,
            desktop::cover_flyout,
            desktop::keep_flyout,
            desktop::preview_flyout,
            scenery::wallpaper_screens,
            scenery::wallpaper_frame,
            scenery::image_frame,
        ])
        .register_uri_scheme_protocol(modules::SCHEME, |context, request| {
            plugin_file(context.app_handle(), &request)
        })
        .setup(move |app| {
            // 交給 Tauri 處理的話，程式會直接中斷而沒有說明
            open(app, options, logs, is_hidden, instance, &opening, &running)
                .unwrap_or_else(|error| give_up(app, &opening, error.as_ref()));
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                desktop::close_requested(window);
            }
            WindowEvent::Moved(_) | WindowEvent::Resized(_) => desktop::moved_or_resized(window),
            _ => {}
        })
        .build(tauri::generate_context!());
    match result {
        Ok(app) => {
            app.run(|app, event| {
                if let RunEvent::Exit = event {
                    settle(app);
                }
            });
            ExitCode::SUCCESS
        }
        Err(error) => fail(&error),
    }
}

/// Windows 關機或登出時會直接結束程式，不經過 [`desktop::quit`]，所以要在這裡等還原與存檔完成。
/// 平常到這裡時已經完成，不會再等。
fn settle(app: &AppHandle) {
    if let Some(bridge) = app.try_state::<Bridge>() {
        tauri::async_runtime::block_on(bridge.hub.shutdown(false));
    }
}

/// 提供插件在畫面裡執行的檔案。
fn plugin_file(app: &AppHandle, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let bridge = app.try_state::<Bridge>();
    let content = bridge.and_then(|bridge| bridge.hub.modules().get(request.uri().path()));
    let Some(content) = content else {
        let mut response = Response::new(Vec::new());
        *response.status_mut() = StatusCode::NOT_FOUND;
        return response;
    };
    let mut response = Response::new(content.to_vec());
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
        // 和畫面的來源不同，沒有這一行就不能當成模組載入
        (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
        (header::CACHE_CONTROL, "no-store"),
    ] {
        headers.insert(name, header::HeaderValue::from_static(value));
    }
    response
}

/// 說明原因後結束。插件可能已經開始執行，要先正常停止。
fn give_up(app: &App, cover: &Cover, error: &(dyn Error + 'static)) -> ! {
    let bridge = app.try_state::<Bridge>();
    let language = bridge.map_or(Language::System, |bridge| {
        tauri::async_runtime::block_on(bridge.hub.shutdown(false));
        bridge.hub.settings().borrow().language
    });
    cover.finish();
    failure::show(language, error);
    process::exit(1)
}

/// 紀錄檔要最先準備好，之後的錯誤才有地方寫。
fn read_options() -> Result<(Options, Logs), String> {
    let app_data = std::env::var_os("APPDATA").ok_or("找不到 %APPDATA%")?;
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let program_dir = program.parent().ok_or("找不到執行檔的位置")?;
    let mut options = Options::parse(
        std::env::args().skip(1),
        &PathBuf::from(app_data),
        program_dir,
    )?;
    let logs = Logs::open(options.data.join("logs"));
    report::begin(logs.log("soundfader"));
    options.upgrade_startup(&UserStartup, &program);
    Ok((options, logs))
}

fn open(
    app: &mut App,
    options: Options,
    logs: Logs,
    is_hidden: bool,
    instance: Instance,
    cover: &Cover,
    running: &OnceLock<AppHandle>,
) -> Result<(), Box<dyn Error>> {
    // 測試用的資料夾不能更改電腦的開機啟動
    let program = if options.is_isolated() {
        None
    } else {
        Some(std::env::current_exe()?)
    };
    app.manage(Scenery::new(&options.data));
    let environment = environment::describe(app);
    logs.log("soundfader").write("start", &environment);
    let picker = Arc::new(SystemPicker(app.handle().clone()));
    let handle = app.handle().clone();
    let updater = Arc::new(AppUpdater::new(
        app.handle().clone(),
        options.is_isolated(),
        logs.log("updates"),
        move |quiet| {
            let app = handle.clone();
            // 核心還在處理按鈕，不能在這裡等它結束
            let _ = handle.run_on_main_thread(move || desktop::quit_to_update(&app, quiet));
        },
    ));
    app.manage(updater.clone());
    // 測試用的副本不能搶走使用者正在用的按鍵
    let keyboard = (!options.is_isolated()).then(hotkeys::system);
    let on_window = |act: fn(&AppHandle)| {
        let handle = app.handle().clone();
        Arc::new(move || {
            let app = handle.clone();
            let _ = handle.run_on_main_thread(move || act(&app));
        })
    };
    let hub = tauri::async_runtime::block_on(async {
        let data = options.data.clone();
        let hub = Hub::start(Config {
            plugins: plugins::builtin(&options.plugins, options.matrix_port),
            data: options.data,
            logs: logs.clone(),
            environment,
            timing: Timing::default(),
            picker,
            updater: Some(updater),
            keyboard,
            show_window: on_window(desktop::open),
            toggle_window: on_window(desktop::toggle),
            programs: Arc::new(running::programs),
        })?;
        pipe::start(&hub, &data, logs.log("connections"));
        let usage = usage::follow(hub.settings(), logs.log("usage"), usage::INTERVAL);
        tokio::spawn(usage);
        std::io::Result::Ok(hub)
    })?;
    let place = hub.window();
    app.manage(Bridge::new(hub));
    cover.set_place(place);
    app.manage(Desktop::new(
        cover.clone(),
        !is_hidden,
        place,
        options.webview,
    ));
    // 建立視窗可能很久，這段時間重複開啟或關閉底色視窗也要有反應
    let handle = app.handle().clone();
    instance.on_open(move || desktop::open(&handle));
    app.manage(instance);
    let _ = running.set(app.handle().clone());

    let window = build_window(app.handle(), desktop::MAIN)?;
    window_frame::apply(window.hwnd()?)?;
    if let Some(place) = place {
        window_frame::restore(window.hwnd()?, place)?;
    }
    desktop::follow_settings(app.handle(), program.as_deref())?;
    if is_hidden {
        browser::hide(window.as_ref())?;
    }
    Ok(())
}

/// 上一次開啟的 WebView2 會比程式晚結束，這段時間不能使用同一個資料夾，所以要重試。
pub fn build_window(app: &AppHandle, label: &'static str) -> Result<WebviewWindow, Box<dyn Error>> {
    let mut windows = app.config().app.windows.iter();
    let config = windows.find(|window| window.label == label);
    let config = config.ok_or_else(|| format!("tauri.conf.json 沒有定義視窗 {label}"))?;
    let data = app.state::<Desktop>().webview_data();
    let start = Instant::now();
    loop {
        let mut builder = WebviewWindowBuilder::from_config(app, config)?;
        if let Some(dir) = &data {
            builder = builder.data_directory(dir.clone());
        }
        let error = match browser::restrict(builder).build() {
            Ok(window) => {
                browser::limit_context_menu(&window)?;
                let handle = app.clone();
                browser::on_trouble(&window, move |trouble| {
                    desktop::page_troubled(&handle, label, trouble);
                })?;
                return Ok(window);
            }
            Err(error) => error,
        };
        if !is_in_use(&error) {
            return Err(error.into());
        }
        if start.elapsed() >= CLOSING_LIMIT {
            return Err(StillClosing(error.to_string()).into());
        }
        thread::sleep(RETRY);
    }
}

/// Tauri 沒有公開 WebView2 的錯誤型別，只能從文字判斷。
fn is_in_use(error: &tauri::Error) -> bool {
    // ERROR_BUSY；ERROR_INVALID_STATE 是仍在執行的 WebView2 使用不同的參數，例如剛更新版本
    let codes = ["0x800700AA", "0x8007139F"];
    let text = error.to_string();
    codes.iter().any(|code| text.contains(code))
}
