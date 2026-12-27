//! 請使用者選檔案。視窗由主程式提供，測試換成固定的答案。

use std::path::PathBuf;

/// 等使用者選好才返回；取消時是 `None`。
pub trait Picker: Send + Sync {
    fn image(&self) -> Option<PathBuf>;
    fn folder(&self) -> Option<PathBuf>;
}
