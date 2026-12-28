//! SoundFader 主程式：建立視窗，並把視窗接到 [`soundfader_app::hub`]。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod browser;
mod desktop;
mod dialogs;
mod instance;
mod scenery;
mod tray;
mod window_frame;

use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use sf_host::Timing;
use soundfader_app::hub::{Config, Hub, RECHECK};
use soundfader_app::options::{Options, USAGE};
use soundfader_app::{pipe, plugins};
use tauri::{App, Manager, WebviewWindowBuilder, WindowEvent};

use crate::bridge::Bridge;
use crate::desktop::Desktop;
use crate::dialogs::SystemPicker;
use crate::instance::Instance;
use crate::scenery::Scenery;

fn main() -> ExitCode {
    let options = match read_options() {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let instance = match Instance::claim(&options.data) {
        Ok(Some(instance)) => instance,
        Ok(None) => return ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("無法確認是否已經開啟：{error}");
            return ExitCode::FAILURE;
        }
    };
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            bridge::connect,
            bridge::send,
            desktop::window_events,
            desktop::leave,
            desktop::page_ready,
            scenery::wallpaper_screens,
            scenery::wallpaper_frame,
            scenery::image_frame,
        ])
        .setup(move |app| open(app, options, instance))
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                desktop::close_requested(window);
            }
            WindowEvent::Moved(_) | WindowEvent::Resized(_) => desktop::moved_or_resized(window),
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("SoundFader 無法啟動");
    ExitCode::SUCCESS
}

fn read_options() -> Result<Options, String> {
    let app_data = std::env::var_os("APPDATA").ok_or("找不到 %APPDATA%")?;
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let program_dir = program.parent().ok_or("找不到執行檔的位置")?;
    Options::parse(
        std::env::args().skip(1),
        &PathBuf::from(app_data),
        program_dir,
    )
}

fn open(app: &mut App, options: Options, instance: Instance) -> Result<(), Box<dyn Error>> {
    // 測試用的資料夾不能更改電腦的開機啟動
    let program = if options.is_isolated() {
        None
    } else {
        Some(std::env::current_exe()?)
    };
    app.manage(Scenery::new(&options.data));
    let picker = Arc::new(SystemPicker(app.handle().clone()));
    let hub = tauri::async_runtime::block_on(async {
        let data = options.data.clone();
        let hub = Hub::start(Config {
            plugins: plugins::builtin(&options.plugins, options.matrix_port),
            data: options.data,
            timing: Timing::default(),
            recheck: RECHECK,
            picker,
        })?;
        pipe::start(&hub, &data);
        std::io::Result::Ok(hub)
    })?;
    let place = hub.window();
    app.manage(Bridge::new(hub));
    app.manage(Desktop::new(!options.starts_in_tray));

    let config = app
        .config()
        .app
        .windows
        .first()
        .ok_or("tauri.conf.json 沒有定義視窗")?
        .clone();
    let mut builder = WebviewWindowBuilder::from_config(app.handle(), &config)?;
    if let Some(dir) = options.webview {
        builder = builder.data_directory(dir);
    }
    let window = browser::restrict(builder).build()?;
    browser::limit_context_menu(&window)?;
    window_frame::apply(window.hwnd()?)?;
    if let Some(place) = place {
        window_frame::restore(window.hwnd()?, place)?;
    }
    desktop::follow_settings(app.handle(), program.as_deref())?;
    if options.starts_in_tray {
        window.as_ref().hide()?;
    } else {
        desktop::show_when_ready(app.handle(), place.is_some_and(|place| place.maximized));
    }

    let handle = app.handle().clone();
    instance.on_open(move || desktop::open(&handle));
    app.manage(instance);
    Ok(())
}
