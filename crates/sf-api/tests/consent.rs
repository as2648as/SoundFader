//! 外部連線的界線：不經使用者同意就不能改版面，使用者看到的和實際執行的相同。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::{ConnectionId, ErrorCode};
use sf_protocol::Connection;
use support::*;

fn propose(rig: &mut Rig, ai: ConnectionId, ops: Json) -> String {
    let pending = rig
        .call(ai, "changes.apply", json!({ "ops": ops }))
        .unwrap();
    assert_eq!(pending["status"], "pending");
    pending["message"].as_str().unwrap().to_owned()
}

fn rename(id: &str, name: &str) -> Json {
    json!({ "method": "fader.update", "params": { "id": id, "name": name } })
}

fn level(id: &str, db: f64) -> Json {
    json!({ "method": "fader.set", "params": { "id": id, "db": db } })
}

fn press(rig: &mut Rig, message: &str, button: &str) -> Result<Json, sf_api::ApiError> {
    let window = rig.window;
    let act = json!({ "id": message, "button": button });
    rig.call(window, "message.act", act)
}

fn decided(rig: &Rig) -> Json {
    let (_, method, params) = rig.notes.last().unwrap();
    assert_eq!(*method, "proposal.decided");
    params.clone()
}

#[test]
fn 等待同意時面板改變_更新內容並要求再確認一次() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let mic = rig.add("mic", "main");
    rig.run("fader.set", json!({ "id": mic, "db": -3 }));
    let scene = rig.capture();
    let ai = rig.ai();
    let apply = json!({ "method": "function.run", "params": { "function": scene } });
    let proposal = propose(&mut rig, ai, json!([apply, rename(&music, "音樂")]));

    // 提案時麥克風的音量和記下的相同，所以沒有列出來
    rig.run("fader.set", json!({ "id": mic, "db": -30 }));
    press(&mut rig, &proposal, "accept").unwrap();
    let state = rig.state();
    assert_eq!(state["faders"][&mic]["db"], -30.0);
    assert_eq!(state["faders"][&music]["name"], Json::Null);
    let message = &state["messages"][&proposal];
    assert_eq!(message["body"]["key"], "change.proposal.updated");
    assert!(message["items"].to_string().contains("\"db\":-3.0"));

    press(&mut rig, &proposal, "accept").unwrap();
    let state = rig.state();
    assert_eq!(state["faders"][&mic]["db"], -3.0);
    assert_eq!(state["faders"][&music]["name"], "音樂");
    assert_eq!(decided(&rig)["accepted"], true);
}

#[test]
fn 等待同意時無關的推桿改變_按一次就套用() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let mic = rig.add("mic", "main");
    let ai = rig.ai();
    let proposal = propose(
        &mut rig,
        ai,
        json!([rename(&music, "音樂"), level(&music, -20.0)]),
    );
    rig.run("fader.set", json!({ "id": mic, "db": -30 }));
    rig.run("fader.set", json!({ "id": music, "db": -20 }));
    press(&mut rig, &proposal, "accept").unwrap();
    assert_eq!(rig.state()["faders"][&music]["name"], "音樂");
}

#[test]
fn 等待同意時對象被刪除_不套用並說明原因() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let mic = rig.add("mic", "main");
    let ai = rig.ai();
    let proposal = propose(
        &mut rig,
        ai,
        json!([rename(&mic, "主麥"), rename(&music, "音樂")]),
    );
    rig.unlink("music>main");
    rig.run("fader.remove", json!({ "id": music }));

    assert!(press(&mut rig, &proposal, "accept").is_err());
    let state = rig.state();
    assert_eq!(state["faders"][&mic]["name"], Json::Null);
    assert_eq!(state["messages"][&proposal], Json::Null);
    let failed = rig.messages("change.failed").remove(0);
    assert_eq!(failed["body"]["key"], "change.failed.changed");
    assert_eq!(decided(&rig)["reason"], "outdated");
}

#[test]
fn 等待同意時軟體離線_提案留著等恢復後再按() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let ai = rig.ai();
    let proposal = propose(
        &mut rig,
        ai,
        json!([rename(&music, "音樂"), level(&music, -20.0)]),
    );
    rig.status(MIXER, Connection::Offline);
    let error = press(&mut rig, &proposal, "accept").unwrap_err();
    assert_eq!(error.code, ErrorCode::Offline);
    let failed = rig.messages("change.failed").remove(0);
    assert_eq!(failed["body"]["key"], "change.failed.offline");

    rig.status(MIXER, Connection::Connected);
    press(&mut rig, &proposal, "accept").unwrap();
    assert_eq!(rig.state()["faders"][&music]["db"], -20.0);
}

#[test]
fn AI復原版面_使用者同意後才復原() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let ai = rig.ai();
    let proposal = propose(&mut rig, ai, json!([rename(&music, "音樂")]));
    press(&mut rig, &proposal, "accept").unwrap();
    let undo = decided(&rig)["undo"].clone();

    let pending = rig
        .call(ai, "changes.undo", json!({ "undo": undo }))
        .unwrap();
    assert_eq!(pending["status"], "pending");
    assert_eq!(rig.state()["faders"][&music]["name"], "音樂");
    press(&mut rig, pending["message"].as_str().unwrap(), "accept").unwrap();
    assert_eq!(rig.state()["faders"][&music]["name"], Json::Null);
    assert_eq!(rig.messages("change.applied")[0]["outcome"], "undone");
}

#[test]
fn 可控制等級_不能復原先前同意的版面改動() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let ai = rig.ai();
    let proposal = propose(&mut rig, ai, json!([rename(&music, "音樂")]));
    press(&mut rig, &proposal, "accept").unwrap();
    rig.run("access.set", json!({ "client": "ai", "level": "control" }));
    let error = rig.call(ai, "changes.undo", json!({})).unwrap_err();
    assert_eq!(error.code, ErrorCode::Denied);
}

#[test]
fn AI不能替使用者處理訊息_改動仍可復原() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let ai = rig.ai();
    let proposal = propose(&mut rig, ai, json!([rename(&music, "音樂")]));
    press(&mut rig, &proposal, "accept").unwrap();
    let applied = rig.messages("change.applied").remove(0)["id"].clone();
    for (method, params) in [
        ("message.act", json!({ "id": applied, "button": "keep" })),
        ("message.dismiss", json!({ "id": applied })),
        ("message.clear", json!({})),
        ("message.read", json!({})),
    ] {
        let error = rig.call(ai, method, params).unwrap_err();
        assert_eq!(error.code, ErrorCode::LocalOnly, "{method}");
    }
    press(&mut rig, applied.as_str().unwrap(), "undo").unwrap();
    assert_eq!(rig.state()["faders"][&music]["name"], Json::Null);
}

#[test]
fn 使用者降低權限_撤回等待中的提案() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let ai = rig.ai();
    let proposal = propose(&mut rig, ai, json!([rename(&music, "音樂")]));
    rig.run("access.set", json!({ "client": "ai", "level": "view" }));
    assert_eq!(rig.state()["messages"][&proposal], Json::Null);
    assert_eq!(decided(&rig)["reason"], "accessChanged");
}

#[test]
fn 大量提案_超過上限時拒絕() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let connections = [rig.ai(), rig.ai()];
    for (index, name) in ["一", "二", "三", "四"].iter().enumerate() {
        propose(
            &mut rig,
            connections[index % 2],
            json!([rename(&music, name)]),
        );
    }
    let ops = json!({ "ops": [rename(&music, "五")] });
    let error = rig.call(connections[0], "changes.apply", ops).unwrap_err();
    assert_eq!(error.code, ErrorCode::Conflict);
    assert_eq!(rig.messages("change.proposal").len(), 4);
}

#[test]
fn 提案的內容_列出設定的新值與隱藏的程式() {
    let mut rig = Rig::new();
    rig.start(APPS);
    let state = rig.state();
    let mut faders = state["faders"].as_object().unwrap().values();
    let browser = faders.find(|fader| fader["source"] == format!("{APPS}/browser"));
    let browser = browser.unwrap()["id"].clone();
    let ai = rig.ai();
    let ops = json!({ "ops": [
        { "method": "settings.update", "params": { "background": { "image": { "dim": 40 } }, "accent": "#112233" } },
        { "method": "fader.update", "params": { "id": browser, "hidden": true } },
    ]});
    let items = rig.call(ai, "changes.preview", ops).unwrap()["items"].clone();
    assert_eq!(items[0]["title"]["key"], "change.fader.update");
    assert_eq!(items[0]["body"][0]["key"], "field.hidden");
    let settings: Vec<_> = items.as_array().unwrap().last().unwrap()["body"]
        .as_array()
        .unwrap()
        .iter()
        .map(|say| (say["args"]["name"].clone(), say["args"]["value"].clone()))
        .collect();
    assert_eq!(
        settings,
        [
            (json!({ "key": "accent" }), json!("#112233")),
            (
                json!({ "key": "setting.part", "args": { "of": { "key": "image" }, "name": { "key": "dim" } } }),
                json!("40")
            )
        ]
    );
}

#[test]
fn AI一次改三層的深淺_復原一次全部還原() {
    let mut rig = Rig::new();
    let ai = rig.ai();
    let layers = |rig: &mut Rig| rig.state()["settings"]["background"]["layers"].clone();
    let usual = layers(&mut rig);
    let wanted = json!({ "content": 0, "card": 8, "button": 12 });
    let params = json!({ "background": { "layers": wanted.clone() } });
    let proposal = propose(
        &mut rig,
        ai,
        json!([{ "method": "settings.update", "params": params }]),
    );
    press(&mut rig, &proposal, "accept").unwrap();
    assert_eq!(layers(&mut rig), wanted);
    let undo = decided(&rig)["undo"].clone();
    rig.run("changes.undo", json!({ "undo": undo }));
    assert_eq!(layers(&mut rig), usual);
}

#[test]
fn 不會改變任何東西或文字會誤導_不提出() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    rig.run("fader.update", json!({ "id": music, "name": "音樂" }));
    let ai = rig.ai();
    for name in ["音樂", "音樂\n同意並套用", "\u{202e}abc"] {
        let ops = json!({ "ops": [rename(&music, name)] });
        let error = rig.call(ai, "changes.apply", ops).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidParams, "{name:?}");
    }
    assert!(rig.messages("change.proposal").is_empty());
}

#[test]
fn 推桿換成AI新建的路由_AI復原先前的靜音也不會讓它出聲() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let ai = rig.ai();
    let mute =
        json!({ "ops": [{ "method": "fader.mute", "params": { "id": music, "mute": true } }] });
    let undo = rig.call(ai, "changes.apply", mute).unwrap()["undo"].clone();
    let source = format!("{MIXER}/chat");
    let change = json!({ "method": "fader.update", "params": { "id": music, "source": source } });
    let proposal = propose(&mut rig, ai, json!([change]));
    press(&mut rig, &proposal, "accept").unwrap();
    assert_eq!(rig.state()["faders"][&music]["guarded"], true);

    rig.call(ai, "changes.undo", json!({ "undo": undo }))
        .unwrap();
    assert_eq!(rig.software[MIXER].values["chat>main.mute"], on(true));
}

fn arrange(group: &str, data: Json) -> Json {
    json!({ "layout": "test.layouts/demo", "data": { group: data } })
}

#[test]
fn AI修改排列_同意後順序_折疊與內容一起生效_復原一次就回到原本() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    rig.add("music", "main");
    let main = rig.group("main");
    let order = rig.state()["groupOrder"].clone();
    let mut reversed = order.as_array().unwrap().clone();
    reversed.reverse();
    let before = json!({ "x": 2, "y": 0, "after": ["a", "b"] });
    let mut first = arrange(&main, before.clone());
    first["shared"] = json!({ "zones": ["a", "b"], "gap": 1 });
    rig.run("group.arrange", first);
    let ai = rig.ai();
    let after = json!({ "x": 7, "y": 0, "after": ["b"] });
    let mut change = arrange(&main, after.clone());
    change["order"] = json!(reversed);
    change["shared"] = json!({ "zones": ["b"], "gap": 1 });
    change["folded"] = json!({ &main: true });
    let pending = rig.call(ai, "group.arrange", change).unwrap();
    let shown = |rig: &mut Rig| {
        let state = rig.state();
        let data = state["groups"][&main]["layoutData"]["test.layouts/demo"].clone();
        let shared = state["layoutShared"]["test.layouts/demo"]["zones"].clone();
        let folded = state["groups"][&main]["folded"].clone();
        (data, state["groupOrder"].clone(), shared, folded)
    };
    assert_eq!(
        shown(&mut rig),
        (
            before.clone(),
            order.clone(),
            json!(["a", "b"]),
            json!(false)
        )
    );
    press(&mut rig, pending["message"].as_str().unwrap(), "accept").unwrap();
    assert_eq!(
        shown(&mut rig),
        (after, json!(reversed), json!(["b"]), json!(true))
    );
    let applied = rig.messages("change.applied").remove(0);
    let body = applied["items"][0]["body"].as_array().unwrap().iter();
    let body: Vec<_> = body.map(|say| say["key"].clone()).collect();
    assert_eq!(body, ["field.folded", "field.position"]);
    let titles = applied["items"].as_array().unwrap().iter();
    let titles: Vec<_> = titles.map(|item| item["title"]["key"].clone()).collect();
    assert_eq!(
        titles,
        ["change.group.update", "change.order", "change.layout"]
    );
    press(&mut rig, applied["id"].as_str().unwrap(), "undo").unwrap();
    assert_eq!(
        shown(&mut rig),
        (before, order, json!(["a", "b"]), json!(false))
    );
}

/// 內容的意思只有排法知道，不能把兩邊的欄位混在一起。
#[test]
fn AI修改排列後使用者又調整過_復原時維持使用者的內容() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let main = rig.group("main");
    rig.run("group.arrange", arrange(&main, json!({ "x": 2, "y": 0 })));
    let ai = rig.ai();
    let change = arrange(&main, json!({ "x": 7, "y": 0 }));
    let pending = rig.call(ai, "group.arrange", change).unwrap();
    press(&mut rig, pending["message"].as_str().unwrap(), "accept").unwrap();
    let applied = rig.messages("change.applied").remove(0);
    rig.run("group.arrange", arrange(&main, json!({ "x": 7, "y": 5 })));
    press(&mut rig, applied["id"].as_str().unwrap(), "undo").unwrap();
    assert_eq!(
        rig.state()["groups"][&main]["layoutData"]["test.layouts/demo"],
        json!({ "x": 7, "y": 5 })
    );
}

#[test]
fn AI第一次選排法的選項_逐項說明() {
    let mut rig = Rig::new();
    let ai = rig.ai();
    let patch = json!({ "layout": "test.layouts/pack", "layoutOptions": { "test.layouts/pack": { "columns": "3" } } });
    let ops = json!({ "ops": [{ "method": "settings.update", "params": patch }] });
    let items = rig.call(ai, "changes.preview", ops).unwrap()["items"].clone();
    let body = items[0]["body"].as_array().unwrap().iter();
    let lines: Vec<_> = body.map(|say| say["args"].clone()).collect();
    assert_eq!(
        lines,
        [
            json!({ "name": { "key": "layoutsPage" }, "value": "test.layouts/pack" }),
            // 畫面還沒載入時不知道名稱
            json!({
                "name": { "key": "setting.part", "args": { "of": "test.layouts/pack", "name": "columns" } },
                "value": "3",
            }),
        ]
    );
}

#[test]
fn AI折疊只有總輸出的群組_略過而且不算錯誤_同一批的其他群組照樣折疊() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let (main, phones) = (rig.group("main"), rig.group("phones"));
    let ai = rig.ai();
    let fold = json!({ "id": main, "folded": true });
    let done = rig.call(ai, "group.update", fold.clone()).unwrap();
    assert_eq!(done, json!({ "status": "applied" }));
    assert!(rig.messages("change.proposal").is_empty());

    let music = rig.add("music", "phones");
    let ops = json!({ "ops": [
        { "method": "group.update", "params": fold },
        { "method": "group.arrange", "params": { "layout": "test.layouts/demo", "folded": { &main: true, &phones: true } } },
    ]});
    let preview = rig.call(ai, "changes.preview", ops.clone()).unwrap();
    assert_eq!(preview["items"].as_array().unwrap().len(), 1);
    let pending = rig.call(ai, "changes.apply", ops).unwrap();
    press(&mut rig, pending["message"].as_str().unwrap(), "accept").unwrap();
    let folded = |rig: &mut Rig, id: &str| rig.state()["groups"][id]["folded"].clone();
    assert_eq!(folded(&mut rig, &main), false);
    assert_eq!(folded(&mut rig, &phones), true);

    // 推桿隱藏後看不到，存的狀態留著；編輯版面時又看得到
    rig.run("fader.update", json!({ "id": music, "hidden": true }));
    let unfold = json!({ "id": phones, "folded": false });
    rig.run("group.update", unfold.clone());
    assert_eq!(folded(&mut rig, &phones), true);
    rig.run("edit.begin", json!({}));
    rig.run("group.update", unfold);
    assert_eq!(folded(&mut rig, &phones), false);
}

#[test]
fn AI折疊群組_使用者同意後才折疊並說明改了什麼() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    rig.add("music", "main");
    let group = rig.group("main");
    let ai = rig.ai();
    let folded = |rig: &mut Rig| rig.state()["groups"][&group]["folded"].clone();

    let fold = json!({ "id": group, "folded": true });
    let pending = rig.call(ai, "group.update", fold).unwrap();
    assert_eq!(folded(&mut rig), false);
    rig.run(
        "message.act",
        json!({ "id": pending["message"], "button": "accept" }),
    );
    assert_eq!(folded(&mut rig), true);
    let items = rig.messages("change.applied").remove(0)["items"].clone();
    assert_eq!(items[0]["body"][0]["key"], "field.folded");

    let unfold = json!({ "ops": [
        { "method": "group.update", "params": { "id": group, "folded": false } },
    ]});
    let preview = rig.call(ai, "changes.preview", unfold).unwrap();
    assert_eq!(preview["items"][0]["body"][0]["key"], "field.unfolded");
}
