use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::is_default;

/// 文字代號與參數。句子放在插件的語言檔，切換語言時不必重新詢問插件。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Text {
    /// 語言檔裡的代號
    pub key: String,
    /// 填入句子中 `{名稱}` 的內容
    #[serde(default, skip_serializing_if = "is_default")]
    pub args: BTreeMap<String, Arg>,
}

impl Text {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            args: BTreeMap::new(),
        }
    }

    pub fn arg(mut self, name: impl Into<String>, value: impl Into<Arg>) -> Self {
        self.args.insert(name.into(), value.into());
        self
    }
}

/// 文字參數。數字由 SoundFader 依語言排版，所以不要先轉成文字。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum Arg {
    Number(f64),
    Text(String),
}

impl From<f64> for Arg {
    fn from(value: f64) -> Self {
        Arg::Number(value)
    }
}

impl From<&str> for Arg {
    fn from(value: &str) -> Self {
        Arg::Text(value.to_owned())
    }
}

impl From<String> for Arg {
    fn from(value: String) -> Self {
        Arg::Text(value)
    }
}

/// 直接寫出各種語言；沒有寫的語言改用英文。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Languages {
    pub en: String,
    #[serde(rename = "zh-TW", default, skip_serializing_if = "is_default")]
    pub zh_tw: Option<String>,
    #[serde(rename = "zh-CN", default, skip_serializing_if = "is_default")]
    pub zh_cn: Option<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub ja: Option<String>,
}

/// 名稱：軟體裡本來就有的名稱 (程式、裝置) 直接寫文字，其他用文字代號，或直接寫各種語言。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum Label {
    Literal(String),
    Text(Text),
    Languages(Languages),
}

impl Default for Label {
    fn default() -> Self {
        Label::Literal(String::new())
    }
}

impl From<&str> for Label {
    fn from(value: &str) -> Self {
        Label::Literal(value.to_owned())
    }
}

impl From<String> for Label {
    fn from(value: String) -> Self {
        Label::Literal(value)
    }
}

impl From<Text> for Label {
    fn from(value: Text) -> Self {
        Label::Text(value)
    }
}
