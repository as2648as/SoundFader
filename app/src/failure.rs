//! 開啟失敗時的說明。正式版沒有主控台，不說明的話使用者只會覺得沒有反應。

use std::error::Error;
use std::io;

use sf_api::Language;
use soundfader_app::report;
use soundfader_app::storage::Unreadable;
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
    report::error(&format!("SoundFader 無法開啟：{error}"));
    let [title, closing, unreadable, other] = texts(tray::resolve(language));
    let cause = error
        .downcast_ref::<io::Error>()
        .and_then(io::Error::get_ref);
    let reason = if error.is::<StillClosing>() {
        closing
    } else if cause.is_some_and(|cause| cause.is::<Unreadable>()) {
        unreadable
    } else {
        other
    };
    message(title, &format!("{reason}\n\n{error}"));
}

/// 畫面一直失敗，已經不再重新載入。等使用者按下確定。
pub fn show_page(language: Language) {
    let [title, text] = page_texts(tray::resolve(language));
    message(title, text);
}

fn message(title: &str, text: &str) {
    let style = MB_OK | MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST;
    // SAFETY: 文字在呼叫期間有效。
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(title), style) };
}

fn page_texts(language: Language) -> [&'static str; 2] {
    match language {
        Language::TraditionalChinese => [
            "SoundFader 的畫面無法顯示",
            "畫面連續發生問題，所以先縮到系統匣，音量維持目前的設定。從系統匣選「開啟 SoundFader」可以再試一次；仍然不行時，請重新登入 Windows。",
        ],
        Language::SimplifiedChinese => [
            "SoundFader 的界面无法显示",
            "界面连续出现问题，所以先缩到系统托盘，音量保持当前的设置。从系统托盘选择“打开 SoundFader”可以再试一次；仍然不行时，请重新登录 Windows。",
        ],
        Language::Japanese => [
            "SoundFader の画面を表示できません",
            "画面で問題が続いたため、システムトレイに格納しました。音量は現在の設定のままです。システムトレイの「SoundFader を開く」でもう一度試せます。それでも表示されない場合は、Windows にサインインし直してください。",
        ],
        Language::English | Language::System => [
            "SoundFader can't show its window",
            "The window kept failing, so SoundFader moved to the system tray. Volumes stay as they are. To try again, select Open SoundFader in the tray. If that doesn't help, sign out of Windows and back in.",
        ],
    }
}

fn texts(language: Language) -> [&'static str; 4] {
    match language {
        Language::TraditionalChinese => [
            "SoundFader 無法開啟",
            "上一次開啟的 SoundFader 還沒有完全結束。請稍等一下再開啟；仍然不行時，請重新登入 Windows。",
            "無法讀取設定檔，可能有其他程式正在使用。請稍後再開啟；仍然不行時，請確認檔案的權限。檔案的內容沒有變更。",
            "開啟時發生錯誤。請再試一次；仍然不行時，請重新登入 Windows。",
        ],
        Language::SimplifiedChinese => [
            "SoundFader 无法打开",
            "上一次打开的 SoundFader 还没有完全退出。请稍等一下再打开；仍然不行时，请重新登录 Windows。",
            "无法读取设置文件，可能有其他程序正在使用。请稍后再打开；仍然不行时，请检查文件的权限。文件的内容没有更改。",
            "打开时发生错误。请再试一次；仍然不行时，请重新登录 Windows。",
        ],
        Language::Japanese => [
            "SoundFader を開けません",
            "前回の SoundFader がまだ終了していません。少し待ってから開き直してください。それでも開けない場合は、Windows にサインインし直してください。",
            "設定ファイルを読み込めません。ほかのアプリが使用している可能性があります。しばらくしてから開き直してください。それでも開けない場合は、ファイルのアクセス許可を確認してください。ファイルの内容は変更していません。",
            "起動中にエラーが発生しました。もう一度お試しください。それでも開けない場合は、Windows にサインインし直してください。",
        ],
        Language::English | Language::System => [
            "SoundFader couldn't open",
            "The previous SoundFader hasn't fully closed yet. Wait a moment and open it again. If that doesn't help, sign out of Windows and back in.",
            "The settings files couldn't be read. Another app may be using them. Wait a moment and open SoundFader again. If that doesn't help, check the file permissions. The files were not changed.",
            "Something went wrong while opening. Try again. If that doesn't help, sign out of Windows and back in.",
        ],
    }
}
