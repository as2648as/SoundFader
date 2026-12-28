//! 開啟失敗時的說明。正式版沒有主控台，不說明的話使用者只會覺得沒有反應。

use std::error::Error;

use sf_api::Language;
use windows::Win32::UI::WindowsAndMessaging::{
    MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MessageBoxW,
};
use windows::core::HSTRING;

use crate::tray;

/// 上一次開啟的程式一直沒有完全結束。
#[derive(Debug)]
pub struct StillClosing(pub String);

impl std::fmt::Display for StillClosing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for StillClosing {}

/// 顯示原因，等使用者按下確定。
pub fn show(language: Language, error: &(dyn Error + 'static)) {
    eprintln!("SoundFader 無法開啟：{error}");
    let [title, closing, other] = texts(tray::resolve(language));
    let reason = if error.is::<StillClosing>() {
        closing
    } else {
        other
    };
    let text = HSTRING::from(format!("{reason}\n\n{error}"));
    let style = MB_OK | MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST;
    // SAFETY: 文字在呼叫期間有效。
    unsafe { MessageBoxW(None, &text, &HSTRING::from(title), style) };
}

fn texts(language: Language) -> [&'static str; 3] {
    match language {
        Language::TraditionalChinese => [
            "SoundFader 無法開啟",
            "上一次開啟的 SoundFader 還沒有完全結束。請稍等一下再開啟；仍然不行時，請重新登入 Windows。",
            "開啟時發生錯誤。請再試一次；仍然不行時，請重新登入 Windows。",
        ],
        Language::SimplifiedChinese => [
            "SoundFader 无法打开",
            "上一次打开的 SoundFader 还没有完全退出。请稍等一下再打开；仍然不行时，请重新登录 Windows。",
            "打开时发生错误。请再试一次；仍然不行时，请重新登录 Windows。",
        ],
        Language::Japanese => [
            "SoundFader を開けません",
            "前回の SoundFader がまだ終了していません。少し待ってから開き直してください。それでも開けない場合は、Windows にサインインし直してください。",
            "起動中にエラーが発生しました。もう一度お試しください。それでも開けない場合は、Windows にサインインし直してください。",
        ],
        Language::English | Language::System => [
            "SoundFader couldn't open",
            "The previous SoundFader hasn't fully closed yet. Wait a moment and open it again. If that doesn't help, sign out of Windows and back in.",
            "Something went wrong while opening. Try again. If that doesn't help, sign out of Windows and back in.",
        ],
    }
}
