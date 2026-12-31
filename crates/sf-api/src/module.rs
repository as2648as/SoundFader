//! 插件在畫面裡執行的檔案。主程式提供檔案，畫面載入後回報裡面有什麼；核心只保管，不執行。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use sf_core::is_item_id;

use sf_protocol::{Ability, Field, Languages, SettingValue};

use crate::{ApiError, Say};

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
    /// 有哪些選項與可以選的值，寫法和裝置的設定相同，另外可能有畫面才用到的欄位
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

fn fields(item: &ModuleItem) -> serde_json::Result<Vec<Field>> {
    item.options.iter().map(Field::deserialize).collect()
}

/// 目前的排法、樣式與小工具宣告的名稱與選項；停用或還沒載入的不在裡面。
#[derive(Clone, Debug, Default)]
pub(crate) struct Declared(BTreeMap<(Ability, String), DeclaredItem>);

#[derive(Clone, Debug)]
struct DeclaredItem {
    name: BTreeMap<String, String>,
    fields: Vec<Field>,
}

impl Declared {
    pub fn new<'a>(modules: impl Iterator<Item = (Ability, &'a ModuleView)>) -> Self {
        let items = modules.flat_map(|(ability, module)| {
            let items = module.items.iter();
            items.filter_map(move |item| {
                let declared = DeclaredItem {
                    name: item.name.clone(),
                    fields: fields(item).ok()?,
                };
                Some(((ability, item.id.clone()), declared))
            })
        });
        Self(items.collect())
    }

    fn fields(&self, ability: Ability, item: &str) -> Option<&[Field]> {
        let item = self.0.get(&(ability, item.to_owned()))?;
        Some(&item.fields)
    }

    /// 顯示的名稱；不知道，或沒有寫英文時是 `None`。
    pub fn name(&self, ability: Ability, item: &str) -> Option<Say> {
        let item = self.0.get(&(ability, item.to_owned()))?;
        let name = |language: &str| item.name.get(language).cloned();
        Some(Say::Languages(Languages {
            en: name("en")?,
            zh_tw: name("zh-TW"),
            zh_cn: name("zh-CN"),
            ja: name("ja"),
        }))
    }

    /// 選項的宣告；不知道時是 `None`。
    pub fn field(&self, ability: Ability, item: &str, option: &str) -> Option<&Field> {
        self.fields(ability, item)?
            .iter()
            .find(|field| field.id == option)
    }

    /// 這個選項可不可以改成這個值；不知道宣告時都可以。
    pub fn check(
        &self,
        ability: Ability,
        item: &str,
        option: &str,
        value: &Json,
    ) -> Result<(), ApiError> {
        let Some(fields) = self.fields(ability, item) else {
            return Ok(());
        };
        let field = fields.iter().find(|field| field.id == option);
        let field = field.ok_or_else(|| ApiError::invalid(format!("{item} 沒有選項 {option}")))?;
        let accepted = SettingValue::deserialize(value).is_ok_and(|value| field.accepts(&value));
        accepted.then_some(()).ok_or_else(|| {
            ApiError::invalid(format!(
                "{item} 的選項 {option} 不能是 {value}，請查看可以填的值"
            ))
        })
    }
}

impl Declared {
    /// 第一次使用 `to` 時的選項：代號和 `from` 相同，而且接受目前的值才沿用，其他用預設值。
    /// 沒改過的選項也算，否則從「預設直向」換到「預設橫向」時不會沿用。
    /// 不知道 `to` 有哪些選項時是 `None`。
    pub fn inherit(
        &self,
        ability: Ability,
        from: &str,
        saved: &BTreeMap<String, Json>,
        to: &str,
    ) -> Option<BTreeMap<String, Json>> {
        let own = |item: &str| self.fields(ability, item);
        let before = own(from);
        let read = |value: &Json| SettingValue::deserialize(value).ok();
        let shown = |id: &str| {
            // 不知道 `from` 的宣告時，只看得到改過的
            let Some(fields) = before else {
                return saved.get(id).cloned();
            };
            let field = fields.iter().find(|field| field.id == id)?;
            let is_valid = |value: &&Json| read(value).is_some_and(|value| field.accepts(&value));
            let saved = saved.get(id).filter(is_valid).cloned();
            Some(saved.unwrap_or_else(|| json!(field.default_value())))
        };
        let taken = own(to)?.iter().filter_map(|field| {
            let value = shown(&field.id)?;
            let is_changed = read(&value)
                .is_some_and(|value| field.accepts(&value) && value != field.default_value());
            is_changed.then(|| (field.id.clone(), value))
        });
        Some(taken.collect())
    }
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
        for item in &items {
            fields(item).map_err(ApiError::invalid)?;
        }
        if items.len() > MAX_ITEMS || json!(items).to_string().len() > MAX_SIZE {
            return Err(ApiError::invalid("項目太多"));
        }
        self.state = ModuleState::Ready;
        self.items = items;
        Ok(())
    }
}
