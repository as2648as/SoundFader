//! 推桿：音量計算、讀回、獨奏與還原。
#![allow(non_snake_case)]

mod support;

use sf_core::{Error, Event, FaderPatch, Key, Screen};
use sf_protocol::{Availability, AvailabilityItem, Db, Fader, State, Text, Value};
use support::*;

#[test]
fn 推桿加總推桿超過上限_停在12dB且總推桿拉下後恢復() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let master = desk.master(MIXER, "main");

    desk.volume(&mic, 6.0);
    desk.volume(&master, 10.0);
    assert_eq!(*desk.value(MIXER, "mic>main.left"), db(12.0));
    assert_eq!(desk.shown(&mic), Some(6.0));

    desk.volume(&master, -4.0);
    assert_eq!(*desk.value(MIXER, "mic>main.left"), db(2.0));
}

#[test]
fn 左右聲道音量不同_一起移動並保留差距() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let music = desk.add("music", "main");
    assert_eq!(desk.shown(&music), Some(-6.0));

    desk.volume(&music, 0.0);
    assert_eq!(*desk.value(MIXER, "music>main.left"), db(0.0));
    assert_eq!(*desk.value(MIXER, "music>main.right"), db(-3.0));
}

#[test]
fn 音量拉到最底再拉回_左右差距不變() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let music = desk.add("music", "main");

    desk.volume(&music, -60.0);
    assert_eq!(
        *desk.value(MIXER, "music>main.left"),
        Value::Level(Db::SILENCE)
    );
    desk.volume(&music, -10.0);
    assert_eq!(*desk.value(MIXER, "music>main.right"), db(-13.0));
}

#[test]
fn 在軟體裡把音量拉到最底後由面板拉回_左右差距不變() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let music = desk.add("music", "main");
    let both = ["music>main.left", "music>main.right"];
    desk.change_all(MIXER, &both, Value::Level(Db::SILENCE));
    assert_eq!(desk.shown(&music), Some(f64::NEG_INFINITY));

    desk.volume(&music, -10.0);
    assert_eq!(*desk.value(MIXER, "music>main.right"), db(-13.0));
}

#[test]
fn 左右聲道先後在軟體裡拉到最底_由面板拉回後兩邊都有聲音() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let music = desk.add("music", "main");
    for id in ["music>main.left", "music>main.right"] {
        desk.change(MIXER, id, Value::Level(Db::SILENCE));
    }

    desk.volume(&music, -10.0);
    assert_eq!(*desk.value(MIXER, "music>main.left"), db(-10.0));
}

#[test]
fn 在軟體裡改音量_算到來源推桿且總推桿不動() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let master = desk.master(MIXER, "main");
    desk.volume(&master, -10.0);
    desk.forget_sent();

    desk.change(MIXER, "mic>main.left", db(-15.0));
    desk.change(MIXER, "mic>main.right", db(-15.0));

    assert_eq!(desk.shown(&mic), Some(-5.0));
    assert_eq!(desk.shown(&master), Some(-10.0));
    assert!(desk.sent(MIXER).is_empty());
}

#[test]
fn 送出後收到較舊的讀回值_推桿不跳動() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    desk.pause(MIXER);

    desk.volume(&mic, -3.0);
    desk.reads(MIXER, "mic>main.left", db(-12.0));
    desk.reads(MIXER, "mic>main.right", db(-12.0));
    assert_eq!(desk.shown(&mic), Some(-3.0));

    desk.resume(MIXER);
    desk.wait(1_000);
    assert_eq!(desk.shown(&mic), Some(-3.0));
}

#[test]
fn 快速靜音解除再獨奏_較早的讀回值不算完成_最後仍送出() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    desk.pause(MIXER);
    desk.mute(&music, true);
    desk.mute(&music, false);
    // 插件一次只處理一個設定：靜音完成後才送出解除，這時又因為獨奏要靜音
    desk.step(MIXER);
    desk.solo(&mic, true);

    // 第一次靜音的讀回值這時才到，和排隊中的值剛好相同
    desk.reads(MIXER, "music>main.mute", on(true));
    desk.resume(MIXER);

    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(true));
}

#[test]
fn 插件一直不回答_等候後推桿回到實際位置() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let software = desk.software.get_mut(MIXER).unwrap();
    software.stuck.insert("mic>main.left".to_owned());
    software.stuck.insert("mic>main.right".to_owned());

    desk.volume(&mic, -3.0);
    assert_eq!(desk.shown(&mic), Some(-3.0));
    desk.wait(4_999);
    assert_eq!(desk.shown(&mic), Some(-3.0));
    desk.wait(1);
    assert_eq!(desk.shown(&mic), Some(-12.0));
}

#[test]
fn 等待回覆期間連續調整_只補送最後一筆() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    desk.forget_sent();
    desk.pause(MIXER);

    for value in [-11.0, -10.0, -9.0, -8.0] {
        desk.volume(&mic, value);
    }
    desk.resume(MIXER);

    let left: Vec<_> = desk
        .sent(MIXER)
        .iter()
        .filter(|item| item.id == "mic>main.left")
        .map(|item| item.value.clone())
        .collect();
    assert_eq!(left, [db(-11.0), db(-8.0)]);
}

#[test]
fn 重新開啟_採用軟體目前的值且不送出設定() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let master = desk.master(MIXER, "main");
    desk.volume(&master, -10.0);
    desk.mute(&master, true);

    let mut desk = desk.reopen();
    let software = desk.software.get_mut(MIXER).unwrap();
    software
        .values
        .insert("mic>main.left".to_owned(), db(-30.0));
    software
        .values
        .insert("mic>main.right".to_owned(), db(-30.0));
    software
        .values
        .insert("mic>main.mute".to_owned(), on(false));
    desk.connect(MIXER);

    assert!(desk.sent(MIXER).is_empty());
    assert_eq!(desk.shown(&mic), Some(-20.0));
    assert!(!desk.core.strip(&mic).silent);
}

#[test]
fn 被上限截掉的音量重新開啟_仍記得推桿位置() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let master = desk.master(MIXER, "main");
    desk.volume(&mic, 6.0);
    desk.volume(&master, 10.0);

    let mut desk = desk.reopen();
    desk.connect(MIXER);
    assert_eq!(desk.shown(&mic), Some(6.0));
}

#[test]
fn 拖曳期間在軟體裡改音量_放開後才採用() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    desk.core.hold_fader(ME, &mic, true, desk.now).unwrap();
    desk.volume(&mic, -5.0);

    desk.change(MIXER, "mic>main.left", db(-20.0));
    desk.change(MIXER, "mic>main.right", db(-20.0));
    assert_eq!(desk.shown(&mic), Some(-5.0));

    desk.core.hold_fader(ME, &mic, false, desk.now).unwrap();
    desk.run();
    assert_eq!(desk.shown(&mic), Some(-20.0));
}

#[test]
fn 拖曳期間其他連線調整同一支推桿_拒絕() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    desk.core.hold_fader(ME, &mic, true, desk.now).unwrap();

    let result = desk.core.set_volume(REMOTE, &mic, Db(0.0));
    assert_eq!(result, Err(Error::Held(mic.clone())));

    desk.core.release_actor(ME.actor, desk.now);
    assert!(desk.core.set_volume(REMOTE, &mic, Db(0.0)).is_ok());
}

#[test]
fn 獨奏_同組其他推桿靜音且解除後恢復原本的靜音() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    let web = desk.add("web", "main");
    desk.add("mic", "phones");

    desk.solo(&mic, true);
    assert_eq!(*desk.value(MIXER, "mic>main.mute"), on(false));
    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(true));
    assert_eq!(*desk.value(MIXER, "mic>phones.mute"), on(false));
    assert!(!desk.muted(&music));
    assert!(desk.core.strip(&music).silent);

    desk.solo(&mic, false);
    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(false));
    assert_eq!(*desk.value(MIXER, "web>main.mute"), on(true));
    assert!(desk.muted(&web));
}

/// 總推桿由 SoundFader 計算、推桿又沒有靜音功能的群組。
fn without_mutes() -> Desk {
    let mut desk = Desk::new();
    let software = desk.software.get_mut(APPS).unwrap();
    software.catalog.faders.push(master("headset"));
    for id in ["radio", "tv"] {
        software.catalog.faders.push(Fader {
            mutes: Vec::new(),
            ..app(id, "headset")
        });
        software.values.insert(format!("{id}.volume"), db(-6.0));
    }
    desk.connect(APPS);
    desk
}

#[test]
fn 推桿沒有靜音功能_總靜音時沒有聲音且解除後恢復() {
    let mut desk = without_mutes();
    let master = desk.master(APPS, "headset");
    let radio = desk.listed("radio");
    desk.mute(&master, true);
    assert_eq!(*desk.value(APPS, "radio.volume"), Value::Level(Db::SILENCE));
    assert!(desk.core.strip(&radio).silent);
    assert_eq!(desk.shown(&radio), Some(-6.0));

    desk.volume(&radio, -10.0);
    assert_eq!(*desk.value(APPS, "radio.volume"), Value::Level(Db::SILENCE));
    let mut desk = desk.reopen();
    desk.connect(APPS);
    assert_eq!(desk.shown(&radio), Some(-10.0));

    desk.mute(&master, false);
    assert_eq!(*desk.value(APPS, "radio.volume"), db(-10.0));
    assert!(!desk.core.strip(&radio).silent);
}

#[test]
fn 推桿沒有靜音功能_獨奏時其他的沒有聲音且異常結束後恢復() {
    let mut desk = without_mutes();
    let radio = desk.listed("radio");
    let tv = desk.listed("tv");
    desk.solo(&radio, true);
    assert_eq!(*desk.value(APPS, "radio.volume"), db(-6.0));
    assert_eq!(*desk.value(APPS, "tv.volume"), Value::Level(Db::SILENCE));
    assert!(desk.core.strip(&tv).silent);

    let mut desk = desk.reopen();
    desk.connect(APPS);
    assert_eq!(*desk.value(APPS, "tv.volume"), db(-6.0));
    assert_eq!(desk.shown(&tv), Some(-6.0));

    desk.solo(&radio, true);
    desk.solo(&radio, false);
    assert_eq!(*desk.value(APPS, "tv.volume"), db(-6.0));
}

#[test]
fn 推桿沒有靜音功能_總靜音沒有送到時退回() {
    let mut desk = without_mutes();
    let master = desk.master(APPS, "headset");
    let software = desk.software.get_mut(APPS).unwrap();
    software
        .refused
        .extend(["radio.volume".to_owned(), "tv.volume".to_owned()]);
    desk.mute(&master, true);
    assert!(!desk.muted(&master));
    assert_eq!(desk.shown(&desk.listed("radio")), Some(-6.0));
}

#[test]
fn 獨奏的推桿自己靜音_保持靜音() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let web = desk.add("web", "main");
    desk.solo(&web, true);
    assert_eq!(*desk.value(MIXER, "web>main.mute"), on(true));
}

#[test]
fn 獨奏期間在軟體裡解除靜音_顯示實際狀態且不搶回() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    desk.solo(&mic, true);
    desk.forget_sent();

    desk.change(MIXER, "music>main.mute", on(false));
    desk.volume(&mic, -1.0);

    assert!(!desk.core.strip(&music).silent);
    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(false));
    assert_eq!(desk.session.restore, []);
}

#[test]
fn 獨奏_送出靜音前先存還原紀錄() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    desk.add("music", "main");
    desk.forget_sent();

    desk.solo(&mic, true);

    let restore = &desk.saved_before_set[0].restore;
    assert_eq!(restore.len(), 1);
    assert_eq!(restore[0].item.id, "music>main.mute");
    assert_eq!(restore[0].original, on(false));
}

#[test]
fn 獨奏期間異常結束_重新開啟後恢復原本的靜音() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    desk.solo(&mic, true);

    let mut desk = desk.reopen();
    desk.connect(MIXER);

    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(false));
    assert!(!desk.muted(&music));
    assert_eq!(desk.session.restore, []);
}

#[test]
fn 解除獨奏的指令送出前異常結束_重新開啟後仍恢復() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    desk.add("music", "main");
    desk.solo(&mic, true);
    desk.pause(MIXER);
    desk.solo(&mic, false);

    let mut desk = desk.reopen();
    desk.software.get_mut(MIXER).unwrap().paused = false;
    desk.connect(MIXER);
    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(false));
}

#[test]
fn 隱藏獨奏中的推桿或輸出_獨奏不變而且仍顯示_解除後才隱藏() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    desk.add("music", "main");
    let group = desk.group(MIXER, "main");
    desk.solo(&mic, true);

    let patch = FaderPatch {
        hidden: Some(true),
        ..FaderPatch::default()
    };
    desk.core.update_fader(ME, &mic, patch).unwrap();
    desk.core
        .update_group(Screen::Main, &group, None, Some(true), None)
        .unwrap();
    desk.run();
    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(true));
    assert!(
        !desk.core.hidden(&mic, Screen::Main) && !desk.core.is_group_hidden(&group, Screen::Main)
    );

    desk.solo(&mic, false);
    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(false));
    assert!(
        desk.core.hidden(&mic, Screen::Main) && desk.core.is_group_hidden(&group, Screen::Main)
    );
}

#[test]
fn 總靜音_整組靜音且解除後恢復各自的靜音() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    desk.add("mic", "main");
    desk.add("web", "main");
    let master = desk.master(MIXER, "main");

    desk.mute(&master, true);
    assert_eq!(*desk.value(MIXER, "mic>main.mute"), on(true));
    desk.mute(&master, false);
    assert_eq!(*desk.value(MIXER, "mic>main.mute"), on(false));
    assert_eq!(*desk.value(MIXER, "web>main.mute"), on(true));
}

#[test]
fn 軟體有自己的總音量_只改總音量不動各推桿() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let master = desk.master(APPS, "speakers");
    assert_eq!(desk.shown(&master), Some(-10.0));

    desk.volume(&master, -20.0);
    assert_eq!(*desk.value(APPS, "speakers.volume"), db(-20.0));
    assert_eq!(*desk.value(APPS, "browser.volume"), db(-3.0));
}

#[test]
fn 推桿上限是0dB_超過時套用上限() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let browser = desk.listed("browser");
    let applied = desk.core.set_volume(ME, &browser, Db(6.0)).unwrap();
    assert_eq!(applied, Db(0.0));
}

#[test]
fn 群組沒有總音量_沒有總推桿() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    desk.play_on("game", "headset");
    let group = desk.group(APPS, "headset");
    assert_eq!(
        desk.core.strip_order(&group, Screen::Main),
        [desk.listed("game@headset")]
    );
    assert_eq!(
        desk.core.set_volume(ME, &group, Db(0.0)),
        Err(Error::NotFound(group))
    );
}

#[test]
fn 一個插件離線_只鎖住自己的推桿() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    desk.connect(APPS);
    let mic = desk.add("mic", "main");
    let browser = desk.listed("browser");

    desk.status(MIXER, sf_protocol::Connection::Offline);

    let result = desk.core.set_volume(ME, &mic, Db(0.0));
    assert_eq!(result, Err(Error::Offline(mic.clone())));
    assert_eq!(desk.shown(&mic), Some(-12.0));
    desk.volume(&browser, -20.0);
    assert_eq!(*desk.value(APPS, "browser.volume"), db(-20.0));
}

#[test]
fn 送出前斷線_恢復連線後不補送並採用軟體的值() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    desk.pause(MIXER);
    desk.volume(&mic, 0.0);
    desk.status(MIXER, sf_protocol::Connection::Offline);
    desk.software.get_mut(MIXER).unwrap().paused = false;
    desk.forget_sent();

    desk.status(MIXER, sf_protocol::Connection::Connected);
    assert!(desk.sent(MIXER).is_empty());
    assert_eq!(desk.shown(&mic), Some(-12.0));
}

#[test]
fn 獨奏期間斷線_恢復連線後解除獨奏並還原靜音() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    desk.add("music", "main");
    desk.solo(&mic, true);

    desk.status(MIXER, sf_protocol::Connection::Offline);
    assert!(!desk.core.strip(&mic).solo);
    desk.status(MIXER, sf_protocol::Connection::Connected);
    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(false));
}

#[test]
fn 插件失敗太多次_鎖住推桿直到重新啟動() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");

    desk.event(MIXER, sf_core::PluginEvent::Stopped(sf_core::Phase::Failed));
    desk.status(MIXER, sf_protocol::Connection::Connected);
    assert_eq!(desk.phase(MIXER), sf_core::Phase::Failed);
    assert!(!desk.core.strip(&mic).ready);

    desk.connect(MIXER);
    assert!(desk.core.strip(&mic).ready);
}

#[test]
fn 程式關閉後重新出現_採用軟體目前的值且不送出設定() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let browser = desk.listed("browser");
    desk.volume(&browser, -20.0);
    desk.mute(&browser, true);
    let catalog = desk.software[APPS].catalog.clone();
    let software = desk.software.get_mut(APPS).unwrap();
    software
        .catalog
        .faders
        .retain(|fader| fader.id != "browser");
    desk.relist(APPS);
    assert_eq!(desk.core.strip(&browser).availability, Availability::Absent);

    let software = desk.software.get_mut(APPS).unwrap();
    software.catalog = catalog;
    software.values.insert("browser.volume".to_owned(), db(0.0));
    software.values.insert("browser.mute".to_owned(), on(false));
    desk.relist(APPS);

    assert_eq!(desk.shown(&browser), Some(0.0));
    assert!(!desk.muted(&browser));
    // 只有關閉前使用者自己調整的那兩次
    assert_eq!(desk.sent(APPS).len(), 2);
}

#[test]
fn 重新開啟時程式的音量已經不同_採用軟體目前的值() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let browser = desk.listed("browser");
    desk.volume(&browser, -20.0);

    let mut desk = desk.reopen();
    let software = desk.software.get_mut(APPS).unwrap();
    software
        .values
        .insert("browser.volume".to_owned(), db(-1.0));
    desk.connect(APPS);
    assert!(desk.sent(APPS).is_empty());
    assert_eq!(desk.shown(&browser), Some(-1.0));
}

#[test]
fn 獨奏期間出現新的程式_一起靜音() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let browser = desk.listed("browser");
    desk.solo(&browser, true);
    let software = desk.software.get_mut(APPS).unwrap();
    software.catalog.faders.push(app("music", "speakers"));
    software.values.insert("music.volume".to_owned(), db(0.0));
    software.values.insert("music.mute".to_owned(), on(false));

    desk.relist(APPS);
    assert_eq!(*desk.value(APPS, "music.mute"), on(true));
    desk.solo(&browser, false);
    assert_eq!(*desk.value(APPS, "music.mute"), on(false));
}

#[test]
fn 程式閒置_仍可調整() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let browser = desk.listed("browser");
    let state = State {
        faders: vec![AvailabilityItem {
            id: "browser".to_owned(),
            availability: Availability::Idle,
        }],
        ..State::default()
    };
    desk.event(APPS, sf_core::PluginEvent::State(state));

    assert_eq!(desk.core.strip(&browser).availability, Availability::Idle);
    assert!(desk.core.set_volume(ME, &browser, Db(-9.0)).is_ok());
}

#[test]
fn 推桿不在清單裡_不顯示_列為不存在的仍顯示() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let browser = desk.listed("browser");
    let game = desk.listed("game");
    let group = desk.group(APPS, "speakers");

    let software = desk.software.get_mut(APPS).unwrap();
    software.catalog.faders[0].availability = Availability::Absent;
    software.catalog.faders.remove(1);
    desk.relist(APPS);

    let shown = desk.core.strip_order(&group, Screen::Main);
    assert!(shown.contains(&browser));
    assert!(!shown.contains(&game));
    assert_eq!(desk.core.strip(&browser).availability, Availability::Absent);
}

/// 只回報來源或群組不在，底下的推桿就不能調整。
#[test]
fn 來源或群組不在_推桿不能調整並解除獨奏_恢復後採用軟體的值() {
    let gone = |id: &str| {
        vec![AvailabilityItem {
            id: id.to_owned(),
            availability: Availability::Absent,
        }]
    };
    let source = State {
        sources: gone("browser"),
        ..State::default()
    };
    let group = State {
        groups: gone("speakers"),
        ..State::default()
    };
    for state in [source, group] {
        let mut desk = Desk::new();
        desk.connect(APPS);
        let browser = desk.listed("browser");
        desk.solo(&browser, true);
        desk.event(APPS, sf_core::PluginEvent::State(state));
        assert_eq!(desk.core.strip(&browser).availability, Availability::Absent);
        assert!(desk.core.set_volume(ME, &browser, Db(-9.0)).is_err());

        let software = desk.software.get_mut(APPS).unwrap();
        software
            .values
            .insert("browser.volume".to_owned(), db(-20.0));
        desk.relist(APPS);
        assert_eq!(desk.shown(&browser), Some(-20.0));
        assert!(!desk.core.strip(&browser).solo);
    }
}

// ---- 直接調整失敗時的說明 ----

/// 讓假軟體拒絕這些項目。
fn refuse(desk: &mut Desk, ids: &[&str]) {
    let software = desk.software.get_mut(MIXER).unwrap();
    software.refused = ids.iter().map(|id| (*id).to_owned()).collect();
}

fn failed(fader: &str, reason: Option<&str>) -> Event {
    Event::FaderFailed {
        fader: fader.to_owned(),
        plugin: MIXER.to_owned(),
        reason: reason.map(Text::new),
    }
}

#[test]
fn 插件拒絕音量或靜音_說明是哪一支推桿與原因_左右聲道只說一次() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    refuse(
        &mut desk,
        &["mic>main.left", "mic>main.right", "mic>main.mute"],
    );
    desk.volume(&mic, -3.0);
    assert_eq!(desk.shown(&mic), Some(-12.0));
    assert_eq!(desk.events, [failed(&mic, Some("error.refused"))]);

    desk.events.clear();
    desk.mute(&mic, true);
    assert!(!desk.muted(&mic));
    assert_eq!(desk.events, [failed(&mic, Some("error.refused"))]);
}

#[test]
fn 插件一直不回答_等候後說明一次() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let software = desk.software.get_mut(MIXER).unwrap();
    for id in ["mic>main.left", "mic>main.right", "mic>main.mute"] {
        software.stuck.insert(id.to_owned());
    }
    desk.volume(&mic, -3.0);
    assert!(desk.events.is_empty());
    desk.wait(5_000);
    assert_eq!(desk.events, [failed(&mic, None)]);

    desk.events.clear();
    desk.mute(&mic, true);
    desk.wait(5_000);
    assert_eq!(desk.events, [failed(&mic, None)]);
}

#[test]
fn 軟體只能停在自己的刻度_採用讀回的值_不算失敗() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    // 刻度是 5 dB：差不到一格時停在原位，差得多時停在接近的值
    for (wanted, step) in [(-11.0, -12.0), (-3.0, -5.0)] {
        let software = desk.software.get_mut(MIXER).unwrap();
        for id in ["mic>main.left", "mic>main.right"] {
            software.steps.insert(id.to_owned(), db(step));
        }
        desk.volume(&mic, wanted);
        assert_eq!(desk.shown(&mic), Some(step));
        assert!(desk.events.is_empty(), "{:?}", desk.events);
    }
}

/// 送出 −5 與 −40，兩個都還沒有回答。回傳推桿與第一次的編號。
fn lower_twice(desk: &mut Desk) -> (String, u64) {
    desk.connect(APPS);
    let browser = desk.listed("browser");
    let software = desk.software.get_mut(APPS).unwrap();
    software.stuck.insert("browser.volume".to_owned());
    desk.volume(&browser, -5.0);
    let first = desk.software[APPS].batch;
    desk.volume(&browser, -40.0);
    (browser, first)
}

#[test]
fn 先收到較早那次設定的回答_推桿停在最後設定的音量() {
    let mut desk = Desk::new();
    let (browser, first) = lower_twice(&mut desk);
    desk.answers(APPS, first, "browser.volume", db(-5.0), None);
    assert_eq!(desk.shown(&browser), Some(-40.0));
    let last = desk.software[APPS].batch;
    desk.answers(APPS, last, "browser.volume", db(-40.0), None);
    assert_eq!(desk.shown(&browser), Some(-40.0));
    assert_eq!(desk.core.next_deadline(), None);
}

#[test]
fn 較早那次設定被拒絕_不影響最後設定的音量() {
    let mut desk = Desk::new();
    let (browser, first) = lower_twice(&mut desk);
    let reason = Some("error.refused");
    desk.answers(APPS, first, "browser.volume", db(-3.0), reason);
    assert_eq!(desk.shown(&browser), Some(-40.0));
    assert!(desk.events.is_empty(), "{:?}", desk.events);
}

#[test]
fn 被拒絕的音量_斷線再連線後不補送() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    refuse(&mut desk, &["mic>main.left", "mic>main.right"]);
    desk.volume(&mic, 0.0);
    desk.forget_sent();
    refuse(&mut desk, &[]);
    desk.status(MIXER, sf_protocol::Connection::Offline);
    desk.status(MIXER, sf_protocol::Connection::Connected);
    assert_eq!(desk.shown(&mic), Some(-12.0));
    assert!(desk.sent(MIXER).is_empty());
}

#[test]
fn 調整總推桿時各推桿都失敗_只說明總推桿() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    desk.add("mic", "main");
    desk.add("music", "main");
    let main = desk.master(MIXER, "main");
    refuse(
        &mut desk,
        &[
            "mic>main.left",
            "mic>main.right",
            "music>main.left",
            "music>main.right",
        ],
    );
    desk.volume(&main, -10.0);
    assert_eq!(desk.events, [failed(&main, Some("error.refused"))]);
}

#[test]
fn 拖曳期間一直被拒絕_放開後才說明一次_最後調得到就不說明() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let sides = ["mic>main.left", "mic>main.right"];
    for last_refused in [true, false] {
        desk.events.clear();
        refuse(&mut desk, &sides);
        desk.core.hold_fader(ME, &mic, true, desk.now).unwrap();
        for value in [-9.0, -8.0, -7.0] {
            desk.volume(&mic, value);
        }
        if !last_refused {
            refuse(&mut desk, &[]);
            desk.volume(&mic, -6.0);
        }
        assert!(desk.events.is_empty());
        desk.core.hold_fader(ME, &mic, false, desk.now).unwrap();
        desk.run();
        let expected = last_refused.then(|| failed(&mic, Some("error.refused")));
        assert_eq!(desk.events, Vec::from_iter(expected));
    }
}

#[test]
fn 拖曳期間軟體附上原因_放開後說明同一個原因() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let software = desk.software.get_mut(MIXER).unwrap();
    for id in ["mic>main.left", "mic>main.right"] {
        software.stuck.insert(id.to_owned());
    }
    desk.core.hold_fader(ME, &mic, true, desk.now).unwrap();
    desk.volume(&mic, 6.0);
    let batch = desk.software[MIXER].batch;
    for id in ["mic>main.left", "mic>main.right"] {
        desk.answers(MIXER, batch, id, db(0.0), Some("error.limited"));
    }
    assert_eq!(desk.shown(&mic), Some(6.0));
    desk.core.hold_fader(ME, &mic, false, desk.now).unwrap();
    desk.run();
    assert_eq!(desk.shown(&mic), Some(0.0));
    assert_eq!(desk.events, [failed(&mic, Some("error.limited"))]);
}

#[test]
fn 調整還沒有結果時插件重新啟動_不說明_恢復後也不補說() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let faders = ["mic", "music"].map(|source| desk.add(source, "main"));
    refuse(&mut desk, &["mic>main.left", "music>main.left"]);
    desk.pause(MIXER);
    for fader in &faders {
        desk.volume(fader, -1.0);
    }
    desk.event(MIXER, sf_core::PluginEvent::Restarting);
    desk.software.get_mut(MIXER).unwrap().paused = false;
    desk.connect(MIXER);
    desk.wait(1000);
    assert!(desk.events.is_empty(), "{:?}", desk.events);
}

/// 斷線時送出的設定沒有回覆；軟體的值不變。
fn lose_unanswered(desk: &mut Desk, plugin: &str) {
    desk.event(plugin, sf_core::PluginEvent::Restarting);
    desk.software.get_mut(plugin).unwrap().paused = false;
    desk.forget_sent();
}

#[test]
fn 調整還沒確認就斷線_馬上顯示最後讀到的值_恢復後也不補送() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let browser = desk.listed("browser");
    let speakers = desk.master(APPS, "speakers");
    let effect = Key::new(APPS, "effect");
    desk.volume(&browser, -5.0);
    desk.pause(APPS);
    desk.volume(&browser, -20.0);
    desk.volume(&browser, -30.0);
    desk.mute(&browser, true);
    desk.volume(&speakers, -40.0);
    desk.option("effect", "hall");
    assert_eq!(desk.shown(&browser), Some(-30.0));

    lose_unanswered(&mut desk, APPS);
    let shown = |desk: &Desk| {
        (
            desk.shown(&browser),
            desk.muted(&browser),
            desk.shown(&speakers),
        )
    };
    assert_eq!(shown(&desk), (Some(-5.0), false, Some(-10.0)));
    desk.connect(APPS);
    assert_eq!(shown(&desk), (Some(-5.0), false, Some(-10.0)));
    assert_eq!(desk.core.option_value(&effect), Some(choice("off")));
    assert!(desk.sent(APPS).is_empty());
}

#[test]
fn 總推桿的調整沒有任何推桿接受_總推桿與推桿都維持原本的音量() {
    for is_lost in [false, true] {
        let mut desk = Desk::new();
        desk.connect(MIXER);
        let mic = desk.add("mic", "main");
        let music = desk.add("music", "main");
        let main = desk.master(MIXER, "main");
        if is_lost {
            desk.pause(MIXER);
        } else {
            let ids = ["mic>main", "music>main"]
                .map(|id| ["left", "right", "mute"].map(|side| format!("{id}.{side}")));
            let ids: Vec<_> = ids.iter().flatten().map(String::as_str).collect();
            refuse(&mut desk, &ids);
        }
        desk.volume(&main, -20.0);
        desk.mute(&main, true);
        if is_lost {
            lose_unanswered(&mut desk, MIXER);
            desk.connect(MIXER);
        }
        assert_eq!(desk.shown(&main), Some(0.0), "{is_lost}");
        assert!(!desk.muted(&main), "{is_lost}");
        assert_eq!(desk.shown(&mic), Some(-12.0), "{is_lost}");
        assert_eq!(desk.shown(&music), Some(-6.0), "{is_lost}");
        assert!(!desk.muted(&mic) && !desk.muted(&music), "{is_lost}");
    }
}

#[test]
fn 總推桿的調整只有部分推桿接受_沒接受的推桿顯示實際的音量() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    let main = desk.master(MIXER, "main");
    refuse(&mut desk, &["music>main.left", "music>main.right"]);
    desk.volume(&main, -10.0);
    assert_eq!(desk.shown(&main), Some(-10.0));
    assert_eq!(desk.shown(&mic), Some(-12.0));
    // 加上總推桿的 -10 就是軟體裡的 -6
    assert_eq!(desk.shown(&music), Some(4.0));
}
