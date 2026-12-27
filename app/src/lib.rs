//! SoundFader 主程式和視窗無關的部分，測試不必開視窗就能執行。
//!
//! - [`hub`]：把控制接口、插件管理員與存檔接起來。
//! - [`plugins`]：內建插件，以及和插件管理員之間的訊息轉換。
//! - [`listing`]：來源或群組第一次出現時，找出已經接通的路由。
//! - [`storage`]：設定、版面與狀態的存檔。
//! - [`options`]：啟動參數。
//! - [`pipe`]：其他程式透過具名管道使用控制接口。

pub mod hub;
pub mod listing;
pub mod options;
pub mod pipe;
pub mod plugins;
pub mod storage;
mod texts;
