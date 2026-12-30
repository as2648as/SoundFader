//! SoundFader 主程式和視窗無關的部分，測試不必開視窗就能執行。
//!
//! - [`external`]：外部插件的檔案。
//! - [`hub`]：把控制接口、插件管理員與存檔接起來。
//! - [`pick`]：請使用者選檔案。
//! - [`plugins`]：內建插件，以及和插件管理員之間的訊息轉換。
//! - [`listing`]：來源或群組第一次出現時，找出已經接通的路由。
//! - [`saver`]：所有檔案共用的存檔流程，在背景寫入。
//! - [`storage`]：設定、版面與狀態的檔案。
//! - [`modules`]：插件在畫面裡執行的檔案。
//! - [`options`]：啟動參數。
//! - [`page_watch`]：判斷畫面是不是停住了。
//! - [`update`]：更新用到的網路與安裝檔。
//! - [`autostart`]：開機啟動。
//! - [`backdrop`]：視窗背景的圖片處理。
//! - [`pipe`]：其他程式透過具名管道使用控制接口。

pub mod autostart;
pub mod backdrop;
pub mod external;
pub mod hub;
pub mod listing;
pub mod modules;
pub mod options;
pub mod page_watch;
pub mod pick;
pub mod pipe;
pub mod plugins;
mod saver;
pub mod storage;
mod texts;
pub mod update;
