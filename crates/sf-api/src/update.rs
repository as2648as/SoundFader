//! 更新用到的型別。什麼時候檢查、下載與安裝由 [`crate::Api`] 決定；網路與安裝檔由主程式處理。

use serde::{Deserialize, Serialize};

use crate::Say;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdateMode {
    /// 提示有新版，使用者按了才更新
    #[default]
    Ask,
    /// 自動下載，下次結束程式時安裝
    OnQuit,
    /// 自動下載，閒置時重新啟動
    Auto,
    /// 不自動檢查
    Off,
}

/// `settings.json` 裡和更新有關的內容，外部連線不能提案更改；
/// 只有更新方式例外，由 [`crate::Settings::update_mode`] 改變。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateFile {
    pub mode: UpdateMode,
    /// 使用者選擇略過的版本
    pub skipped: Option<String>,
    /// 已經提示過的版本，不再跳出
    pub announced: Option<String>,
    /// 結束前正要安裝的版本；下次開啟時確認有沒有成功
    pub installing: Option<String>,
    /// 沒有安裝成功的版本；不再自動重試，避免一直重新啟動
    pub failed: Option<String>,
}

/// 執行中的程式能怎麼更新。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateSetup {
    pub version: String,
    /// 免安裝版不能，只能開啟下載頁
    pub can_install: bool,
    /// 開發版與測試時不自動檢查
    pub automatic: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// 更新內容，可能是空的
    pub notes: String,
    /// 還是測試版；同一版之後可能轉成正式版
    pub beta: bool,
}

impl Release {
    /// 顯示的版本，測試版會標示出來。
    pub(crate) fn say(&self) -> Say {
        if self.beta {
            Say::key("update.beta").with("version", self.version.as_str())
        } else {
            self.version.as_str().into()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateProblem {
    /// 連不上，或內容看不懂
    Unreachable,
    /// 還沒有任何發布
    NoRelease,
    /// 下載中斷
    Download,
    /// 簽章或版本不符
    Invalid,
}

impl UpdateProblem {
    pub(crate) fn say(self) -> Say {
        Say::key(match self {
            Self::Unreachable => "update.unreachable",
            Self::NoRelease => "update.noRelease",
            Self::Download => "update.interrupted",
            Self::Invalid => "update.invalid",
        })
    }
}

/// 主程式要做的事；結果用 [`crate::Api::update_event`] 交回來。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateAction {
    /// `beta` 是連測試版一起找
    Check {
        beta: bool,
    },
    Download,
    /// 停止下載，並丟掉找到與下載好的版本
    Discard,
    /// 走完平常的結束流程再安裝，完成後重新開啟。`quiet` 是使用者不在場，不顯示安裝進度
    Install {
        quiet: bool,
    },
    OpenPage,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateEvent {
    /// `None` 是已經是最新版本
    Checked(Result<Option<Release>, UpdateProblem>),
    /// 下載了百分之幾
    Progress(u8),
    /// 下載完成並核對過簽章
    Downloaded(Result<(), UpdateProblem>),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateView {
    pub mode: UpdateMode,
    /// 執行中的版本；主程式沒有提供更新功能時是 `None`
    pub current: Option<String>,
    pub can_install: bool,
    pub state: UpdateState,
    /// 有新版時才有
    pub version: Option<String>,
    /// 找到的新版是測試版
    pub beta: bool,
    pub notes: Option<String>,
    pub percent: Option<u8>,
    /// 上次檢查為什麼沒有結果。自動檢查的不必告訴使用者，所以 `state` 不會是 `failed`
    pub problem: Option<Say>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    Latest,
    Available,
    Downloading,
    /// 已經下載，等著安裝
    Ready,
    Installing,
    /// 使用者按了檢查卻沒有結果
    Failed,
}
