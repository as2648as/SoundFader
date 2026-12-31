//! 使用的語言和 SoundFader 視窗選的相同，名稱與句子才對得起來。

use serde_json::Value as Json;
use windows::Win32::Globalization::GetUserDefaultLocaleName;

/// 視窗目前使用的語言。
pub fn of(state: &Json) -> &str {
    match state["settings"]["language"].as_str() {
        None | Some("system") => system(),
        Some(language) => language,
    }
}

/// 視窗用的句子，直接讀介面的語言檔，不另外維護一份。
pub fn sentence(language: &str, key: &str) -> Option<&'static str> {
    macro_rules! texts {
        ($language:literal) => {
            [
                include_str!(concat!("../../../ui/i18n/", $language, ".ts")),
                include_str!(concat!("../../../ui/i18n/settings/", $language, ".ts")),
            ]
        };
    }
    let texts = match language {
        "zh-TW" => texts!("zh-TW"),
        "zh-CN" => texts!("zh-CN"),
        "ja" => texts!("ja"),
        "en" => texts!("en"),
        _ => return None,
    };
    // 每句一行：`  '代號': '句子',`，代號單純時沒有引號；句子裡有單引號時改用雙引號包住
    texts.into_iter().flat_map(str::lines).find_map(|line| {
        let (name, sentence) = line.trim_start().split_once(": ")?;
        let sentence = sentence.trim_end().strip_suffix(',')?;
        let quote = sentence
            .chars()
            .next()
            .filter(|c| matches!(c, '\'' | '"'))?;
        let is_found = name.trim_matches('\'') == key;
        is_found.then(|| sentence.strip_prefix(quote)?.strip_suffix(quote))?
    })
}

fn system() -> &'static str {
    let mut name = [0_u16; 85];
    // SAFETY: 緩衝區在呼叫期間有效，長度由切片提供。
    let length = unsafe { GetUserDefaultLocaleName(&mut name) };
    let length = usize::try_from(length).unwrap_or(0).saturating_sub(1);
    supported(&String::from_utf16_lossy(&name[..length]))
}

/// SoundFader 有的四種語言之一；其他語言用英文。
fn supported(locale: &str) -> &'static str {
    let locale = locale.to_lowercase();
    let has = |part: &str| locale.split('-').any(|other| other == part);
    match locale.split('-').next() {
        Some("zh") if ["hans", "cn", "sg"].into_iter().any(has) => "zh-CN",
        Some("zh") => "zh-TW",
        Some("ja") => "ja",
        _ => "en",
    }
}

#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]

    /// 說明變更會用到的句子；語言檔改了寫法時要發現。
    #[test]
    fn 變更的句子_四種語言都讀得到() {
        for language in ["zh-TW", "zh-CN", "ja", "en"] {
            for key in [
                "change.fader.add",
                "field.volume",
                "name.master",
                "target.missing",
                "master",
                "closeToTray",
            ] {
                let sentence = super::sentence(language, key).unwrap_or_default();
                assert!(
                    !sentence.is_empty() && !sentence.contains('\''),
                    "{language} {key}"
                );
            }
        }
    }

    #[test]
    fn 系統語言_換成支援的語言() {
        for (locale, expected) in [
            ("zh-TW", "zh-TW"),
            ("zh-Hans-SG", "zh-CN"),
            ("ja-JP", "ja"),
            ("fr-FR", "en"),
        ] {
            assert_eq!(super::supported(locale), expected);
        }
    }
}
