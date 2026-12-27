//! 插件的語言檔。

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

type Texts = BTreeMap<String, String>;

/// 目前語言的文字，缺少的用插件的預設語言補上。
pub fn load(dir: &Path, default: &str, language: &str) -> Result<Texts, String> {
    let mut texts = read(dir, default)?;
    texts.extend(read(dir, language)?);
    Ok(texts)
}

/// 沒有這個語言時是空的。
fn read(dir: &Path, language: &str) -> Result<Texts, String> {
    // 語言會成為檔名，不能指到其他資料夾
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
    if language.is_empty() || !language.bytes().all(is_plain) {
        return Err(format!("語言「{language}」不正確"));
    }
    match fs::read(dir.join(format!("{language}.json"))) {
        Ok(json) => serde_json::from_slice(&json).map_err(|error| format!("{language}：{error}")),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Texts::new()),
        Err(error) => Err(format!("{language}：{error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 目前語言缺少的文字_用預設語言補上() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/tmp/texts");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("en.json"), r#"{"a":"A","b":"B"}"#).unwrap();
        fs::write(dir.join("ja.json"), r#"{"a":"あ"}"#).unwrap();

        let texts = load(&dir, "en", "ja").unwrap();
        assert_eq!(texts["a"], "あ");
        assert_eq!(texts["b"], "B");
        assert_eq!(load(&dir, "en", "zh-TW").unwrap()["a"], "A");
        assert!(load(&dir, "en", "../en").is_err());
    }
}
