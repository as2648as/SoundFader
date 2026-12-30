//! 版面：新增與刪除推桿、群組、隱藏、順序、復原與系統裝置。
#![allow(non_snake_case)]

mod support;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;
use sf_core::{Effect, Error, Event, FaderPatch, Key, Mode, PluginEvent, RouteRequest, RouteSpec};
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
fn 列出路由前已經在軟體裡移除_不建立並顯示成不存在() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let chat = desk.adopt("chat", "main");

    let strip = desk.core.strip(&chat);
    assert_eq!(strip.availability, Availability::Absent);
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
fn 一支推桿綁兩個來源_一起移動() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let routes = ["mic", "music"]
        .map(|source| RouteSpec {
            source: Key::new(MIXER, source),
            channels: Vec::new(),
        })
        .to_vec();
    let patch = FaderPatch {
        routes: Some(routes),
        ..FaderPatch::default()
    };
    desk.core.update_fader(ME, &mic, patch).unwrap();
    desk.run();
    assert_eq!(desk.shown(&mic), Some(-6.0));

    desk.volume(&mic, 0.0);
    assert_eq!(*desk.value(MIXER, "music>main.left"), db(0.0));
    assert_eq!(*desk.value(MIXER, "mic>main.left"), db(-6.0));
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
fn 隱藏程式_其他裝置與之後出現的同一程式都隱藏() {
    let mut desk = Desk::new();
    let twin = |id: &str, group: &str| sf_protocol::Fader {
        identity: Some("steam".to_owned()),
        ..app(id, group)
    };
    let software = desk.software.get_mut(APPS).unwrap();
    software.catalog.faders.push(twin("steam-1", "speakers"));
    software.catalog.faders.push(twin("steam-2", "headset"));
    desk.connect(APPS);
    let first = desk.listed("steam-1");
    hide(&mut desk, &first, true);
    assert!(desk.core.hidden(&desk.listed("steam-2")));

    let software = desk.software.get_mut(APPS).unwrap();
    software.catalog.faders.push(twin("steam-3", "headset"));
    desk.relist(APPS);
    let third = desk.listed("steam-3");
    assert!(desk.core.hidden(&third));
    hide(&mut desk, &third, false);
    assert!(!desk.core.hidden(&first));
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

#[test]
fn 推桿換到別的群組_保留設定並解除獨奏() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let browser = desk.listed("browser");
    let patch = FaderPatch {
        name: Some(Some("上網".to_owned())),
        ..FaderPatch::default()
    };
    desk.core.update_fader(ME, &browser, patch).unwrap();
    desk.volume(&browser, -8.0);
    desk.solo(&browser, true);

    let software = desk.software.get_mut(APPS).unwrap();
    software.catalog.faders[0].group = "headset".to_owned();
    desk.relist(APPS);

    let headset = desk.group(APPS, "headset");
    assert_eq!(
        desk.core.strip_order(&headset),
        std::slice::from_ref(&browser)
    );
    assert_eq!(
        desk.core.layout().faders[&browser].look.name.as_deref(),
        Some("上網")
    );
    assert_eq!(desk.shown(&browser), Some(-8.0));
    assert!(!desk.core.strip(&browser).solo);
    assert_eq!(*desk.value(APPS, "game.mute"), on(false));
}

/// 程式在某個裝置上的推桿；音量與靜音的項目固定屬於那個裝置。
fn game_on(device: &str, id: &str) -> Fader {
    Fader {
        volumes: vec![format!("game@{device}.volume")],
        mutes: vec![format!("game@{device}.mute")],
        identity: Some("game".to_owned()),
        ..app(id, device)
    }
}

/// 遊戲在喇叭上，和瀏覽器同一組。
fn game_on_speakers() -> Desk {
    let mut desk = Desk::new();
    let software = desk.software.get_mut(APPS).unwrap();
    software.catalog.faders[1] = game_on("speakers", "game");
    for device in ["speakers", "headset"] {
        let values = [("volume", db(-5.0)), ("mute", on(false))];
        for (kind, value) in values {
            software
                .values
                .insert(format!("game@{device}.{kind}"), value);
        }
    }
    desk.connect(APPS);
    desk
}

/// 遊戲改在耳機播放，喇叭上的還留著。`is_new` 是剛在耳機新增的聲音，插件照抄喇叭的靜音。
fn move_to_headset(desk: &mut Desk, is_new: bool) {
    let software = desk.software.get_mut(APPS).unwrap();
    if is_new {
        let muted = software.values["game@speakers.mute"].clone();
        software
            .values
            .insert("game@headset.mute".to_owned(), muted);
    }
    software.catalog.faders[1] = game_on("headset", "game");
    let left = game_on("speakers", "game@speakers");
    software.catalog.faders.push(left);
    desk.relist(APPS);
}

fn game_mutes(desk: &Desk) -> [bool; 2] {
    ["speakers", "headset"].map(|device| {
        let id = format!("game@{device}.mute");
        *desk.value(APPS, &id) == on(true)
    })
}

#[test]
fn 獨奏中程式移到別的裝置_兩個裝置都不留下獨奏的靜音() {
    let mut desk = game_on_speakers();
    desk.solo(&desk.listed("browser"), true);
    assert_eq!(game_mutes(&desk), [true, false]);
    move_to_headset(&mut desk, true);
    desk.solo(&desk.listed("browser"), false);
    assert_eq!(game_mutes(&desk), [false, false]);
    assert!(!desk.muted(&desk.listed("game")));
    assert!(!desk.muted(&desk.listed("game@speakers")));
}

/// 插件照抄靜音之後、核心收到清單之前，獨奏可能剛好解除。
#[test]
fn 照抄獨奏的靜音後獨奏剛好解除_新的位置仍會解除靜音() {
    let mut desk = game_on_speakers();
    let browser = desk.listed("browser");
    desk.solo(&browser, true);
    desk.pause(APPS);
    move_to_headset(&mut desk, true);
    desk.solo(&browser, false);
    // 送出的順序是要清單、解除靜音；讀回先到
    desk.change(APPS, "game@speakers.mute", on(false));
    desk.resume(APPS);
    assert_eq!(game_mutes(&desk), [false, false]);
}

#[test]
fn 獨奏中程式在別的裝置新增聲音_新的推桿解除照抄的靜音() {
    let mut desk = game_on_speakers();
    desk.solo(&desk.listed("browser"), true);
    let software = desk.software.get_mut(APPS).unwrap();
    let new = game_on("headset", "game@headset");
    software.catalog.faders.push(new);
    software
        .values
        .insert("game@headset.mute".to_owned(), on(true));
    desk.relist(APPS);
    // 喇叭上的仍在獨奏，耳機那一組沒有獨奏
    assert_eq!(game_mutes(&desk), [true, false]);
    assert!(!desk.muted(&desk.listed("game@headset")));
}

/// 耳機上的靜音是使用者之前設定的，不是插件照抄的。
// 協定還不能說明靜音是照抄的，所以現在會解除；改好之後要拿掉 should_panic
#[test]
#[should_panic(expected = "left: [true, false]\n right: [true, true]")]
fn 按住靜音時出現本來就靜音的推桿_不解除它的靜音() {
    let mut desk = game_on_speakers();
    let game = desk.listed("game");
    let pad = desk.pad(Mode::Hold, vec![mute_action(&[&game])]);
    desk.press(&pad);
    let software = desk.software.get_mut(APPS).unwrap();
    software
        .values
        .insert("game@headset.mute".to_owned(), on(true));
    let headset = game_on("headset", "game@headset");
    software.catalog.faders.push(headset);
    desk.relist(APPS);
    assert_eq!(game_mutes(&desk), [true, true]);
    desk.release(&pad);
    assert_eq!(game_mutes(&desk), [false, true]);
}

#[test]
fn 切換按鈕開啟時程式移到別的裝置_按鈕只影響現在的位置() {
    let mut desk = game_on_speakers();
    let game = desk.listed("game");
    let pad = desk.pad(Mode::Toggle, vec![mute_action(&[&game])]);
    desk.press(&pad);
    move_to_headset(&mut desk, true);
    assert_eq!(game_mutes(&desk), [false, true]);
    desk.press(&pad);
    assert_eq!(game_mutes(&desk), [false, false]);
}

#[test]
fn 切換按鈕開啟時關閉SoundFader並換裝置_重開後原本的位置恢復() {
    let mut desk = game_on_speakers();
    let game = desk.listed("game");
    let pad = desk.pad(Mode::Toggle, vec![mute_action(&[&game])]);
    desk.press(&pad);
    let mut desk = desk.reopen();
    move_to_headset(&mut desk, false);
    desk.connect(APPS);
    assert_eq!(game_mutes(&desk), [false, false]);
}

#[test]
fn 切換按鈕靜音的程式關閉後重新開啟_維持靜音且按鈕關閉後恢復() {
    let mut desk = game_on_speakers();
    let game = desk.listed("game");
    let pad = desk.pad(Mode::Toggle, vec![mute_action(&[&game])]);
    desk.press(&pad);
    let closed = desk.software.get_mut(APPS).unwrap().catalog.faders.pop();
    desk.relist(APPS);
    let software = desk.software.get_mut(APPS).unwrap();
    software.catalog.faders.extend(closed);
    desk.relist(APPS);
    assert_eq!(game_mutes(&desk), [true, false]);
    desk.press(&pad);
    assert_eq!(game_mutes(&desk), [false, false]);
}

#[test]
fn 使用者自己靜音的程式移到別的裝置_兩個裝置都維持靜音() {
    let mut desk = game_on_speakers();
    desk.mute(&desk.listed("game"), true);
    desk.solo(&desk.listed("browser"), true);
    move_to_headset(&mut desk, true);
    assert_eq!(game_mutes(&desk), [true, true]);
    assert!(desk.muted(&desk.listed("game")));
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
    software.catalog.faders[1] = game_on("headset", "game");
    let left = game_on("speakers", "game@speakers");
    software.catalog.faders.push(left);
    desk.connect(APPS);
    assert_eq!(game_mutes(&desk), [false, true]);
    assert!(desk.muted(&desk.listed("game")));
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
