//! 版面：新增與刪除推桿、群組、隱藏、順序、復原與系統裝置。
#![allow(non_snake_case)]

mod support;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;
use sf_core::{
    Action, Effect, Error, Event, FaderPatch, Id, Key, Lamp, Look, Mode, PluginEvent, RouteRequest,
    SourcePatch, Switching,
};
use sf_protocol::{Availability, ChannelPair, Db, Value};
use support::*;

fn hide(desk: &mut Desk, id: &str, hidden: bool) {
    let patch = FaderPatch {
        hidden: Some(hidden),
        ..FaderPatch::default()
    };
    desk.core.update_fader(ME, id, patch).unwrap();
    desk.run();
}

#[test]
fn 新增還沒接通的路由_由軟體建立並保持靜音() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let chat = desk.add("chat", "main");

    let sent = desk.sent(MIXER);
    assert!(sent.iter().all(|item| item.create));
    assert_eq!(sent[0].id, "chat>main.mute");
    assert_eq!(sent[0].value, on(true));
    assert_eq!(desk.shown(&chat), Some(0.0));
    assert!(desk.muted(&chat));
}

#[test]
fn 外部連線新建的路由_只能在本機視窗解除靜音() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let chat = desk.try_add(REMOTE, "chat", "main").unwrap();

    assert_eq!(
        desk.core.set_mute(REMOTE, &chat, false),
        Err(Error::LocalOnly)
    );
    let unmute = sf_core::Action::Mute {
        target: faders(&[&chat]),
        value: sf_core::Switching::Off,
    };
    let pad = desk.pad(Mode::Tap, vec![unmute]);
    assert_eq!(
        desk.core.press_pad(REMOTE, &pad, desk.now),
        Err(Error::LocalOnly)
    );

    desk.mute(&chat, false);
    desk.mute(&chat, true);
    assert_eq!(desk.core.set_mute(REMOTE, &chat, false), Ok(()));
}

#[test]
fn 外部連線加入已經接通的路由_可以自己解除靜音() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let web = desk.try_add(REMOTE, "web", "main").unwrap();
    assert_eq!(desk.core.set_mute(REMOTE, &web, false), Ok(()));
}

#[test]
fn 重新連線後路由已不在軟體裡_不自動建立() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let software = desk.software.get_mut(MIXER).unwrap();
    software.values.retain(|id, _| !id.starts_with("mic>main"));
    desk.forget_sent();

    desk.connect(MIXER);
    assert!(desk.sent(MIXER).is_empty());
    assert!(!desk.core.strip(&mic).ready);
}

#[test]
fn 列出已經接通的路由_採用目前的值且不送出設定() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let music = desk.adopt("music", "main");

    assert_eq!(desk.shown(&music), Some(-6.0));
    assert!(desk.core.strip(&music).ready);
    assert!(desk.sent(MIXER).is_empty());
}

#[test]
fn 列出路由前已經在軟體裡移除_不建立並顯示成沒有接通() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let chat = desk.adopt("chat", "main");

    let strip = desk.core.strip(&chat);
    assert_eq!(strip.availability, Availability::Unlinked);
    assert!(desk.sent(MIXER).is_empty());
}

#[test]
fn 路由已經有推桿_拒絕重複新增() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    assert_eq!(desk.try_add(ME, "mic", "main"), Err(Error::Conflict(mic)));
}

#[test]
fn 查詢路由_回報是否接通與使用中的推桿() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let main = desk.group(MIXER, "main");
    let routes = ["mic", "chat"].map(|source| RouteRequest {
        group: main.clone(),
        source: Key::new(MIXER, source),
        channels: Vec::new(),
    });
    desk.forget_sent();

    desk.core.probe(7, &routes);
    desk.run();

    let [Event::Probed { ticket: 7, results }] = desk.events.as_slice() else {
        panic!("{:?}", desk.events);
    };
    assert_eq!(results[0].exists, Some(true));
    assert_eq!(results[0].used_by, Some(mic));
    assert_eq!(results[1].exists, Some(false));
    assert!(desk.sent(MIXER).is_empty());
}

#[test]
fn 查詢路由時來源的裝置不在_回報不知道是否接通() {
    let mut desk = Desk::new();
    let software = desk.software.get_mut(MIXER).unwrap();
    software.absent.insert("chat".to_owned());
    desk.connect(MIXER);
    let route = RouteRequest {
        group: desk.group(MIXER, "main"),
        source: Key::new(MIXER, "chat"),
        channels: Vec::new(),
    };
    desk.core.probe(7, &[route]);
    desk.run();
    let [Event::Probed { results, .. }] = desk.events.as_slice() else {
        panic!("{:?}", desk.events);
    };
    assert_eq!(results[0].exists, None);
}

#[test]
fn 新增兩支推桿期間另一個插件更新清單_兩條路由都會建立() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    desk.connect(APPS);
    desk.pause(MIXER);
    desk.add("chat", "main");
    desk.add("web", "phones");
    // 只回覆第一條，還在等第二條
    desk.step(MIXER);
    desk.relist(APPS);
    desk.resume(MIXER);
    for route in ["chat>main", "web>phones"] {
        let created = desk.software[MIXER].values.get(&format!("{route}.mute"));
        assert_eq!(created, Some(&on(true)), "{route}");
    }
}

#[test]
fn 變更推桿的來源_原來的路由恢復靜音_改成控制新的來源() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    desk.solo(&music, true);
    assert_eq!(*desk.value(MIXER, "mic>main.mute"), on(true));
    desk.solo(&music, false);
    let patch = FaderPatch {
        source: Some(Key::new(MIXER, "web")),
        ..FaderPatch::default()
    };
    desk.core.update_fader(ME, &mic, patch).unwrap();
    desk.run();
    assert_eq!(desk.shown(&mic), Some(-9.0));
    desk.volume(&mic, 0.0);
    assert_eq!(*desk.value(MIXER, "web>main.left"), db(0.0));
    assert_eq!(*desk.value(MIXER, "mic>main.left"), db(-12.0));
    assert_eq!(*desk.value(MIXER, "mic>main.mute"), on(false));
}

#[test]
fn 變更來源時已被另一支推桿使用_拒絕() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    let patch = FaderPatch {
        source: Some(Key::new(MIXER, "music")),
        ..FaderPatch::default()
    };
    assert_eq!(
        desk.core.update_fader(ME, &mic, patch),
        Err(Error::Conflict(music))
    );
}

fn pair(from: &str, to: &str) -> ChannelPair {
    ChannelPair {
        from: from.to_owned(),
        to: to.to_owned(),
    }
}

#[test]
fn 沒寫聲道_左對左右對右_單聲道來源接到左右兩邊() {
    let mut desk = Desk::new();
    let software = desk.software.get_mut(MIXER).unwrap();
    software.catalog.sources[0].channels.truncate(1);
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    let faders = &desk.core.layout().faders;
    assert_eq!(
        faders[&mic].channels,
        [pair("left", "left"), pair("left", "right")]
    );
    assert_eq!(
        faders[&music].channels,
        [pair("left", "left"), pair("right", "right")]
    );
}

#[test]
fn 插件列出的聲道順序不同_仍是同一支推桿() {
    let mut desk = Desk::new();
    let pairs = vec![pair("left", "left"), pair("right", "right")];
    let software = desk.software.get_mut(APPS).unwrap();
    software.catalog.faders[0].channels.clone_from(&pairs);
    desk.connect(APPS);
    let count = desk.core.layout().faders.len();
    let software = desk.software.get_mut(APPS).unwrap();
    software.catalog.faders[0].channels.reverse();
    desk.relist(APPS);
    assert_eq!(desk.core.layout().faders.len(), count);
}

#[test]
fn 刪除被獨奏排除的推桿_恢復原本的靜音() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    desk.solo(&mic, true);

    desk.core.remove_fader(&music).unwrap();
    desk.run();
    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(false));
    assert_eq!(desk.session.restore, []);
}

#[test]
fn 復原刪除的推桿_回到原位並保留名稱與音量() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    desk.add("music", "main");
    let main = desk.group(MIXER, "main");
    let patch = FaderPatch {
        name: Some(Some("主麥".to_owned())),
        ..FaderPatch::default()
    };
    desk.core.update_fader(ME, &mic, patch).unwrap();
    desk.volume(&mic, -20.0);
    let before = desk.core.layout().clone();
    let order = desk.core.strip_order(&main);

    desk.core.remove_fader(&mic).unwrap();
    desk.run();
    desk.core.replace_layout(before).unwrap();
    desk.run();

    assert_eq!(desk.core.strip_order(&main), order);
    assert_eq!(
        desk.core.layout().faders[&mic].look.name.as_deref(),
        Some("主麥")
    );
    assert_eq!(desk.shown(&mic), Some(-20.0));
    assert!(desk.core.strip(&mic).ready);
}

#[test]
fn 自動列出的推桿_不能刪除只能隱藏() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let browser = desk.listed("browser");
    assert!(matches!(
        desk.core.remove_fader(&browser),
        Err(Error::Unsupported(_))
    ));
}

#[test]
fn 隱藏程式的一支推桿_其他裝置的仍顯示() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let speakers = desk.listed("game");
    hide(&mut desk, &speakers, true);
    desk.play_on("game", "headset");
    assert!(desk.core.hidden(&speakers));
    assert!(!desk.core.hidden(&desk.listed("game@headset")));
}

#[test]
fn 插件預設隱藏_使用者選擇顯示後以使用者為準() {
    let mut desk = Desk::new();
    desk.software.get_mut(APPS).unwrap().catalog.faders[1].hidden = true;
    desk.connect(APPS);
    let game = desk.listed("game");
    assert!(desk.core.hidden(&game));
    hide(&mut desk, &game, false);
    desk.relist(APPS);
    assert!(!desk.core.hidden(&game));
}

#[test]
fn 隱藏的推桿_排在最後且重新顯示後回到原位() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    let main = desk.group(MIXER, "main");

    hide(&mut desk, &mic, true);
    assert_eq!(
        desk.core.strip_order(&main),
        [music.clone(), main.clone(), mic.clone()]
    );
    hide(&mut desk, &mic, false);
    assert_eq!(desk.core.strip_order(&main), [mic, music, main]);
}

#[test]
fn 鎖定的推桿_其他推桿重新排序時留在同一格() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    let web = desk.add("web", "main");
    let main = desk.group(MIXER, "main");
    let patch = FaderPatch {
        locked: Some(true),
        ..FaderPatch::default()
    };
    desk.core.update_fader(ME, &music, patch).unwrap();

    desk.core
        .order_faders(&main, &[web.clone(), mic.clone()])
        .unwrap();
    assert_eq!(desk.core.strip_order(&main), [web, music, mic, main]);
}

#[test]
fn 調整順序時有隱藏的推桿_隱藏的留在原位() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    let web = desk.add("web", "main");
    let main = desk.group(MIXER, "main");
    hide(&mut desk, &music, true);

    desk.core
        .order_faders(&main, &[web.clone(), mic.clone()])
        .unwrap();
    hide(&mut desk, &music, false);
    assert_eq!(desk.core.strip_order(&main), [web, music, mic, main]);
}

/// 遊戲在喇叭上，和瀏覽器同一組。
fn game_on_speakers() -> Desk {
    let mut desk = Desk::new();
    desk.connect(APPS);
    desk.leave("game");
    desk.play_on("game", "speakers");
    desk
}

/// 喇叭與耳機上的靜音。
fn game_mutes(desk: &Desk) -> [bool; 2] {
    ["game@speakers", "game@headset"].map(|id| desk.is_app_muted(id))
}

#[test]
fn 程式換到別的裝置_來源的名稱仍在_獨奏解除() {
    let mut desk = game_on_speakers();
    let source = Key::new(APPS, "game");
    let patch = SourcePatch {
        name: Some(Some("遊戲".to_owned())),
        ..SourcePatch::default()
    };
    desk.core.update_source(&source, patch).unwrap();
    let speakers = desk.listed("game@speakers");
    desk.solo(&speakers, true);
    assert_eq!(*desk.value(APPS, "browser.mute"), on(true));

    desk.leave("game@speakers");
    desk.play_on("game", "headset");
    let layout = desk.core.layout();
    let headset = &layout.faders[&desk.listed("game@headset")];
    assert_eq!(headset.source_key(), source);
    let look = headset.look.or(&layout.sources[&source].look);
    assert_eq!(look.name.as_deref(), Some("遊戲"));
    assert_eq!(*desk.value(APPS, "browser.mute"), on(false));

    // 回來時是同一支，設定還在，獨奏不會自己回來
    desk.play_on("game", "speakers");
    assert_eq!(desk.listed("game@speakers"), speakers);
    assert!(!desk.core.strip(&speakers).solo);
}

#[test]
fn 推桿自己有名稱_不用來源的_清掉後才用來源的() {
    let named = |name: Option<&str>| Look {
        name: name.map(str::to_owned),
        ..Look::default()
    };
    let source = Look {
        color: Some("#112233".to_owned()),
        ..named(Some("來源"))
    };
    let own = named(Some("自己")).or(&source);
    assert_eq!(own.name.as_deref(), Some("自己"));
    assert_eq!(own.color.as_deref(), Some("#112233"));
    assert_eq!(named(None).or(&source).name.as_deref(), Some("來源"));
}

#[test]
fn 同一個來源在每個群組_用同一個預設顏色() {
    let mut desk = game_on_speakers();
    desk.play_on("game", "headset");
    let layout = desk.core.layout();
    let tint = |id: &str| layout.sources[&Key::new(APPS, id)].tint.clone();
    assert_ne!(tint("game"), "");
    assert_ne!(tint("game"), tint("browser"));
    let speakers = layout.faders[&desk.listed("game@speakers")].source_key();
    let headset = layout.faders[&desk.listed("game@headset")].source_key();
    assert_eq!(speakers, headset);
}

#[test]
fn 獨奏中程式也在別的裝置播放_兩個裝置都不留下獨奏的靜音() {
    let mut desk = game_on_speakers();
    let browser = desk.listed("browser");
    desk.solo(&browser, true);
    assert!(desk.is_app_muted("game@speakers"));
    desk.play_on("game", "headset");
    // 喇叭上的仍在獨奏，耳機那一組沒有獨奏
    assert_eq!(game_mutes(&desk), [true, false]);
    desk.solo(&browser, false);
    assert_eq!(game_mutes(&desk), [false, false]);
    assert!(!desk.muted(&desk.listed("game@headset")));
}

#[test]
fn 獨奏中程式離開原本的裝置才在新裝置播放_新的位置不靜音() {
    let mut desk = game_on_speakers();
    desk.solo(&desk.listed("browser"), true);
    let mute = "game@headset.mute".to_owned();
    let software = desk.software.get_mut(APPS).unwrap();
    software.values.insert(mute.clone(), on(true));
    software
        .copied
        .insert(mute, "game@speakers.mute".to_owned());
    let last = software.catalog.faders.len() - 1;
    software.catalog.faders[last] = app_on("game", "headset");
    desk.relist(APPS);
    assert!(!desk.is_app_muted("game@headset"));
}

/// 插件照抄靜音之後、核心收到清單之前，獨奏可能剛好解除。
#[test]
fn 照抄獨奏的靜音後獨奏剛好解除_新的位置仍會解除靜音() {
    let mut desk = game_on_speakers();
    let browser = desk.listed("browser");
    desk.solo(&browser, true);
    desk.pause(APPS);
    desk.play_on("game", "headset");
    desk.solo(&browser, false);
    // 送出的順序是要清單、解除靜音；讀回先到
    desk.change(APPS, "game@speakers.mute", on(false));
    desk.resume(APPS);
    assert_eq!(game_mutes(&desk), [false, false]);
}

/// 耳機上的靜音是使用者之前設定的，不是插件照抄的。
#[test]
fn 按住靜音時出現本來就靜音的推桿_不解除它的靜音() {
    let mut desk = game_on_speakers();
    let game = desk.listed("game@speakers");
    let pad = desk.pad(Mode::Hold, vec![mute_action(&[&game])]);
    desk.press(&pad);
    let software = desk.software.get_mut(APPS).unwrap();
    software
        .values
        .insert("game@headset.mute".to_owned(), on(true));
    desk.play_on("game", "headset");
    assert_eq!(game_mutes(&desk), [true, true]);
    desk.release(&pad);
    assert_eq!(game_mutes(&desk), [false, true]);
}

fn mute_game(desk: &mut Desk, mode: Mode) -> Id {
    let action = Action::Mute {
        target: kind(APPS, "game"),
        value: Switching::On,
    };
    desk.pad(mode, vec![action])
}

#[test]
fn 切換靜音整個程式_換到新裝置仍靜音_關閉後兩邊都恢復() {
    let mut desk = game_on_speakers();
    let pad = mute_game(&mut desk, Mode::Toggle);
    desk.press(&pad);
    desk.play_on("game", "headset");
    assert_eq!(game_mutes(&desk), [true, true]);
    assert_eq!(desk.core.pad(&pad).unwrap().lamp, Lamp::On);
    desk.press(&pad);
    assert_eq!(game_mutes(&desk), [false, false]);
    assert_eq!(desk.session.restore, []);
}

#[test]
fn 按住靜音整個程式_換到新裝置仍靜音_放開後兩邊都恢復() {
    let mut desk = game_on_speakers();
    let pad = mute_game(&mut desk, Mode::Hold);
    desk.press(&pad);
    desk.leave("game@speakers");
    desk.play_on("game", "headset");
    assert_eq!(game_mutes(&desk), [true, true]);
    desk.release(&pad);
    assert!(!desk.is_app_muted("game@headset"));
    desk.play_on("game", "speakers");
    assert_eq!(game_mutes(&desk), [false, false]);
}

#[test]
fn 切換靜音整個程式_關閉時程式不在原本的裝置_回來後不留下靜音() {
    let mut desk = game_on_speakers();
    let pad = mute_game(&mut desk, Mode::Toggle);
    desk.press(&pad);
    desk.play_on("game", "headset");
    desk.leave("game@speakers");
    desk.press(&pad);
    assert_eq!(game_mutes(&desk), [true, false]);
    desk.play_on("game", "speakers");
    assert_eq!(game_mutes(&desk), [false, false]);
}

#[test]
fn 按下靜音整個程式時不在的裝置_程式回來就靜音_放開後恢復() {
    for mode in [Mode::Toggle, Mode::Hold] {
        let mut desk = game_on_speakers();
        desk.play_on("game", "headset");
        desk.leave("game@headset");
        let pad = mute_game(&mut desk, mode);
        desk.press(&pad);
        desk.play_on("game", "headset");
        assert_eq!(game_mutes(&desk), [true, true], "{mode:?}");
        if mode == Mode::Hold {
            desk.release(&pad);
        } else {
            desk.press(&pad);
        }
        assert_eq!(game_mutes(&desk), [false, false], "{mode:?}");
    }
}

/// 只看壓低後的總音量倒推，放開後會突然變大聲。
#[test]
fn 按住按鈕壓低總輸出時出現新的路由_放開後是它原本的音量() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let main = desk.group(MIXER, "main");
    let pad = desk.pad(Mode::Hold, vec![level_action(&main, -40.0)]);
    desk.press(&pad);
    let music = desk.adopt("music", "main");
    assert_eq!(*desk.value(MIXER, "music>main.left"), db(-46.0));
    desk.release(&pad);
    assert_eq!(*desk.value(MIXER, "music>main.left"), db(-6.0));
    assert_eq!(*desk.value(MIXER, "music>main.right"), db(-9.0));
    assert_eq!(desk.shown(&music), Some(-6.0));
}

#[test]
fn 切換按鈕只選一支推桿_程式也在別的裝置播放時不受影響() {
    let mut desk = game_on_speakers();
    let game = desk.listed("game@speakers");
    let pad = desk.pad(Mode::Toggle, vec![mute_action(&[&game])]);
    desk.press(&pad);
    desk.play_on("game", "headset");
    assert_eq!(game_mutes(&desk), [true, false]);
    desk.press(&pad);
    assert_eq!(game_mutes(&desk), [false, false]);
}

#[test]
fn 切換靜音整個程式後在一個裝置手動解除_另一個裝置仍靜音() {
    let mut desk = game_on_speakers();
    desk.play_on("game", "headset");
    let pad = mute_game(&mut desk, Mode::Toggle);
    desk.press(&pad);
    desk.mute(&desk.listed("game@headset"), false);
    assert_eq!(game_mutes(&desk), [true, false]);
    assert_eq!(desk.core.pad(&pad).unwrap().lamp, Lamp::Half);
}

#[test]
fn 切換按鈕開啟時關閉SoundFader並換裝置_重開後兩邊都靜音_關閉後恢復() {
    let mut desk = game_on_speakers();
    let pad = mute_game(&mut desk, Mode::Toggle);
    desk.press(&pad);
    let mut desk = desk.reopen();
    desk.play_on("game", "headset");
    desk.connect(APPS);
    assert_eq!(game_mutes(&desk), [true, true]);
    desk.press(&pad);
    assert_eq!(game_mutes(&desk), [false, false]);
}

#[test]
fn 切換按鈕靜音的程式關閉後重新開啟_維持靜音且按鈕關閉後恢復() {
    let mut desk = game_on_speakers();
    let game = desk.listed("game@speakers");
    let pad = desk.pad(Mode::Toggle, vec![mute_action(&[&game])]);
    desk.press(&pad);
    desk.leave("game@speakers");
    desk.play_on("game", "speakers");
    assert!(desk.is_app_muted("game@speakers"));
    desk.press(&pad);
    assert!(!desk.is_app_muted("game@speakers"));
}

#[test]
fn 使用者自己靜音的程式也在別的裝置播放_兩個裝置都維持靜音() {
    let mut desk = game_on_speakers();
    desk.mute(&desk.listed("game@speakers"), true);
    desk.solo(&desk.listed("browser"), true);
    desk.play_on("game", "headset");
    assert_eq!(game_mutes(&desk), [true, true]);
    assert!(desk.muted(&desk.listed("game@headset")));
}

#[test]
fn 獨奏中插件當掉而且程式換到別的裝置_只還原獨奏的靜音() {
    let mut desk = game_on_speakers();
    desk.solo(&desk.listed("browser"), true);
    desk.event(APPS, PluginEvent::Restarting);
    // 耳機上的是使用者自己靜音的
    let software = desk.software.get_mut(APPS).unwrap();
    software
        .values
        .insert("game@headset.mute".to_owned(), on(true));
    software.catalog.faders.push(app_on("game", "headset"));
    desk.connect(APPS);
    assert_eq!(game_mutes(&desk), [false, true]);
    assert!(desk.muted(&desk.listed("game@headset")));
}

#[test]
fn 裝置移除後接回_群組回到原位並保留名稱() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let speakers = desk.group(APPS, "speakers");
    desk.core
        .update_group(&speakers, Some(Some("喇叭".to_owned())), None, None)
        .unwrap();
    let catalog = desk.software[APPS].catalog.clone();
    let order = desk.core.layout().group_order.clone();

    let software = desk.software.get_mut(APPS).unwrap();
    software.catalog.groups.remove(0);
    software.catalog.faders.clear();
    desk.relist(APPS);
    desk.software.get_mut(APPS).unwrap().catalog = catalog;
    desk.relist(APPS);

    assert_eq!(desk.core.layout().group_order, order);
    assert_eq!(
        desk.core.layout().groups[&speakers].name.as_deref(),
        Some("喇叭")
    );
    assert!(desk.core.strip(&desk.listed("browser")).ready);
}

#[test]
fn 訂閱電平改變_只向插件要求訂閱的項目() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    desk.core
        .watch_meters(BTreeSet::from([Key::new(APPS, "browser.left")]));
    let effects = desk.core.take_effects();
    let [Effect::Watch { plugin, request }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(plugin, APPS);
    assert_eq!(request.meters, ["browser.left"]);
}

#[test]
fn 按鈕重疊或超出範圍_拒絕且對調可以一次完成() {
    let mut desk = Desk::new();
    let first = desk.pad(Mode::Tap, Vec::new());
    let second = desk.pad(Mode::Tap, Vec::new());
    let place = |id: &str, x: u8| sf_core::PadPlace {
        id: id.to_owned(),
        x,
        y: 0,
        w: None,
        h: None,
    };

    assert_eq!(
        desk.core.place_pads(&[place(&first, 1)]),
        Err(Error::Conflict(second.clone()))
    );
    assert!(matches!(
        desk.core.place_pads(&[place(&first, 8)]),
        Err(Error::Invalid(_))
    ));
    assert_eq!(
        desk.core.place_pads(&[place(&first, 1), place(&second, 0)]),
        Ok(())
    );
    assert_eq!(desk.core.layout().pads[&first].x, 1);
}

#[test]
fn 版面存檔後讀回_內容不變() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    desk.connect(APPS);
    let mic = desk.add("mic", "main");
    desk.add("music", "main");
    let effect = sf_core::Action::Option {
        option: Key::new(APPS, "effect"),
        item: "hall".to_owned(),
    };
    let pad = desk.pad(
        Mode::Toggle,
        vec![
            mute_action(&[&mic]),
            level_action(&mic, f64::NEG_INFINITY),
            effect,
        ],
    );
    desk.press(&pad);
    desk.core.add_scene("日常".to_owned()).unwrap();

    let layout = serde_json::to_string(desk.core.layout()).unwrap();
    let session = serde_json::to_string(&desk.session).unwrap();
    assert_eq!(
        serde_json::from_str::<sf_core::Layout>(&layout).unwrap(),
        *desk.core.layout()
    );
    assert_eq!(
        serde_json::from_str::<sf_core::Session>(&session).unwrap(),
        desk.session
    );
    assert_eq!(desk.session.levels[&mic].db, Some(Db(-12.0)));
    assert_eq!(
        desk.session.values[&Key::new(APPS, "effect")],
        Value::Choice("off".to_owned())
    );
}

fn data(entries: &[(&str, serde_json::Value)]) -> BTreeMap<String, serde_json::Value> {
    let entries = entries.iter();
    entries
        .map(|(id, value)| ((*id).to_owned(), value.clone()))
        .collect()
}

#[test]
fn 替一種排法存內容_其他排法與其他群組不變_清掉時只清這一種() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let main = desk.group(MIXER, "main");
    let core = &mut desk.core;
    core.arrange_groups(
        "test.a/x",
        &[],
        data(&[(&main, json!({ "x": 1 }))]),
        None,
        &BTreeMap::new(),
    )
    .unwrap();
    core.arrange_groups(
        "test.b/x",
        &[],
        data(&[(&main, json!([true, "二"]))]),
        None,
        &BTreeMap::new(),
    )
    .unwrap();
    let kept = |core: &sf_core::Core| core.layout().groups[&main].layout_data.clone();
    assert_eq!(
        kept(core),
        data(&[
            ("test.a/x", json!({ "x": 1 })),
            ("test.b/x", json!([true, "二"]))
        ])
    );
    core.arrange_groups(
        "test.a/x",
        &[],
        data(&[(&main, json!(null))]),
        None,
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(kept(core), data(&[("test.b/x", json!([true, "二"]))]));

    let shared = |core: &sf_core::Core| core.layout().layout_shared.clone();
    for (layout, value) in [
        ("test.a/x", json!([1])),
        ("test.b/x", json!({ "zones": 2 })),
    ] {
        core.arrange_groups(layout, &[], data(&[]), Some(value), &BTreeMap::new())
            .unwrap();
    }
    core.arrange_groups("test.a/x", &[], data(&[]), None, &BTreeMap::new())
        .unwrap();
    assert_eq!(
        shared(core),
        data(&[
            ("test.a/x", json!([1])),
            ("test.b/x", json!({ "zones": 2 }))
        ])
    );
    core.arrange_groups(
        "test.a/x",
        &[],
        data(&[]),
        Some(json!(null)),
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(shared(core), data(&[("test.b/x", json!({ "zones": 2 }))]));
}

#[test]
fn 排列有一項不正確_順序與內容都不變() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let core = &mut desk.core;
    let before = core.layout().clone();
    let mut order = before.group_order.clone();
    order.reverse();
    let main = &order[0];
    let deep = (0..17).fold(json!(1), |inner, _| json!([inner]));
    let fine = json!({ "x": 1 });
    for (layout, order, data) in [
        ("test.a/Grid", order.clone(), data(&[(main, fine.clone())])),
        (
            "test.a/grid",
            order.clone(),
            data(&[(main, json!("x".repeat(2047)))]),
        ),
        ("test.a/grid", order.clone(), data(&[(main, deep)])),
        (
            "test.a/grid",
            order.clone(),
            data(&[(main, fine.clone()), ("g99", fine.clone())]),
        ),
        (
            "test.a/grid",
            vec![main.clone(), main.clone()],
            data(&[(main, fine.clone())]),
        ),
    ] {
        assert!(
            core.arrange_groups(layout, &order, data, Some(json!(1)), &BTreeMap::new())
                .is_err(),
            "{layout}"
        );
        assert_eq!(*core.layout(), before);
    }
    let good = || data(&[(main, json!("x".repeat(2046)))]);
    let large = Some(json!("x".repeat(16383)));
    assert!(
        core.arrange_groups("test.a/grid", &order, good(), large, &BTreeMap::new())
            .is_err()
    );
    assert_eq!(*core.layout(), before);
    let folded = [(main.clone(), true), ("g99".into(), true)].into();
    assert!(
        core.arrange_groups("test.a/grid", &order, good(), None, &folded)
            .is_err()
    );
    assert_eq!(*core.layout(), before);
    let shared = Some(json!("x".repeat(16382)));
    core.arrange_groups("test.a/grid", &order, good(), shared, &BTreeMap::new())
        .unwrap();
    assert_eq!(core.layout().group_order, order);
}
