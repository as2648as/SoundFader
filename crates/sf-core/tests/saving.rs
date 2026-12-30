//! 存檔很慢時：靠還原紀錄才能恢復的調整要先存好才送出，其他調整不必一起等。
#![allow(non_snake_case)]

mod support;

use sf_core::{Function, Key, Until};
use support::*;

#[test]
fn 還原紀錄還沒存好_獨奏先不送出_其他推桿照常調整() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    desk.is_disk_paused = true;

    desk.solo(&mic, true);
    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(false));
    assert!(desk.core.is_waiting_for_save(MIXER));

    // 同一個插件、同一支推桿的音量也不必等
    for level in [-20.0, -21.0, -22.0] {
        desk.volume(&music, level);
        assert_eq!(*desk.value(MIXER, "music>main.left"), db(level));
    }
    desk.mute(&mic, true);
    assert_eq!(*desk.value(MIXER, "mic>main.mute"), on(true));
    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(false));

    desk.resume_disk();
    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(true));
    assert!(!desk.core.is_waiting_for_save(MIXER));
}

#[test]
fn 等存檔時再調整同一支推桿_存好後只送最後的值() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(Until::Press, vec![level_action(&mic, -20.0)]);
    desk.forget_sent();
    desk.is_disk_paused = true;

    desk.press(&pad);
    // 使用者自己調整後不再受按鈕影響，這也要先記下
    desk.volume(&mic, -5.0);
    desk.volume(&mic, -7.0);
    desk.save_one();
    assert_eq!(desk.sent(MIXER), []);

    desk.resume_disk();
    let sent: Vec<_> = desk.sent(MIXER).iter().map(|item| &item.value).collect();
    assert_eq!(sent, [&db(-7.0), &db(-7.0)]);
}

#[test]
fn 指令前的靜音在等存檔_指令與之後的調整依原本的順序送出() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    desk.add("music", "main");
    let command = Key::new(MIXER, "tap");
    let pad = desk.function(Function::sequence(vec![
        Function::command(command),
        Function::set(Until::Stay, vec![level_action(&mic, -20.0)]),
    ]));
    desk.forget_sent();
    desk.is_disk_paused = true;

    desk.solo(&mic, true);
    desk.press(&pad);
    assert_eq!(desk.software[MIXER].log, [""; 0]);

    desk.resume_disk();
    let log = &desk.software[MIXER].log;
    assert_eq!(log.len(), 4);
    assert!(log[0].starts_with("music>main.mute="), "{log:?}");
    assert_eq!(log[1], "tap");
    assert!(log[2].starts_with("mic>main.left="), "{log:?}");
}

#[test]
fn 還原紀錄存好前就解除獨奏_靜音沒有改變() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    desk.add("music", "main");
    desk.forget_sent();
    desk.is_disk_paused = true;

    desk.solo(&mic, true);
    desk.solo(&mic, false);
    desk.resume_disk();
    let sent = desk.sent(MIXER).iter();
    assert!(sent.into_iter().all(|item| item.value == on(false)));
    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(false));
    assert_eq!(desk.session.restore, []);
}
