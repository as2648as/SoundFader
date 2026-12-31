//! 功能的組合：依序執行、多選一、等待、確認與誰能按。
#![allow(non_snake_case)]

mod support;

use sf_core::{
    Amount, By, Countdown, Error, Event, Function, Id, Item, Key, Lamp, PadChoice, Path, Pressed,
    Reason, Stopped, Until,
};
use sf_protocol::{CommandState, Connection, Db, RunEvent, State};
use support::*;

fn stay(items: Vec<Item>) -> Function {
    Function::set(Until::Stay, items)
}

fn press_set(items: Vec<Item>) -> Function {
    Function::set(Until::Press, items)
}

fn hold_set(items: Vec<Item>) -> Function {
    Function::set(Until::Release, items)
}

fn menu(choices: Vec<Function>) -> Function {
    let choices = choices.into_iter().map(|function| PadChoice {
        name: String::new(),
        function,
    });
    Function::Choose {
        next: false,
        choices: choices.collect(),
        confirm: false,
    }
}

fn lamp(desk: &Desk, pad: &str) -> Lamp {
    desk.core.pad(pad).unwrap().lamp
}

fn both() -> (Desk, Id, Id) {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    (desk, mic, music)
}

/// 調小聲，等 30 分鐘，再靜音。
fn sleep_pad(desk: &mut Desk, mic: &Id) -> Id {
    desk.function(Function::sequence(vec![
        stay(vec![level_action(mic, -20.0)]),
        Function::wait(1_800),
        stay(vec![mute_action(&[mic])]),
    ]))
}

#[test]
fn 按住功能_放開就恢復_不管哪一層() {
    let (mut desk, mic, music) = both();
    let pad = desk.function(Function::sequence(vec![
        hold_set(vec![mute_action(&[&mic])]),
        press_set(vec![mute_action(&[&music])]),
    ]));
    desk.press(&pad);
    assert!(desk.muted(&mic) && desk.muted(&music));
    assert_eq!(lamp(&desk, &pad), Lamp::On);

    desk.release(&pad);
    assert!(!desk.muted(&mic) && desk.muted(&music));
    assert_eq!(lamp(&desk, &pad), Lamp::Half);

    desk.press(&pad);
    assert!(!desk.muted(&music));
}

#[test]
fn 依序執行已經相符的靜音_開始時不解除_結束時恢復原本的樣子() {
    let (mut desk, mic, music) = both();
    desk.mute(&mic, true);
    let pad = desk.function(Function::sequence(vec![
        press_set(vec![mute_action(&[&mic])]),
        press_set(vec![mute_action(&[&music])]),
    ]));
    desk.press(&pad);
    assert!(desk.muted(&mic) && desk.muted(&music));
    desk.press(&pad);
    assert!(desk.muted(&mic) && !desk.muted(&music));
}

#[test]
fn 等待的時間到_才執行後面的步驟() {
    let (mut desk, mic, _) = both();
    let pad = sleep_pad(&mut desk, &mic);
    let started = desk.now;
    desk.press(&pad);
    desk.release(&pad);
    assert_eq!(desk.shown(&mic), Some(-20.0));
    let wait = desk.core.pad(&pad).unwrap().wait;
    let ends = started + 1_800_000;
    assert_eq!(
        wait,
        Some(Countdown {
            ends,
            seconds: 1_800
        })
    );
    assert_eq!(lamp(&desk, &pad), Lamp::On);
    assert_eq!(desk.core.next_deadline(), Some(ends));
    assert!(desk.core.has_temporary());

    desk.wait(1_799_999);
    assert!(!desk.muted(&mic));
    desk.wait(1);
    assert!(desk.muted(&mic));
    assert_eq!(lamp(&desk, &pad), Lamp::None);
    assert!(!desk.core.has_temporary());
}

#[test]
fn 等待中再按一次_停止而且後面的步驟不執行() {
    let (mut desk, mic, _) = both();
    let pad = sleep_pad(&mut desk, &mic);
    desk.press(&pad);
    desk.press(&pad);
    desk.wait(1_800_000);
    assert!(!desk.muted(&mic));
    assert_eq!(desk.shown(&mic), Some(-20.0));
}

#[test]
fn 晚了一分鐘以上才輪到執行_停止並說明原因() {
    for (late, is_muted) in [(60_000, true), (60_001, false)] {
        let (mut desk, mic, _) = both();
        let pad = sleep_pad(&mut desk, &mic);
        desk.press(&pad);
        desk.wait(1_800_000 + late);
        assert_eq!(desk.muted(&mic), is_muted, "{late}");
        let reason = Stopped::Late;
        let expected = [Event::PadStopped { pad, reason }];
        assert_eq!(desk.events, expected[..usize::from(!is_muted)], "{late}");
    }
}

#[test]
fn 等待中結束程式_已經做的維持不變並說明() {
    let (mut desk, mic, _) = both();
    let pad = sleep_pad(&mut desk, &mic);
    desk.press(&pad);
    desk.core.release_temporary(None);
    desk.run();
    assert_eq!(desk.shown(&mic), Some(-20.0));
    let reason = Stopped::Quit;
    assert_eq!(desk.events, [Event::PadStopped { pad, reason }]);
}

#[test]
fn 等待之後放要有人在場的步驟_標示原因而且整顆按鈕不開始() {
    let (mut desk, mic, _) = both();
    let restart = Function::command(Key::new(MIXER, "restart"));
    for (step, reason) in [
        (restart, Reason::Confirm),
        (hold_set(vec![mute_action(&[&mic])]), Reason::Hold),
        (menu(vec![stay(Vec::new())]), Reason::Menu),
    ] {
        let pad = desk.function(Function::sequence(vec![
            stay(vec![level_action(&mic, -20.0)]),
            Function::sequence(vec![Function::wait(1)]),
            step,
        ]));
        let state = desk.core.pad(&pad).unwrap();
        let problems: Vec<(Path, Reason)> = state
            .problems
            .into_iter()
            .map(|it| (it.at, it.reason))
            .collect();
        assert_eq!(problems, [(vec![2], reason)]);
        assert!(!state.enabled);
        assert!(desk.core.press_pad(ME, &pad, &[], desk.now).is_err());
        desk.run();
        assert_eq!(desk.shown(&mic), Some(-12.0));
        desk.core.remove_pad(&pad).unwrap();
    }
}

#[test]
fn 等待期間推桿變成要有人在場才能解除靜音_時間到時停止() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    desk.add("mic", "main");
    let pad = desk.function(Function::sequence(vec![
        Function::wait(10),
        stay(vec![mute_item(kind(MIXER, "chat"), false)]),
    ]));
    desk.press(&pad);
    let chat = desk.try_add(REMOTE, "chat", "main").unwrap();
    desk.wait(10_000);
    assert!(desk.muted(&chat));
    let reason = Stopped::NeedsPerson;
    assert_eq!(desk.events, [Event::PadStopped { pad, reason }]);
}

#[test]
fn 外部連線新建的路由_在視窗按一次按鈕就解除靜音() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let chat = desk.try_add(REMOTE, "chat", "main").unwrap();
    let pad = desk.pad(Until::Stay, vec![mute_item(faders(&[&chat]), false)]);
    let by_remote = desk.core.press_pad(REMOTE, &pad, &[], desk.now);
    assert_eq!(by_remote, Err(Error::LocalOnly));
    desk.press(&pad);
    assert!(!desk.muted(&chat));
}

#[test]
fn 選單的每一項_列出直接選它需要什麼() {
    let (mut desk, mic, music) = both();
    let mut asks = stay(vec![mute_action(&[&music])]);
    let Function::Set { confirm, .. } = &mut asks else {
        unreachable!()
    };
    *confirm = true;
    let pad = desk.function(menu(vec![
        stay(vec![mute_action(&[&mic])]),
        hold_set(vec![mute_action(&[&mic])]),
        asks,
    ]));
    let picks = desk.core.pad(&pad).unwrap().picks;
    let needs: Vec<_> = picks
        .iter()
        .map(|pick| (pick.at.clone(), pick.needs.hold, pick.needs.person))
        .collect();
    let expected = [
        (vec![0], false, false),
        (vec![1], true, false),
        (vec![2], false, true),
    ];
    assert_eq!(needs, expected);
}

#[test]
fn 亮著的按鈕再按會解除外部連線新建路由的靜音_外部連線不能按() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let chat = desk.try_add(REMOTE, "chat", "main").unwrap();
    let pad = desk.pad(Until::Press, vec![mute_action(&[&chat])]);
    assert_eq!(lamp(&desk, &pad), Lamp::On);
    let by_remote = desk.core.press_pad(REMOTE, &pad, &[], desk.now);
    assert_eq!(by_remote, Err(Error::LocalOnly));
    desk.press(&pad);
    assert!(!desk.muted(&chat));
}

#[test]
fn 看不到畫面的來源_不能開選單也不能按住_指定選項就可以() {
    let (mut desk, mic, music) = both();
    let options = [&mic, &music].map(|id| stay(vec![mute_action(&[id])]));
    let pad = desk.function(menu(options.to_vec()));
    let press = |desk: &mut Desk, by: By, pad: &Id, at: &[usize]| {
        let result = desk.core.press_pad(by, pad, at, desk.now);
        desk.run();
        result.is_ok()
    };
    assert!(!press(&mut desk, REMOTE, &pad, &[]));
    assert!(press(&mut desk, REMOTE, &pad, &[1]));
    assert!(!desk.muted(&mic) && desk.muted(&music));

    let talk = desk.function(hold_set(vec![mute_action(&[&mic])]));
    assert!(!press(&mut desk, REMOTE, &talk, &[]));
    let shortcut = By {
        actor: 5,
        local: false,
        can_hold: true,
    };
    assert!(press(&mut desk, shortcut, &talk, &[]));
    assert!(desk.muted(&mic));
    // 再按一次就是結束，也不能替按住的人放開
    assert!(!press(&mut desk, REMOTE, &talk, &[]));
    assert!(desk.muted(&mic));
    desk.core.release_actor(5, desk.now);
    desk.run();
    assert!(!desk.muted(&mic));
}

#[test]
fn 選單的一項是放開就恢復_按住那一項才生效() {
    let (mut desk, mic, _) = both();
    let pad = desk.function(menu(vec![hold_set(vec![mute_action(&[&mic])])]));
    let opened = desk.core.press_pad(ME, &pad, &[], desk.now);
    assert_eq!(opened, Ok(Pressed::Menu));
    desk.release(&pad);
    assert_eq!(desk.core.pad(&pad).unwrap().menu, Some(Vec::new()));
    desk.choose(&pad, &[0]);
    assert!(desk.muted(&mic));
    desk.release(&pad);
    assert!(!desk.muted(&mic));
}

#[test]
fn 選單關掉而沒有選_結束先前的步驟而且後面的不執行() {
    let (mut desk, mic, music) = both();
    let pad = desk.function(Function::sequence(vec![
        press_set(vec![mute_action(&[&mic])]),
        menu(vec![stay(Vec::new())]),
        stay(vec![mute_action(&[&music])]),
    ]));
    desk.press(&pad);
    assert!(desk.muted(&mic));
    desk.core.close_pad(&pad).unwrap();
    desk.core.close_pad(&pad).unwrap();
    desk.run();
    assert!(!desk.muted(&mic) && !desk.muted(&music));
    assert_eq!(lamp(&desk, &pad), Lamp::Off);
}

#[test]
fn 從選單選了之後_繼續後面的步驟() {
    let (mut desk, mic, music) = both();
    let pad = desk.function(Function::sequence(vec![
        menu(vec![stay(Vec::new()), stay(vec![mute_action(&[&mic])])]),
        stay(vec![mute_action(&[&music])]),
    ]));
    desk.press(&pad);
    assert!(!desk.muted(&music));
    desk.choose(&pad, &[0, 1]);
    assert!(desk.muted(&mic) && desk.muted(&music));
}

#[test]
fn 換到多選一的另一個_先結束正在進行的那一個() {
    let (mut desk, mic, music) = both();
    let options = [&mic, &music].map(|id| press_set(vec![mute_action(&[id])]));
    let pad = desk.function(menu(options.to_vec()));
    desk.choose(&pad, &[0]);
    assert!(desk.muted(&mic));
    assert_eq!(desk.core.pad(&pad).unwrap().current, Some(0));
    desk.choose(&pad, &[1]);
    assert!(!desk.muted(&mic) && desk.muted(&music));
    assert_eq!(lamp(&desk, &pad), Lamp::On);
    desk.press(&pad);
    assert!(!desk.muted(&music));
}

#[test]
fn 等待中修改按鈕的功能_停止並恢復原狀() {
    let (mut desk, mic, _) = both();
    let pad = desk.function(Function::sequence(vec![
        press_set(vec![mute_action(&[&mic])]),
        Function::wait(5),
    ]));
    desk.press(&pad);
    let mut settings = desk.core.layout().pads[&pad].clone();
    settings.text = "改名不影響".to_owned();
    desk.core.update_pad(&pad, settings.clone()).unwrap();
    desk.run();
    assert!(desk.muted(&mic));
    settings.function = Function::default();
    desk.core.update_pad(&pad, settings).unwrap();
    desk.run();
    assert!(!desk.muted(&mic));
    assert!(!desk.core.has_temporary());
}

#[test]
fn 組合裡維持到再按一次的效果_重新開啟程式後仍能結束() {
    let (mut desk, mic, _) = both();
    let pad = desk.function(Function::sequence(vec![
        stay(Vec::new()),
        press_set(vec![mute_action(&[&mic])]),
    ]));
    desk.press(&pad);
    let mut desk = desk.reopen();
    desk.connect(MIXER);
    assert_eq!(lamp(&desk, &pad), Lamp::On);
    desk.press(&pad);
    assert!(!desk.muted(&mic));
}

#[test]
fn 直接執行的功能_再執行一次就恢復_重新開啟程式後也一樣() {
    let (mut desk, mic, _) = both();
    let function = press_set(vec![level_action(&mic, -20.0)]);
    let run = |desk: &mut Desk| {
        let result = desk.core.run_function(ME, function.clone(), desk.now);
        assert_eq!(result, Ok(Pressed::Done));
        desk.run();
    };
    run(&mut desk);
    assert_eq!(desk.shown(&mic), Some(-20.0));
    let mut desk = desk.reopen();
    desk.connect(MIXER);
    run(&mut desk);
    assert_eq!(desk.shown(&mic), Some(-12.0));
}

/// 對講：按住才有作用，會回報狀態。
fn talkback() -> (Desk, Function) {
    let mut desk = Desk::new();
    let software = desk.software.get_mut(MIXER).unwrap();
    let command = software.catalog.commands.last_mut().unwrap();
    command.hold = true;
    command.stateful = true;
    desk.connect(MIXER);
    (desk, Function::command(Key::new(MIXER, "tap")))
}

fn report(desk: &mut Desk, lit: bool, busy: bool) {
    let state = State {
        commands: vec![CommandState {
            id: "tap".to_owned(),
            lit,
            busy,
            text: Some("對講中".into()),
            ..CommandState::default()
        }],
        ..State::default()
    };
    desk.event(MIXER, sf_core::PluginEvent::State(state));
}

#[test]
fn 插件的指令要按住_收到按下與放開_斷線與刪除按鈕也會放開() {
    let (mut desk, function) = talkback();
    let pad = desk.function(function);
    assert!(desk.core.pad(&pad).unwrap().needs.hold);
    assert!(desk.core.press_pad(REMOTE, &pad, &[], desk.now).is_err());
    desk.press(&pad);
    report(&mut desk, true, false);
    let state = desk.core.pad(&pad).unwrap();
    assert_eq!(state.lamp, Lamp::On);
    assert_eq!(state.label, Some((MIXER.to_owned(), "對講中".into())));
    desk.release(&pad);
    report(&mut desk, false, false);
    assert_eq!(
        desk.software[MIXER].events,
        [RunEvent::Start, RunEvent::Release]
    );

    desk.press(&pad);
    desk.core.release_actor(ME.actor, desk.now);
    desk.run();
    desk.press(&pad);
    desk.core.remove_pad(&pad).unwrap();
    desk.run();
    let events = &desk.software[MIXER].events[2..];
    let expected = [
        RunEvent::Start,
        RunEvent::Release,
        RunEvent::Start,
        RunEvent::Release,
    ];
    assert_eq!(events, expected);
}

#[test]
fn 依序執行遇到還沒做完的指令_等插件做完才繼續_中斷時停止() {
    for is_lost in [false, true] {
        let (mut desk, function) = talkback();
        let command = desk.software.get_mut(MIXER).unwrap();
        command.catalog.commands.last_mut().unwrap().hold = false;
        desk.relist(MIXER);
        let mic = desk.add("mic", "main");
        let pad = desk.function(Function::sequence(vec![
            function,
            stay(vec![mute_action(&[&mic])]),
        ]));
        desk.pause(MIXER);
        desk.press(&pad);
        report(&mut desk, false, true);
        desk.resume(MIXER);
        assert!(!desk.muted(&mic));
        assert_eq!(lamp(&desk, &pad), Lamp::On);
        if is_lost {
            desk.status(MIXER, Connection::Offline);
            desk.status(MIXER, Connection::Connected);
            let reason = Stopped::Offline;
            assert_eq!(desk.events, [Event::PadStopped { pad, reason }]);
        } else {
            report(&mut desk, false, false);
        }
        assert_eq!(desk.muted(&mic), !is_lost);
    }
}

#[test]
fn 太深或太多的內容_拒絕() {
    let (mut desk, mic, _) = both();
    let nested = |depth: usize| {
        (1..depth).fold(Function::default(), |inner, _| {
            Function::sequence(vec![inner])
        })
    };
    let check = |desk: &mut Desk, function: Function| {
        let pad = sf_core::Pad {
            x: 0,
            y: 3,
            w: 1,
            h: 1,
            text: String::new(),
            style: Default::default(),
            function,
        };
        let added = desk.core.add_pad(pad);
        added.is_ok_and(|id| desk.core.remove_pad(&id).is_ok())
    };
    assert!(check(&mut desk, nested(10)) && !check(&mut desk, nested(11)));
    let many = |count| stay(vec![mute_action(&[&mic]); count]);
    assert!(check(&mut desk, many(499)) && !check(&mut desk, many(500)));
    assert!(!check(&mut desk, menu(Vec::new())));
    assert!(!check(&mut desk, Function::wait(0)) && !check(&mut desk, Function::wait(86_401)));
}

#[test]
fn 功能的寫法_讀取後再存檔不變_多寫或矛盾的欄位拒絕() {
    let text = r#"{"type":"sequence","steps":[{"type":"set","until":"press","items":[{"faders":["f1"],"db":"-inf","mute":true},{"kind":"soundfader/master","by":-3.0},{"switch":"a.b/night","on":true}],"confirm":true},{"type":"choose","choices":[{"name":"夜間","function":{"type":"wait","seconds":5}}]},{"type":"command","command":"a.b/go"}]}"#;
    let function: Function = serde_json::from_str(text).unwrap();
    assert_eq!(serde_json::to_string(&function).unwrap(), text);
    for item in [
        r#"{"faders":["f1"]}"#,
        r#"{"faders":["f1"],"db":0,"by":1}"#,
        r#"{"faders":["f1"],"kind":"a.b/c","mute":true}"#,
        r#"{"option":"a.b/c"}"#,
        r#"{"faders":["f1"],"mute":true,"extra":1}"#,
    ] {
        let set = format!(r#"{{"type":"set","items":[{item}]}}"#);
        assert!(serde_json::from_str::<Function>(&set).is_err(), "{item}");
    }
}

// ---- 舊版的按鈕與場景 ----

fn converted(pad: serde_json::Value) -> Function {
    let scenes = vec![serde_json::json!({
        "id": "s1", "name": "夜間",
        "values": [
            { "target": { "kind": "a.b/game" }, "mute": true },
            { "target": { "faders": ["f2"] }, "db": -20.0, "mute": false },
        ],
        "options": { "a.b/effect": "hall" },
    })];
    let mut base = serde_json::json!({ "x": 1, "y": 2, "w": 2, "h": 1, "text": "舊的" });
    for (name, value) in pad.as_object().unwrap() {
        base[name] = value.clone();
    }
    let result = sf_core::convert_pads(serde_json::json!({ "p1": base }), scenes).unwrap();
    let pad = result.pads["p1"].clone();
    assert_eq!(
        (pad.x, pad.y, pad.w, pad.h, pad.text.as_str()),
        (1, 2, 2, 1, "舊的")
    );
    pad.function
}

fn f(id: &str) -> sf_core::Target {
    sf_core::Target::Faders(vec![id.to_owned()])
}

fn night() -> Vec<Item> {
    vec![
        mute_item(kind("a.b", "game"), true),
        Item::Faders {
            target: f("f2"),
            level: Some(Amount::To(Db(-20.0))),
            mute: Some(false),
        },
        Item::Option {
            option: Key::new("a.b", "effect"),
            item: "hall".to_owned(),
        },
    ]
}

#[test]
fn 舊按鈕的四種按法_轉成對應的功能() {
    let mute = serde_json::json!({ "type": "mute", "target": { "faders": ["f1"] }, "value": "on" });
    let volume =
        serde_json::json!({ "type": "volume", "target": { "faders": ["f1"] }, "db": -3.0 });
    let one = vec![Item::Faders {
        target: f("f1"),
        level: Some(Amount::To(Db(-3.0))),
        mute: Some(true),
    }];
    for (mode, until) in [
        ("tap", Until::Stay),
        ("toggle", Until::Press),
        ("hold", Until::Release),
    ] {
        let pad = serde_json::json!({ "mode": mode, "actions": [mute, volume] });
        assert_eq!(converted(pad), Function::set(until, one.clone()), "{mode}");
    }
    let pad = serde_json::json!({
        "mode": "multi", "pick": "next",
        "options": [{ "name": "甲", "actions": [mute, volume] }, { "name": "乙", "actions": [] }],
    });
    let choices = [("甲", stay(one)), ("乙", stay(Vec::new()))];
    let choices = choices.map(|(name, function)| PadChoice {
        name: name.to_owned(),
        function,
    });
    let expected = Function::Choose {
        next: true,
        choices: choices.to_vec(),
        confirm: false,
    };
    assert_eq!(converted(pad), expected);
    let empty = serde_json::json!({ "mode": "tap", "confirm": true });
    let expected = Function::Set {
        until: Until::Stay,
        items: Vec::new(),
        capture: false,
        confirm: true,
    };
    assert_eq!(converted(empty), expected);
}

#[test]
fn 舊按鈕的指令與切換_各自成為一步_前後的調整順序不變() {
    let target = serde_json::json!({ "faders": ["f1"] });
    let command = serde_json::json!({ "type": "command", "command": "a.b/restart" });
    let alone = serde_json::json!({ "mode": "tap", "actions": [command] });
    let restart = Function::command(Key::new("a.b", "restart"));
    assert_eq!(converted(alone), restart);
    let pad = serde_json::json!({ "mode": "tap", "actions": [
        { "type": "adjust", "target": target, "by": -3.0 },
        command,
        { "type": "mute", "target": target, "value": "toggle" },
        { "type": "switch", "switch": "a.b/night", "value": "toggle" },
        { "type": "switch", "switch": "a.b/night", "value": "off" },
    ]});
    let switch = |on| Item::Switch {
        switch: Key::new("a.b", "night"),
        on,
    };
    let expected = Function::sequence(vec![
        stay(vec![adjust_item(f("f1"), -3.0)]),
        restart,
        press_set(vec![mute_item(f("f1"), true)]),
        press_set(vec![switch(true)]),
        stay(vec![switch(false)]),
    ]);
    assert_eq!(converted(pad), expected);
}

#[test]
fn 舊按鈕套用場景_展開成場景的內容_找不到的場景仍標示() {
    let scene = |id: &str| serde_json::json!({ "mode": "tap", "actions": [{ "type": "scene", "scene": id }] });
    assert_eq!(converted(scene("s1")), stay(night()));
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let pad = desk.capture();
    let mut settings = desk.core.layout().pads[&pad].clone();
    settings.function = converted(scene("s9"));
    let mut layout = desk.core.layout().clone();
    layout.pads.insert(pad.clone(), settings);
    let desk = Desk::open(layout, sf_core::Session::default());
    let problems = desk.core.pad(&pad).unwrap().problems;
    assert_eq!(problems[0].reason, Reason::Missing);
}

#[test]
fn 沒有按鈕使用的場景_放進一顆按鈕_放不下的留到有空位時() {
    let scene = |id: &str, name: &str| serde_json::json!({ "id": id, "name": name, "values": [] });
    let no_pads = serde_json::json!({});
    let scenes = vec![scene("s2", "日常"), scene("s1", "夜間")];
    let unplaced = sf_core::convert_pads(no_pads, scenes).unwrap().unplaced;
    let names: Vec<&str> = unplaced.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(names, ["日常", "夜間"]);

    let (mut desk, mic, _) = both();
    let full = desk.pad(Until::Stay, vec![mute_action(&[&mic])]);
    let mut layout = desk.core.layout().clone();
    let pad = layout.pads.get_mut(&full).unwrap();
    (pad.w, pad.h) = (8, 4);
    layout.unplaced.clone_from(&unplaced);
    let mut desk = Desk::open(layout, sf_core::Session::default());
    assert_eq!(desk.core.place_scenes("場景"), None);
    assert_eq!(desk.core.layout().unplaced, unplaced);

    let mut small = desk.core.layout().pads[&full].clone();
    (small.w, small.h) = (7, 4);
    desk.core.update_pad(&full, small).unwrap();
    let id = desk.core.place_scenes("場景").unwrap();
    let layout = desk.core.layout();
    let pad = &layout.pads[&id];
    assert_eq!((pad.x, pad.y, pad.w, pad.text.as_str()), (7, 0, 1, "場景"));
    assert!(matches!(&pad.function, Function::Choose { choices, .. } if *choices == unplaced));
    assert!(layout.unplaced.is_empty());

    desk.core.remove_pad(&id).unwrap();
    let mut layout = desk.core.layout().clone();
    layout.unplaced.push(unplaced[0].clone());
    let mut desk = Desk::open(layout, sf_core::Session::default());
    let id = desk.core.place_scenes("場景").unwrap();
    assert_eq!(desk.core.layout().pads[&id].text, "日常");
}
