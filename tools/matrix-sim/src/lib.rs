//! 假的 Matrix：依真機實測的行為回覆 VBAN-TEXT 指令，測試與開發都不必連到真的 Matrix。
//!
//! [`Matrix`] 只有規則，時間由呼叫端給，可以用虛擬時鐘測試；[`Server`] 才會開 UDP。

mod matrix;
mod server;

pub use matrix::{Device, Matrix, Slot};
pub use server::Server;

/// VBAN 封包的標頭長度，後面接指令或回覆的文字。
pub const HEADER_BYTES: usize = 28;

/// 一個封包最多放多少文字；更長的回覆會拆成多個封包。
pub const MAX_TEXT_BYTES: usize = 1436;
