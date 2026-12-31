//! 請使用者選檔案，或開啟資料夾。視窗由主程式提供，測試換成固定的答案。

use std::io;
use std::path::{Path, PathBuf};

/// 等使用者選好才返回；取消時是 `None`。
pub trait Picker: Send + Sync {
    fn image(&self) -> Option<PathBuf>;
    fn folder(&self) -> Option<PathBuf>;
    /// 要存到哪裡；`name` 是建議的檔名。
    fn save(&self, name: &str) -> Option<PathBuf>;
    /// 用檔案總管開啟資料夾，不必等關閉。
    fn show(&self, folder: &Path) -> io::Result<()>;
}
