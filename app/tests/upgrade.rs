//! 舊版的版面與還原紀錄轉成目前的格式：真的存檔沒有的接法與設定。
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use serde_json::{Value as Json, json};
use sf_core::{Id, Layout, Owner, Subject};
use sf_plugin_matrix::split::Splits;
use sf_plugin_matrix::vban::Side;
use soundfader_app::upgrade::{Upgraded, upgrade};

const MATRIX: &str = "soundfader.matrix";
const WINDOWS: &str = "soundfader.windows";

fn group(plugin: &str, code: &str, order: &[&str]) -> Json {
    let (master, channels) = if plugin == MATRIX {
        (json!({ "by": "host" }), json!([{ "id": "1", "name": "1" }]))
    } else {
        let range = json!({ "min": -96.0, "max": 0.0 });
        let volume = format!("{code}:volume");
        let mute = format!("{code}:mute");
        (
            json!({ "by": "plugin", "volume": volume, "mute": mute, "range": range }),
            json!([]),
        )
    };
    json!({
        "plugin": plugin, "name": null, "hidden": null, "order": order, "look": {}, "slot": null,
        "level": { "db": 0.0, "mute": false },
        "last": { "id": code, "name": code, "master": master, "channels": channels },
    })
}

/// 來源與它接到的每一個聲道，寫成 `(來源, 輸出)` 的接孔。
fn route(source: &str, output: &str, points: &[(u16, u16)]) -> Json {
    let item = |kind: &str| -> Vec<String> {
        let ids = points.iter();
        ids.map(|(from, to)| format!("{kind}:{source}/{from}>{output}/{to}"))
            .collect()
    };
    let channels = points.iter();
    let channels =
        channels.map(|(from, to)| json!({ "from": from.to_string(), "to": to.to_string() }));
    json!({
        "source": source, "channels": channels.collect::<Vec<_>>(), "name": source,
        "fader": {
            "id": format!("r:{source}>{output}"), "group": output, "name": source,
            "range": { "min": -100.0, "max": 12.0 },
            "volumes": item("g"), "mutes": item("m"), "meters": item("e"),
        },
    })
}

fn routed(group: &str, db: f64, routes: &[Json]) -> Json {
    json!({
        "plugin": MATRIX, "group": group, "origin": { "type": "routes", "routes": routes },
        "look": {}, "tint": "#111111", "hidden": null, "slot": null, "guarded": false,
        "level": { "db": db, "mute": false },
    })
}

/// `device` 是空的時是程式主要的那支。
fn program(group: &str, name: &str, on: &str, device: &str, db: f64) -> Json {
    let id = if device.is_empty() {
        format!("app:{name}")
    } else {
        format!("app:{name}@{device}")
    };
    json!({
        "plugin": WINDOWS, "group": group,
        "origin": { "type": "listed", "fader": {
            "id": id, "group": format!("device:{on}"), "name": name, "range": { "max": 0.0 },
            "volumes": [format!("{id}:volume")], "mutes": [format!("{id}:mute")],
            "whenAbsent": "unlisted", "identity": name,
        }},
        "look": {}, "tint": "#222222", "hidden": null, "slot": null, "guarded": false,
        "level": { "db": db, "mute": false },
    })
}

fn pad(mode: &str, actions: Json) -> Json {
    json!({ "x": 0, "y": 0, "w": 1, "h": 1, "mode": mode, "actions": actions })
}

fn convert(layout: Json) -> Upgraded {
    upgrade(layout, None).unwrap()
}

fn own_volumes(layout: &Layout, id: &str) -> Vec<(String, f64)> {
    let fader = &layout.faders[id];
    let level = &fader.level;
    let own = |item: &String| {
        let offset = level.offsets.get(item).map_or(0.0, |offset| offset.0);
        (item.clone(), level.db.unwrap().0 + offset)
    };
    fader.last.volumes.iter().map(own).collect()
}

fn order(layout: &Layout, group: &str) -> Vec<Id> {
    layout.groups[group].order.clone()
}

/// 插件讀取這份設定後，切出來的就是轉換時的代號。
fn assert_accepted(upgraded: &Upgraded) {
    let texts = [&upgraded.learned, &upgraded.chosen];
    for (id, text) in texts.into_iter().flat_map(|it| it.get(MATRIX)).flatten() {
        let side = id.strip_prefix("split.").unwrap();
        assert!(Side::parse(side).is_some(), "{id}");
        assert!(
            sf_plugin_matrix::split::Spans::parse(text).is_some(),
            "{text}"
        );
    }
}

#[test]
fn 控制好幾個來源的推桿_拆成一個來源一支_各自的音量不變() {
    let mut fader = routed(
        "g1",
        -3.0,
        &[
            route("VAIO1.IN", "WIN1.OUT", &[(1, 1), (2, 2)]),
            route("VAIO2.IN", "WIN1.OUT", &[(1, 1), (2, 2)]),
        ],
    );
    let quiet = ["g:VAIO2.IN/1>WIN1.OUT/1", "g:VAIO2.IN/2>WIN1.OUT/2"];
    fader["level"]["offsets"] = json!({ quiet[0]: -6.0, quiet[1]: -6.0 });
    fader["look"] = json!({ "name": "一起", "color": "#ff0000" });
    fader["slot"] = json!(0);
    let upgraded = convert(json!({
        "version": 1, "nextId": 3, "groupOrder": ["g1"],
        "groups": { "g1": group(MATRIX, "WIN1.OUT", &["f2", "f3", "g1"]) },
        "faders": {
            "f2": fader,
            "f3": routed("g1", 0.0, &[route("VAIO3.IN", "WIN1.OUT", &[(1, 1)])]),
        },
        "pads": { "p1": pad("tap", json!([{ "type": "volume", "target": { "type": "faders", "ids": ["f2"] }, "db": 0.0 }])) },
    }));
    let layout = &upgraded.layout;
    assert_eq!(order(layout, "g1"), ["f2", "f4", "f3", "g1"]);
    assert_eq!(layout.faders["f2"].source.as_deref(), Some("VAIO1.IN"));
    assert_eq!(layout.faders["f4"].source.as_deref(), Some("VAIO2.IN"));
    assert!(own_volumes(layout, "f2").iter().all(|(_, db)| *db == -3.0));
    assert!(own_volumes(layout, "f4").iter().all(|(_, db)| *db == -9.0));
    let look = |id: &str| {
        let fader = &layout.faders[id];
        fader
            .look
            .or(&layout.sources[&fader.source_key().unwrap()].look)
    };
    assert_eq!(look("f2").name.as_deref(), Some("一起"));
    assert_eq!(
        (look("f4").name, look("f4").color),
        (None, Some("#ff0000".to_owned()))
    );
    assert_eq!(
        (layout.faders["f2"].slot, layout.faders["f4"].slot),
        (Some(0), None)
    );
    assert_eq!(layout.faders["f4"].shown, None);
    // 按鈕按下後，比較小聲的那一個仍然比較小聲
    let items = serde_json::to_value(&layout.pads["p1"]).unwrap()["function"]["items"].clone();
    assert_eq!(
        items,
        json!([{ "faders": ["f2"], "db": 0.0 }, { "faders": ["f4"], "db": -6.0 }])
    );
}

#[test]
fn 接到ASIO第3個以後接孔的推桿_移到新的輸出_總輸出的音量各複製一份() {
    let mut dac = group(MATRIX, "ASIO32.OUT", &["f2", "f3", "g1"]);
    dac["level"] = json!({ "db": -20.0, "mute": true });
    dac["name"] = json!("DAC");
    dac["folded"] = json!(true);
    let pairs = |source: &str, to: u16| route(source, "ASIO32.OUT", &[(1, to), (2, to + 1)]);
    let upgraded = convert(json!({
        "version": 1, "nextId": 3, "groupOrder": ["g1", "g9"],
        "groups": { "g1": dac, "g9": group(MATRIX, "VAIO1.OUT", &["g9"]) },
        "faders": {
            "f2": routed("g1", -3.0, &[pairs("VAIO1.IN", 1)]),
            "f3": routed("g1", -5.0, &[pairs("VAIO2.IN", 3)]),
        },
        "pads": { "p1": pad("tap", json!([{ "type": "mute", "target": { "type": "faders", "ids": ["g1"] }, "value": "on" }])) },
    }));
    assert_accepted(&upgraded);
    assert_eq!(upgraded.learned[MATRIX]["split.ASIO32.OUT"], "1-2,3-4");
    let layout = &upgraded.layout;
    assert_eq!(layout.group_order, ["g1", "g4", "g9"]);
    let new = &layout.groups["g4"];
    assert_eq!(
        (new.last.id.as_str(), &new.name, new.folded),
        ("ASIO32.OUT/3", &None, true)
    );
    assert_eq!(order(layout, "g1"), ["f2", "g1"]);
    assert_eq!(order(layout, "g4"), ["f3", "f5"]);
    for master in ["g1", "f5"] {
        assert!(layout.faders[master].is_master());
        assert_eq!(layout.faders[master].level.db.unwrap().0, -20.0);
        assert_eq!(layout.faders[master].level.mute, Some(true));
    }
    assert_eq!(layout.faders["f3"].level.db.unwrap().0, -5.0);
    // 原本靜音整個輸出的按鈕，仍然靜音全部
    let items = serde_json::to_value(&layout.pads["p1"]).unwrap()["function"]["items"].clone();
    assert_eq!(items[0]["faders"], json!(["g1", "f5"]));
}

#[test]
fn 單聲道麥克風多出來的接孔_先隱藏_按鈕仍控制全部() {
    let upgraded = convert(json!({
        "version": 1, "nextId": 3, "groupOrder": ["g1"],
        "groups": { "g1": group(MATRIX, "WIN1.OUT", &["f2", "g1"]) },
        "faders": { "f2": routed("g1", 0.0, &[route("ASIO64A.IN", "WIN1.OUT", &[(1, 1), (1, 2), (2, 2)])]) },
        "pads": { "p1": pad("hold", json!([{ "type": "mute", "target": { "type": "source", "id": "soundfader.matrix/ASIO64A.IN" }, "value": "on" }])) },
    }));
    let layout = &upgraded.layout;
    assert_eq!(upgraded.learned[MATRIX]["split.ASIO64A.IN"], "1,2");
    assert_eq!(layout.faders["f2"].last.volumes.len(), 2);
    assert_eq!(layout.faders["f2"].shown, None);
    assert_eq!(layout.faders["f4"].source.as_deref(), Some("ASIO64A.IN/2"));
    assert_eq!(layout.faders["f4"].shown, Some(false));
    assert_eq!(upgraded.hidden, ["f4"]);
    let items = serde_json::to_value(&layout.pads["p1"]).unwrap()["function"]["items"].clone();
    let kinds: Vec<&Json> = items
        .as_array()
        .unwrap()
        .iter()
        .map(|it| &it["kind"])
        .collect();
    assert_eq!(
        kinds,
        [
            "soundfader.matrix/ASIO64A.IN",
            "soundfader.matrix/ASIO64A.IN/2"
        ]
    );
}

/// 同一個來源在同一個輸出有兩支。
fn doubled(look: Json, second: &[(u16, u16)], other: &[(u16, u16)]) -> Json {
    let mut named = routed("g1", -20.0, &[route("VAIO1.IN", "WIN1.OUT", second)]);
    named["look"] = look;
    json!({
        "version": 1, "nextId": 4, "groupOrder": ["g1", "g5"],
        "groups": {
            "g1": group(MATRIX, "WIN1.OUT", &["f2", "f3", "g1"]),
            "g5": group(MATRIX, "VAIO1.OUT", &["f4", "g5"]),
        },
        "faders": {
            "f2": routed("g1", -3.0, &[route("VAIO1.IN", "WIN1.OUT", &[(1, 1), (2, 2)])]),
            "f3": named,
            "f4": routed("g5", 0.0, &[route("VAIO1.IN", "VAIO1.OUT", other)]),
        },
    })
}

#[test]
fn 同一個來源有兩支而且沒有改過_合成一支_各接點維持原值() {
    let upgraded = convert(doubled(json!({}), &[(3, 1), (4, 2)], &[(1, 1)]));
    let layout = &upgraded.layout;
    assert_eq!(order(layout, "g1"), ["f2", "g1"]);
    let volumes: Vec<f64> = own_volumes(layout, "f2")
        .iter()
        .map(|(_, db)| *db)
        .collect();
    assert_eq!(volumes, [-3.0, -3.0, -20.0, -20.0]);
    assert_eq!(upgraded.merged["f3"], "f2");
    assert_eq!(upgraded.joined, []);
    assert!(upgraded.chosen.is_empty());
}

#[test]
fn 同一個來源有兩支而且改過_切開來源保留每一支() {
    let upgraded = convert(doubled(
        json!({ "name": "聊天" }),
        &[(3, 1), (4, 2)],
        &[(1, 1), (2, 2)],
    ));
    assert_accepted(&upgraded);
    assert_eq!(upgraded.chosen[MATRIX]["split.VAIO1.IN"], "1-2,3-4");
    let layout = &upgraded.layout;
    assert_eq!(order(layout, "g1"), ["f2", "f3", "g1"]);
    assert_eq!(layout.faders["f3"].source.as_deref(), Some("VAIO1.IN/3"));
    assert_eq!(layout.faders["f3"].shown, None);
    assert!(upgraded.merged.is_empty());
}

#[test]
fn 切開會影響別的輸出時_合成一支並說明() {
    let upgraded = convert(doubled(
        json!({ "name": "聊天" }),
        &[(3, 1), (4, 2)],
        &[(2, 1), (3, 2)],
    ));
    let layout = &upgraded.layout;
    assert_eq!(order(layout, "g1"), ["f2", "g1"]);
    assert_eq!(upgraded.joined.len(), 2);
    assert!(upgraded.chosen.is_empty());
    let volumes: Vec<f64> = own_volumes(layout, "f2")
        .iter()
        .map(|(_, db)| *db)
        .collect();
    assert_eq!(volumes, [-3.0, -3.0, -20.0, -20.0]);
}

#[test]
fn 依輸出的接孔拆開的左右聲道_合成一支並說明() {
    let mut layout = doubled(json!({ "name": "右邊" }), &[(1, 2)], &[(1, 1)]);
    layout["faders"]["f2"] = routed("g1", 0.0, &[route("VAIO1.IN", "WIN1.OUT", &[(1, 1)])]);
    layout["faders"]["f3"]["level"]["mute"] = json!(true);
    let upgraded = convert(layout);
    let fader = &upgraded.layout.faders["f2"];
    assert_eq!(upgraded.joined.len(), 2);
    // 還有一邊有聲音，所以推桿不是靜音，靜音的那一邊維持靜音
    assert_eq!(fader.level.mute, Some(false));
    assert_eq!(
        fader.level.muted,
        BTreeSet::from(["m:VAIO1.IN/1>WIN1.OUT/2".to_owned()])
    );
}

/// 遊戲在喇叭是主要的那支，在耳機另外有一支。
fn game(pads: Json) -> Json {
    json!({
        "version": 1, "nextId": 9, "groupOrder": ["g1", "g2"],
        "groups": {
            "g1": group(WINDOWS, "device:speakers", &["f3", "g1"]),
            "g2": group(WINDOWS, "device:headset", &["f4", "g2"]),
        },
        "faders": {
            "f3": program("g1", "game.exe", "speakers", "", -5.0),
            "f4": program("g2", "game.exe", "headset", "headset", -30.0),
        },
        "pads": pads,
    })
}

#[test]
fn 指到程式主要那支的按鈕_靜音跟著程式_音量只改原本那一支() {
    let faders = json!({ "type": "faders", "ids": ["f3"] });
    let upgraded = convert(game(json!({
        "p1": pad("tap", json!([
            { "type": "mute", "target": faders, "value": "on" },
            { "type": "mute", "target": faders, "value": "off" },
            { "type": "volume", "target": faders, "db": 0.0 },
            { "type": "mute", "target": { "type": "faders", "ids": ["f4", "f3"] }, "value": "on" },
        ])),
    })));
    let items =
        serde_json::to_value(&upgraded.layout.pads["p1"]).unwrap()["function"]["items"].clone();
    let kind = "soundfader.windows/game.exe";
    assert_eq!(
        items,
        json!([
            { "kind": kind, "mute": true },
            { "faders": ["f3"], "db": 0.0, "mute": false },
            { "kind": kind, "mute": true },
            { "faders": ["f4"], "mute": true },
        ])
    );
}

#[test]
fn 程式只有一支時_按鈕與場景都跟著程式() {
    let mut layout = game(json!({
        "p1": pad("tap", json!([{ "type": "volume", "target": { "type": "faders", "ids": ["f3"] }, "db": 0.0 }])),
    }));
    layout["faders"].as_object_mut().unwrap().remove("f4");
    layout["scenes"] =
        json!({ "s1": { "name": "夜間", "values": { "f3": { "db": -20.0, "mute": false } } } });
    let upgraded = convert(layout);
    let pad = serde_json::to_value(&upgraded.layout.pads["p1"]).unwrap();
    let kind = "soundfader.windows/game.exe";
    assert_eq!(
        pad["function"]["items"],
        json!([{ "kind": kind, "db": 0.0 }])
    );
    let unplaced = serde_json::to_value(&upgraded.layout.unplaced).unwrap();
    let night = json!([{ "kind": kind, "db": -20.0, "mute": false }]);
    assert_eq!(unplaced[0]["name"], "夜間");
    assert_eq!(unplaced[0]["function"]["items"], night);
}

#[test]
fn 按鈕套用的場景變成按鈕的內容_沒有用到的另外留著並依原本的順序() {
    let mut layout = game(json!({ "p1": pad("tap", json!([{ "type": "scene", "scene": "s2" }])) }));
    let scene = |name: &str, db: f64| json!({ "name": name, "values": { "f4": { "db": db, "mute": true } }, "options": {} });
    layout["scenes"] = json!({ "s1": scene("第一個", -1.0), "s2": scene("會議", -2.0), "s3": scene("第三個", -3.0) });
    layout["sceneOrder"] = json!(["s3", "s2", "s1"]);
    let layout = convert(layout).layout;
    let pad = serde_json::to_value(&layout.pads["p1"]).unwrap();
    assert_eq!(
        pad["function"]["items"],
        json!([{ "faders": ["f4"], "db": -2.0, "mute": true }])
    );
    let names: Vec<&str> = layout.unplaced.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(names, ["第三個", "第一個"]);
}

#[test]
fn 更新前開啟中的靜音與獨奏紀錄_換成新的代號_不影響其他推桿() {
    let layout = game(json!({
        "p1": pad("toggle", json!([{ "type": "mute", "target": { "type": "faders", "ids": ["f3"] }, "value": "on" }])),
    }));
    let change = |kind: &str, id: &str, shift: Json| json!({ "prop": { "kind": kind, "id": id }, "shift": shift, "detached": false });
    let session = json!({ "version": 1, "core": {
        "engaged": [{ "pad": "p1", "changes": [change("mute", "f3", json!({ "type": "mute", "value": true }))] }],
        "levels": { "f3": { "db": null, "mute": false } },
        "restore": [
            { "item": "soundfader.windows/app:game.exe:mute", "wrote": [true], "original": false },
            { "item": "soundfader.windows/app:game.exe@headset:mute", "wrote": [true], "original": false },
        ],
    }});
    let session = upgrade(layout, Some(session)).unwrap().session;
    assert_eq!(session.engaged[0].owner, Owner::Pad("p1".to_owned()));
    let change = &session.engaged[0].changes[0];
    assert_eq!(
        change.target,
        Subject::Kind(sf_core::Key::new(WINDOWS, "game.exe"))
    );
    // 耳機那支更新前沒有受影響
    assert_eq!(change.detached, BTreeSet::from(["f4".to_owned()]));
    assert_eq!(session.levels["f3"].mute, Some(false));
    let items: BTreeSet<String> = session
        .restore
        .iter()
        .map(|it| it.item.to_string())
        .collect();
    let expected =
        ["speakers", "headset"].map(|on| format!("soundfader.windows/app:game.exe@{on}:mute"));
    assert_eq!(items, BTreeSet::from(expected));
}

#[test]
fn 同一份舊檔轉換兩次_結果相同() {
    let layout = || {
        doubled(
            json!({ "name": "聊天" }),
            &[(3, 1), (4, 2)],
            &[(1, 1), (2, 2)],
        )
    };
    assert_eq!(convert(layout()).layout, convert(layout()).layout);
}

#[test]
fn 不正確的版面_不轉換() {
    assert!(upgrade(json!({ "version": 1, "faders": { "f1": {} } }), None).is_none());
}

/// 轉換時的判斷要和插件自己讀到相同接線時一樣，否則推桿會對不上。
#[test]
fn 依接法切分_和插件的結果相同() {
    use sf_plugin_matrix::devices::ActiveSide;
    use sf_plugin_matrix::vban::Point;
    let pairs: Vec<(u16, u16)> = [1, 3, 5, 7]
        .iter()
        .flat_map(|from| {
            [1, 3, 5]
                .iter()
                .flat_map(move |to| [(*from, *to), (from + 1, to + 1)])
        })
        .collect();
    let mono: Vec<(u16, u16)> = pairs
        .iter()
        .copied()
        .filter(|(from, _)| *from != 2)
        .chain([(1, 2), (1, 4), (1, 6)])
        .collect();
    let straight: Vec<(u16, u16)> = (1..=8).map(|jack| (jack, jack)).collect();
    for points in [
        pairs,
        mono,
        straight,
        vec![(1, 1), (1, 2), (2, 2)],
        vec![(2, 3), (3, 4)],
        vec![(1, 1), (2, 1)],
    ] {
        let upgraded = convert(json!({
            "version": 1, "nextId": 2, "groupOrder": ["g1"],
            "groups": { "g1": group(MATRIX, "ASIO32.OUT", &["f2", "g1"]) },
            "faders": { "f2": routed("g1", 0.0, &[route("ASIO64A.IN", "ASIO32.OUT", &points)]) },
        }));
        let links: Vec<Point> = points
            .iter()
            .map(|(from, to)| Point::parse(&format!("ASIO64A.IN/{from}>ASIO32.OUT/{to}")).unwrap())
            .collect();
        let sides = ["ASIO64A.IN", "ASIO32.OUT"].map(|side| ActiveSide {
            side: Side::parse(side).unwrap(),
            channels: 8,
            running: true,
            device: None,
        });
        let mut splits = Splits::new();
        sf_plugin_matrix::split::learn(&mut splits, &sides, &links, |_| true);
        for ActiveSide { side, .. } in &sides {
            let learned = splits[side].learned.clone().unwrap().to_string();
            assert_eq!(
                upgraded.learned[MATRIX][&format!("split.{side}")],
                learned,
                "{points:?}"
            );
        }
    }
}
