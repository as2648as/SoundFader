use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sf_protocol::{Arg, Label, Languages, Text};

/// 要顯示的文字：原文，或由畫面翻譯的代號與參數。切換語言時不必重新產生。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Say {
    Raw(String),
    Key {
        key: String,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        args: BTreeMap<String, SayArg>,
        /// 有寫時用這個插件的語言檔，沒有時用 SoundFader 的
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plugin: Option<String>,
    },
    /// 插件直接寫出各種語言
    Languages(Languages),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SayArg {
    Number(f64),
    Say(Say),
}

impl Say {
    pub(crate) fn key(key: impl Into<String>) -> Self {
        Self::Key {
            key: key.into(),
            args: BTreeMap::new(),
            plugin: None,
        }
    }

    pub(crate) fn with(self, name: &str, value: impl Into<Say>) -> Self {
        self.arg(name, SayArg::Say(value.into()))
    }

    pub(crate) fn with_number(self, name: &str, value: f64) -> Self {
        self.arg(name, SayArg::Number(value))
    }

    fn arg(mut self, name: &str, value: SayArg) -> Self {
        if let Self::Key { args, .. } = &mut self {
            args.insert(name.to_owned(), value);
        }
        self
    }

    pub(crate) fn plugin_text(plugin: &str, text: &Text) -> Self {
        Self::Key {
            key: text.key.clone(),
            args: text
                .args
                .iter()
                .map(|(name, value)| {
                    let value = match value {
                        Arg::Number(number) => SayArg::Number(*number),
                        Arg::Text(text) => SayArg::Say(Self::Raw(text.clone())),
                    };
                    (name.clone(), value)
                })
                .collect(),
            plugin: Some(plugin.to_owned()),
        }
    }

    pub(crate) fn label(plugin: &str, label: &Label) -> Self {
        match label {
            Label::Literal(text) => Self::Raw(text.clone()),
            Label::Text(text) => Self::plugin_text(plugin, text),
            Label::Languages(languages) => Self::Languages(languages.clone()),
        }
    }
}

impl From<&str> for Say {
    fn from(text: &str) -> Self {
        Self::Raw(text.to_owned())
    }
}

impl From<String> for Say {
    fn from(text: String) -> Self {
        Self::Raw(text)
    }
}
