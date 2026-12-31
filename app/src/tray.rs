//! 系統匣圖示與選單。

use sf_api::Language;
use tauri::menu::{Menu, MenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Result, Wry};
use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use windows::core::PWSTR;

const OPEN: &str = "open";
const PLAIN: &str = "plain";
const QUIT: &str = "quit";

/// 選單的內容依這些決定。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub language: Language,
    /// 有載入外部的排法、樣式或小工具，才需要先不使用它們的項目
    pub has_views: bool,
}

/// 要由程式一直保存，丟棄後圖示就會消失。
pub struct Tray {
    icon: TrayIcon,
    shown: Shown,
}

impl Tray {
    /// `reopen_plain` 是不使用外部的排法、樣式與小工具重新開啟。
    pub fn new(
        app: &AppHandle,
        shown: Shown,
        open: impl Fn(&AppHandle) + Clone + Send + Sync + 'static,
        reopen_plain: impl Fn(&AppHandle) + Send + Sync + 'static,
        quit: impl Fn(&AppHandle) + Send + Sync + 'static,
    ) -> Result<Self> {
        let open_from_menu = open.clone();
        let mut builder = TrayIconBuilder::new()
            .tooltip("SoundFader")
            .menu(&menu(app, shown)?)
            .show_menu_on_left_click(false)
            .on_menu_event(move |app, event| match event.id().as_ref() {
                OPEN => open_from_menu(app),
                PLAIN => reopen_plain(app),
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
        Ok(Self {
            icon: builder.build(app)?,
            shown,
        })
    }

    /// 選單的內容有改變時才換掉。
    pub fn update(&mut self, shown: Shown) -> Result<()> {
        if shown != self.shown {
            self.icon
                .set_menu(Some(menu(self.icon.app_handle(), shown)?))?;
            self.shown = shown;
        }
        Ok(())
    }
}

fn menu(app: &AppHandle, shown: Shown) -> Result<Menu<Wry>> {
    let items = items(shown, &system_languages());
    let menu = MenuBuilder::new(app);
    items
        .into_iter()
        .fold(menu, |menu, (id, text)| menu.text(id, text))
        .build()
}

/// 介面還沒載入或停住時也要顯示，所以這幾句不放在介面的語言檔。
fn items(shown: Shown, system: &[String]) -> Vec<(&'static str, &'static str)> {
    let [open, plain, quit] = match shown.language {
        Language::System => {
            let language = system_language(system);
            return items(Shown { language, ..shown }, &[]);
        }
        Language::TraditionalChinese => [
            "開啟 SoundFader",
            "不使用外部排法、樣式與小工具重新開啟",
            "結束",
        ],
        Language::SimplifiedChinese => [
            "打开 SoundFader",
            "不使用外部排法、样式与小工具重新打开",
            "退出",
        ],
        Language::Japanese => [
            "SoundFader を開く",
            "外部の配置・スタイル・ウィジェットを使わずに開き直す",
            "終了",
        ],
        Language::English => [
            "Open SoundFader",
            "Reopen without external layouts, styles and widgets",
            "Quit",
        ],
    };
    let plain = shown.has_views.then_some((PLAIN, plain));
    [(OPEN, open)]
        .into_iter()
        .chain(plain)
        .chain([(QUIT, quit)])
        .collect()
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

pub fn system_languages() -> Vec<String> {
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
            let shown = Shown {
                language: Language::System,
                has_views: false,
            };
            assert_eq!(items(shown, &system)[0], (OPEN, open));
        }
    }

    #[test]
    fn 載入外部的排法或樣式時_選單才有先不使用它們的項目() {
        let ids = |has_views| {
            let shown = Shown {
                language: Language::TraditionalChinese,
                has_views,
            };
            let items = items(shown, &[]).into_iter();
            items.map(|(id, _)| id).collect::<Vec<_>>()
        };
        assert_eq!(ids(false), [OPEN, QUIT]);
        assert_eq!(ids(true), [OPEN, PLAIN, QUIT]);
    }
}
