use serde::{Deserialize, Serialize};

/// 目前的協定版本。
pub const PROTOCOL_VERSION: &str = "0.1";

/// `plugin.json` 的內容。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Manifest {
    /// 不會和別人重複的識別碼，例如 `com.example.obs-audio`；只能用小寫英文、數字、`-` 與 `.`
    pub id: String,
    pub name: String,
    pub version: String,
    /// 使用的協定版本，例如 `0.1`
    pub protocol: String,
    /// 第一個是插件資料夾內的執行檔，其餘是啟動參數
    pub run: Vec<String>,
    /// 預設語言；目前的介面語言缺字時使用
    #[serde(default = "default_locale")]
    pub locale: String,
}

fn default_locale() -> String {
    "en".to_owned()
}

impl Manifest {
    /// 只檢查內容；`run` 指向的檔案由插件管理員檢查。
    pub fn parse(json: &[u8]) -> Result<Self, String> {
        let manifest: Self = serde_json::from_slice(json).map_err(|error| error.to_string())?;
        if !is_valid_id(&manifest.id) {
            return Err(format!(
                "id「{}」要像 com.example.my-plugin，只能用小寫英文、數字、- 與 .",
                manifest.id
            ));
        }
        for (field, value) in [("name", &manifest.name), ("version", &manifest.version)] {
            if value.trim().is_empty() {
                return Err(format!("{field} 不能是空的"));
            }
        }
        Ok(manifest)
    }
}

/// 識別碼會用在檔名，所以限制字元與長度。
fn is_valid_id(id: &str) -> bool {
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
        assert!(is_compatible("0.1"));
        assert!(!is_compatible("0.2"));
        assert!(!is_compatible("1.1"));
    }

    #[test]
    fn 識別碼含有不能當檔名的字元_拒絕() {
        let json = |id: &str| {
            format!(r#"{{"id":"{id}","name":"a","version":"1","protocol":"0.1","run":["a.exe"]}}"#)
        };
        assert!(Manifest::parse(json("com.example.a-1").as_bytes()).is_ok());
        assert!(Manifest::parse(json("com.example/../a").as_bytes()).is_err());
    }
}
