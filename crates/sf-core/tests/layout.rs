//! 版面：新增與刪除推桿、群組、隱藏、順序、復原與系統裝置。
#![allow(non_snake_case)]

mod support;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;
use sf_core::{
    Effect, Error, Event, FaderPatch, Id, Item, Key, Lamp, Look, PluginEvent, Screen, SourcePatch,
    Until,
};
use sf_protocol::{Availability, Db, Fader, Value};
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
    let unmute = mute_item(faders(&[&chat]), false);
    let pad = desk.pad(Until::Stay, vec![unmute]);
    assert_eq!(
        desk.core.press_pad(REMOTE, &pad, &[], desk.now),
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
    let music = desk.find("music", "main");

    assert_eq!(desk.shown(&music), Some(-6.0));
    assert!(desk.core.strip(&music).ready);
    assert!(desk.sent(MIXER).is_empty());
}

/// 變更推桿的來源；和目前相同時是重新接通。
fn reroute(desk: &mut Desk, id: &str, source: &str) -> Result<(), Error> {
    let patch = FaderPatch {
        source: Some(Key::new(MIXER, source)),
        ..FaderPatch::default()
    };
    let result = desk.core.update_fader(ME, id, patch);
    desk.run();
    result
}

/// 在軟體裡直接加上項目，例如接通另一個接孔。
fn link(desk: &mut Desk, plugin: &str, items: &[(&str, Value)]) {
    let software = desk.software.get_mut(plugin).unwrap();
    for (id, value) in items {
        software.values.insert((*id).to_owned(), value.clone());
    }
}

fn unlink_items(desk: &mut Desk, plugin: &str, items: &[&str]) {
    let software = desk.software.get_mut(plugin).unwrap();
    software
        .values
        .retain(|id, _| !items.contains(&id.as_str()));
}

/// 核心正在向插件要清單。
fn is_listing(desk: &mut Desk) -> bool {
    let effects = desk.core.take_effects();
    effects.iter().any(|it| matches!(it, Effect::List { .. }))
}

const CHAT: [(&str, Value); 2] = [
    ("chat>main.left", Value::Level(Db(-8.0))),
    ("chat>main.mute", Value::Switch(false)),
];

#[test]
fn 新增前剛在軟體裡接通_採用目前的值且不送出設定() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    link(&mut desk, MIXER, &CHAT);
    let chat = desk.add("chat", "main");
    assert_eq!(desk.shown(&chat), Some(-8.0));
    assert!(!desk.muted(&chat));
    assert!(desk.sent(MIXER).is_empty());
}

#[test]
fn 新增時還在等先前的清單_專程查過才決定要不要建立() {
    let mut desk = Desk::new();
    let software = desk.software.get_mut(MIXER).unwrap();
    software.found.insert("chat>main".to_owned());
    // 先前的清單說沒有接通，但使用者剛在軟體裡接好
    let old = software.list(&[]);
    software.found.clear();
    desk.connect(MIXER);
    desk.core
        .plugin_event(MIXER, PluginEvent::Changed, desk.now);
    let Some(Effect::List { tag, .. }) = desk.core.take_effects().pop() else {
        panic!("沒有要清單");
    };
    link(&mut desk, MIXER, &CHAT);
    let chat = desk.add("chat", "main");
    desk.event(MIXER, PluginEvent::Listed { tag, catalog: old });
    assert_eq!(desk.shown(&chat), Some(-8.0));
    assert!(desk.sent(MIXER).is_empty());
}

#[test]
fn 編號不同的清單_不採用() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let count = desk.core.layout().groups.len();
    let catalog = desk.software[APPS].catalog.clone();
    desk.core
        .plugin_event(MIXER, PluginEvent::Changed, desk.now);
    assert!(is_listing(&mut desk));
    desk.event(MIXER, PluginEvent::Listed { tag: 0, catalog });
    assert_eq!(desk.core.layout().groups.len(), count);
}

#[test]
fn 插件找到新的路由_採用目前的值_獨奏中只先靜音() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.find("music", "main");
    assert_eq!(desk.shown(&music), Some(-6.0));
    assert!(desk.sent(MIXER).is_empty());

    desk.solo(&mic, true);
    desk.forget_sent();
    link(&mut desk, MIXER, &CHAT);
    let chat = desk.find("chat", "main");
    let sent: Vec<_> = desk.sent(MIXER).iter().map(|it| it.id.as_str()).collect();
    assert_eq!(sent, ["chat>main.mute"]);
    assert_eq!(*desk.value(MIXER, "chat>main.mute"), on(true));
    assert!(!desk.muted(&chat));
    desk.solo(&mic, false);
    assert_eq!(*desk.value(MIXER, "chat>main.mute"), on(false));
}

#[test]
fn 接通的接孔增加再減少_不送出設定_名稱與按鈕都留著() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let patch = FaderPatch {
        name: Some(Some("主麥".to_owned())),
        ..FaderPatch::default()
    };
    desk.core.update_fader(ME, &mic, patch).unwrap();
    let pad = desk.pad(Until::Press, vec![mute_action(&[&mic])]);

    let more = ["3", "4", "5", "6", "7", "8"].map(|jack| format!("mic>main.{jack}"));
    for id in &more {
        link(&mut desk, MIXER, &[(id, db(-3.0))]);
    }
    desk.relist(MIXER);
    assert_eq!(desk.route("mic", "main"), Some(mic.clone()));
    assert_eq!(desk.shown(&mic), Some(-3.0));

    unlink_items(&mut desk, MIXER, &more.each_ref().map(String::as_str));
    desk.relist(MIXER);
    assert_eq!(desk.shown(&mic), Some(-12.0));
    assert!(desk.sent(MIXER).is_empty());
    let look = &desk.core.layout().faders[&mic].look;
    assert_eq!(look.name.as_deref(), Some("主麥"));
    desk.press(&pad);
    assert!(desk.muted(&mic));
}

#[test]
fn 最大聲的接孔中斷_改用剩下最大聲的_之後調整不跳升() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let music = desk.add("music", "main");
    unlink_items(&mut desk, MIXER, &["music>main.left"]);
    desk.relist(MIXER);
    assert_eq!(desk.shown(&music), Some(-9.0));
    assert!(desk.core.strip(&music).ready);
    assert!(desk.sent(MIXER).is_empty());
    desk.volume(&music, -10.0);
    assert_eq!(*desk.value(MIXER, "music>main.right"), db(-10.0));
}

#[test]
fn 靜音按鈕開啟時多接通一個接孔_跟著靜音_關閉後恢復() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(Until::Press, vec![mute_action(&[&mic])]);
    desk.press(&pad);
    link(
        &mut desk,
        MIXER,
        &[
            ("mic>main.third", db(-12.0)),
            ("mic>main.third.mute", on(false)),
        ],
    );
    desk.relist(MIXER);
    let muted = |desk: &Desk| {
        ["mic>main.mute", "mic>main.third.mute"].map(|id| *desk.value(MIXER, id) == on(true))
    };
    assert_eq!(muted(&desk), [true, true]);
    desk.press(&pad);
    assert_eq!(muted(&desk), [false, false]);
}

/// 喇叭上的推桿，每個接孔有自己的音量與靜音。
fn jacks(source: &str, jacks: &[&str]) -> Fader {
    Fader {
        volumes: jacks.iter().map(|jack| format!("{jack}.volume")).collect(),
        mutes: jacks.iter().map(|jack| format!("{jack}.mute")).collect(),
        ..app(source, "speakers")
    }
}

#[test]
fn 改切分使兩支推桿合併再分開_不送出設定_名稱與按鈕都留著() {
    let mut desk = Desk::new();
    let split = [jacks("mic", &["1"]), jacks("chat", &["2"])];
    link(
        &mut desk,
        APPS,
        &[
            ("1.volume", db(-3.0)),
            ("1.mute", on(false)),
            ("2.volume", db(-20.0)),
            ("2.mute", on(true)),
        ],
    );
    desk.software.get_mut(APPS).unwrap().catalog.faders = split.to_vec();
    desk.connect(APPS);
    let [mic, chat] = ["mic", "chat"].map(|id| desk.listed(id));
    let patch = FaderPatch {
        name: Some(Some("聊天".to_owned())),
        ..FaderPatch::default()
    };
    desk.core.update_fader(ME, &chat, patch).unwrap();
    let pad = desk.pad(Until::Press, vec![level_action(&chat, -30.0)]);

    let merged = vec![jacks("mic", &["1", "2"])];
    desk.software.get_mut(APPS).unwrap().catalog.faders = merged;
    desk.relist(APPS);
    assert_eq!(desk.shown(&mic), Some(-3.0));
    // 還有聲音，所以不算靜音
    assert!(!desk.muted(&mic));
    assert!(!desk.core.strip(&chat).listed);

    // 併到較晚出現的那一支也一樣
    let merged = vec![jacks("chat", &["1", "2"])];
    desk.software.get_mut(APPS).unwrap().catalog.faders = merged;
    desk.relist(APPS);
    assert_eq!(desk.shown(&chat), Some(-3.0));

    desk.software.get_mut(APPS).unwrap().catalog.faders = split.to_vec();
    desk.relist(APPS);
    assert_eq!(desk.listed("chat"), chat);
    assert_eq!(desk.shown(&chat), Some(-20.0));
    assert!(desk.muted(&chat));
    assert!(desk.sent(APPS).is_empty());
    let look = &desk.core.layout().faders[&chat].look;
    assert_eq!(look.name.as_deref(), Some("聊天"));
    desk.press(&pad);
    assert_eq!(*desk.value(APPS, "2.volume"), db(-30.0));
    assert_eq!(*desk.value(APPS, "1.volume"), db(-3.0));
}

#[test]
fn 路由在軟體裡中斷_顯示成沒有接通_重新接通時先靜音() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    desk.unlink("mic>main");
    let strip = desk.core.strip(&mic);
    assert_eq!(strip.availability, Availability::Unlinked);
    assert!(!strip.ready);
    assert!(desk.sent(MIXER).is_empty());

    reroute(&mut desk, &mic, "mic").unwrap();
    assert!(desk.sent(MIXER).iter().all(|item| item.create));
    assert_eq!(desk.sent(MIXER)[0].value, on(true));
    assert!(desk.muted(&mic));
    assert_eq!(desk.shown(&mic), Some(0.0));
}

#[test]
fn 已經接通時指定相同的來源_不改變() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let patch = FaderPatch {
        source: Some(Key::new(MIXER, "mic")),
        ..FaderPatch::default()
    };
    desk.core.update_fader(ME, &mic, patch).unwrap();
    assert!(!is_listing(&mut desk));
    assert!(desk.core.strip(&mic).ready);
}

#[test]
fn 重新接通的推桿原本就是0dB而且靜音_仍然建立() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    desk.volume(&mic, 0.0);
    desk.mute(&mic, true);
    desk.unlink("mic>main");
    desk.forget_sent();
    reroute(&mut desk, &mic, "mic").unwrap();
    assert_eq!(desk.sent(MIXER).len(), 3);
    assert_eq!(*desk.value(MIXER, "mic>main.mute"), on(true));
}

#[test]
fn 按鈕調高音量後多接通一個同樣大聲的接孔_關閉後仍是它原本的音量() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(Until::Press, vec![level_action(&mic, -2.0)]);
    desk.press(&pad);
    link(&mut desk, MIXER, &[("mic>main.third", db(-2.0))]);
    desk.relist(MIXER);
    desk.press(&pad);
    assert_eq!(*desk.value(MIXER, "mic>main.third"), db(-2.0));
    assert_eq!(*desk.value(MIXER, "mic>main.left"), db(-12.0));
}

#[test]
fn 建立路由還沒有結果時清單說沒有接通_繼續等_失敗後才算沒有接通() {
    let mut desk = Desk::new();
    let software = desk.software.get_mut(MIXER).unwrap();
    let items = ["left", "right", "mute"].map(|it| format!("chat>main.{it}"));
    software.stuck = BTreeSet::from(items);
    desk.connect(MIXER);
    let chat = desk.add("chat", "main");
    desk.relist(MIXER);
    let state = |desk: &Desk| desk.core.strip(&chat).availability;
    assert_eq!(state(&desk), Availability::Active);

    desk.wait(5_000);
    assert_eq!(state(&desk), Availability::Unlinked);
    let failed =
        |event: &Event| matches!(event, Event::FaderFailed { fader, .. } if *fader == chat);
    assert_eq!(desk.events.iter().filter(|it| failed(it)).count(), 1);
}

#[test]
fn 來源的裝置不在_不能新增() {
    let mut desk = Desk::new();
    let software = desk.software.get_mut(MIXER).unwrap();
    software.catalog.sources[3].availability = Availability::Absent;
    desk.connect(MIXER);
    let result = desk.try_add(ME, "chat", "main");
    assert!(matches!(result, Err(Error::Offline(_))));
}

#[test]
fn 復原新增的推桿_軟體裡還接通所以改成隱藏() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let before = desk.core.layout().clone();
    let chat = desk.add("chat", "main");
    desk.core.replace_layout(before).unwrap();
    desk.run();
    desk.relist(MIXER);
    assert_eq!(desk.route("chat", "main"), Some(chat.clone()));
    assert!(desk.core.hidden(&chat, Screen::Main));
}

#[test]
fn 復原變更來源_後來自動列出的原路由讓出位置() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let before = desk.core.layout().faders[&mic].clone();
    reroute(&mut desk, &mic, "web").unwrap();
    let listed = desk.find("mic", "main");
    assert_ne!(listed, mic);

    let mut layout = desk.core.layout().clone();
    layout.faders.insert(mic.clone(), before);
    desk.core.replace_layout(layout).unwrap();
    desk.run();
    assert_eq!(desk.route("mic", "main"), Some(mic.clone()));
    assert!(!desk.core.layout().faders.contains_key(&listed));
    assert_eq!(desk.shown(&mic), Some(-12.0));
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
    let order = desk.core.strip_order(&main, Screen::Main);

    let kept = desk.software[MIXER].values.clone();
    desk.unlink("mic>main");
    desk.core.remove_fader(&mic).unwrap();
    desk.run();
    desk.software.get_mut(MIXER).unwrap().values = kept;
    desk.core.replace_layout(before).unwrap();
    desk.run();

    assert_eq!(desk.core.strip_order(&main, Screen::Main), order);
    assert_eq!(
        desk.core.layout().faders[&mic].look.name.as_deref(),
        Some("主麥")
    );
    assert_eq!(desk.shown(&mic), Some(-20.0));
    assert!(desk.core.strip(&mic).ready);
}

#[test]
fn 軟體裡還有的推桿_不能刪除只能隱藏() {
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
    assert!(desk.core.hidden(&speakers, Screen::Main));
    assert!(!desk.core.hidden(&desk.listed("game@headset"), Screen::Main));
}

#[test]
fn 插件預設隱藏_使用者選擇顯示後以使用者為準() {
    let mut desk = Desk::new();
    desk.software.get_mut(APPS).unwrap().catalog.faders[1].hidden = true;
    desk.connect(APPS);
    let game = desk.listed("game");
    assert!(desk.core.hidden(&game, Screen::Main));
    hide(&mut desk, &game, false);
    desk.relist(APPS);
    assert!(!desk.core.hidden(&game, Screen::Main));
}

#[test]
fn 隱藏的推桿_排在最後且重新顯示後回到原位() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    let main = desk.group(MIXER, "main");
    let master = desk.master(MIXER, "main");

    hide(&mut desk, &mic, true);
    assert_eq!(
        desk.core.strip_order(&main, Screen::Main),
        [music.clone(), master.clone(), mic.clone()]
    );
    hide(&mut desk, &mic, false);
    assert_eq!(
        desk.core.strip_order(&main, Screen::Main),
        [mic, music, master]
    );
}

#[test]
fn 鎖定的推桿_其他推桿重新排序時留在同一格() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    let web = desk.add("web", "main");
    let main = desk.group(MIXER, "main");
    let master = desk.master(MIXER, "main");
    let patch = FaderPatch {
        locked: Some(true),
        ..FaderPatch::default()
    };
    desk.core.update_fader(ME, &music, patch).unwrap();

    desk.core
        .order_faders(&main, &[web.clone(), mic.clone()])
        .unwrap();
    assert_eq!(
        desk.core.strip_order(&main, Screen::Main),
        [web, music, mic, master]
    );
}

#[test]
fn 調整順序時有隱藏的推桿_隱藏的留在原位() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    let web = desk.add("web", "main");
    let main = desk.group(MIXER, "main");
    let master = desk.master(MIXER, "main");
    hide(&mut desk, &music, true);

    desk.core
        .order_faders(&main, &[web.clone(), mic.clone()])
        .unwrap();
    hide(&mut desk, &music, false);
    assert_eq!(
        desk.core.strip_order(&main, Screen::Main),
        [web, music, mic, master]
    );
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
    assert_eq!(headset.source_key().as_ref(), Some(&source));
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
    let pad = desk.pad(Until::Release, vec![mute_action(&[&game])]);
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

fn mute_game(desk: &mut Desk, mode: Until) -> Id {
    let action = mute_item(kind(APPS, "game"), true);
    desk.pad(mode, vec![action])
}

#[test]
fn 切換靜音整個程式_換到新裝置仍靜音_關閉後兩邊都恢復() {
    let mut desk = game_on_speakers();
    let pad = mute_game(&mut desk, Until::Press);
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
    let pad = mute_game(&mut desk, Until::Release);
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
    let pad = mute_game(&mut desk, Until::Press);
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
    for mode in [Until::Press, Until::Release] {
        let mut desk = game_on_speakers();
        desk.play_on("game", "headset");
        desk.leave("game@headset");
        let pad = mute_game(&mut desk, mode);
        desk.press(&pad);
        desk.play_on("game", "headset");
        assert_eq!(game_mutes(&desk), [true, true], "{mode:?}");
        if mode == Until::Release {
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
    let main = desk.master(MIXER, "main");
    let pad = desk.pad(Until::Release, vec![level_action(&main, -40.0)]);
    desk.press(&pad);
    let music = desk.find("music", "main");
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
    let pad = desk.pad(Until::Press, vec![mute_action(&[&game])]);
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
    let pad = mute_game(&mut desk, Until::Press);
    desk.press(&pad);
    desk.mute(&desk.listed("game@headset"), false);
    assert_eq!(game_mutes(&desk), [true, false]);
    assert_eq!(desk.core.pad(&pad).unwrap().lamp, Lamp::Half);
}

#[test]
fn 切換按鈕開啟時關閉SoundFader並換裝置_重開後兩邊都靜音_關閉後恢復() {
    let mut desk = game_on_speakers();
    let pad = mute_game(&mut desk, Until::Press);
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
    let pad = desk.pad(Until::Press, vec![mute_action(&[&game])]);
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
        .update_group(
            Screen::Main,
            &speakers,
            Some(Some("喇叭".to_owned())),
            None,
            None,
        )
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
    let first = desk.pad(Until::Stay, Vec::new());
    let second = desk.pad(Until::Stay, Vec::new());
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
    let effect = Item::Option {
        option: Key::new(APPS, "effect"),
        item: "hall".to_owned(),
    };
    let pad = desk.pad(
        Until::Press,
        vec![
            mute_action(&[&mic]),
            level_action(&mic, f64::NEG_INFINITY),
            effect,
        ],
    );
    desk.press(&pad);
    desk.capture();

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
        Screen::Main,
        "test.a/x",
        &[],
        data(&[(&main, json!({ "x": 1 }))]),
        None,
        &BTreeMap::new(),
    )
    .unwrap();
    core.arrange_groups(
        Screen::Main,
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
        Screen::Main,
        "test.a/x",
        &[],
        data(&[(&main, json!(null))]),
        None,
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(kept(core), data(&[("test.b/x", json!([true, "二"]))]));

    let shared = |core: &sf_core::Core| core.layout().saved.main.layout_shared.clone();
    for (layout, value) in [
        ("test.a/x", json!([1])),
        ("test.b/x", json!({ "zones": 2 })),
    ] {
        core.arrange_groups(
            Screen::Main,
            layout,
            &[],
            data(&[]),
            Some(value),
            &BTreeMap::new(),
        )
        .unwrap();
    }
    core.arrange_groups(
        Screen::Main,
        "test.a/x",
        &[],
        data(&[]),
        None,
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(
        shared(core),
        data(&[
            ("test.a/x", json!([1])),
            ("test.b/x", json!({ "zones": 2 }))
        ])
    );
    core.arrange_groups(
        Screen::Main,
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
            core.arrange_groups(
                Screen::Main,
                layout,
                &order,
                data,
                Some(json!(1)),
                &BTreeMap::new()
            )
            .is_err(),
            "{layout}"
        );
        assert_eq!(*core.layout(), before);
    }
    let good = || data(&[(main, json!("x".repeat(2046)))]);
    let large = Some(json!("x".repeat(16383)));
    assert!(
        core.arrange_groups(
            Screen::Main,
            "test.a/grid",
            &order,
            good(),
            large,
            &BTreeMap::new()
        )
        .is_err()
    );
    assert_eq!(*core.layout(), before);
    let folded = [(main.clone(), true), ("g99".into(), true)].into();
    assert!(
        core.arrange_groups(Screen::Main, "test.a/grid", &order, good(), None, &folded)
            .is_err()
    );
    assert_eq!(*core.layout(), before);
    let shared = Some(json!("x".repeat(16382)));
    core.arrange_groups(
        Screen::Main,
        "test.a/grid",
        &order,
        good(),
        shared,
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(core.layout().group_order, order);
}
