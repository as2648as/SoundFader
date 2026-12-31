//! 寫進紀錄檔與診斷資料以前，拿掉個人內容。
//!
//! 路徑只留下最後一段，不必知道使用者把資料夾放在哪裡；其他要隱藏的文字換成 `***`。

use std::borrow::Cow;

const HIDDEN: &str = "***";

/// 要隱藏的文字，長的在前面，才不會只換掉其中一部分。
#[derive(Clone, Debug, Default)]
pub struct Private(Vec<String>);

impl Private {
    /// 目前的 Windows 使用者名稱，以及使用者資料夾的名稱；兩者可能不同。
    pub fn of_user() -> Self {
        let mut private = Self::default();
        private.hide(&std::env::var("USERNAME").unwrap_or_default());
        let home = std::env::var("USERPROFILE").unwrap_or_default();
        private.hide(home.rsplit(['\\', '/']).next().unwrap_or_default());
        private
    }

    pub fn hide(&mut self, word: &str) {
        let word = word.trim();
        if !word.is_empty() && !self.0.iter().any(|known| known == word) {
            self.0.push(word.to_owned());
            self.0.sort_by_key(|word| std::cmp::Reverse(word.len()));
        }
    }

    pub fn clean(&self, text: &str) -> String {
        let text = shorten_paths(text);
        let mut cleaned = String::with_capacity(text.len());
        let mut rest = &*text;
        let mut before = None;
        while let Some(next) = rest.chars().next() {
            let found = self.0.iter().find_map(|word| {
                let after = strip(rest, word)?;
                let is_whole = !is_joined(before, word.chars().next())
                    && !is_joined(word.chars().next_back(), after.chars().next());
                is_whole.then_some(after)
            });
            if let Some(after) = found {
                cleaned += HIDDEN;
                before = None;
                rest = after;
            } else {
                cleaned.push(next);
                before = Some(next);
                rest = &rest[next.len_utf8()..];
            }
        }
        cleaned
    }
}

/// 兩個字在同一個英文單字或數字裡；短的名稱才不會換掉別的字的一部分。
fn is_joined(a: Option<char>, b: Option<char>) -> bool {
    let is_part = |char: Option<char>| char.is_some_and(|char| char.is_ascii_alphanumeric());
    is_part(a) && is_part(b)
}

/// `text` 的開頭是 `word` 時，回傳後面的部分；不分大小寫。
fn strip<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let mut rest = text.chars();
    for expected in word.chars() {
        let char = rest.next()?;
        if char != expected && !char.to_lowercase().eq(expected.to_lowercase()) {
            return None;
        }
    }
    Some(rest.as_str())
}

/// 絕對路徑與網路路徑只留下最後一段，例如 `…\layout.json`。
fn shorten_paths(text: &str) -> Cow<'_, str> {
    let bytes = text.as_bytes();
    let (mut cleaned, mut kept, mut at) = (String::new(), 0, 0);
    while at < bytes.len() {
        if !starts_path(bytes, at) {
            at += 1;
            continue;
        }
        // 資料夾的名稱可以有空格與中文標點，分不出路徑後面的文字，所以算到不能用在名稱的字為止
        let root = at + 2;
        let is_end = |byte: &u8| {
            matches!(
                byte,
                b'"' | b'<' | b'>' | b'|' | b'?' | b'*' | b':' | b'\r' | b'\n'
            )
        };
        let end = bytes[root..].iter().position(is_end);
        let end = end.map_or(bytes.len(), |length| root + length);
        let last = bytes[at..end].iter().rposition(|byte| is_separator(*byte));
        // 開頭就有分隔符號，所以一定找得到
        let name = at + last.unwrap_or(0) + 1;
        cleaned += &text[kept..at];
        cleaned += "…\\";
        (kept, at) = (name, name);
    }
    if kept == 0 {
        return text.into();
    }
    cleaned += &text[kept..];
    cleaned.into()
}

fn is_separator(byte: u8) -> bool {
    matches!(byte, b'\\' | b'/')
}

/// `C:\…` 或 `\\伺服器\…`。網址的 `https://` 前面還有字母，不算磁碟。
fn starts_path(bytes: &[u8], at: usize) -> bool {
    let byte = |index: usize| bytes.get(index).copied().unwrap_or(b' ');
    let before = at.checked_sub(1).map_or(b' ', byte);
    let is_drive = byte(at).is_ascii_alphabetic()
        && !before.is_ascii_alphanumeric()
        && byte(at + 1) == b':'
        && is_separator(byte(at + 2));
    // `\\?\` 與 `\\.\` 後面是裝置，或另一個開頭
    let is_server = byte(at) == b'\\'
        && before != b'\\'
        && byte(at + 1) == b'\\'
        && !matches!(byte(at + 2), b'\\' | b'?' | b'.' | b' ' | b'"');
    is_drive || is_server
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn assert_cleaned(words: &[&str], cases: &[(&str, &str)]) {
        let mut private = Private::default();
        words.iter().for_each(|word| private.hide(word));
        for (text, cleaned) in cases {
            assert_eq!(private.clean(text), *cleaned);
        }
    }

    #[test]
    fn 絕對路徑_不論在哪個磁碟都只留下最後一段() {
        assert_cleaned(
            &[],
            &[
                (
                    r"存檔失敗：C:\Users\Amy Lin\AppData\layout.json",
                    r"存檔失敗：…\layout.json",
                ),
                (r#""E:/文件/Amy，Lin/a.txt": 5"#, r#""…\a.txt": 5"#),
                (r"C:\a\b.dll、D:\c\d.dll", r"…\b.dll、…\d.dll"),
                (
                    r#"{"command":"C:\\Users\\Amy\\x.exe"}"#,
                    r#"{"command":"…\x.exe"}"#,
                ),
                (r"\\?\C:\Users\Amy\x", r"\\?\…\x"),
                (r"\\nas\Amy\music\x.mp3", r"…\x.mp3"),
                (r"file:///C:/Users/Amy/x.js:3:14", r"file:///…\x.js:3:14"),
                (r"D:\", r"…\"),
            ],
        );
    }

    #[test]
    fn 不是絕對路徑的內容_維持原樣() {
        let same = |text| (text, text);
        assert_cleaned(
            &["Amy"],
            &[
                same("at http://tauri.localhost/assets/index.js:1:20"),
                same(r"panicked at app\src\hub.rs:10:5"),
                same("2026-12-31 10:20:30.123 [app] 已結束"),
                same(r"\\?\SWD#MMDEVAPI#{0.0.0}"),
                same(""),
            ],
        );
    }

    #[test]
    fn 要隱藏的文字_不分大小寫_只換掉完整的字() {
        assert_cleaned(
            &["Amy", "陳小美", "Amy Lin", " "],
            &[
                ("amy 的耳機、AMY-PC", "*** 的耳機、***-PC"),
                ("Amy Lin's Headphones", "***'s Headphones"),
                ("使用者陳小美的耳機", "使用者***的耳機"),
                ("amygdala、Amy2", "amygdala、Amy2"),
                (r"C:\Users\Amy", r"…\***"),
            ],
        );
    }
}
