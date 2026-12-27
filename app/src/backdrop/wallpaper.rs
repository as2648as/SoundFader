//! 桌布：只讀取，不寫入。依每個螢幕的範圍與填滿方式，合成和 Windows 顯示相同的圖。

use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

use serde::Serialize;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, RegNotifyChangeKeyValue,
    RegOpenKeyExW,
};
use windows::Win32::UI::Shell::{
    DWPOS_CENTER, DWPOS_FIT, DWPOS_SPAN, DWPOS_STRETCH, DWPOS_TILE, DesktopWallpaper,
    IDesktopWallpaper,
};
use windows::core::{PWSTR, Result, w};

use super::effect::{Frame, Look, render};
use super::picture::{Com, Picture, Source};

/// 更換桌布時會連續寫入好幾次，等它寫完。
const SETTLE: Duration = Duration::from_millis(400);
/// 和模擬頁相同的底色與壓暗比例。
const SHADE: [f32; 3] = [16.0, 19.0, 28.0];
const DIM: f32 = 0.8;

/// 一個螢幕在桌面上的範圍，單位是實際像素。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Screen {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fit {
    Center,
    Tile,
    Stretch,
    Contain,
    Fill,
    Span,
}

/// 每個螢幕的桌布與修改時間，用來判斷有沒有改變。
type Paper = Option<(PathBuf, Option<SystemTime>)>;

#[derive(Debug, PartialEq, Eq)]
struct Setup {
    screens: Vec<(Screen, Paper)>,
    fit: Fit,
    color: [u8; 3],
}

/// 目前的桌面。合成後的圖留著，調整模糊度時不必重做。
#[derive(Default)]
pub struct Desktop {
    setup: Option<Setup>,
    pictures: Vec<Option<Picture>>,
}

impl Desktop {
    /// 重新讀取桌布設定；沒有改變時沿用合成好的圖。
    pub fn refresh(&mut self) -> Result<()> {
        let setup = query()?;
        if self.setup.as_ref() != Some(&setup) {
            self.pictures = vec![None; setup.screens.len()];
            self.setup = Some(setup);
        }
        Ok(())
    }

    pub fn screens(&self) -> Vec<Screen> {
        let setup = self.setup.iter();
        setup
            .flat_map(|setup| setup.screens.iter().map(|(screen, _)| *screen))
            .collect()
    }

    pub fn has_wallpaper(&self) -> bool {
        let mut setup = self.setup.iter();
        setup.any(|setup| setup.screens.iter().any(|(_, paper)| paper.is_some()))
    }

    /// `blur` 是螢幕上的實際像素。沒有這個螢幕時是 `None`。
    pub fn render(&mut self, index: usize, blur: f32) -> Option<Frame> {
        let setup = self.setup.as_ref()?;
        let picture = self.pictures.get_mut(index)?;
        let picture = picture.get_or_insert_with(|| compose(setup, index));
        let look = Look {
            blur,
            saturation: 1.0,
            dim: DIM,
            shade: SHADE,
        };
        Some(render(picture, &look))
    }
}

fn query() -> Result<Setup> {
    let _com = Com::start();
    // SAFETY: COM 已經啟動；系統配置的文字讀完後才釋放。
    unsafe {
        let desktop: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let mut screens = Vec::new();
        for index in 0..desktop.GetMonitorDevicePathCount()? {
            let id = desktop.GetMonitorDevicePathAt(index)?;
            // 已拔除或停用的螢幕仍會列出，但取不到範圍
            if let Ok(area) = desktop.GetMonitorRECT(id)
                && area.right > area.left
            {
                let screen = Screen {
                    x: area.left,
                    y: area.top,
                    width: (area.right - area.left) as u32,
                    height: (area.bottom - area.top) as u32,
                };
                let path = desktop.GetWallpaper(id).map(take).unwrap_or_default();
                let paper = (!path.is_empty()).then(|| {
                    let modified = std::fs::metadata(&path).and_then(|file| file.modified());
                    (PathBuf::from(path), modified.ok())
                });
                screens.push((screen, paper));
            }
            CoTaskMemFree(Some(id.0.cast()));
        }
        let color = desktop.GetBackgroundColor()?.0;
        Ok(Setup {
            screens,
            fit: match desktop.GetPosition()? {
                DWPOS_CENTER => Fit::Center,
                DWPOS_TILE => Fit::Tile,
                DWPOS_STRETCH => Fit::Stretch,
                DWPOS_FIT => Fit::Contain,
                DWPOS_SPAN => Fit::Span,
                _ => Fit::Fill,
            },
            color: [color as u8, (color >> 8) as u8, (color >> 16) as u8],
        })
    }
}

/// 讀出系統配置的文字並釋放。
fn take(text: PWSTR) -> String {
    // SAFETY: 由 GetWallpaper 傳回，以 0 結尾，之後不再使用。
    unsafe {
        let copy = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0.cast()));
        copy
    }
}

fn compose(setup: &Setup, index: usize) -> Picture {
    let (screen, paper) = &setup.screens[index];
    let mut picture = Picture::filled(screen.width, screen.height, setup.color);
    if let Some((path, _)) = paper {
        let screens = setup.screens.iter().map(|(screen, _)| *screen);
        // 讀不到圖片時只顯示桌面的底色，和 Windows 相同
        let _ = draw(&mut picture, path, setup.fit, *screen, bounds(screens));
    }
    picture
}

/// 圖片在螢幕上的位置與大小，單位是像素。
#[derive(Clone, Copy, Debug, PartialEq)]
struct Area {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl From<Screen> for Area {
    fn from(screen: Screen) -> Self {
        Self {
            x: screen.x.into(),
            y: screen.y.into(),
            width: screen.width.into(),
            height: screen.height.into(),
        }
    }
}

/// 包含所有螢幕的範圍。
fn bounds(screens: impl Iterator<Item = Screen> + Clone) -> Area {
    let edge = |of: fn(Area) -> f64, pick: fn(f64, f64) -> f64| {
        let edges = screens.clone().map(|screen| of(screen.into()));
        edges.reduce(pick).unwrap_or_default()
    };
    let (left, top) = (edge(|area| area.x, f64::min), edge(|area| area.y, f64::min));
    Area {
        x: left,
        y: top,
        width: edge(|area| area.x + area.width, f64::max) - left,
        height: edge(|area| area.y + area.height, f64::max) - top,
    }
}

/// 規則由 Windows 11 實際顯示的桌布比對而得：
/// 「填滿」與「跨螢幕」上下超出時，上方裁掉 1/3、下方裁掉 2/3，不是置中。
fn place(fit: Fit, image: (f64, f64), screen: Area, all: Area) -> Area {
    let scaled = |scale: f64, within: Area, above: f64| {
        let (width, height) = (image.0 * scale, image.1 * scale);
        Area {
            x: (within.width - width) / 2.0,
            y: (within.height - height) * above,
            width,
            height,
        }
    };
    let ratios = |within: Area| (within.width / image.0, within.height / image.1);
    let cover = |within: Area| {
        let (x, y) = ratios(within);
        scaled(x.max(y), within, 1.0 / 3.0)
    };
    match fit {
        Fit::Center => scaled(1.0, screen, 0.5),
        // 從桌面原點連續鋪到所有螢幕，由 draw 重複
        Fit::Tile => Area {
            x: -screen.x.rem_euclid(image.0),
            y: -screen.y.rem_euclid(image.1),
            width: image.0,
            height: image.1,
        },
        Fit::Stretch => Area {
            x: 0.0,
            y: 0.0,
            ..screen
        },
        Fit::Contain => {
            let (x, y) = ratios(screen);
            scaled(x.min(y), screen, 0.5)
        }
        Fit::Fill => cover(screen),
        Fit::Span => {
            let area = cover(all);
            Area {
                x: area.x + all.x - screen.x,
                y: area.y + all.y - screen.y,
                ..area
            }
        }
    }
}

fn draw(picture: &mut Picture, path: &Path, fit: Fit, screen: Screen, all: Area) -> Result<()> {
    let source = Source::open(path)?;
    let size = (f64::from(source.width), f64::from(source.height));
    let area = place(fit, size, screen.into(), all);
    if fit == Fit::Tile {
        let tile = source.fit_within(u32::MAX)?;
        for y in (area.y as i64..i64::from(screen.height)).step_by(tile.height as usize) {
            for x in (area.x as i64..i64::from(screen.width)).step_by(tile.width as usize) {
                picture.paste(&tile, x, y);
            }
        }
        return Ok(());
    }
    // 只取落在螢幕內的部分再縮放，避免先放大整張圖
    let (left, top) = (area.x.max(0.0), area.y.max(0.0));
    let right = (area.x + area.width).min(screen.width.into());
    let bottom = (area.y + area.height).min(screen.height.into());
    if right <= left || bottom <= top {
        return Ok(());
    }
    let (across, down) = (size.0 / area.width, size.1 / area.height);
    let cut = |from: f64, to: f64, scale: f64, limit: u32| {
        let start = ((from * scale).round() as u32).min(limit - 1);
        let length = (((to - from) * scale).round() as u32).clamp(1, limit - start);
        (start, length)
    };
    let (x, width) = cut(left - area.x, right - area.x, across, source.width);
    let (y, height) = cut(top - area.y, bottom - area.y, down, source.height);
    let shown = |from: f64, to: f64| ((to - from).round() as u32).max(1);
    let part = source.region(
        [x, y, width, height],
        shown(left, right),
        shown(top, bottom),
    )?;
    picture.paste(&part, left.round() as i64, top.round() as i64);
    Ok(())
}

/// 桌布設定改變時執行 `changed`。
///
/// 個別設定螢幕的桌布時 Windows 不會通知視窗，只有登錄值會變。沒有變更時執行緒完全休眠。
pub fn watch(changed: impl Fn() + Send + 'static) {
    thread::spawn(move || {
        let mut key = HKEY::default();
        // SAFETY: 名稱是常數；key 開啟成功後一直使用到程式結束。
        unsafe {
            let name = w!("Control Panel\\Desktop");
            if RegOpenKeyExW(HKEY_CURRENT_USER, name, None, KEY_NOTIFY, &mut key).is_err() {
                return;
            }
            while RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_LAST_SET, None, false)
                .is_ok()
            {
                thread::sleep(SETTLE);
                changed();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn area(x: f64, y: f64, width: f64, height: f64) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    const MAIN: Area = area(0.0, 0.0, 2560.0, 1440.0);
    const SECOND: Area = area(2560.0, 0.0, 1920.0, 1080.0);
    const ALL: Area = area(0.0, 0.0, 4480.0, 1440.0);

    #[test]
    fn 各種填滿方式_位置和系統顯示的相同() {
        let square = (1000.0, 1000.0);
        for (fit, screen, image, expected) in [
            (
                Fit::Fill,
                MAIN,
                square,
                area(0.0, -1120.0 / 3.0, 2560.0, 2560.0),
            ),
            (Fit::Contain, MAIN, square, area(560.0, 0.0, 1440.0, 1440.0)),
            (
                Fit::Center,
                MAIN,
                square,
                area(780.0, 220.0, 1000.0, 1000.0),
            ),
            (Fit::Stretch, MAIN, square, area(0.0, 0.0, 2560.0, 1440.0)),
            // 平鋪與跨螢幕都接著前一個螢幕
            (
                Fit::Tile,
                SECOND,
                (700.0, 500.0),
                area(-460.0, 0.0, 700.0, 500.0),
            ),
            (
                Fit::Span,
                SECOND,
                (4480.0, 1440.0),
                area(-2560.0, 0.0, 4480.0, 1440.0),
            ),
        ] {
            let placed = place(fit, image, screen, ALL);
            for (a, b) in [
                (placed.x, expected.x),
                (placed.y, expected.y),
                (placed.width, expected.width),
                (placed.height, expected.height),
            ] {
                assert!((a - b).abs() < 0.001, "{fit:?} {placed:?}");
            }
        }
    }

    #[test]
    fn 螢幕在主螢幕左邊_跨螢幕仍從最左邊開始() {
        let left = Screen {
            x: -1920,
            y: -200,
            width: 1920,
            height: 1080,
        };
        let main = Screen {
            x: 0,
            y: 0,
            width: 2560,
            height: 1440,
        };
        let all = bounds([main, left].into_iter());
        assert_eq!(all, area(-1920.0, -200.0, 4480.0, 1640.0));
        let image = (4480.0, 1640.0);
        assert_eq!(place(Fit::Span, image, left.into(), all).x, 0.0);
        assert_eq!(place(Fit::Span, image, main.into(), all).x, -1920.0);
    }

    /// 左半紅、右半藍的 BMP。
    fn two_colors(width: u32, height: u32) -> Vec<u8> {
        let stride = (width * 3).next_multiple_of(4);
        let mut file = Vec::new();
        file.extend(b"BM");
        file.extend((54 + stride * height).to_le_bytes());
        file.extend([0; 4]);
        file.extend(54_u32.to_le_bytes());
        file.extend(40_u32.to_le_bytes());
        file.extend(width.to_le_bytes());
        file.extend(height.to_le_bytes());
        file.extend(1_u16.to_le_bytes());
        file.extend(24_u16.to_le_bytes());
        file.extend([0; 24]);
        for _ in 0..height {
            let start = file.len();
            for x in 0..width {
                // BMP 的順序是藍、綠、紅
                file.extend(if x < width / 2 {
                    [0, 0, 255]
                } else {
                    [255, 0, 0]
                });
            }
            file.resize(start + stride as usize, 0);
        }
        file
    }

    #[test]
    fn 讀取圖片檔_依填滿方式合成到螢幕() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/tmp/wallpaper");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("two");
        std::fs::write(&path, two_colors(200, 100)).unwrap();
        let screen = Screen {
            x: 0,
            y: 0,
            width: 400,
            height: 400,
        };
        const RED: [u8; 3] = [255, 0, 0];
        const BLUE: [u8; 3] = [0, 0, 255];
        const EMPTY: [u8; 3] = [1, 2, 3];
        for (fit, points) in [
            (
                Fit::Contain,
                [((200, 10), EMPTY), ((10, 200), RED), ((390, 200), BLUE)],
            ),
            (
                Fit::Fill,
                [((10, 10), RED), ((10, 390), RED), ((390, 390), BLUE)],
            ),
            (
                Fit::Center,
                [((99, 200), EMPTY), ((101, 200), RED), ((298, 200), BLUE)],
            ),
            (
                Fit::Tile,
                [((250, 350), RED), ((350, 350), BLUE), ((150, 10), BLUE)],
            ),
            (
                Fit::Stretch,
                [((10, 390), RED), ((390, 10), BLUE), ((190, 5), RED)],
            ),
        ] {
            let setup = Setup {
                screens: vec![(screen, Some((path.clone(), None)))],
                fit,
                color: EMPTY,
            };
            let picture = compose(&setup, 0);
            for ((x, y), expected) in points {
                let at = (y * 400 + x) * 3;
                assert_eq!(picture.pixels[at..at + 3], expected, "{fit:?} {x},{y}");
            }
        }
    }

    #[test]
    fn 圖片打不開_顯示桌面的底色() {
        let screen = Screen {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };
        let setup = Setup {
            screens: vec![(screen, Some((PathBuf::from("C:/no-such-file"), None)))],
            fit: Fit::Fill,
            color: [9, 8, 7],
        };
        assert_eq!(compose(&setup, 0), Picture::filled(4, 4, [9, 8, 7]));
    }
}
