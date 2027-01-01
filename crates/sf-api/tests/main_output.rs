//! 主要輸出：系統匣的圖示、小面板、排法與 AI 都用同一個。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_protocol::{Choice, ChoiceItem, Value};
use support::{core, *};

const DEVICE: &str = "test.apps/device";

/// `device` 決定主要輸出，和「預設輸出」相同；`headset` 也有總輸出。
fn rig() -> Rig {
    let mut rig = Rig::new();
    let software = rig.software.get_mut(APPS).unwrap();
    software.catalog.faders.push(core::master("headset"));
    software.catalog.options.push(Choice {
        id: "device".into(),
        name: "Device".into(),
        main: true,
        items: ["speakers", "headset"]
            .map(|id| ChoiceItem {
                id: id.into(),
                name: id.into(),
                group: Some(id.into()),
                ..ChoiceItem::default()
            })
            .to_vec(),
        ..Choice::default()
    });
    let speakers = Value::Choice("speakers".into());
    software.values.insert("device".into(), speakers);
    // 先列出沒有標示的輸出，才看得出不是取第一個
    rig.start(MIXER);
    rig.start(APPS);
    rig
}

fn hide(rig: &mut Rig, group: &str, hidden: bool) {
    let id = rig.group(group);
    rig.run("group.update", json!({ "id": id, "hidden": hidden }));
}

fn main_of(rig: &mut Rig) -> Json {
    rig.state()["main"].clone()
}

#[test]
fn 插件標示了主要輸出_跟著選項目前的項目改變_並通知畫面() {
    let mut rig = rig();
    let [speakers, headset] = ["Speakers", "Headset"].map(|name| rig.group(name));
    assert_ne!(rig.state()["groupOrder"][0], *speakers);
    let marked = |group: &str| json!({ "group": group, "option": DEVICE });
    assert_eq!(main_of(&mut rig), marked(&speakers));

    rig.run("state.subscribe", json!({}));
    rig.notes.clear();
    rig.run("function.run", set_option(DEVICE, "headset"));
    assert_eq!(main_of(&mut rig), marked(&headset));
    let told = rig
        .notes
        .iter()
        .map(|(_, _, params)| &params["state"]["main"]);
    assert_eq!(
        told.rev().find(|main| !main.is_null()),
        Some(&marked(&headset))
    );
}

#[test]
fn 標示的輸出隱藏_改用順序最前面而且有總輸出的_全部隱藏時沒有主要輸出() {
    let mut rig = rig();
    hide(&mut rig, "Speakers", true);
    let first = rig.group("main");
    let unmarked = json!({ "group": first, "option": null });
    assert_eq!(main_of(&mut rig), unmarked);

    for name in ["main", "phones", "Headset"] {
        hide(&mut rig, name, true);
    }
    assert_eq!(main_of(&mut rig), Json::Null);
}

#[test]
fn 標示的輸出沒有總輸出_跳過它() {
    let mut rig = Rig::new();
    let software = rig.software.get_mut(APPS).unwrap();
    software.catalog.options[0].main = true;
    // 目前的項目代表 headset，它沒有總輸出
    software.catalog.options[0].items[0].group = Some("headset".into());
    rig.start(APPS);
    let speakers = rig.group("Speakers");
    let unmarked = json!({ "group": speakers, "option": null });
    assert_eq!(main_of(&mut rig), unmarked);
}

#[test]
fn 在一個畫面隱藏標示的輸出_只有那個畫面改用別的() {
    for (screen, [main, flyout]) in [
        ("main", ["main", "Speakers"]),
        ("flyout", ["Speakers", "main"]),
    ] {
        let mut rig = rig();
        let id = rig.group("Speakers");
        rig.run(
            "group.update",
            json!({ "id": id, "hidden": true, "screen": screen }),
        );
        let state = rig.state();
        assert_eq!(state["main"]["group"], *rig.group(main), "{screen}");
        assert_eq!(
            state["flyout"]["main"]["group"],
            *rig.group(flyout),
            "{screen}"
        );
    }
}
