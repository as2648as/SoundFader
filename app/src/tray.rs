//! 系統匣圖示與選單。

use sf_api::Language;
use tauri::menu::{Menu, MenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Result, Wry};
use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use windows::core::PWSTR;

const OPEN: &str = "open";
const QUIT: &str = "quit";

/// 要由程式一直保存，丟棄後圖示就會消失。
pub struct Tray(TrayIcon);

impl Tray {
    pub fn new(
        app: &AppHandle,
        language: Language,
        open: impl Fn(&AppHandle) + Clone + Send + Sync + 'static,
        quit: impl Fn(&AppHandle) + Send + Sync + 'static,
    ) -> Result<Self> {
        let open_from_menu = open.clone();
        let mut builder = TrayIconBuilder::new()
            .tooltip("SoundFader")
            .menu(&menu(app, language)?)
            .show_menu_on_left_click(false)
            .on_menu_event(move |app, event| match event.id().as_ref() {
                OPEN => open_from_menu(app),
                QUIT => quit(app),
                _ => {}
            })
            .on_tray_icon_event(move |tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    open(tray.app_handle());
                }
            });
        if let Some(icon) = app.default_window_icon() {
            builder = builder.icon(icon.clone());
        }
        Ok(Self(builder.build(app)?))
    }

    pub fn set_language(&self, language: Language) -> Result<()> {
        self.0.set_menu(Some(menu(self.0.app_handle(), language)?))
    }
}

fn menu(app: &AppHandle, language: Language) -> Result<Menu<Wry>> {
    let [open, quit] = labels(language, &system_languages());
    MenuBuilder::new(app)
        .text(OPEN, open)
        .text(QUIT, quit)
        .build()
}

/// 介面還沒載入時就要顯示，所以這兩句不放在介面的語言檔。
fn labels(language: Language, system: &[String]) -> [&'static str; 2] {
    match language {
        Language::System => labels(system_language(system), &[]),
        Language::TraditionalChinese => ["開啟 SoundFader", "結束"],
        Language::SimplifiedChinese => ["打开 SoundFader", "退出"],
        Language::Japanese => ["SoundFader を開く", "終了"],
        Language::English => ["Open SoundFader", "Quit"],
    }
}

/// 把「跟隨系統」換成實際的語言。
pub fn resolve(language: Language) -> Language {
    match language {
        Language::System => system_language(&system_languages()),
        chosen => chosen,
    }
}

/// 規則和介面的 `systemLocale` 相同：依偏好順序找第一個支援的語言，都沒有時用英文。
fn system_language(system: &[String]) -> Language {
    let supported = system.iter().find_map(|name| {
        let name = name.to_ascii_lowercase();
        let mut parts = name.split('-');
        Some(match parts.next()? {
            "zh" if parts.any(|part| matches!(part, "hans" | "cn" | "sg")) => {
                Language::SimplifiedChinese
            }
            "zh" => Language::TraditionalChinese,
            "ja" => Language::Japanese,
            "en" => Language::English,
            _ => return None,
        })
    });
    supported.unwrap_or(Language::English)
}

fn system_languages() -> Vec<String> {
    let (mut count, mut length) = (0, 0);
    // SAFETY: 第一次只詢問長度；第二次的緩衝區就是這個長度。
    unsafe {
        let _ = GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut length);
        let mut names = vec![0; length as usize];
        let buffer = Some(PWSTR(names.as_mut_ptr()));
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, buffer, &mut length).is_err()
        {
            return Vec::new();
        }
        // 每個名稱以 0 結尾，最後再多一個 0
        String::from_utf16_lossy(&names)
            .split('\0')
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 跟隨系統語言_選單使用第一個支援的語言() {
        for (system, open) in [
            (&["zh-TW", "en-US"][..], "開啟 SoundFader"),
            (&["zh-Hans-CN"], "打开 SoundFader"),
            (&["fr-FR", "ja-JP"], "SoundFader を開く"),
            (&["fr-FR"], "Open SoundFader"),
        ] {
            let system: Vec<_> = system.iter().map(|name| (*name).to_owned()).collect();
            assert_eq!(labels(Language::System, &system)[0], open);
        }
    }
}
