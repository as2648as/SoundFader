//! 按鈕與場景：疊加、恢復原狀、燈號、確認與失敗。
#![allow(non_snake_case)]

mod support;

use sf_core::{
    Amount, Error, Event, FaderPatch, Failed, Function, Item, Key, Lamp, Layout, Pad, PadChoice,
    PluginEvent, Pressed, Prop, PropKind, Reason, Screen, Session, Until,
};
use sf_protocol::{Choice, ChoiceItem, Connection, Db, Scope, State, Text, Usability, Value};
use support::*;

fn lamp(desk: &Desk, pad: &str) -> Lamp {
    desk.core.pad(pad).unwrap().lamp
}

fn volume_of(strip: &str) -> Prop {
    Prop {
        kind: PropKind::Volume,
        id: strip.to_owned(),
    }
}

/// 每個選項是一個維持這樣的調整。
fn choose(next: bool, choices: impl IntoIterator<Item = Vec<Item>>) -> Function {
    let choices = choices.into_iter().map(|items| PadChoice {
        name: String::new(),
        function: Function::set(Until::Stay, items),
    });
    Function::Choose {
        next,
        choices: choices.collect(),
        confirm: false,
    }
}

#[test]
fn 兩顆按鈕靜音同一支推桿_都關閉才恢復() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let music = desk.add("music", "main");
    let meeting = desk.pad(Until::Press, vec![mute_action(&[&music])]);
    let silence = desk.pad(Until::Press, vec![mute_action(&[&music])]);

    desk.press(&meeting);
    desk.press(&silence);
    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(true));
    desk.press(&meeting);
    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(true));
    desk.press(&silence);
    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(false));
}

#[test]
fn 兩顆按鈕設定不同音量_依開啟順序恢復到對的值() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let low = desk.pad(Until::Press, vec![level_action(&mic, -20.0)]);
    let high = desk.pad(Until::Press, vec![level_action(&mic, 3.0)]);

    desk.press(&low);
    desk.press(&high);
    assert_eq!(desk.shown(&mic), Some(3.0));
    desk.press(&high);
    assert_eq!(desk.shown(&mic), Some(-20.0));
    desk.press(&low);
    assert_eq!(*desk.value(MIXER, "mic>main.left"), db(-12.0));
}

#[test]
fn 開啟期間使用者動過音量_關閉時保留使用者的值並恢復靜音() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(
        Until::Press,
        vec![level_action(&mic, -20.0), mute_action(&[&mic])],
    );
    desk.press(&pad);

    desk.volume(&mic, -5.0);
    assert_eq!(lamp(&desk, &pad), Lamp::Half);
    desk.press(&pad);

    assert_eq!(desk.shown(&mic), Some(-5.0));
    assert!(!desk.muted(&mic));
}

#[test]
fn 開啟期間在軟體裡改掉唯一的對象_按鈕變暗() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(Until::Press, vec![mute_action(&[&mic])]);
    desk.press(&pad);
    assert_eq!(lamp(&desk, &pad), Lamp::On);

    desk.change(MIXER, "mic>main.mute", on(false));
    assert_eq!(lamp(&desk, &pad), Lamp::Off);
    assert!(desk.session.engaged.is_empty());
}

#[test]
fn 使用者自己把所有對象靜音_按鈕亮起且按下後解除靜音() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(Until::Press, vec![mute_action(&[&mic])]);

    desk.mute(&mic, true);
    assert_eq!(lamp(&desk, &pad), Lamp::On);
    desk.press(&pad);
    assert!(!desk.muted(&mic));
}

#[test]
fn 使用者自己調成按鈕的內容_按下後只反轉靜音並說明音量維持不變() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let actions = vec![level_action(&mic, -20.0), mute_action(&[&mic])];
    let pad = desk.pad(Until::Press, actions);
    desk.volume(&mic, -20.0);
    desk.mute(&mic, true);
    assert_eq!(lamp(&desk, &pad), Lamp::On);

    desk.press(&pad);
    assert!(!desk.muted(&mic));
    assert_eq!(desk.shown(&mic), Some(-20.0));
    let kept = vec![volume_of(&mic)];
    assert_eq!(desk.events, [Event::PadKept { pad, kept }]);
}

#[test]
fn 開啟期間套用內容相同的場景_關閉時說明沒有原本的值() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(Until::Press, vec![level_action(&mic, -20.0)]);
    desk.press(&pad);
    let scene = desk.capture();
    desk.press(&scene);
    assert_eq!(lamp(&desk, &pad), Lamp::On);

    desk.press(&pad);
    assert_eq!(desk.shown(&mic), Some(-20.0));
    let kept = vec![volume_of(&mic)];
    assert_eq!(desk.events, [Event::PadKept { pad, kept }]);
}

#[test]
fn 切換按鈕開啟後重新開啟程式_仍能關閉並恢復() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(
        Until::Press,
        vec![level_action(&mic, -20.0), mute_action(&[&mic])],
    );
    desk.press(&pad);
    desk.core.release_temporary(None);
    desk.run();

    let mut desk = desk.reopen();
    desk.connect(MIXER);
    assert_eq!(lamp(&desk, &pad), Lamp::On);
    desk.press(&pad);
    assert_eq!(*desk.value(MIXER, "mic>main.left"), db(-12.0));
    assert_eq!(*desk.value(MIXER, "mic>main.mute"), on(false));
}

#[test]
fn 切換按鈕影響選項_重新開啟程式後關閉仍恢復原本的項目() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let option = Key::new(APPS, "effect");
    let item = "hall".to_owned();
    let pad = desk.pad(Until::Press, vec![Item::Option { option, item }]);
    desk.press(&pad);
    assert_eq!(*desk.value(APPS, "effect"), Value::Choice("hall".into()));

    let mut desk = desk.reopen();
    desk.connect(APPS);
    desk.press(&pad);
    assert_eq!(*desk.value(APPS, "effect"), Value::Choice("off".into()));
}

/// 兩個都屬於整個插件的選項；改了 `output` 時 `voice` 跟著改，除非同時指定。
fn linked_options() -> Desk {
    let mut desk = Desk::new();
    let software = desk.software.get_mut(APPS).unwrap();
    for (id, item) in [("output", "off"), ("voice", "hall")] {
        let option = Choice {
            id: id.to_owned(),
            ..software.catalog.options[0].clone()
        };
        software.catalog.options.push(option);
        software.values.insert(id.to_owned(), choice(item));
    }
    software.follows = Some(("output", "voice"));
    desk.connect(APPS);
    desk
}

#[test]
fn 按鈕同時指定互相影響的選項_其中一個原本就是那個值_開啟與關閉都照指定的() {
    let option = |id: &str, item: &str| Item::Option {
        option: Key::new(APPS, id),
        item: item.to_owned(),
    };
    for is_output_first in [true, false] {
        let mut desk = linked_options();
        let mut actions = vec![option("output", "room"), option("voice", "hall")];
        if !is_output_first {
            actions.reverse();
        }
        let pad = desk.pad(Until::Press, actions);
        let both = |desk: &Desk| ["output", "voice"].map(|id| desk.value(APPS, id).clone());
        desk.press(&pad);
        assert_eq!(both(&desk), [choice("room"), choice("hall")]);
        assert_eq!(lamp(&desk, &pad), Lamp::On);
        desk.press(&pad);
        assert_eq!(both(&desk), [choice("off"), choice("hall")]);
    }
}

#[test]
fn 切換按鈕_先存原本的值再送出() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(Until::Press, vec![level_action(&mic, -20.0)]);
    desk.forget_sent();
    desk.press(&pad);

    let saved = &desk.saved_before_set[0];
    assert_eq!(saved.engaged[0].owner, sf_core::Owner::Pad(pad));
    assert_eq!(saved.levels[&mic].db, Some(sf_protocol::Db(-12.0)));
}

#[test]
fn 按鈕只靜音推桿時調整音量_不必先存還原資料() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(Until::Press, vec![mute_action(&[&mic])]);
    desk.press(&pad);
    let saved = desk.session.clone();

    desk.volume(&mic, -3.0);
    assert_eq!(desk.session, saved);
}

#[test]
fn 按住降低音量_放開後恢復() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let music = desk.add("music", "main");
    let duck = adjust_item(faders(&[&music]), -12.0);
    let pad = desk.pad(Until::Release, vec![duck]);

    desk.press(&pad);
    assert_eq!(*desk.value(MIXER, "music>main.left"), db(-18.0));
    assert_eq!(lamp(&desk, &pad), Lamp::On);
    desk.release(&pad);
    assert_eq!(*desk.value(MIXER, "music>main.left"), db(-6.0));
    assert_eq!(*desk.value(MIXER, "music>main.right"), db(-9.0));
}

#[test]
fn 按住期間連線中斷_自動放開() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let web = desk.add("web", "main");
    let talk = mute_item(faders(&[&web]), false);
    let pad = desk.pad(Until::Release, vec![talk]);
    desk.press(&pad);
    assert_eq!(*desk.value(MIXER, "web>main.mute"), on(false));

    desk.core.release_actor(ME.actor, desk.now);
    desk.run();
    assert_eq!(*desk.value(MIXER, "web>main.mute"), on(true));
}

#[test]
fn 按住期間異常結束_重新開啟後恢復() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let web = desk.add("web", "main");
    let talk = mute_item(faders(&[&web]), false);
    let pad = desk.pad(Until::Release, vec![talk]);
    desk.press(&pad);

    let mut desk = desk.reopen();
    desk.connect(MIXER);
    assert_eq!(*desk.value(MIXER, "web>main.mute"), on(true));
}

#[test]
fn 按住期間異常結束後使用者改過音量_不還原() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(Until::Release, vec![level_action(&mic, -20.0)]);
    desk.press(&pad);

    let mut desk = desk.reopen();
    let software = desk.software.get_mut(MIXER).unwrap();
    for id in ["mic>main.left", "mic>main.right"] {
        software.values.insert(id.to_owned(), db(-30.0));
    }
    desk.connect(MIXER);
    assert_eq!(*desk.value(MIXER, "mic>main.left"), db(-30.0));
    assert_eq!(desk.shown(&mic), Some(-30.0));
}

#[test]
fn 結束程式_解除獨奏與按住但保留切換() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    let web = desk.add("web", "main");
    let toggle = desk.pad(Until::Press, vec![level_action(&mic, -20.0)]);
    let talk = mute_item(faders(&[&web]), false);
    let hold = desk.pad(Until::Release, vec![talk]);
    desk.press(&toggle);
    desk.press(&hold);
    desk.solo(&music, true);

    desk.core.release_temporary(None);
    desk.run();

    assert_eq!(*desk.value(MIXER, "web>main.mute"), on(true));
    assert_eq!(*desk.value(MIXER, "mic>main.mute"), on(false));
    assert_eq!(*desk.value(MIXER, "mic>main.left"), db(-20.0));
}

#[test]
fn 需要確認的按鈕_第一次不送出指令且逾時取消() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let pad = desk.function(Function::command(Key::new(MIXER, "restart")));
    desk.forget_sent();

    assert_eq!(
        desk.core.press_pad(ME, &pad, &[], desk.now),
        Ok(Pressed::Confirm)
    );
    desk.run();
    assert_eq!(desk.core.pad(&pad).unwrap().armed, Some(Vec::new()));
    assert_eq!(desk.core.next_deadline(), Some(desk.now + 3_000));

    desk.wait(3_000);
    assert_eq!(desk.core.pad(&pad).unwrap().armed, None);
    desk.press(&pad);
    assert!(desk.software[MIXER].log.is_empty());

    desk.wait(2_999);
    desk.press(&pad);
    assert_eq!(desk.software[MIXER].log, ["restart"]);
}

#[test]
fn 別人按過第一次_自己仍要按兩次才執行() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(Until::Stay, vec![mute_action(&[&mic])]);
    let mut settings = desk.core.layout().pads[&pad].clone();
    settings.function = Function::Set {
        until: Until::Stay,
        items: vec![mute_action(&[&mic])],
        capture: false,
        confirm: true,
    };
    desk.core.update_pad(&pad, settings).unwrap();

    let other = sf_core::By { actor: 3, ..ME };
    desk.core.press_pad(other, &pad, &[], desk.now).unwrap();
    assert_eq!(
        desk.core.press_pad(ME, &pad, &[], desk.now),
        Ok(Pressed::Confirm)
    );
}

#[test]
fn 含有風險指令的按鈕_外部連線不能按() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let pad = desk.function(Function::command(Key::new(MIXER, "restart")));
    assert_eq!(
        desk.core.press_pad(REMOTE, &pad, &[], desk.now),
        Err(Error::LocalOnly)
    );
}

#[test]
fn 動作依序執行_指令前後的設定不會顛倒() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let command = Function::command(Key::new(MIXER, "tap"));
    let unmute = mute_item(faders(&[&mic]), false);
    let pad = desk.function(Function::sequence(vec![
        Function::set(Until::Stay, vec![mute_action(&[&mic])]),
        command,
        Function::set(Until::Stay, vec![unmute]),
    ]));
    desk.forget_sent();

    desk.press(&pad);
    assert_eq!(
        desk.software[MIXER].log,
        [
            "mic>main.mute=Switch(true)",
            "tap",
            "mic>main.mute=Switch(false)"
        ]
    );
}

#[test]
fn 多選項按鈕_依實際狀態顯示符合的選項() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let master = desk.master(MIXER, "main");
    let options = [0.0, -6.0, -20.0].map(|value| vec![level_action(&master, value)]);
    let pad = desk.function(choose(false, options));
    let current = |desk: &Desk| desk.core.pad(&pad).unwrap().current;

    assert_eq!(current(&desk), Some(0));
    desk.press(&pad);
    assert_eq!(desk.core.pad(&pad).unwrap().menu, Some(Vec::new()));
    desk.choose(&pad, &[2]);
    assert_eq!(desk.core.pad(&pad).unwrap().menu, None);
    assert_eq!(current(&desk), Some(2));
    desk.volume(&master, -7.0);
    assert_eq!(current(&desk), None);
    desk.volume(&master, -6.0);
    assert_eq!(current(&desk), Some(1));
}

#[test]
fn 多選項按鈕設為換下一個_從目前符合的往後換() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let master = desk.master(MIXER, "main");
    let options = [0.0, -6.0, -20.0].map(|value| vec![level_action(&master, value)]);
    let pad = desk.function(choose(true, options));
    desk.volume(&master, -20.0);

    desk.press(&pad);
    assert_eq!(desk.shown(&master), Some(0.0));
}

#[test]
fn 對象是同一來源的所有推桿_每個輸出都靜音() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    desk.add("mic", "main");
    desk.add("mic", "phones");
    desk.add("music", "main");
    let action = mute_item(kind(MIXER, "mic"), true);
    let pad = desk.pad(Until::Press, vec![action]);

    desk.press(&pad);
    assert_eq!(*desk.value(MIXER, "mic>main.mute"), on(true));
    assert_eq!(*desk.value(MIXER, "mic>phones.mute"), on(true));
    assert_eq!(*desk.value(MIXER, "music>main.mute"), on(false));
}

#[test]
fn 動作失敗_其他動作照常執行並回報失敗項目() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    let pad = desk.pad(
        Until::Press,
        vec![level_action(&mic, -20.0), mute_action(&[&music])],
    );
    let software = desk.software.get_mut(MIXER).unwrap();
    software.refused.insert("mic>main.left".to_owned());
    software.refused.insert("mic>main.right".to_owned());

    desk.press(&pad);

    assert!(desk.muted(&music));
    assert_eq!(desk.shown(&mic), Some(-12.0));
    assert_eq!(lamp(&desk, &pad), Lamp::Half);
    let [
        Event::PadFailed {
            pad: failed,
            failures,
        },
    ] = desk.events.as_slice()
    else {
        panic!("{:?}", desk.events);
    };
    assert_eq!(*failed, pad);
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].reason, Some(Text::new("error.refused")));
    let Failed::Change(prop, _) = &failures[0].what else {
        panic!("{failures:?}");
    };
    assert_eq!(prop.id, mic);
}

#[test]
fn 重試失敗的動作後關閉按鈕_全部恢復原狀() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let music = desk.add("music", "main");
    let pad = desk.pad(Until::Press, vec![mute_action(&[&mic, &music])]);
    let refused = "mic>main.mute".to_owned();
    let software = desk.software.get_mut(MIXER).unwrap();
    software.refused.insert(refused.clone());
    desk.press(&pad);
    desk.software
        .get_mut(MIXER)
        .unwrap()
        .refused
        .remove(&refused);
    let Some(Event::PadFailed { failures, .. }) = desk.events.pop() else {
        panic!("沒有回報失敗");
    };

    desk.core.retry_pad(ME, &pad, &failures);
    desk.run();
    assert_eq!(lamp(&desk, &pad), Lamp::On);
    desk.press(&pad);
    assert!(!desk.muted(&mic));
    assert!(!desk.muted(&music));
}

/// 不論要求什麼，這支推桿的音量最高只到 0 dB。
fn limit_mic(desk: &mut Desk) {
    let software = desk.software.get_mut(MIXER).unwrap();
    for side in ["left", "right"] {
        let max = sf_protocol::Db(0.0);
        software.limits.insert(format!("mic>main.{side}"), max);
    }
}

#[test]
fn 按鈕的音量被軟體限制_推桿維持原本的音量() {
    for mode in [Until::Release, Until::Press] {
        let mut desk = Desk::new();
        desk.connect(MIXER);
        let mic = desk.add("mic", "main");
        desk.volume(&mic, -30.0);
        let pad = desk.pad(mode, vec![level_action(&mic, 6.0)]);
        limit_mic(&mut desk);
        desk.press(&pad);
        assert_eq!(desk.shown(&mic), Some(-30.0), "{mode:?}");
        assert_eq!(*desk.value(MIXER, "mic>main.left"), db(-30.0), "{mode:?}");
        assert_eq!(lamp(&desk, &pad), Lamp::Off, "{mode:?}");
    }
}

#[test]
fn 按鈕的音量停在軟體的刻度_按鈕仍有效_關閉或異常結束後恢復原本的音量() {
    for mode in [Until::Release, Until::Press] {
        for is_killed in [false, true] {
            let mut desk = Desk::new();
            desk.connect(APPS);
            let browser = desk.listed("browser");
            let pad = desk.pad(mode, vec![level_action(&browser, -20.0)]);
            let steps = &mut desk.software.get_mut(APPS).unwrap().steps;
            steps.insert("browser.volume".to_owned(), db(-21.0));
            desk.press(&pad);
            assert_eq!(lamp(&desk, &pad), Lamp::On, "{mode:?}");
            assert!(desk.events.is_empty(), "{:?}", desk.events);
            // 插件再回報一次同一個值，不是使用者另外改的
            desk.change(APPS, "browser.volume", db(-21.0));
            desk.software.get_mut(APPS).unwrap().steps.clear();
            if is_killed && mode == Until::Release {
                desk = desk.reopen();
                desk.connect(APPS);
            } else if mode == Until::Release {
                desk.release(&pad);
            } else {
                desk.press(&pad);
            }
            assert_eq!(*desk.value(APPS, "browser.volume"), db(-3.0), "{mode:?}");
            assert_eq!(desk.shown(&browser), Some(-3.0), "{mode:?}");
        }
    }
}

#[test]
fn 疊加的按鈕做不到_另一顆按鈕的效果照舊() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let quiet = desk.pad(Until::Press, vec![level_action(&mic, -20.0)]);
    let loud = desk.pad(Until::Release, vec![level_action(&mic, 6.0)]);
    desk.press(&quiet);
    limit_mic(&mut desk);
    desk.press(&loud);
    assert_eq!(desk.shown(&mic), Some(-20.0));
    assert_eq!(lamp(&desk, &quiet), Lamp::On);

    desk.press(&quiet);
    assert_eq!(desk.shown(&mic), Some(-12.0));
}

#[test]
fn 按住失敗的按鈕放開後重試_不會變成一直生效() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(Until::Release, vec![mute_action(&[&mic])]);
    let refused = &mut desk.software.get_mut(MIXER).unwrap().refused;
    refused.insert("mic>main.mute".to_owned());
    desk.press(&pad);
    desk.release(&pad);
    desk.software.get_mut(MIXER).unwrap().refused.clear();
    let Some(Event::PadFailed { failures, .. }) = desk.events.pop() else {
        panic!("沒有回報失敗");
    };
    desk.core.retry_pad(ME, &pad, &failures);
    desk.run();
    assert!(!desk.muted(&mic));
}

#[test]
fn 部分對象離線時關閉按鈕_恢復連線後再關一次才恢復其餘部分() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    desk.connect(APPS);
    let mic = desk.add("mic", "main");
    let browser = desk.listed("browser");
    let pad = desk.pad(Until::Press, vec![mute_action(&[&mic, &browser])]);
    desk.press(&pad);
    desk.status(APPS, Connection::Offline);

    desk.press(&pad);
    assert!(!desk.muted(&mic));
    desk.forget_sent();
    desk.status(APPS, Connection::Connected);
    assert!(desk.sent(APPS).is_empty());
    assert_eq!(lamp(&desk, &pad), Lamp::On);

    desk.press(&pad);
    assert_eq!(*desk.value(APPS, "browser.mute"), on(false));
}

#[test]
fn 按下切換按鈕還沒確認就斷線_恢復連線後不補送() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(Until::Press, vec![mute_action(&[&mic])]);
    desk.pause(MIXER);
    desk.press(&pad);
    desk.status(MIXER, Connection::Offline);
    desk.software.get_mut(MIXER).unwrap().paused = false;
    desk.forget_sent();

    desk.status(MIXER, Connection::Connected);
    assert!(desk.sent(MIXER).is_empty());
    assert_eq!(lamp(&desk, &pad), Lamp::Off);
}

#[test]
fn 指令送出前斷線_恢復連線後不執行() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let command = Function::command(Key::new(MIXER, "tap"));
    let pad = desk.function(Function::sequence(vec![
        Function::set(Until::Stay, vec![mute_action(&[&mic])]),
        command,
    ]));
    desk.pause(MIXER);
    desk.press(&pad);
    desk.status(MIXER, Connection::Offline);
    desk.software.get_mut(MIXER).unwrap().paused = false;
    desk.forget_sent();

    desk.status(MIXER, Connection::Connected);
    assert!(desk.software[MIXER].log.is_empty());
}

#[test]
fn 對象全部離線_按鈕不能按() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(Until::Press, vec![mute_action(&[&mic])]);
    desk.status(MIXER, Connection::Offline);

    assert!(!desk.core.pad(&pad).unwrap().enabled);
    assert!(matches!(
        desk.core.press_pad(ME, &pad, &[], desk.now),
        Err(Error::Offline(_))
    ));
}

#[test]
fn 按鈕開啟期間被刪除_恢復原狀() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(Until::Press, vec![mute_action(&[&mic])]);
    desk.press(&pad);

    desk.core.remove_pad(&pad).unwrap();
    desk.run();
    assert_eq!(*desk.value(MIXER, "mic>main.mute"), on(false));
}

#[test]
fn 對象的推桿被刪除_標示找不到且不影響其他推桿() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let pad = desk.pad(Until::Stay, vec![mute_action(&[&mic])]);
    desk.unlink("mic>main");
    desk.core.remove_fader(&mic).unwrap();
    desk.add("mic", "main");
    desk.forget_sent();

    let problems = desk.core.pad(&pad).unwrap().problems;
    assert_eq!(
        (problems[0].item, problems[0].reason),
        (Some(0), Reason::Missing)
    );
    desk.press(&pad);
    assert!(desk.sent(MIXER).is_empty());
}

#[test]
fn 套用場景_音量與靜音都和存檔時一致() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let web = desk.add("web", "main");
    let master = desk.master(MIXER, "main");
    desk.volume(&master, -3.0);
    let scene = desk.capture();

    desk.volume(&mic, 5.0);
    desk.mute(&web, false);
    desk.volume(&master, 0.0);
    desk.mute(&master, true);
    desk.press(&scene);

    assert_eq!(*desk.value(MIXER, "mic>main.left"), db(-15.0));
    assert_eq!(*desk.value(MIXER, "mic>main.mute"), on(false));
    assert_eq!(*desk.value(MIXER, "web>main.mute"), on(true));
}

#[test]
fn 套用場景_選項回到存檔時的項目() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    desk.option("effect", "hall");
    let scene = desk.capture();
    desk.option("effect", "off");

    desk.press(&scene);

    assert_eq!(*desk.value(APPS, "effect"), choice("hall"));
}

/// 瀏覽器可以移到耳機的軟體，以及「在耳機、-3 dB」的場景；目前在喇叭，-5 dB。
fn movable_browser() -> (Desk, String) {
    let mut desk = Desk::new();
    let software = desk.software.get_mut(APPS).unwrap();
    software.catalog.options.push(Choice {
        id: "browser.output".to_owned(),
        scope: Scope::Source {
            id: "browser".to_owned(),
        },
        items: ["speakers", "headset"]
            .map(|id| ChoiceItem {
                id: id.to_owned(),
                ..ChoiceItem::default()
            })
            .to_vec(),
        moves: true,
        ..Choice::default()
    });
    software
        .values
        .insert("browser.output".to_owned(), choice("headset"));
    software.catalog.faders[0] = app_on("browser", "headset");
    software.values.insert(ON_HEADSET.to_owned(), db(-3.0));
    software
        .values
        .insert("browser@headset.mute".to_owned(), on(false));
    desk.connect(APPS);
    let scene = desk.capture();
    desk.option("browser.output", "speakers");
    desk.leave("browser@headset");
    desk.play_on("browser", "speakers");
    (desk, scene)
}

const ON_HEADSET: &str = "browser@headset.volume";

/// 程式真的換到耳機了；音量是它在耳機上的值。
fn arrive_at_headset(desk: &mut Desk, volume: f64) {
    let software = desk.software.get_mut(APPS).unwrap();
    software.values.insert(ON_HEADSET.to_owned(), db(volume));
    desk.leave("browser@speakers");
    desk.play_on("browser", "headset");
}

#[test]
fn 場景把程式移到別的裝置_很久才移動完成也補上場景的音量一次() {
    let (mut desk, scene) = movable_browser();
    desk.press(&scene);
    desk.wait(60_000);

    arrive_at_headset(&mut desk, -20.0);
    let browser = desk.listed("browser@headset");
    assert_eq!(*desk.value(APPS, ON_HEADSET), db(-3.0));
    assert_eq!(desk.shown(&browser), Some(-3.0));

    desk.change(APPS, ON_HEADSET, db(-30.0));
    assert_eq!(*desk.value(APPS, ON_HEADSET), db(-30.0));
    assert_eq!(desk.shown(&browser), Some(-30.0));
}

#[test]
fn 套用場景後在軟體裡改原本裝置的音量_不影響場景在新裝置的音量() {
    let (mut desk, scene) = movable_browser();
    desk.press(&scene);

    desk.change(APPS, "browser@speakers.volume", db(-20.0));
    assert_eq!(*desk.value(APPS, "browser@speakers.volume"), db(-20.0));

    arrive_at_headset(&mut desk, -25.0);
    assert_eq!(*desk.value(APPS, ON_HEADSET), db(-3.0));
}

#[test]
fn 套用場景後自己又換過輸出_之後移動時採用那個裝置的音量() {
    let (mut desk, scene) = movable_browser();
    desk.press(&scene);
    desk.option("browser.output", "speakers");

    desk.option("browser.output", "headset");
    arrive_at_headset(&mut desk, -20.0);
    assert_eq!(*desk.value(APPS, ON_HEADSET), db(-20.0));
}

/// 一個動作換輸出，一個動作設定整個程式的音量。
#[test]
fn 按鈕把程式移到別的裝置並設定音量_新的裝置也套用() {
    let (mut desk, _) = movable_browser();
    let actions = vec![
        level_item(kind(APPS, "browser"), -12.0),
        Item::Option {
            option: Key::new(APPS, "browser.output"),
            item: "headset".to_owned(),
        },
    ];
    let pad = desk.pad(Until::Stay, actions);
    desk.press(&pad);
    assert_eq!(*desk.value(APPS, "browser@speakers.volume"), db(-12.0));
    arrive_at_headset(&mut desk, -20.0);
    assert_eq!(*desk.value(APPS, ON_HEADSET), db(-12.0));
    desk.change(APPS, ON_HEADSET, db(-30.0));
    assert_eq!(*desk.value(APPS, ON_HEADSET), db(-30.0));
}

#[test]
fn 選項沒有成功_程式之後自己換裝置時不套用指定的音量() {
    let (mut desk, scene) = movable_browser();
    let software = desk.software.get_mut(APPS).unwrap();
    software.refused.insert("browser.output".to_owned());
    desk.press(&scene);
    arrive_at_headset(&mut desk, -20.0);
    assert_eq!(*desk.value(APPS, ON_HEADSET), db(-20.0));
}

#[test]
fn 場景改了不會移動推桿的選項_馬上在軟體裡改音量_採用新的音量() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let browser = desk.listed("browser");
    desk.option("effect", "hall");
    let scene = desk.capture();
    desk.option("effect", "off");
    desk.press(&scene);

    desk.change(APPS, "browser.volume", db(-20.0));

    assert_eq!(*desk.value(APPS, "browser.volume"), db(-20.0));
    assert_eq!(desk.shown(&browser), Some(-20.0));
}

#[test]
fn 選項有風險_不隨場景改變() {
    let mut desk = Desk::new();
    let software = desk.software.get_mut(APPS).unwrap();
    software.catalog.options[0].risky = true;
    desk.connect(APPS);
    let scene = desk.capture();
    desk.change(APPS, "effect", choice("hall"));

    desk.press(&scene);

    assert_eq!(*desk.value(APPS, "effect"), choice("hall"));
}

#[test]
fn 選項記下後才變成有風險_要再按一次才改變() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let pad = desk.capture();
    desk.change(APPS, "effect", choice("hall"));
    let software = desk.software.get_mut(APPS).unwrap();
    software.catalog.options[0].risky = true;
    desk.relist(APPS);

    desk.press(&pad);
    assert_eq!(*desk.value(APPS, "effect"), choice("hall"));
    desk.press(&pad);
    assert_eq!(*desk.value(APPS, "effect"), choice("off"));
}

#[test]
fn 重新記下狀態時有軟體離線_保留它原本的內容() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    desk.connect(APPS);
    let mic = desk.add("mic", "main");
    let browser = desk.listed("browser");
    let id = desk.capture();
    desk.volume(&mic, 0.0);
    desk.volume(&browser, -30.0);
    desk.status(APPS, Connection::Offline);

    let mut pad = desk.core.layout().pads[&id].clone();
    if let Function::Set { capture, .. } = &mut pad.function {
        *capture = true;
    }
    desk.core.update_pad(&id, pad).unwrap();
    let Function::Set { items, .. } = &desk.core.layout().pads[&id].function else {
        panic!("要是調整");
    };
    let level = |id: &sf_core::Id| {
        let mut items = items.iter();
        items.find_map(|item| match item {
            Item::Faders { target, level, .. } if *target == faders(&[id]) => *level,
            _ => None,
        })
    };
    assert_eq!(level(&mic), Some(Amount::To(Db(0.0))));
    assert_eq!(level(&browser), Some(Amount::To(Db(-3.0))));
}

#[test]
fn 選項沒有照設定改變_恢復原本的顯示並回報原因() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let software = desk.software.get_mut(APPS).unwrap();
    software.refused.insert("effect".to_owned());
    let option = Key::new(APPS, "effect");

    desk.core
        .run_function(
            ME,
            Function::option(option.clone(), "hall".to_owned()),
            desk.now,
        )
        .unwrap();
    desk.run();

    assert_eq!(
        desk.core.tuning(&option).value,
        Some(Value::Choice("off".into()))
    );
    assert_eq!(
        desk.events,
        [Event::OptionFailed {
            option,
            reason: Some(Text::new("error.refused")),
            hidden: None,
        }]
    );
}

fn unusable_hall() -> (Desk, Key) {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let software = desk.software.get_mut(APPS).unwrap();
    software.unusable.insert("hall".to_owned());
    (desk, Key::new(APPS, "effect"))
}

#[test]
fn 選了不能用的項目_隱藏並回報_存檔重開後仍隱藏() {
    let (mut desk, option) = unusable_hall();
    desk.core
        .run_function(
            ME,
            Function::option(option.clone(), "hall".to_owned()),
            desk.now,
        )
        .unwrap();
    desk.run();
    assert_eq!(
        desk.events,
        [Event::OptionFailed {
            option: option.clone(),
            reason: Some(Text::new("error.license")),
            hidden: Some("hall".into()),
        }]
    );
    assert_eq!(hidden_items(&desk, &option), ["hall"]);
    let saved = serde_json::to_string(desk.core.layout()).unwrap();
    let layout: Layout = serde_json::from_str(&saved).unwrap();
    let mut desk = Desk::open(layout, Session::default());
    desk.connect(APPS);
    assert_eq!(hidden_items(&desk, &option), ["hall"]);
}

/// 選項裡不列在選單的項目。
fn hidden_items(desk: &Desk, option: &Key) -> Vec<String> {
    let items = desk.core.option(option).unwrap().items.iter();
    items
        .map(|item| item.id.clone())
        .filter(|item| desk.core.is_item_hidden(option, item))
        .collect()
}

#[test]
fn 不能用的項目_插件說可以用或使用者選擇顯示後就列出() {
    let (mut desk, option) = unusable_hall();
    let tell = |desk: &mut Desk, state: Usability| {
        let state = State {
            choices: vec![item_state("effect", "hall", state)],
            ..State::default()
        };
        desk.event(APPS, PluginEvent::State(state));
    };
    tell(&mut desk, Usability::Unusable);
    assert_eq!(hidden_items(&desk, &option), ["hall"]);
    tell(&mut desk, Usability::Usable);
    assert_eq!(hidden_items(&desk, &option), [""; 0]);
    tell(&mut desk, Usability::Unusable);
    desk.core
        .update_option_item(&option, "hall", false)
        .unwrap();
    assert_eq!(hidden_items(&desk, &option), [""; 0]);
    // 之後又說不能用，仍以使用者選的為準
    tell(&mut desk, Usability::Unusable);
    assert_eq!(hidden_items(&desk, &option), [""; 0]);
}

#[test]
fn 改選別的之後才知道前一個不能用_只隱藏前一個() {
    let (mut desk, option) = unusable_hall();
    desk.software.get_mut(APPS).unwrap().paused = true;
    desk.core
        .run_function(
            ME,
            Function::option(option.clone(), "room".to_owned()),
            desk.now,
        )
        .unwrap();
    desk.run();
    let state = State {
        choices: vec![unusable_item("effect", "hall")],
        ..State::default()
    };
    desk.core
        .plugin_event(APPS, PluginEvent::State(state), desk.now);
    assert_eq!(hidden_items(&desk, &option), ["hall"]);
    assert_eq!(
        desk.core.tuning(&option).value,
        Some(Value::Choice("room".into()))
    );
}

#[test]
fn 輸出_推桿_總推桿與項目_使用中一定顯示_再看使用者的選擇與預設() {
    // 依序是預設隱藏、使用者的選擇、使用中，以及應不應該顯示
    let cases = [
        (false, None, false, true),
        (true, None, false, false),
        (false, Some(false), false, false),
        (true, Some(true), false, true),
        (true, None, true, true),
        (false, Some(false), true, true),
    ];
    for (default_hidden, chosen, in_use, expected) in cases {
        let case = format!("{default_hidden} {chosen:?} {in_use}");
        let mut desk = Desk::new();
        let mixer = &mut desk.software.get_mut(MIXER).unwrap().catalog;
        mixer
            .groups
            .iter_mut()
            .for_each(|it| it.hidden = default_hidden);
        mixer
            .faders
            .iter_mut()
            .for_each(|it| it.hidden = default_hidden);
        let effect = &mut desk.software.get_mut(APPS).unwrap().catalog.options[0];
        effect
            .items
            .iter_mut()
            .for_each(|it| it.hidden = default_hidden);
        desk.connect(MIXER);
        desk.connect(APPS);
        let (mic, total) = (desk.add("mic", "main"), desk.master(MIXER, "main"));
        desk.add("music", "main");
        let group = desk.group(MIXER, "main");
        // 新增的推桿沒有插件的預設可以看，由輸出、總推桿與項目確認
        let patch = |hidden| FaderPatch {
            hidden: Some(hidden),
            ..FaderPatch::default()
        };
        if let Some(shown) = chosen {
            let core = &mut desk.core;
            core.update_group(Screen::Main, &group, None, Some(!shown), None)
                .unwrap();
            core.update_fader(ME, &mic, patch(!shown)).unwrap();
            core.update_fader(ME, &total, patch(!shown)).unwrap();
        }
        let effect = Key::new(APPS, "effect");
        if let Some(shown) = chosen {
            desk.core
                .update_option_item(&effect, "room", !shown)
                .unwrap();
        }
        if in_use {
            desk.solo(&mic, true);
            desk.mute(&total, true);
            let room = Function::option(effect.clone(), "room".to_owned());
            desk.core.run_function(ME, room, desk.now).unwrap();
            desk.run();
        }
        assert_eq!(
            !desk.core.is_group_hidden(&group, Screen::Main),
            expected,
            "輸出 {case}"
        );
        assert_eq!(
            !desk.core.hidden(&total, Screen::Main),
            expected,
            "總推桿 {case}"
        );
        assert_eq!(
            !desk.core.is_item_hidden(&effect, "room"),
            expected,
            "項目 {case}"
        );
        if chosen.is_some() {
            assert_eq!(
                !desk.core.hidden(&mic, Screen::Main),
                expected,
                "推桿 {case}"
            );
        }
    }
}

#[test]
fn 不存在的項目不能隱藏_使用中與代表關閉的可以() {
    let (mut desk, option) = unusable_hall();
    let mut hide = |item: &str| desk.core.update_option_item(&option, item, true);
    assert!(hide("missing").is_err());
    assert!(hide("off").is_ok());
    // 使用中的仍列出
    assert_eq!(hidden_items(&desk, &option), [""; 0]);
}

#[test]
fn 切換按鈕降低總音量還沒確認就斷線_當作沒按_恢復連線後不補送() {
    let mut desk = Desk::new();
    desk.connect(MIXER);
    let mic = desk.add("mic", "main");
    let main = desk.master(MIXER, "main");
    let pad = desk.pad(Until::Press, vec![level_action(&main, -20.0)]);
    desk.pause(MIXER);
    desk.press(&pad);
    desk.event(MIXER, sf_core::PluginEvent::Restarting);
    desk.software.get_mut(MIXER).unwrap().paused = false;
    desk.forget_sent();
    desk.connect(MIXER);
    assert_eq!(lamp(&desk, &pad), Lamp::Off);
    assert_eq!(desk.shown(&main), Some(0.0));
    assert_eq!(desk.shown(&mic), Some(-12.0));
    assert!(desk.sent(MIXER).is_empty(), "{:?}", desk.sent(MIXER));
}

#[test]
fn 按鈕調整總音量失敗_重試時再調整總音量() {
    for mode in [Until::Stay, Until::Press] {
        let mut desk = Desk::new();
        desk.connect(MIXER);
        let mic = desk.add("mic", "main");
        let main = desk.master(MIXER, "main");
        let pad = desk.pad(mode, vec![level_action(&main, -20.0)]);
        let sides = ["mic>main.left", "mic>main.right"];
        let software = desk.software.get_mut(MIXER).unwrap();
        software.refused = sides.map(str::to_owned).into();
        desk.press(&pad);
        assert_eq!(desk.shown(&main), Some(0.0), "{mode:?}");
        let Some(Event::PadFailed { failures, .. }) = desk.events.pop() else {
            panic!("要說明按鈕失敗");
        };

        desk.software.get_mut(MIXER).unwrap().refused.clear();
        desk.core.retry_pad(ME, &pad, &failures);
        desk.run();
        assert_eq!(desk.shown(&main), Some(-20.0), "{mode:?}");
        assert_eq!(desk.shown(&mic), Some(-12.0), "{mode:?}");
        assert_eq!(*desk.value(MIXER, "mic>main.left"), db(-32.0), "{mode:?}");
    }
}

/// 套用場景後的一段時間內，推桿換了裝置要改回場景的音量；沒有送到的場景不算。
#[test]
fn 套用場景還沒確認就斷線_恢復連線後不補送場景的音量() {
    let mut desk = Desk::new();
    desk.connect(APPS);
    let browser = desk.listed("browser");
    desk.volume(&browser, -30.0);
    desk.option("effect", "hall");
    let scene = desk.capture();
    desk.volume(&browser, -3.0);
    desk.option("effect", "off");
    desk.pause(APPS);
    desk.press(&scene);
    desk.event(APPS, sf_core::PluginEvent::Restarting);
    desk.software.get_mut(APPS).unwrap().paused = false;
    desk.forget_sent();
    desk.now += 1000;
    desk.connect(APPS);
    // 重新啟動期間在軟體裡改過
    desk.change(APPS, "browser.volume", db(-8.0));
    assert_eq!(desk.shown(&browser), Some(-8.0));
    assert!(desk.sent(APPS).is_empty(), "{:?}", desk.sent(APPS));
}

#[test]
fn 插件說不能放到按鈕的指令_不能存成按鈕但仍可執行() {
    let mut desk = Desk::new();
    let commands = &mut desk.software.get_mut(MIXER).unwrap().catalog.commands;
    let tap = commands.iter_mut().find(|command| command.id == "tap");
    tap.unwrap().assignable = false;
    desk.connect(MIXER);
    let command = Function::command(Key::new(MIXER, "tap"));
    let pad = Pad {
        x: 0,
        y: 0,
        w: 1,
        h: 1,
        text: String::new(),
        style: Default::default(),
        function: command.clone(),
    };
    assert_eq!(
        desk.core.add_pad(pad),
        Err(Error::Unsupported("這個指令不能放到按鈕"))
    );
    desk.core.run_function(ME, command, desk.now).unwrap();
    desk.run();
    assert_eq!(desk.software[MIXER].log, ["tap"]);
}
