//! 在軟體裡一次改變整個群組時，由 SoundFader 計算的總推桿跟著變，而且不寫入軟體。
#![allow(non_snake_case)]

mod support;

use sf_core::{FaderPatch, Id, Lamp, Screen, Until};
use sf_protocol::Scope;
use support::*;

const MUTES: [&str; 3] = ["mic>main.mute", "music>main.mute", "web>main.mute"];

/// `main` 裡的三支推桿：mic -12、music -6、web -9，都沒有靜音。
struct Group {
    desk: Desk,
    master: Id,
    faders: [Id; 3],
}

impl Group {
    fn new() -> Self {
        let mut desk = Desk::new();
        desk.software
            .get_mut(MIXER)
            .unwrap()
            .values
            .insert("web>main.mute".to_owned(), on(false));
        desk.connect(MIXER);
        let faders = ["mic", "music", "web"].map(|source| desk.add(source, "main"));
        let master = desk.master(MIXER, "main");
        desk.forget_sent();
        Self {
            desk,
            master,
            faders,
        }
    }

    /// 已經在 SoundFader 按下總靜音。
    fn muted() -> Self {
        let mut group = Self::new();
        group.desk.mute(&group.master.clone(), true);
        assert_eq!(group.actual(), [true; 3]);
        group.desk.forget_sent();
        group
    }

    fn outside(&mut self, ids: &[&str], muted: bool) {
        self.desk.change_all(MIXER, ids, on(muted));
    }

    /// 總推桿與三支推桿自己的靜音。
    fn mutes(&self) -> (bool, [bool; 3]) {
        let own = self.faders.each_ref().map(|id| self.desk.muted(id));
        (self.desk.muted(&self.master), own)
    }

    fn shown(&self) -> (Option<f64>, [Option<f64>; 3]) {
        let own = self.faders.each_ref().map(|id| self.desk.shown(id));
        (self.desk.shown(&self.master), own)
    }

    fn actual(&self) -> [bool; 3] {
        MUTES.map(|id| *self.desk.value(MIXER, id) == on(true))
    }

    fn assert_nothing_sent(&self) {
        assert_eq!(self.desk.sent(MIXER), []);
    }
}

#[test]
fn 在軟體裡一次靜音整個群組_只有總靜音亮起_解除後恢復原本的靜音() {
    let mut group = Group::new();
    group.outside(&MUTES[..1], true);
    assert_eq!(group.mutes(), (false, [true, false, false]));
    group.outside(&MUTES, true);
    assert_eq!(group.mutes(), (true, [true, false, false]));
    group.assert_nothing_sent();

    group.desk.mute(&group.master.clone(), false);
    assert_eq!(group.actual(), [true, false, false]);
}

#[test]
fn 在軟體裡靜音一部分_還有聲音或只改一支時總靜音不變() {
    let mut group = Group::new();
    group.outside(&MUTES[..2], true);
    assert_eq!(group.mutes(), (false, [true, true, false]));
    // 整個群組都沒有聲音了，但只改了一支
    group.outside(&MUTES[2..], true);
    assert_eq!(group.mutes(), (false, [true; 3]));
    group.assert_nothing_sent();
}

#[test]
fn 總靜音時在軟體裡解除一支_總靜音熄滅_其他的改成自己靜音() {
    let mut group = Group::muted();
    group.outside(&MUTES[1..2], false);
    assert_eq!(group.mutes(), (false, [true, false, true]));
    group.assert_nothing_sent();

    group.desk.mute(&group.faders[0].clone(), false);
    assert_eq!(group.actual(), [false, false, true]);
}

#[test]
fn 總靜音時在軟體裡解除整個群組_全部解除() {
    let mut group = Group::muted();
    group.outside(&MUTES, false);
    assert_eq!(group.mutes(), (false, [false; 3]));
    group.assert_nothing_sent();
}

#[test]
fn 總靜音還沒全部確認就在軟體裡解除一支_還沒確認的維持靜音() {
    let mut group = Group::new();
    let software = group.desk.software.get_mut(MIXER).unwrap();
    software.stuck.insert("mic>main.mute".to_owned());
    group.desk.mute(&group.master.clone(), true);
    group.desk.forget_sent();
    group.outside(&MUTES[1..2], false);
    assert_eq!(group.mutes(), (false, [true, false, true]));
    group.assert_nothing_sent();
}

#[test]
fn 軟體不接受其中一支的總靜音_不當成在軟體裡解除() {
    let mut group = Group::new();
    let software = group.desk.software.get_mut(MIXER).unwrap();
    software.refused.insert("music>main.mute".to_owned());
    group.desk.mute(&group.master.clone(), true);
    assert!(group.mutes().0);
    assert_eq!(group.actual(), [true, false, true]);
}

#[test]
fn 重新連線與重新開啟時軟體已經解除_總靜音熄滅() {
    let mut group = Group::muted();
    group.desk.pause(MIXER);
    let software = group.desk.software.get_mut(MIXER).unwrap();
    for id in MUTES {
        software.values.insert(id.to_owned(), on(false));
    }
    software.paused = false;
    group.desk.event(MIXER, sf_core::PluginEvent::Restarting);
    group.desk.connect(MIXER);
    assert_eq!(group.mutes(), (false, [false; 3]));
    group.assert_nothing_sent();

    let mut group = Group::muted();
    let software = group.desk.software.get_mut(MIXER).unwrap();
    software.values.insert(MUTES[2].to_owned(), on(false));
    group.desk = group.desk.reopen();
    group.desk.connect(MIXER);
    assert_eq!(group.mutes(), (false, [true, true, false]));
    group.assert_nothing_sent();
}

#[test]
fn 開啟時軟體已經靜音整個群組_總靜音亮起() {
    let mut group = Group::new();
    let software = group.desk.software.get_mut(MIXER).unwrap();
    for id in MUTES {
        software.values.insert(id.to_owned(), on(true));
    }
    group.desk = group.desk.reopen();
    group.desk.connect(MIXER);
    assert_eq!(group.mutes(), (true, [false; 3]));
    group.assert_nothing_sent();
}

/// 獨奏留下的靜音要還原，不能當成在軟體裡靜音。
#[test]
fn 獨奏中異常結束後重新開啟_還原而不是亮起總靜音() {
    let mut group = Group::new();
    group.desk.solo(&group.faders[0].clone(), true);
    assert_eq!(group.actual(), [false, true, true]);
    group.desk = group.desk.reopen();
    group.desk.connect(MIXER);
    assert_eq!(group.mutes(), (false, [false; 3]));
    assert_eq!(group.actual(), [false; 3]);
}

#[test]
fn 獨奏中在軟體裡靜音獨奏的那一支_總靜音不變() {
    let mut group = Group::new();
    group.desk.solo(&group.faders[0].clone(), true);
    group.desk.forget_sent();
    group.outside(&MUTES[..1], true);
    assert_eq!(group.mutes(), (false, [true, false, false]));
    group.assert_nothing_sent();
}

#[test]
fn 按鈕造成的總靜音在軟體裡解除_按鈕不再生效() {
    let mut group = Group::new();
    let pad = group
        .desk
        .pad(Until::Press, vec![mute_action(&[&group.master])]);
    group.desk.press(&pad);
    assert_eq!(group.actual(), [true; 3]);
    group.desk.forget_sent();
    group.outside(&MUTES, false);
    assert_eq!(group.desk.core.pad(&pad).unwrap().lamp, Lamp::Off);
    assert_eq!(group.mutes(), (false, [false; 3]));
    group.assert_nothing_sent();
}

#[test]
fn 總靜音時接通新的路由_總靜音熄滅_其他的改成自己靜音() {
    let mut group = Group::muted();
    let software = group.desk.software.get_mut(MIXER).unwrap();
    for (kind, value) in [("left", db(-7.0)), ("right", db(-7.0)), ("mute", on(false))] {
        software.values.insert(format!("chat>main.{kind}"), value);
    }
    let chat = group.desk.find("chat", "main");
    assert_eq!(group.mutes(), (false, [true; 3]));
    assert!(!group.desk.muted(&chat));
    group.assert_nothing_sent();
}

#[test]
fn 總靜音時同一支多接通一個接孔_總靜音熄滅() {
    let mut group = Group::muted();
    let software = group.desk.software.get_mut(MIXER).unwrap();
    software
        .values
        .insert("music>main.third.mute".to_owned(), on(false));
    group.desk.relist(MIXER);
    assert_eq!(group.mutes(), (false, [true, false, true]));
    assert_eq!(group.actual(), [true; 3]);
    group.assert_nothing_sent();
}

#[test]
fn 總推桿在最底時在軟體裡調高一支_總推桿回到0dB_其他的在最底() {
    const SILENT: Option<f64> = Some(f64::NEG_INFINITY);
    let mut group = Group::new();
    group.desk.volume(&group.master.clone(), -100.0);
    assert_eq!(group.shown().0, SILENT);
    group.desk.forget_sent();
    let sides = ["music>main.left", "music>main.right"];
    group.desk.change_all(MIXER, &sides, db(-10.0));
    assert_eq!(group.shown(), (Some(0.0), [SILENT, Some(-10.0), SILENT]));
    group.assert_nothing_sent();
}

const MUSIC: [&str; 2] = ["music>main.left", "music>main.right"];
const WEB: [&str; 2] = ["web>main.left", "web>main.right"];

/// 總推桿不在 0 dB，還沒送出別的設定。
fn lowered(total: f64) -> Group {
    let mut group = Group::new();
    group.desk.volume(&group.master.clone(), total);
    group.desk.forget_sent();
    group
}

#[test]
fn 總推桿不在0dB時在軟體裡只調整一支_只動那一支() {
    let mut group = lowered(-20.0);
    group.desk.change_all(MIXER, &MUSIC, db(-10.0));
    assert_eq!(
        group.shown(),
        (Some(-20.0), [Some(-12.0), Some(10.0), Some(-9.0)])
    );
    group.assert_nothing_sent();
}

#[test]
fn 總推桿不在0dB時在軟體裡一次調整兩支_總推桿回到0dB_每一支顯示實際音量() {
    let mut group = lowered(-20.0);
    group
        .desk
        .change_all(MIXER, &[MUSIC, WEB].concat(), db(-10.0));
    assert_eq!(
        group.shown(),
        (Some(0.0), [Some(-32.0), Some(-10.0), Some(-10.0)])
    );
    group.assert_nothing_sent();
}

#[test]
fn 在軟體裡只調整一支但超過上限才表示得出來_總推桿回到0dB() {
    // 推桿的上限是 12 dB
    for (total, shown) in [
        (-20.0, (Some(-20.0), Some(12.0))),
        (-20.1, (Some(0.0), Some(-8.0))),
    ] {
        let mut group = lowered(total);
        group.desk.change_all(MIXER, &MUSIC, db(-8.0));
        let (master, [_, music, _]) = group.shown();
        assert_eq!((master, music), shown);
        group.assert_nothing_sent();
    }
}

#[test]
fn 重新連線與重新開啟時軟體改了兩支_總推桿回到0dB() {
    for reopens in [false, true] {
        let mut group = lowered(-20.0);
        group.desk.status(MIXER, sf_protocol::Connection::Offline);
        let software = group.desk.software.get_mut(MIXER).unwrap();
        for id in MUSIC.iter().chain(&WEB) {
            software.values.insert((*id).to_owned(), db(0.0));
        }
        if reopens {
            group.desk = group.desk.reopen();
        }
        group.desk.connect(MIXER);
        assert_eq!(
            group.shown(),
            (Some(0.0), [Some(-32.0), Some(0.0), Some(0.0)])
        );
        group.assert_nothing_sent();
    }
}

#[test]
fn 總推桿因為軟體改變回到0dB_未接通的推桿重新接通後不變大聲() {
    let mut group = lowered(-20.0);
    let mic = group.faders[0].clone();
    group.desk.unlink("mic>main");
    group
        .desk
        .change_all(MIXER, &[MUSIC, WEB].concat(), db(-10.0));
    assert_eq!(group.shown().0, Some(0.0));
    assert_eq!(group.desk.shown(&mic), Some(-32.0));
}

#[test]
fn 按鈕調低總推桿時在軟體裡調整兩支_按鈕不再生效() {
    let mut group = Group::new();
    let action = level_action(&group.master, -20.0);
    let pad = group.desk.pad(Until::Press, vec![action]);
    group.desk.press(&pad);
    group.desk.forget_sent();
    group
        .desk
        .change_all(MIXER, &[MUSIC, WEB].concat(), db(-10.0));
    assert_eq!(group.desk.core.pad(&pad).unwrap().lamp, Lamp::Off);
    assert_eq!(
        group.shown(),
        (Some(0.0), [Some(-32.0), Some(-10.0), Some(-10.0)])
    );
    group.assert_nothing_sent();
}

#[test]
fn 總推桿和其他推桿一樣可以隱藏與固定位置() {
    let Group {
        mut desk,
        master,
        faders: [mic, music, web],
    } = Group::new();
    let main = desk.group(MIXER, "main");
    let patch = |hidden, locked| FaderPatch {
        hidden,
        locked,
        ..FaderPatch::default()
    };
    desk.core
        .update_fader(ME, &master, patch(Some(true), None))
        .unwrap();
    assert!(desk.core.hidden(&master, Screen::Main));
    desk.core
        .update_fader(ME, &master, patch(Some(false), Some(true)))
        .unwrap();
    desk.core
        .order_faders(&main, &[web.clone(), music.clone(), mic.clone()])
        .unwrap();
    assert_eq!(
        desk.core.strip_order(&main, Screen::Main),
        [web, music, mic, master.clone()]
    );
    assert!(desk.core.remove_fader(&master).is_err());
    assert!(desk.core.set_solo(&master, true).is_err());
}

#[test]
fn 推桿都在最底時在軟體裡解除靜音_總靜音不變() {
    let mut group = Group::new();
    for fader in group.faders.clone() {
        group.desk.mute(&fader, true);
        group.desk.volume(&fader, -100.0);
    }
    group.outside(&MUTES, false);
    assert_eq!(group.mutes(), (false, [false; 3]));
}

#[test]
fn 獨奏時_軟體自己的總靜音不變() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let browser = desk.listed("browser");
    desk.solo(&browser, true);
    assert_eq!(*desk.value(APPS, "game.mute"), on(true));
    assert_eq!(*desk.value(APPS, "speakers.mute"), on(false));
    assert!(!desk.core.strip(&browser).silent);
}

/// 音量在最底的那一支沒有真的靜音，之後調高就會有聲音。
#[test]
fn 有一支只是音量在最底時在軟體裡靜音其他的_總靜音不變() {
    let mut group = Group::new();
    group.desk.volume(&group.faders[0].clone(), -100.0);
    group.outside(&MUTES[1..], true);
    assert_eq!(group.mutes(), (false, [false, true, true]));
}

/// 獨奏中在軟體裡解除的那一支，SoundFader 不會再靜音它；按下總靜音時仍要送出。
#[test]
fn 獨奏中有一支在軟體裡解除後按總靜音_全部靜音() {
    let mut group = Group::new();
    group.desk.solo(&group.faders[0].clone(), true);
    group.outside(&MUTES[1..2], false);
    assert_eq!(group.actual(), [false, false, true]);
    group.desk.mute(&group.master.clone(), true);
    assert_eq!(group.actual(), [true; 3]);
}

#[test]
fn 獨奏中有一支在軟體裡解除後_結束暫時取消總靜音的按鈕_全部靜音() {
    for until in [Until::Press, Until::Release] {
        let mut group = Group::muted();
        let unmute = mute_item(faders(&[&group.master]), false);
        let pad = group.desk.pad(until, vec![unmute]);
        group.desk.press(&pad);
        group.desk.solo(&group.faders[0].clone(), true);
        group.outside(&MUTES[1..2], false);
        assert_eq!(group.actual(), [false, false, true]);
        if until == Until::Press {
            group.desk.press(&pad);
        } else {
            group.desk.release(&pad);
        }
        assert!(group.mutes().0);
        assert_eq!(group.actual(), [true; 3]);
    }
}

/// 不能靜音的推桿，總靜音與獨奏時改成把音量降到最低。
#[test]
fn 獨奏中不能靜音的推桿在軟體裡調高後_結束暫時取消總靜音的按鈕_降到最低() {
    let mut group = Group::new();
    let software = group.desk.software.get_mut(MIXER).unwrap();
    software.values.remove(MUTES[1]);
    group.desk.relist(MIXER);
    group.desk.mute(&group.master.clone(), true);
    let unmute = mute_item(faders(&[&group.master]), false);
    let pad = group.desk.pad(Until::Press, vec![unmute]);
    group.desk.press(&pad);
    group.desk.solo(&group.faders[0].clone(), true);
    group.desk.change_all(MIXER, &MUSIC, db(-5.0));
    group.desk.press(&pad);
    assert!(group.desk.muted(&group.master));
    for id in MUSIC {
        assert_eq!(*group.desk.value(MIXER, id), db(f64::NEG_INFINITY));
    }
}

/// 結束程式時也會放開按住的按鈕。
#[test]
fn 獨奏中有一支在軟體裡解除後_按住取消總靜音時結束程式_全部靜音() {
    let mut group = Group::muted();
    let unmute = mute_item(faders(&[&group.master]), false);
    let pad = group.desk.pad(Until::Release, vec![unmute]);
    group.desk.press(&pad);
    group.desk.solo(&group.faders[0].clone(), true);
    group.outside(&MUTES[1..2], false);
    group.desk.core.release_temporary(None);
    group.desk.run();
    assert_eq!(group.actual(), [true; 3]);
}

#[test]
fn 屬於群組的選項_在總推桿上() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let scope = |id: &str| Scope::Group { id: id.to_owned() };
    let speakers = desk.master(APPS, "speakers");
    assert_eq!(desk.core.scope_strips(APPS, &scope("speakers")), [speakers]);
    assert_eq!(desk.core.scope_strips(APPS, &scope("headset")), [""; 0]);
}
