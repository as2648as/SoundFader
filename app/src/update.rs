//! 更新用到的網路與安裝檔。由主程式提供，測試換成假的，不會真的執行安裝檔。

use std::pin::Pin;

use sf_api::{Release, UpdateProblem, UpdateSetup};

use crate::options::{SHOW, TRAY};

pub type Work<T> = Pin<Box<dyn Future<Output = Result<T, UpdateProblem>> + Send>>;

pub trait Updater: Send + Sync {
    fn setup(&self) -> UpdateSetup;
    /// 找比目前新的版本，取版本號最大的；沒有時是 `None`。`beta` 是也接受測試版。
    fn check(&self, beta: bool) -> Work<Option<Release>>;
    /// 下載上次檢查到的版本並核對簽章。`progress` 是完成的百分比。
    fn download(&self, progress: Box<dyn Fn(u8) + Send + Sync>) -> Work<()>;
    /// 丟掉找到與下載好的版本。還沒完成的下載由呼叫的人停止。
    fn discard(&self);
    /// 走完平常的結束流程，安裝後重新開啟。立即返回。
    fn restart(&self, quiet: bool);
    /// 開啟上次檢查到的版本的下載頁。
    fn open_page(&self);
}

/// 重新開啟自己時的參數：和這次相同，只有要不要顯示視窗依目前的狀態決定，不受設定影響。
pub fn restart_arguments(
    current: impl IntoIterator<Item = String>,
    is_hidden: bool,
) -> Vec<String> {
    let kept = current
        .into_iter()
        .filter(|argument| argument != TRAY && argument != SHOW);
    let start = if is_hidden { TRAY } else { SHOW };
    kept.chain([start.to_owned()]).collect()
}

/// 交給安裝檔的參數。`restart` 是安裝後重新開啟的參數，沒有時不開啟。
///
/// 開關由 Tauri 的 NSIS 範本定義：`/P` 只顯示進度、`/S` 完全不顯示、`/UPDATE` 保留捷徑與開機啟動。
pub fn installer_arguments(quiet: bool, restart: Option<&[String]>) -> String {
    let mut text = format!("{} /UPDATE", if quiet { "/S" } else { "/P" });
    if let Some(arguments) = restart {
        text += " /R /ARGS";
        for argument in arguments {
            text.push(' ');
            text += &quote(argument);
        }
    }
    text
}

/// 斜線也要加引號，否則 NSIS 會當成另一個開關。
fn quote(argument: &str) -> String {
    if !argument.is_empty() && !argument.contains([' ', '\t', '/']) {
        return argument.to_owned();
    }
    // 結尾的反斜線會把引號變成內容，要多寫一次
    let slashes = argument.len() - argument.trim_end_matches('\\').len();
    format!("\"{argument}{}\"", "\\".repeat(slashes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(arguments: &[&str]) -> Vec<String> {
        arguments.iter().map(|text| (*text).to_owned()).collect()
    }

    #[test]
    fn 更新後重新開啟_沿用參數_是否留在系統匣依目前的狀態() {
        let current = owned(&["--tray", "--matrix-port", "50123"]);
        assert_eq!(
            restart_arguments(current.clone(), false),
            ["--matrix-port", "50123", "--show"]
        );
        assert_eq!(
            restart_arguments(current, true),
            ["--matrix-port", "50123", "--tray"]
        );
    }

    #[test]
    fn 安裝參數_結束時安裝不重新開啟_自動更新不顯示畫面() {
        assert_eq!(installer_arguments(false, None), "/P /UPDATE");
        assert_eq!(
            installer_arguments(true, Some(&owned(&["--tray"]))),
            "/S /UPDATE /R /ARGS --tray"
        );
        assert_eq!(
            installer_arguments(false, Some(&owned(&["--data", "D:/a b", "C:\\x y\\"]))),
            r#"/P /UPDATE /R /ARGS --data "D:/a b" "C:\x y\\""#
        );
    }
}
