//! SoundFader 主程式：建立視窗，並把視窗接到 [`soundfader_app::hub`]。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod instance;
mod window_frame;

use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;

use sf_host::Timing;
use soundfader_app::hub::{Config, Hub, RECHECK};
use soundfader_app::options::{Options, USAGE};
use soundfader_app::{pipe, plugins};
use tauri::{App, Manager, Webview, WebviewWindowBuilder, Window, WindowEvent};

use crate::bridge::Bridge;
use crate::instance::Instance;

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
        .invoke_handler(tauri::generate_handler![bridge::connect, bridge::send])
        .setup(move |app| open(app, options, instance))
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                close(window);
            }
            WindowEvent::Resized(_) => pause_when_minimized(window),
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
    let hub = tauri::async_runtime::block_on(async {
        let data = options.data.clone();
        let hub = Hub::start(Config {
            plugins: plugins::builtin(&options.plugins, options.matrix_port),
            data: options.data,
            timing: Timing::default(),
            recheck: RECHECK,
        })?;
        pipe::start(&hub, &data);
        std::io::Result::Ok(hub)
    })?;
    app.manage(Bridge::new(hub));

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
    let window = builder.build()?;
    window_frame::apply(window.hwnd()?)?;
    // 外框設定好才顯示，避免先看到直角
    window.show()?;

    instance.on_open(move || {
        let _ = window.unminimize();
        let _ = window.set_focus();
    });
    app.manage(instance);
    Ok(())
}

/// 最小化時一併隱藏網頁，畫面才知道可以停止更新音量表；WebView2 不會自己處理。
fn pause_when_minimized(window: &Window) {
    let Some(main) = window.app_handle().get_webview_window(window.label()) else {
        return;
    };
    let webview: &Webview = main.as_ref();
    let _ = if window.is_minimized().unwrap_or(false) {
        webview.hide()
    } else {
        webview.show()
    };
}

/// 視窗先消失，再等獨奏還原與存檔完成才結束。
fn close(window: &Window) {
    let app = window.app_handle().clone();
    if !app.state::<Instance>().close() {
        // 還在還原與存檔，第二次關閉不能讓程式提早結束
        return;
    }
    let _ = window.hide();
    tauri::async_runtime::spawn(async move {
        let hub = app.state::<Bridge>().hub.clone();
        hub.shutdown().await;
        app.exit(0);
    });
}
