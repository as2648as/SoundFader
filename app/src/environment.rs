//! 執行環境：每次開啟寫進紀錄檔，問題和環境有關時才看得出來。

use tauri::App;
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use windows::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, REG_VALUE_TYPE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
};
use windows::core::{PCWSTR, w};

use crate::tray;

/// 由 `build.rs` 寫入；不是從 Git 建置時是 `unknown`。
const COMMIT: &str = env!("SOUNDFADER_COMMIT");
/// Windows 11 的第一個組建；登錄檔裡的名稱仍寫 Windows 10。
const WINDOWS_11: u32 = 22000;

/// 有沒有用安裝檔安裝。打包安裝檔時才會寫進執行檔，免安裝版沒有。
pub fn is_installed() -> bool {
    bundle_type() == Some(BundleType::Nsis)
}

/// 每行一類。要在主執行緒呼叫。
pub fn describe(app: &App) -> String {
    let kind = if cfg!(debug_assertions) {
        "開發版"
    } else if is_installed() {
        "安裝版"
    } else {
        "免安裝版"
    };
    let webview = tauri::webview_version().unwrap_or_else(|error| format!("讀不到 ({error})"));
    let screens = app.available_monitors().unwrap_or_default();
    let screens = screens.iter().map(|screen| {
        let size = screen.size();
        let scale = screen.scale_factor() * 100.0;
        format!("{} × {} ({scale:.0}%)", size.width, size.height)
    });
    let screens: Vec<_> = screens.collect();
    format!(
        "SoundFader {} ({COMMIT})，{kind}\n{}，WebView2 {webview}，系統語言 {}\n{} 個螢幕：{}",
        app.package_info().version,
        windows_version(),
        tray::system_languages().join("、"),
        screens.len(),
        screens.join("、"),
    )
}

fn windows_version() -> String {
    let build = text(w!("CurrentBuildNumber")).unwrap_or_default();
    let name = match build.parse::<u32>() {
        Ok(number) if number >= WINDOWS_11 => "Windows 11",
        _ => "Windows 10",
    };
    let release = text(w!("DisplayVersion")).unwrap_or_default();
    let patch = number(w!("UBR")).unwrap_or_default();
    format!("{name} {release} ({build}.{patch})")
}

const VERSION: PCWSTR = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");

fn text(name: PCWSTR) -> Option<String> {
    let mut buffer = [0_u16; 64];
    let mut size = size_of_val(&buffer) as u32;
    // SAFETY: 緩衝區在呼叫期間有效，長度以位元組計算；系統保證以 0 結尾。
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            VERSION,
            name,
            RRF_RT_REG_SZ,
            None::<*mut REG_VALUE_TYPE>,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    result.ok().ok()?;
    let length = buffer.iter().position(|unit| *unit == 0)?;
    Some(String::from_utf16_lossy(&buffer[..length]))
}

fn number(name: PCWSTR) -> Option<u32> {
    let mut value = 0_u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: value 在呼叫期間有效，長度和型別相符。
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            VERSION,
            name,
            RRF_RT_REG_DWORD,
            None::<*mut REG_VALUE_TYPE>,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    };
    result.ok().ok()?;
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 讀得到這台電腦的系統版本() {
        let version = windows_version();
        let (name, build) = version.split_once(" (").unwrap();
        assert!(name.starts_with("Windows 1"), "{version}");
        let build = build.trim_end_matches(')').split_once('.').unwrap().0;
        assert!(build.parse::<u32>().unwrap() > 10_000, "{version}");
    }
}
