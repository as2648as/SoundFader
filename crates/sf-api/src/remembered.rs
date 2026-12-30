//! 程式自己記得的事：說明過什麼、收合了哪裡，以及有沒有背景圖片。
//!
//! 和設定存在同一個檔案，但不是使用者在設定頁選的，所以不能用 `settings.update` 修改，也不能提案。

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// 第一次開啟的畫面，完成後才算看過。
const SETUP: &str = "setup";
/// 使用教學，看完或略過都算。
const TOUR: &str = "tour";
/// 第一次關閉視窗時，說明會留在系統匣。
const TRAY: &str = "tray";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Remembered {
    /// 看過的說明。之後新增的說明只要換一個代號；不認得的可能來自別的版本，原樣保留
    pub seen: BTreeSet<String>,
    /// 收合起來的區域，例如按鈕區
    pub folded: BTreeSet<String>,
    /// 複製到設定資料夾的背景圖片；只有主程式確認過檔案後才會改變
    pub image: Option<BackgroundImage>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackgroundImage {
    /// 原本的檔名，只用來顯示
    pub name: String,
}

impl Remembered {
    /// 已經用過的人，不必從頭設定與看教學。
    pub fn used() -> Self {
        Self {
            seen: BTreeSet::from([SETUP.to_owned(), TOUR.to_owned()]),
            ..Self::default()
        }
    }

    pub fn is_first_run(&self) -> bool {
        !self.seen.contains(SETUP)
    }

    pub(crate) fn finish_setup(&mut self) {
        self.seen.insert(SETUP.to_owned());
    }

    pub fn knows_tray(&self) -> bool {
        self.seen.contains(TRAY)
    }
}
