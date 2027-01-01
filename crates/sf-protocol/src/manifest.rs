use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Label;

/// 目前的協定版本。
pub const PROTOCOL_VERSION: &str = "0.2";

/// 插件提供的能力；一個插件可以同時有好幾種。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Ability {
    /// 控制其他軟體或裝置，是獨立執行的程式
    Device,
    /// 總覽的排法，在畫面裡執行
    Layouts,
    /// 推桿的樣式，在畫面裡執行
    Styles,
    /// 狀態列的小工具，在畫面裡執行
    Widgets,
}

/// `plugin.json` 的內容。至少要有 `run`、`layouts`、`styles` 或 `widgets`。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Manifest {
    /// 不會和別人重複的識別碼，例如 `com.example.obs-audio`；只能用小寫英文、數字、`-` 與 `.`
    pub id: String,
    /// 需要翻譯時寫成 `{ "key": "語言檔裡的代號" }`
    pub name: Label,
    pub version: String,
    /// 使用的協定版本，例如 `0.2`。有 `run` 時必填；沒有 `run` 時不使用協定，不必寫也不檢查
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocol: Option<String>,
    /// 裝置：第一個是插件資料夾內的執行檔，其餘是啟動參數
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub run: Vec<String>,
    /// 總覽的排法：插件資料夾內的一個 JavaScript 模組，寫法見 `docs/layout-plugins.md`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layouts: Option<String>,
    /// 推桿的樣式：插件資料夾內的一個 JavaScript 模組，寫法見 `docs/style-plugins.md`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub styles: Option<String>,
    /// 狀態列的小工具：插件資料夾內的一個 JavaScript 模組，寫法見 `docs/widget-plugins.md`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widgets: Option<String>,
    /// 控制的軟體，寫執行中程式名稱的開頭，例如 `["obs64"]`，不分大小寫。`SoundFader` 的內建插件使用：
    /// 有寫的不會自動啟用，看到軟體在執行時才問使用者要不要加入
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub detect: Vec<String>,
    /// 預設語言；目前的介面語言缺字時使用
    #[serde(default = "default_locale")]
    pub locale: String,
}

fn default_locale() -> String {
    "en".to_owned()
}

impl Manifest {
    /// 只檢查內容；`run` 與各個模組指向的檔案由插件管理員檢查。
    pub fn parse(json: &[u8]) -> Result<Self, String> {
        let manifest: Self = serde_json::from_slice(json).map_err(|error| error.to_string())?;
        if !is_valid_id(&manifest.id) {
            return Err(format!(
                "id「{}」要像 com.example.my-plugin，只能用小寫英文、數字、- 與 .",
                manifest.id
            ));
        }
        let name = match &manifest.name {
            Label::Literal(name) => name,
            Label::Text(text) => &text.key,
            Label::Languages(name) => &name.en,
        };
        for (field, value) in [("name", name), ("version", &manifest.version)] {
            if value.trim().is_empty() {
                return Err(format!("{field} 不能是空的"));
            }
        }
        if manifest.abilities().next().is_none() {
            return Err("run、layouts、styles 與 widgets 至少要有一個".to_owned());
        }
        if !manifest.run.is_empty() && manifest.protocol.is_none() {
            return Err("有 run 時要寫 protocol".to_owned());
        }
        if manifest.detect.iter().any(|name| name.trim().is_empty()) {
            return Err("detect 的程式名稱不能是空的".to_owned());
        }
        Ok(manifest)
    }

    pub fn abilities(&self) -> impl Iterator<Item = Ability> {
        let device = (!self.run.is_empty()).then_some(Ability::Device);
        device.into_iter().chain(self.modules().into_keys())
    }

    /// 在畫面裡執行的能力，以及各自的檔案。
    pub fn modules(&self) -> BTreeMap<Ability, &str> {
        [
            (Ability::Layouts, &self.layouts),
            (Ability::Styles, &self.styles),
            (Ability::Widgets, &self.widgets),
        ]
        .into_iter()
        .filter_map(|(ability, file)| Some((ability, file.as_deref()?)))
        .collect()
    }
}

/// 識別碼會用在檔名，所以限制字元與長度。
pub fn is_valid_id(id: &str) -> bool {
    id.len() <= 100
        && id.contains('.')
        && id.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-'))
        })
}

/// 0.x 是試行期，次版號不同就不相容；1.0 之後只看主版號。
pub fn is_compatible(protocol: &str) -> bool {
    fn parse(version: &str) -> Option<(u32, u32)> {
        let (major, minor) = version.split_once('.')?;
        Some((major.parse().ok()?, minor.parse().ok()?))
    }
    match (parse(protocol), parse(PROTOCOL_VERSION)) {
        (Some((major, minor)), Some((own_major, own_minor))) => {
            major == own_major && (major > 0 || minor == own_minor)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 試行期的次版號不同_不相容() {
        assert!(is_compatible("0.2"));
        assert!(!is_compatible("0.1"));
        assert!(!is_compatible("1.1"));
    }

    #[test]
    fn 沒有任何能力_拒絕_只有排法或樣式時可以沒有執行檔() {
        let json = |ability: &str| {
            format!(r#"{{"id":"a.b","name":"a","version":"1","protocol":"0.2"{ability}}}"#)
        };
        let abilities = |ability: &str| {
            let manifest = Manifest::parse(json(ability).as_bytes());
            manifest.map(|manifest| manifest.abilities().collect::<Vec<_>>())
        };
        assert!(abilities("").is_err());
        assert!(abilities(r#","run":[]"#).is_err());
        assert_eq!(
            abilities(r#","layouts":"layouts.js""#),
            Ok(vec![Ability::Layouts])
        );
        assert_eq!(
            abilities(r#","styles":"styles.js""#),
            Ok(vec![Ability::Styles])
        );
        assert_eq!(
            abilities(r#","widgets":"widgets.js""#),
            Ok(vec![Ability::Widgets])
        );
        assert_eq!(
            abilities(r#","run":["a.exe"],"styles":"styles.js","layouts":"layouts.js""#),
            Ok(vec![Ability::Device, Ability::Layouts, Ability::Styles])
        );
    }

    #[test]
    fn 有執行檔而沒有寫協定版本_拒絕() {
        let json = r#"{"id":"a.b","name":"a","version":"1","run":["a.exe"],"layouts":"a.js"}"#;
        assert!(Manifest::parse(json.as_bytes()).is_err());
    }

    #[test]
    fn 識別碼含有不能當檔名的字元_拒絕() {
        let json = |id: &str| {
            format!(r#"{{"id":"{id}","name":"a","version":"1","protocol":"0.2","run":["a.exe"]}}"#)
        };
        assert!(Manifest::parse(json("com.example.a-1").as_bytes()).is_ok());
        assert!(Manifest::parse(json("com.example/../a").as_bytes()).is_err());
    }
}
