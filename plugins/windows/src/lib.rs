//! Windows 音效插件：每個播放裝置是一個群組，每個程式是一支推桿。
//!
//! - [`audio`]：規則需要的系統功能，可以換成假的。
//! - [`mixer`]：把裝置與程式整理成群組與推桿，並確認設定的結果。
//! - [`worker`]：接收要求與系統通知的執行緒。
//! - [`windows_audio`]：真的 Windows 音效。

pub mod audio;
pub mod mixer;
mod page;
pub mod windows_audio;
pub mod worker;
