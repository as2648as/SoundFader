//! SoundFader 主程式：建立視窗，並把核心、控制接口與插件管理員接起來。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod window_frame;

use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let window = app
                .get_webview_window("main")
                .ok_or("tauri.conf.json 沒有定義 main 視窗")?;
            window_frame::apply(window.hwnd()?)?;
            // 外框設定好才顯示，避免先看到直角
            window.show()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("SoundFader 無法啟動");
}
