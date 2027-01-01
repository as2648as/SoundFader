//! 隱藏、收合與排法自己存的內容，主畫面與系統匣小面板各有一份；聲音、外觀與順序共用。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::{Files, SettingsFile};
use support::*;

const DEMO: &str = "test.layouts/demo";

fn ready() -> (Rig, String, String) {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    rig.add("mic", "main");
    let main = rig.group("main");
    (rig, main, music)
}

/// 輸出與推桿在主畫面和小面板是不是隱藏，以及輸出有沒有收合。
fn seen(rig: &mut Rig, group: &str, fader: &str) -> [[Json; 3]; 2] {
    let state = rig.state();
    let (group, fader) = (&state["groups"][group], &state["faders"][fader]);
    [(group, fader), (&group["flyout"], &fader["flyout"])].map(|(group, fader)| {
        [
            group["hidden"].clone(),
            group["folded"].clone(),
            fader["hidden"].clone(),
        ]
    })
}

fn bools(all: [[bool; 3]; 2]) -> [[Json; 3]; 2] {
    all.map(|one| one.map(Json::from))
}

/// 沒有小面板那一份的存檔，和 0.3.1 相同。
fn without_flyout(json: &mut Json) {
    match json {
        Json::Object(fields) => {
            fields.remove("flyout");
            fields.values_mut().for_each(without_flyout);
        }
        Json::Array(items) => items.iter_mut().for_each(without_flyout),
        _ => {}
    }
}

#[test]
fn 在一個畫面隱藏或收合_另一個畫面不變_聲音與名稱仍共用() {
    for (screen, expected) in [
        (json!("main"), [[true; 3], [false; 3]]),
        (json!("flyout"), [[false; 3], [true; 3]]),
    ] {
        let (mut rig, main, music) = ready();
        let change = json!({ "id": main, "folded": true, "hidden": true, "screen": screen });
        rig.run("group.update", change);
        let change = json!({ "id": music, "hidden": true, "name": "音樂", "screen": screen });
        rig.run("fader.update", change);
        assert_eq!(seen(&mut rig, &main, &music), bools(expected), "{screen}");
        assert_eq!(rig.state()["faders"][&music]["name"], "音樂");

        let mut rig = rig.reopen();
        rig.start(MIXER);
        assert_eq!(seen(&mut rig, &main, &music), bools(expected), "{screen}");
        for id in [&main, &music] {
            let method = if *id == main {
                "group.update"
            } else {
                "fader.update"
            };
            rig.run(
                method,
                json!({ "id": id, "hidden": false, "screen": screen }),
            );
        }
        rig.run(
            "group.update",
            json!({ "id": main, "folded": false, "screen": screen }),
        );
        let shown = seen(&mut rig, &main, &music);
        assert_eq!(shown, bools([[false; 3]; 2]), "{screen}");
    }
}

#[test]
fn 沒有寫畫面_改的是主畫面_不認得的畫面不接受() {
    let (mut rig, main, music) = ready();
    rig.run("group.update", json!({ "id": main, "hidden": true }));
    rig.run("fader.update", json!({ "id": music, "hidden": true }));
    let expected = bools([[true, false, true], [false; 3]]);
    assert_eq!(seen(&mut rig, &main, &music), expected);
    let window = rig.window;
    let wrong = json!({ "id": main, "hidden": false, "screen": "tv" });
    assert!(rig.call(window, "group.update", wrong).is_err());
}

#[test]
fn 存檔沒有小面板那一份_沿用主畫面的選擇一次_之後各自獨立() {
    let (mut rig, main, music) = ready();
    let list = json!({ "version": 1, "open": [main], "folded": [] });
    rig.run(
        "group.update",
        json!({ "id": main, "hidden": true, "folded": true }),
    );
    rig.run("fader.update", json!({ "id": music, "hidden": true }));
    rig.run("group.arrange", json!({ "layout": DEMO, "shared": list }));
    rig.run("page.fold", json!({ "section": "pads", "folded": true }));
    let mut layout = serde_json::to_value(rig.api.layout()).unwrap();
    let mut settings = serde_json::to_value(rig.api.settings_file()).unwrap();
    without_flyout(&mut layout);
    settings["remembered"]
        .as_object_mut()
        .unwrap()
        .remove("flyout");
    let mut rig = Rig::open(Files {
        layout: serde_json::from_value(layout).unwrap(),
        settings: SettingsFile::read(settings.to_string().as_bytes()).unwrap(),
        ..Files::default()
    });
    rig.start(MIXER);
    assert_eq!(seen(&mut rig, &main, &music), bools([[true; 3]; 2]));
    assert_eq!(rig.state()["flyout"]["layoutShared"][DEMO], list);
    assert_eq!(
        rig.state()["remembered"]["flyout"]["folded"],
        json!(["pads"])
    );

    rig.run(
        "group.update",
        json!({ "id": main, "hidden": false, "folded": false }),
    );
    rig.run("fader.update", json!({ "id": music, "hidden": false }));
    rig.run("group.arrange", json!({ "layout": DEMO, "shared": null }));
    rig.run("page.fold", json!({ "section": "pads", "folded": false }));
    for _ in 0..2 {
        rig = rig.reopen();
        rig.start(MIXER);
        let expected = bools([[false; 3], [true; 3]]);
        assert_eq!(seen(&mut rig, &main, &music), expected);
        let state = rig.state();
        assert_eq!(state["layoutShared"], json!({}));
        assert_eq!(state["flyout"]["layoutShared"][DEMO], list);
        assert_eq!(state["remembered"]["folded"], json!([]));
        assert_eq!(state["remembered"]["flyout"]["folded"], json!(["pads"]));
    }
}

#[test]
fn 輸出與推桿的順序共用_隱藏的在各自的畫面排到最後() {
    let (mut rig, main, music) = ready();
    let ids = |json: &Json| -> Vec<String> { serde_json::from_value(json.clone()).unwrap() };
    let state = rig.state();
    let (groups, faders) = (
        ids(&state["groupOrder"]),
        ids(&state["groups"][&main]["faders"]),
    );
    assert_eq!((&groups[0], &faders[0]), (&main, &music));
    rig.run(
        "group.update",
        json!({ "id": main, "hidden": true, "screen": "flyout" }),
    );
    rig.run(
        "fader.update",
        json!({ "id": music, "hidden": true, "screen": "flyout" }),
    );
    let state = rig.state();
    assert_eq!(ids(&state["groupOrder"]), groups);
    assert_eq!(ids(&state["groups"][&main]["faders"]), faders);
    assert_eq!(ids(&state["flyout"]["groupOrder"]).last(), Some(&main));
    let last = ids(&state["groups"][&main]["flyout"]["faders"]);
    assert_eq!(last.last(), Some(&music));

    let mut reversed = groups.clone();
    reversed.reverse();
    rig.run("group.order", json!({ "ids": reversed }));
    let state = rig.state();
    let shown: Vec<_> = reversed.iter().filter(|id| **id != main).cloned().collect();
    assert_eq!(ids(&state["flyout"]["groupOrder"])[..shown.len()], shown);
}

#[test]
fn 排法共用的內容與收合各自一份_每個輸出的位置共用() {
    let (mut rig, main, _) = ready();
    let change = |zones: u8, x: u8, folded: bool, screen: &str| {
        json!({
            "layout": DEMO, "shared": { "zones": zones }, "data": { &main: { "x": x } },
            "folded": { &main: folded }, "screen": screen,
        })
    };
    rig.run("group.arrange", change(1, 1, false, "main"));
    rig.run("group.arrange", change(2, 2, true, "flyout"));
    let state = rig.state();
    let group = &state["groups"][&main];
    assert_eq!(state["layoutShared"][DEMO], json!({ "zones": 1 }));
    assert_eq!(state["flyout"]["layoutShared"][DEMO], json!({ "zones": 2 }));
    assert_eq!(
        (&group["folded"], &group["flyout"]["folded"]),
        (&json!(false), &json!(true))
    );
    assert_eq!(group["layoutData"][DEMO], json!({ "x": 2 }));
}

#[test]
fn 小面板上只剩總輸出的群組不能收合_和主畫面還看得到幾支無關() {
    let (mut rig, main, _) = ready();
    for id in serde_json::from_value::<Vec<String>>(rig.state()["groups"][&main]["faders"].clone())
        .unwrap()
    {
        if rig.state()["faders"][&id]["master"] == false {
            rig.run(
                "fader.update",
                json!({ "id": id, "hidden": true, "screen": "flyout" }),
            );
        }
    }
    for screen in ["flyout", "main"] {
        rig.run(
            "group.update",
            json!({ "id": main, "folded": true, "screen": screen }),
        );
    }
    let state = rig.state();
    assert_eq!(state["groups"][&main]["flyout"]["folded"], false);
    assert_eq!(state["groups"][&main]["folded"], true);
}

#[test]
fn 自訂按鈕區的收合_兩個畫面各自記住() {
    let mut rig = Rig::new();
    rig.run(
        "page.fold",
        json!({ "section": "pads", "folded": true, "screen": "flyout" }),
    );
    let mut rig = rig.reopen();
    let remembered = rig.state()["remembered"].clone();
    assert_eq!(remembered["folded"], json!([]));
    assert_eq!(remembered["flyout"]["folded"], json!(["pads"]));
}

#[test]
fn AI改小面板的_說明寫出是小面板_復原只還原那一份() {
    let (mut rig, main, music) = ready();
    let ai = rig.ai();
    let ops = json!({ "ops": [
        { "method": "group.update", "params": { "id": main, "folded": true, "screen": "flyout" } },
        { "method": "fader.update", "params": { "id": music, "hidden": true, "screen": "flyout" } },
        { "method": "group.arrange", "params": { "layout": DEMO, "shared": { "zones": 2 }, "screen": "flyout" } },
    ]});
    let pending = rig.call(ai, "changes.apply", ops).unwrap();
    let act = |rig: &mut Rig, id: &Json, button: &str| {
        rig.run("message.act", json!({ "id": id, "button": button }));
    };
    act(&mut rig, &pending["message"], "accept");
    let on_flyout = |what: &str| json!({ "key": "field.setting", "args": { "name": { "key": "flyout" }, "value": { "key": what } } });
    let applied = rig.messages("change.applied").remove(0);
    let items = applied["items"].as_array().unwrap();
    let shown: Vec<_> = items
        .iter()
        .map(|it| (it["title"]["key"].clone(), it["body"].clone()))
        .collect();
    assert_eq!(
        shown,
        [
            (
                json!("change.fader.update"),
                json!([on_flyout("field.hidden")])
            ),
            (
                json!("change.group.update"),
                json!([on_flyout("field.folded")])
            ),
            (json!("change.flyoutLayout"), json!([])),
        ]
    );
    assert_eq!(
        seen(&mut rig, &main, &music),
        bools([[false; 3], [false, true, true]])
    );

    // 之後使用者自己改了主畫面的
    rig.run(
        "group.update",
        json!({ "id": main, "hidden": true, "folded": true }),
    );
    act(&mut rig, &applied["id"], "undo");
    assert_eq!(
        seen(&mut rig, &main, &music),
        bools([[true, true, false], [false; 3]])
    );
    assert_eq!(rig.state()["flyout"]["layoutShared"], json!({}));
}

#[test]
fn 編輯版面時的逐步復原_只退回主畫面的_小面板的修改不算一步() {
    let (mut rig, main, music) = ready();
    rig.run("edit.begin", json!({}));
    rig.run("group.update", json!({ "id": main, "hidden": true }));
    rig.run("edit.step", json!({}));
    rig.run(
        "group.update",
        json!({ "id": main, "folded": true, "screen": "flyout" }),
    );
    rig.run(
        "fader.update",
        json!({ "id": music, "hidden": true, "screen": "flyout" }),
    );
    assert_eq!(rig.state()["undoSteps"], 1);
    rig.run("edit.undo", json!({}));
    let state = seen(&mut rig, &main, &music);
    assert_eq!(state, bools([[false; 3], [false, true, true]]));
    assert_eq!(rig.state()["undoSteps"], 0);
}

#[test]
fn 獨奏中的推桿_兩個畫面都一定顯示() {
    let (mut rig, main, music) = ready();
    for screen in ["main", "flyout"] {
        rig.run(
            "fader.update",
            json!({ "id": music, "hidden": true, "screen": screen }),
        );
        rig.run(
            "group.update",
            json!({ "id": main, "hidden": true, "screen": screen }),
        );
    }
    rig.run("fader.solo", json!({ "id": music, "solo": true }));
    assert_eq!(seen(&mut rig, &main, &music), bools([[false; 3]; 2]));
    rig.run("fader.solo", json!({ "id": music, "solo": false }));
    assert_eq!(
        seen(&mut rig, &main, &music),
        bools([[true, false, true]; 2])
    );
}

#[test]
fn 復原新增的推桿_軟體裡還有路由時兩個畫面都隱藏() {
    let (mut rig, main, _) = ready();
    let ai = rig.ai();
    let add = json!({ "ops": [{ "method": "fader.add", "params": { "group": main, "source": format!("{MIXER}/web") } }] });
    let pending = rig.call(ai, "changes.apply", add).unwrap();
    rig.run(
        "message.act",
        json!({ "id": pending["message"], "button": "accept" }),
    );
    let applied = rig.messages("change.applied").remove(0);
    let web = applied["items"][0]["target"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    rig.run(
        "message.act",
        json!({ "id": applied["id"], "button": "undo" }),
    );
    let state = rig.state();
    assert_eq!(state["faders"][&web]["hidden"], true);
    assert_eq!(state["faders"][&web]["flyout"]["hidden"], true);
}
