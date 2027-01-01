//! SoundFader 主程式和視窗無關的部分，測試不必開視窗就能執行。
//!
//! - [`diagnostics`]：匯出診斷資料。
//! - [`external`]：外部插件的檔案。
//! - [`hotkeys`]：在其他程式中也有效的快捷鍵。
//! - [`hub`]：把控制接口、插件管理員與存檔接起來。
//! - [`pick`]：請使用者選檔案。
//! - [`plugins`]：內建插件，以及和插件管理員之間的訊息轉換。
//! - `links`：每個插件的連線變化。
//! - [`report`]：主程式與畫面的錯誤寫進紀錄檔。
//! - [`running`]：執行中的程式。
//! - [`saver`]：所有檔案共用的存檔流程，在背景寫入。
//! - [`storage`]：設定、版面與狀態的檔案。
//! - [`modules`]：插件在畫面裡執行的檔案。
//! - [`options`]：啟動參數。
//! - [`page_watch`]：判斷畫面是不是停住了。
//! - [`tray_link`]：系統匣的連線，包含選單裡的按鈕與主要輸出的音量。
//! - [`update`]：更新用到的網路與安裝檔。
//! - [`autostart`]：開機啟動。
//! - [`backdrop`]：視窗背景的圖片處理。
//! - [`pipe`]：其他程式透過具名管道使用控制接口。
//! - [`usage`]：記錄記憶體與 CPU 用量。

pub mod autostart;
pub mod backdrop;
pub mod diagnostics;
pub mod external;
pub mod hotkeys;
pub mod hub;
mod links;
pub mod modules;
pub mod options;
pub mod page_watch;
pub mod pick;
pub mod pipe;
pub mod plugins;
pub mod report;
pub mod running;
mod saver;
pub mod storage;
mod texts;
pub mod tray_link;
pub mod update;
pub mod upgrade;
pub mod usage;
