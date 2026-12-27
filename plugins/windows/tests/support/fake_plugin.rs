//! 接上假 Windows 音效的插件，給檢查工具執行。

mod fake;

use std::sync::{Arc, Mutex};

use fake::{FakeAudio, FakeWindows};

fn main() -> std::io::Result<()> {
    sf_plugin_windows::worker::serve(|signals| {
        Ok(FakeAudio {
            windows: Arc::new(Mutex::new(FakeWindows::default())),
            signals,
        })
    })
}
