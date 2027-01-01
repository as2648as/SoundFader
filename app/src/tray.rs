//! 系統匣圖示與選單。

use std::sync::atomic::{AtomicBool, Ordering};

use sf_api::{Language, Say};
use sf_core::FLOOR_DB;
use sf_protocol::Db;
use soundfader_app::report;
use soundfader_app::tray_link::{Block, MainOutput, PadItem, TrayView};
use tauri::image::Image;
use tauri::menu::{
    CheckMenuItemBuilder, IsMenuItem, Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder,
};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Rect, Result, Wry};
use windows::Win32::Foundation::RECT;
use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use windows::core::PWSTR;

use crate::icon_wheel;

const ID: &str = "main";
const NAME: &str = "SoundFader";
/// Windows 的提示最多 127 個 UTF-16 字元。
const TIP: usize = 127;
const TOGGLE: &str = "toggle";
const PLAIN: &str = "plain";
const QUIT: &str = "quit";
/// 按鈕的項目是 `pad/<按鈕>/<選單的位置>`。
const PAD: &str = "pad/";
/// 正在靜音的紅點，和介面的 `--hot` 相同。
const MUTING: [u8; 4] = [0xff, 0x5d, 0x77, 0xff];

/// 選單、圖示與提示依這些決定。
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub language: Language,
    /// 有載入外部的排法、樣式或小工具，才需要先不使用它們的項目
    pub has_views: bool,
    pub view: TrayView,
}

/// 使用者在系統匣選的動作。
pub struct Actions {
    /// 顯示或隱藏視窗
    pub toggle: fn(&AppHandle),
    /// 點圖示，打開或收起小面板；另外傳入圖示在桌面上的範圍
    pub flyout: fn(&AppHandle, RECT),
    /// 滑鼠離開圖示，或按了右鍵
    pub away: fn(&AppHandle),
    pub press: fn(&AppHandle, &str, &[u64]),
    /// 在圖示上滾動滾輪，往上是正的
    pub turn: fn(&AppHandle, i32),
    /// 不使用外部的排法、樣式與小工具重新開啟
    pub reopen_plain: fn(&AppHandle),
    pub quit: fn(&AppHandle),
}

/// 要由程式一直保存，丟棄後圖示就會消失。
pub struct Tray {
    icon: TrayIcon,
    shown: Shown,
}

impl Tray {
    pub fn new(app: &AppHandle, shown: Shown, actions: Actions) -> Result<Self> {
        let clicks = Clicks::default();
        let wheel = app.clone();
        if let Err(error) = icon_wheel::listen(move |notches| (actions.turn)(&wheel, notches)) {
            report::error(&format!("無法接收圖示上的滾輪：{error}"));
        }
        let mut builder = TrayIconBuilder::with_id(ID)
            .tooltip(tip(&shown, &system_languages()))
            .menu(&menu(app, &shown)?)
            .show_menu_on_left_click(false)
            .on_menu_event(move |app, event| match event.id().as_ref() {
                TOGGLE => (actions.toggle)(app),
                PLAIN => (actions.reopen_plain)(app),
                QUIT => (actions.quit)(app),
                id => {
                    if let Some((pad, at)) = pad_of(id) {
                        (actions.press)(app, pad, &at);
                    }
                }
            })
            .on_tray_icon_event(move |tray, event| {
                let app = tray.app_handle();
                match &event {
                    TrayIconEvent::Enter { rect, .. } | TrayIconEvent::Move { rect, .. } => {
                        icon_wheel::enter(area(rect));
                    }
                    TrayIconEvent::Leave { .. } => {
                        icon_wheel::leave();
                        (actions.away)(app);
                    }
                    TrayIconEvent::Click {
                        button: MouseButton::Right,
                        ..
                    } => (actions.away)(app),
                    TrayIconEvent::Click { rect, .. } if clicks.is_new(&event) => {
                        (actions.flyout)(app, area(rect));
                    }
                    TrayIconEvent::DoubleClick { .. } => drop(clicks.is_new(&event)),
                    _ => {}
                }
            });
        if let Some(icon) = icon(app, shown.view.pads.is_muting) {
            builder = builder.icon(icon);
        }
        Ok(Self {
            icon: builder.build(app)?,
            shown,
        })
    }

    /// 圖示、提示與選單的內容有改變時才換掉。拖動推桿時音量一直改變，不能每次都重建選單。
    pub fn update(&mut self, shown: Shown) -> Result<()> {
        let app = self.icon.app_handle();
        let before = std::mem::replace(&mut self.shown, shown);
        let shown = &self.shown;
        let is_muting = shown.view.pads.is_muting;
        if is_muting != before.view.pads.is_muting {
            self.icon.set_icon(icon(app, is_muting))?;
        }
        let system = system_languages();
        let tip = tip(shown, &system);
        if tip != self::tip(&before, &system) {
            self.icon.set_tooltip(Some(tip))?;
        }
        let of_menu = |shown: &Shown| (shown.language, shown.has_views);
        if of_menu(shown) != of_menu(&before) || shown.view.pads != before.view.pads {
            self.icon.set_menu(Some(menu(app, shown)?))?;
        }
        Ok(())
    }
}

/// 圖示在桌面上的範圍；圖示還沒建立或系統沒有回報時是 `None`。
pub fn place(app: &AppHandle) -> Option<RECT> {
    let rect = app.tray_by_id(ID)?.rect().ok()??;
    Some(area(&rect))
}

/// 系統回報的範圍已經是實際像素。
fn area(rect: &Rect) -> RECT {
    let (at, size) = (
        rect.position.to_physical::<i32>(1.0),
        rect.size.to_physical::<i32>(1.0),
    );
    RECT {
        left: at.x,
        top: at.y,
        right: at.x + size.width,
        bottom: at.y + size.height,
    }
}

/// 指著圖示時的提示：程式名稱，以及主要輸出的名稱與音量。
fn tip(shown: &Shown, system: &[String]) -> String {
    let Some(MainOutput { name, db, is_muted }) = &shown.view.main else {
        return NAME.to_owned();
    };
    let language = match shown.language {
        Language::System => system_language(system),
        chosen => chosen,
    };
    let level = if *is_muted {
        Some(words(language, system).muted.to_owned())
    } else {
        db.map(level)
    };
    let tail = level.map_or_else(String::new, |level| format!(" · {level}"));
    let name = name.as_ref().and_then(|name| say(name, language));
    let Some(name) = name else {
        // 沒有名稱時只有音量
        return [NAME, tail.trim_start_matches(" · ")].join("\n");
    };
    let room = TIP - NAME.len() - 1 - tail.encode_utf16().count();
    format!("{NAME}\n{}{tail}", shorten(name, room))
}

/// 和介面的 `formatDb` 相同。
fn level(Db(db): Db) -> String {
    if db <= FLOOR_DB {
        "-∞ dB".to_owned()
    } else if db > 0.0 {
        format!("+{db:.1} dB")
    } else {
        format!("{db:.1} dB")
    }
}

/// 要用插件語言檔的名稱是 `None`；語言檔由介面讀取，這裡沒有。
fn say(text: &Say, language: Language) -> Option<&str> {
    match text {
        Say::Raw(text) => Some(text),
        Say::Languages(texts) => {
            let own = match language {
                Language::TraditionalChinese => &texts.zh_tw,
                Language::SimplifiedChinese => &texts.zh_cn,
                Language::Japanese => &texts.ja,
                Language::English | Language::System => &None,
            };
            Some(own.as_ref().unwrap_or(&texts.en))
        }
        Say::Key { .. } => None,
    }
}

/// 最多 `room` 個 UTF-16 字元，太長時最後是 `…`。
fn shorten(text: &str, room: usize) -> String {
    if text.encode_utf16().count() <= room {
        return text.to_owned();
    }
    let mut used = 1;
    let kept = text.chars().take_while(|letter| {
        used += letter.len_utf16();
        used <= room
    });
    kept.chain(['…']).collect()
}

/// 把滑鼠訊息整理成「點了一次」。
#[derive(Default)]
struct Clicks {
    is_second: AtomicBool,
}

impl Clicks {
    /// 連按兩下時，第二次放開也會送來；算成同一次，視窗才不會叫出後又馬上收起。
    fn is_new(&self, event: &TrayIconEvent) -> bool {
        match event {
            TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => {
                self.is_second.store(true, Ordering::Relaxed);
                false
            }
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } => !self.is_second.swap(false, Ordering::Relaxed),
            _ => false,
        }
    }
}

fn icon(app: &AppHandle, is_muting: bool) -> Option<Image<'static>> {
    let icon = app.default_window_icon()?;
    let (width, height) = (icon.width(), icon.height());
    let mut rgba = icon.rgba().to_vec();
    if is_muting {
        add_dot(&mut rgba, width, height);
    }
    Some(Image::new_owned(rgba, width, height))
}

/// 右下角的紅點，外面留一圈透明，才不會和圖示混在一起。
fn add_dot(rgba: &mut [u8], width: u32, height: u32) {
    let size = f64::from(width.min(height));
    let radius = size * 0.24;
    let (x, y) = (f64::from(width) - radius, f64::from(height) - radius);
    let pixels = rgba.as_chunks_mut::<4>().0.iter_mut().zip(0_u32..);
    for (pixel, index) in pixels {
        let (dx, dy) = (
            f64::from(index % width) + 0.5 - x,
            f64::from(index / width) + 0.5 - y,
        );
        let distance = dx.hypot(dy);
        if distance <= radius {
            *pixel = MUTING;
        } else if distance <= radius + size * 0.06 {
            *pixel = [0; 4];
        }
    }
}

fn pad_of(id: &str) -> Option<(&str, Vec<u64>)> {
    let (pad, at) = id.strip_prefix(PAD)?.split_once('/')?;
    let at = at.split('.').filter(|step| !step.is_empty());
    Some((
        pad,
        at.map(str::parse)
            .collect::<std::result::Result<_, _>>()
            .ok()?,
    ))
}

/// 選單的一行；`inside` 有內容時是子選單。
#[derive(Clone, Debug, PartialEq, Eq)]
struct Line {
    id: String,
    text: String,
    is_enabled: bool,
    is_checked: bool,
    inside: Vec<Line>,
}

impl Line {
    fn new(id: &str, text: &str) -> Self {
        Self {
            id: id.to_owned(),
            text: text.to_owned(),
            is_enabled: true,
            is_checked: false,
            inside: Vec::new(),
        }
    }
}

fn menu(app: &AppHandle, shown: &Shown) -> Result<Menu<Wry>> {
    let mut menu = MenuBuilder::new(app);
    for (index, section) in sections(shown, &system_languages()).iter().enumerate() {
        if index > 0 {
            menu = menu.separator();
        }
        for line in section {
            menu = menu.item(build(app, line)?.as_ref());
        }
    }
    menu.build()
}

fn build(app: &AppHandle, line: &Line) -> Result<Box<dyn IsMenuItem<Wry>>> {
    // `&` 在選單裡是快速鍵的記號，定位字元之後是快捷鍵的說明
    let text = line.text.replace('&', "&&").replace(char::is_control, " ");
    if !line.inside.is_empty() {
        let mut submenu = SubmenuBuilder::new(app, text).enabled(line.is_enabled);
        for line in &line.inside {
            submenu = submenu.item(build(app, line)?.as_ref());
        }
        return Ok(Box::new(submenu.build()?));
    }
    Ok(if line.is_checked {
        let item = CheckMenuItemBuilder::with_id(&line.id, text).checked(true);
        Box::new(item.enabled(line.is_enabled).build(app)?)
    } else {
        let item = MenuItemBuilder::with_id(&line.id, text);
        Box::new(item.enabled(line.is_enabled).build(app)?)
    })
}

/// 介面還沒載入或停住時也要顯示，所以這幾句不放在介面的語言檔。
struct Words {
    toggle: &'static str,
    plain: &'static str,
    quit: &'static str,
    untitled: &'static str,
    hold: &'static str,
    window: &'static str,
    muted: &'static str,
}

fn words(language: Language, system: &[String]) -> Words {
    match language {
        Language::System => words(system_language(system), &[]),
        Language::TraditionalChinese => Words {
            toggle: "顯示或隱藏 SoundFader",
            plain: "不使用外部排法、樣式與小工具重新開啟",
            quit: "結束",
            untitled: "未命名",
            hold: "要按住",
            window: "要在視窗確認",
            muted: "靜音",
        },
        Language::SimplifiedChinese => Words {
            toggle: "显示或隐藏 SoundFader",
            plain: "不使用外部排法、样式与小工具重新打开",
            quit: "退出",
            untitled: "未命名",
            hold: "要按住",
            window: "要在窗口确认",
            muted: "静音",
        },
        Language::Japanese => Words {
            toggle: "SoundFader を表示または隠す",
            plain: "外部の配置・スタイル・ウィジェットを使わずに開き直す",
            quit: "終了",
            untitled: "名称未設定",
            hold: "押し続ける操作",
            window: "ウィンドウで確認",
            muted: "ミュート",
        },
        Language::English => Words {
            toggle: "Show or hide SoundFader",
            plain: "Reopen without external layouts, styles and widgets",
            quit: "Quit",
            untitled: "Untitled",
            hold: "press and hold",
            window: "confirm in the window",
            muted: "Muted",
        },
    }
}

/// 用分隔線隔開的每一段。
fn sections(shown: &Shown, system: &[String]) -> Vec<Vec<Line>> {
    let words = words(shown.language, system);
    let pads = shown
        .view
        .pads
        .items
        .iter()
        .map(|pad| pad_line(pad, &words));
    let plain = shown.has_views.then(|| Line::new(PLAIN, words.plain));
    let last = plain.into_iter().chain([Line::new(QUIT, words.quit)]);
    let mut sections = vec![
        vec![Line::new(TOGGLE, words.toggle)],
        pads.collect(),
        last.collect(),
    ];
    sections.retain(|section| !section.is_empty());
    sections
}

fn pad_line(pad: &PadItem, words: &Words) -> Line {
    let name = if pad.text.is_empty() {
        words.untitled
    } else {
        &pad.text
    };
    let reason = match pad.block {
        Some(Block::Hold) => Some(words.hold),
        Some(Block::Window) => Some(words.window),
        Some(Block::Unavailable) | None => None,
    };
    let at: Vec<_> = pad.at.iter().map(u64::to_string).collect();
    Line {
        id: format!("{PAD}{}/{}", pad.pad, at.join(".")),
        text: reason.map_or_else(|| name.to_owned(), |reason| format!("{name} ({reason})")),
        is_enabled: pad.block.is_none(),
        is_checked: pad.is_on,
        inside: pad.picks.iter().map(|pick| pad_line(pick, words)).collect(),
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
    use sf_protocol::Languages;
    use soundfader_app::tray_link::Pads;

    use super::*;

    fn shown(language: Language) -> Shown {
        Shown {
            language,
            has_views: false,
            view: TrayView::default(),
        }
    }

    #[test]
    fn 跟隨系統語言_選單使用第一個支援的語言() {
        for (system, toggle) in [
            (&["zh-TW", "en-US"][..], "顯示或隱藏 SoundFader"),
            (&["zh-Hans-CN"], "显示或隐藏 SoundFader"),
            (&["fr-FR", "ja-JP"], "SoundFader を表示または隠す"),
            (&["fr-FR"], "Show or hide SoundFader"),
        ] {
            let system: Vec<_> = system.iter().map(|name| (*name).to_owned()).collect();
            let sections = sections(&shown(Language::System), &system);
            assert_eq!(sections[0], [Line::new(TOGGLE, toggle)]);
        }
    }

    #[test]
    fn 載入外部的排法或樣式時_選單才有先不使用它們的項目() {
        let ids = |has_views| {
            let shown = Shown {
                has_views,
                ..shown(Language::TraditionalChinese)
            };
            let lines = sections(&shown, &[]).into_iter().flatten();
            lines.map(|line| line.id).collect::<Vec<_>>()
        };
        assert_eq!(ids(false), [TOGGLE, QUIT]);
        assert_eq!(ids(true), [TOGGLE, PLAIN, QUIT]);
    }

    #[test]
    fn 選單裡的按鈕_不能按的變灰並寫出原因_選到的找得回是哪一項() {
        let pad = |text: &str, block| PadItem {
            pad: "p7".to_owned(),
            at: Vec::new(),
            text: text.to_owned(),
            is_on: false,
            block,
            picks: Vec::new(),
        };
        let mut choose = pad("", None);
        choose.picks = vec![PadItem {
            at: vec![1, 0],
            is_on: true,
            ..pad("夜間", Some(Block::Window))
        }];
        let shown = Shown {
            view: TrayView {
                pads: Pads {
                    items: vec![
                        pad("說話", Some(Block::Hold)),
                        pad("離線", Some(Block::Unavailable)),
                        choose,
                    ],
                    is_muting: false,
                },
                main: None,
            },
            ..shown(Language::TraditionalChinese)
        };
        let pads = &sections(&shown, &[])[1];
        let lines = pads.iter().chain(&pads[2].inside);
        let lines: Vec<_> = lines
            .map(|line| (line.text.as_str(), line.is_enabled))
            .collect();
        let expected = [
            ("說話 (要按住)", false),
            ("離線", false),
            ("未命名", true),
            ("夜間 (要在視窗確認)", false),
        ];
        assert_eq!(lines, expected);
        assert_eq!(pad_of(&pads[0].id), Some(("p7", vec![])));
        assert_eq!(pad_of(&pads[2].inside[0].id), Some(("p7", vec![1, 0])));
        assert_eq!(pad_of(QUIT), None);
    }

    /// 主要輸出是這個名稱與音量時的提示。
    fn tip_of(name: impl Into<Option<Say>>, db: f64, is_muted: bool, language: Language) -> String {
        let mut shown = shown(language);
        shown.view.main = Some(MainOutput {
            name: name.into(),
            db: Some(Db(db)),
            is_muted,
        });
        tip(&shown, &[])
    }

    #[test]
    fn 指著圖示_寫出主要輸出的名稱與音量_靜音時寫靜音() {
        let language = Language::TraditionalChinese;
        let speaker = || Say::Raw("喇叭".to_owned());
        for (db, text) in [
            (-12.0, "-12.0 dB"),
            (0.0, "0.0 dB"),
            (3.25, "+3.2 dB"),
            (f64::NEG_INFINITY, "-∞ dB"),
        ] {
            let expected = format!("SoundFader\n喇叭 · {text}");
            assert_eq!(tip_of(speaker(), db, false, language), expected);
        }
        let muted = tip_of(speaker(), -12.0, true, language);
        assert_eq!(muted, "SoundFader\n喇叭 · 靜音");
        assert_eq!(tip(&shown(language), &[]), "SoundFader");
    }

    #[test]
    fn 插件寫出各種語言的名稱_依介面的語言_沒有寫的用英文_不知道名稱時只有音量() {
        let name = || {
            Say::Languages(Languages {
                en: "Speakers".to_owned(),
                ja: Some("スピーカー".to_owned()),
                ..Languages::default()
            })
        };
        for (language, text) in [
            (Language::Japanese, "スピーカー"),
            (Language::TraditionalChinese, "Speakers"),
        ] {
            let expected = format!("SoundFader\n{text} · -3.0 dB");
            assert_eq!(tip_of(name(), -3.0, false, language), expected);
        }
        let unnamed = tip_of(None, -3.0, false, Language::English);
        assert_eq!(unnamed, "SoundFader\n-3.0 dB");
    }

    #[test]
    fn 輸出的名稱太長_縮短名稱並保留音量() {
        let name = Say::Raw("長".repeat(200));
        let tip = tip_of(name, -12.0, false, Language::English);
        assert_eq!(tip.encode_utf16().count(), TIP);
        assert!(tip.ends_with("長… · -12.0 dB"), "{tip}");
    }

    #[test]
    fn 圖示點一次算一次_連按兩下也算一次_右鍵不算() {
        let (position, rect) = (Default::default(), Default::default());
        let click = |button, button_state| TrayIconEvent::Click {
            id: "tray".into(),
            position,
            rect,
            button,
            button_state,
        };
        let double = || TrayIconEvent::DoubleClick {
            id: "tray".into(),
            position,
            rect,
            button: MouseButton::Left,
        };
        let down = || click(MouseButton::Left, MouseButtonState::Down);
        let up = || click(MouseButton::Left, MouseButtonState::Up);
        let count = |events: Vec<TrayIconEvent>| {
            let clicks = Clicks::default();
            events.iter().filter(|event| clicks.is_new(event)).count()
        };
        assert_eq!(count(vec![down(), up()]), 1);
        assert_eq!(count(vec![down(), up(), double(), up()]), 1);
        assert_eq!(count(vec![down(), up(), double(), up(), down(), up()]), 2);
        assert_eq!(
            count(vec![click(MouseButton::Right, MouseButtonState::Up)]),
            0
        );
    }

    #[test]
    fn 正在靜音_圖示右下角是紅點_左上角不變() {
        let mut rgba = [1, 2, 3, 255].repeat(32 * 32);
        add_dot(&mut rgba, 32, 32);
        let pixel = |x: usize, y: usize| &rgba[(y * 32 + x) * 4..][..4];
        assert_eq!(pixel(24, 24), MUTING);
        assert_eq!(pixel(8, 8), [1, 2, 3, 255]);
    }
}
