use std::fmt;

use serde::{Deserialize, Serialize};

/// 插件提供的東西，寫成 `<插件>/<代號>`。插件識別碼不含斜線，代號可以包含任何字元。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Key {
    pub plugin: String,
    pub id: String,
}

impl Key {
    pub fn new(plugin: impl Into<String>, id: impl Into<String>) -> Self {
        Self {
            plugin: plugin.into(),
            id: id.into(),
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let (plugin, id) = text.split_once('/')?;
        (!plugin.is_empty() && !id.is_empty()).then(|| Self::new(plugin, id))
    }

    pub(crate) fn is(&self, plugin: &str, id: &str) -> bool {
        self.plugin == plugin && self.id == id
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.plugin, self.id)
    }
}

impl From<Key> for String {
    fn from(key: Key) -> Self {
        key.to_string()
    }
}

impl TryFrom<String> for Key {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        Self::parse(&text).ok_or_else(|| format!("「{text}」要寫成 <插件>/<代號>"))
    }
}
