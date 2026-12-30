//! 插件訊息格式，以及寫插件用的共用程式。
//!
//! 插件只依賴這個 crate，不需要理解核心。寫插件從 [`plugin::serve`] 開始，
//! 完整說明見 `docs/plugin-development.md`。

mod catalog;
mod manifest;
mod message;
mod page;
pub mod plugin;
#[cfg(feature = "schema")]
mod schema;
mod text;
mod value;
pub mod wire;

pub use catalog::*;
pub use manifest::{Ability, Manifest, PROTOCOL_VERSION, is_compatible, is_valid_id};
pub use message::*;
pub use page::*;
#[cfg(feature = "schema")]
pub use schema::schema;
pub use text::{Arg, Label, Languages, Text};
pub use value::{Db, Value};

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// 讓開發說明裡的 Rust 範例跟著測試一起編譯，避免文件過期。
#[cfg(doctest)]
#[doc = include_str!("../../../docs/plugin-development.md")]
struct PluginDevelopmentGuide;
