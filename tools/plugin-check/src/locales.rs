//! 插件資料夾內的語言檔。

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use sf_protocol::Text;

/// 內建插件必須齊全的語言；`en` 也是所有插件的最低要求。
const BUILTIN_LOCALES: [&str; 4] = ["en", "zh-TW", "zh-CN", "ja"];

type Sentences = BTreeMap<String, String>;

pub struct Locales {
    /// 預設語言的句子
    default: Sentences,
}

impl Locales {
    /// 讀取所有語言檔並列出問題；沒有 `locales` 資料夾時回傳 `None`。
    pub fn load(dir: &Path, default: &str, builtin: bool) -> Option<(Self, Vec<String>)> {
        let mut problems = Vec::new();
        let mut files: BTreeMap<String, Sentences> = BTreeMap::new();
        for entry in fs::read_dir(dir.join("locales")).ok()?.flatten() {
            let path = entry.path();
            let (Some(name), Some("json")) = (
                path.file_stem().and_then(|name| name.to_str()),
                path.extension().and_then(|extension| extension.to_str()),
            ) else {
                continue;
            };
            let sentences = fs::read(&path)
                .map_err(|error| error.to_string())
                .and_then(|json| serde_json::from_slice(&json).map_err(|error| error.to_string()));
            match sentences {
                Ok(sentences) => {
                    files.insert(name.to_owned(), sentences);
                }
                Err(error) => problems.push(format!("{name}.json 無法讀取：{error}")),
            }
        }

        let mut required = BTreeSet::from(["en", default]);
        if builtin {
            required.extend(BUILTIN_LOCALES);
        }
        for locale in &required {
            if !files.contains_key(*locale) {
                problems.push(format!("缺少 {locale}.json"));
            }
        }
        let base = files.remove(default).unwrap_or_default();
        for (locale, sentences) in &files {
            // 內建插件每種語言都要齊全；外部插件缺字時會改用預設語言
            if builtin {
                for key in base.keys().filter(|key| !sentences.contains_key(*key)) {
                    problems.push(format!("{locale}.json 缺少「{key}」"));
                }
            }
            for (key, sentence) in sentences {
                match base.get(key) {
                    None => problems.push(format!("{default}.json 缺少「{key}」")),
                    Some(original) if placeholders(original) != placeholders(sentence) => {
                        problems.push(format!(
                            "{locale}.json「{key}」的參數和 {default}.json 不同"
                        ));
                    }
                    Some(_) => {}
                }
            }
        }
        Some((Self { default: base }, problems))
    }

    pub fn empty() -> Self {
        Self {
            default: Sentences::new(),
        }
    }

    /// 插件用到的文字代號有沒有對應的句子與參數。
    pub fn problem(&self, text: &Text) -> Option<String> {
        let key = &text.key;
        let Some(sentence) = self.default.get(key) else {
            return Some(format!("預設語言沒有「{key}」"));
        };
        let missing: Vec<&str> = placeholders(sentence)
            .into_iter()
            .filter(|name| !text.args.contains_key(*name))
            .collect();
        (!missing.is_empty()).then(|| format!("「{key}」沒有提供參數 {}", missing.join("、")))
    }
}

/// 句子裡 `{名稱}` 的名稱。
fn placeholders(sentence: &str) -> BTreeSet<&str> {
    sentence
        .split('{')
        .skip(1)
        .filter_map(|part| part.split_once('}'))
        .map(|(name, _)| name)
        .collect()
}
