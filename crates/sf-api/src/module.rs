//! 插件在畫面裡執行的檔案。主程式提供檔案，畫面載入後回報裡面有什麼；核心只保管，不執行。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use sf_core::is_item_id;

use crate::ApiError;

const MAX_ITEMS: usize = 32;
/// 一個檔案回報的內容寫成 JSON 的長度
const MAX_SIZE: usize = 65536;

/// 主程式準備檔案的結果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleFile {
    /// 畫面可以載入了。每次提供的編號都不同，畫面才不會沿用舊的內容
    Ready(u64),
    Failed(ModuleProblem),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModuleProblem {
    /// 讀不到檔案
    Unreadable,
    /// 檔案不能執行，或內容不符合接口
    Invalid,
    /// 使用時畫面沒有回應，等使用者再試一次
    Stuck,
    /// 使用者選擇先不使用
    Skipped,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModuleState {
    #[default]
    Disabled,
    /// 等畫面載入
    Loading,
    Ready,
    Failed,
}

/// 檔案提供的一個項目，例如一種排法。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleItem {
    /// 「插件識別碼/代號」
    pub id: String,
    /// 語言 → 名稱
    pub name: BTreeMap<String, String>,
    /// 有哪些選項與可以選的值；內容由畫面檢查
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<Json>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ModuleView {
    pub state: ModuleState,
    pub load: Option<u64>,
    pub problem: Option<ModuleProblem>,
    pub items: Vec<ModuleItem>,
}

impl ModuleView {
    pub(crate) fn new(file: ModuleFile) -> Self {
        match file {
            ModuleFile::Ready(load) => Self {
                state: ModuleState::Loading,
                load: Some(load),
                ..Self::default()
            },
            ModuleFile::Failed(problem) => Self {
                state: ModuleState::Failed,
                problem: Some(problem),
                ..Self::default()
            },
        }
    }

    /// 畫面載入後的結果；`None` 是不能使用。
    pub(crate) fn report(
        &mut self,
        plugin: &str,
        items: Option<Vec<ModuleItem>>,
    ) -> Result<(), ApiError> {
        let Some(items) = items else {
            *self = Self::new(ModuleFile::Failed(ModuleProblem::Invalid));
            return Ok(());
        };
        let ids: BTreeSet<&String> = items.iter().map(|item| &item.id).collect();
        let is_own = |id: &str| {
            is_item_id(id) && id.split_once('/').is_some_and(|(owner, _)| owner == plugin)
        };
        if ids.len() != items.len() || !ids.into_iter().all(|id| is_own(id)) {
            return Err(ApiError::invalid("項目的識別碼不正確或重複"));
        }
        if items.len() > MAX_ITEMS || json!(items).to_string().len() > MAX_SIZE {
            return Err(ApiError::invalid("項目太多"));
        }
        self.state = ModuleState::Ready;
        self.items = items;
        Ok(())
    }
}
