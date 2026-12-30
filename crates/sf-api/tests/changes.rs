//! 整批操作、使用者同意、復原與訊息。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::{ConnectionId, ErrorCode, Files, MessagesFile};
use sf_core::{Phase, PluginEvent};
use sf_protocol::{Connection, Level, Notice, NoticeAction, NoticeButton, Text, Withdraw};
use support::{core, *};

const DAY_MS: u64 = 24 * 60 * 60 * 1000;

/// AI 的「開會模式」：新增推桿與按鈕，並降低音樂。
fn meeting(group: &str, music: &str) -> Json {
    json!({ "ops": [
        {
            "method": "fader.add",
            "params": { "group": group, "source": format!("{MIXER}/chat") },
            "as": "chat",
        },
        { "method": "pad.add", "params": mute_pad(0, "$chat") },
        { "method": "fader.set", "params": { "id": music, "db": -20 } },
    ]})
}

fn accept(rig: &mut Rig, ai: ConnectionId, changes: Json) -> Json {
    let pending = rig.call(ai, "changes.apply", changes).unwrap();
    assert_eq!(pending["status"], "pending");
    rig.run(
        "message.act",
        json!({ "id": pending["message"], "button": "accept" }),
    );
    rig.messages("change.applied").remove(0)
}

fn keys(items: &Json) -> Vec<&str> {
    items
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["title"]["key"].as_str().unwrap())
        .collect()
}

#[test]
fn AI改版面_使用者同意後才套用並可復原() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let group = rig.group("main");
    let ai = rig.ai();
    let before = rig.state();

    let changes = meeting(&group, &music);
    let preview = rig.call(ai, "changes.preview", changes.clone()).unwrap();
    assert_eq!(preview["needsApproval"], true);
    assert_eq!(
        keys(&preview["items"]),
        ["change.pad.add", "change.fader.add", "change.fader.level"]
    );
    let pending = rig.call(ai, "changes.apply", changes).unwrap();
    let state = rig.state();
    assert_eq!(state["pads"], before["pads"]);
    assert_eq!(state["faders"], before["faders"]);

    let act = |button: &str| json!({ "id": pending["message"], "button": button });
    let error = rig.call(ai, "message.act", act("accept")).unwrap_err();
    assert_eq!(error.code, ErrorCode::LocalOnly);
    rig.run("message.act", act("accept"));
    let state = rig.state();
    assert_eq!(state["pads"].as_object().unwrap().len(), 1);
    assert_eq!(state["faders"][&music]["db"], -20.0);
    let (to, method, params) = rig.notes.last().unwrap();
    assert_eq!((*to, *method), (ai, "proposal.decided"));
    assert_eq!(params["accepted"], true);

    let applied = rig.messages("change.applied").remove(0);
    rig.run(
        "message.act",
        json!({ "id": applied["id"], "button": "undo" }),
    );
    let after = rig.state();
    assert_eq!(after["pads"], before["pads"]);
    assert_eq!(after["faders"][&music], before["faders"][&music]);
    // 新增的路由還在軟體裡，只能隱藏
    let faders = after["faders"].as_object().unwrap().iter();
    let mut added = faders.filter(|(id, _)| before["faders"].get(*id).is_none());
    assert!(added.all(|(_, fader)| fader["hidden"] == true));
    assert_eq!(
        after["messages"][applied["id"].as_str().unwrap()]["outcome"],
        "undone"
    );
}

#[test]
fn 使用者拒絕提案_不套用並通知對方() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let ai = rig.ai();
    let pending = rig
        .call(ai, "fader.update", json!({ "id": music, "name": "音樂" }))
        .unwrap();
    rig.run(
        "message.act",
        json!({ "id": pending["message"], "button": "reject" }),
    );
    assert_eq!(rig.state()["faders"][&music]["name"], Json::Null);
    assert_eq!(rig.notes.last().unwrap().2["accepted"], false);
    assert!(rig.messages("change.proposal").is_empty());
}

#[test]
fn 復原AI改的排法與樣式選項_只還原AI改過而且之後沒有再改的() {
    let mut rig = Rig::new();
    let ai = rig.ai();
    let (layout, style) = ("soundfader.layouts/pack", "soundfader.styles/knob");
    let change = json!({
        "layoutOptions": { (layout): { "direction": "horizontal", "columns": "3" } },
        "styleOptions": { (style): { "ticks": true } },
    });
    let ops = json!({ "ops": [{ "method": "settings.update", "params": change }] });
    let applied = accept(&mut rig, ai, ops);
    let own = json!({ "layoutOptions": { (layout): { "verticalHeight": 300, "columns": "2" } } });
    rig.run("settings.update", own);

    let undo = json!({ "id": applied["id"], "button": "undo" });
    rig.run("message.act", undo);
    let settings = rig.state()["settings"].clone();
    let left = json!({ (layout): { "verticalHeight": 300, "columns": "2" } });
    assert_eq!(settings["layoutOptions"], left);
    assert_eq!(settings["styleOptions"], json!({}));
}

#[test]
fn 復原AI的改動_保留使用者之後的修改() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let ai = rig.ai();
    let changes = json!({ "ops": [
        { "method": "fader.update", "params": { "id": music, "name": "AI 取的名字", "color": "#112233", "style": "soundfader.styles/knob" } },
        { "method": "fader.set", "params": { "id": music, "db": -20 } },
        { "method": "fader.mute", "params": { "id": music, "mute": true } },
        { "method": "settings.update", "params": { "step": 3, "soloButton": false } },
    ]});
    let applied = accept(&mut rig, ai, changes);

    rig.run("fader.update", json!({ "id": music, "name": "音樂" }));
    rig.run("fader.set", json!({ "id": music, "db": -8 }));
    rig.run("settings.update", json!({ "step": 2 }));
    let mic = rig.add("mic", "main");
    rig.run(
        "message.act",
        json!({ "id": applied["id"], "button": "undo" }),
    );

    let state = rig.state();
    let fader = &state["faders"][&music];
    assert_eq!(fader["name"], "音樂");
    assert_ne!(fader["color"], "#112233");
    assert_eq!(fader["style"], Json::Null);
    assert_eq!(fader["db"], -8.0);
    assert_eq!(fader["mute"], false);
    assert_eq!(state["settings"]["step"], 2.0);
    assert_eq!(state["settings"]["soloButton"], true);
    assert!(state["faders"][&mic].is_object());
}

#[test]
fn 整批其中一項不合法_全部不做並指出第幾項() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let before = rig.state();
    let window = rig.window;
    let error = rig
        .call(
            window,
            "changes.apply",
            json!({ "ops": [
                { "method": "fader.set", "params": { "id": music, "db": 0 } },
                { "method": "pad.add", "params": mute_pad(9, &music) },
            ]}),
        )
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidParams);
    assert_eq!(error.target.as_deref(), Some("1"));
    assert_eq!(rig.state(), before);
    assert_eq!(
        rig.software[MIXER].values["music>main.left"],
        core::db(-6.0)
    );
}

#[test]
fn 只有控制操作的整批_可控制等級直接套用並可復原() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    rig.run("access.set", json!({ "client": "ai", "level": "control" }));
    let ai = rig.ai();
    let ops = json!({ "ops": [
        { "method": "fader.set", "params": { "id": music, "db": -20 } },
        { "method": "fader.mute", "params": { "id": music, "mute": true } },
    ]});
    let applied = rig.call(ai, "changes.apply", ops).unwrap();
    assert_eq!(applied["status"], "applied");

    rig.call(ai, "changes.undo", json!({})).unwrap();
    let fader = rig.state()["faders"][&music].clone();
    assert_eq!(fader["db"], -6.0);
    assert_eq!(fader["mute"], false);
}

#[test]
fn 外部連線_不能復原使用者的改動() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    rig.unlink("music>main");
    let undo = rig.run("fader.remove", json!({ "id": music }))["undo"].clone();
    let ai = rig.ai();
    let error = rig
        .call(ai, "changes.undo", json!({ "undo": undo }))
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::NotFound);
}

#[test]
fn 刪除推桿後復原_按鈕重新找到對象() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let pad = rig.mute_pad(0, &music);
    rig.unlink("music>main");
    let before = rig.state();

    let undo = rig.run("fader.remove", json!({ "id": music }));
    let problems = rig.state()["pads"][&pad]["problems"].clone();
    assert_eq!(
        problems,
        json!([{ "at": [], "item": 0, "reason": "missing" }])
    );
    rig.run("changes.undo", undo);
    let after = rig.state();
    assert_eq!(after["faders"], before["faders"]);
    assert_eq!(after["pads"], before["pads"]);
}

#[test]
fn 套用AI改動_先存復原資料再送出且重新開啟後仍可復原() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let ai = rig.ai();
    rig.undo_before_set.clear();
    let changes = json!({ "ops": [
        { "method": "fader.set", "params": { "id": music, "db": -20 } },
        { "method": "fader.update", "params": { "id": music, "name": "音樂" } },
    ]});
    let applied = accept(&mut rig, ai, changes);
    assert_eq!(rig.undo_before_set, [1]);

    let mut rig = rig.reopen();
    rig.start(MIXER);
    rig.run(
        "message.act",
        json!({ "id": applied["id"], "button": "undo" }),
    );
    let fader = rig.state()["faders"][&music].clone();
    assert_eq!(fader["name"], Json::Null);
    assert_eq!(fader["db"], -6.0);
    assert!(rig.session.undo.is_empty());
}

/// 更新前同意的改動，存檔裡是舊的背景欄位。
#[test]
fn 更新前AI改的背景_更新後仍可復原() {
    let mut rig = Rig::new();
    let ai = rig.ai();
    let change = json!({ "background": {
        "source": "image", "mica": { "blur": 80 }, "image": { "blur": 30, "dim": 40 },
    }});
    let changes = json!({ "ops": [{ "method": "settings.update", "params": change }] });
    let applied = accept(&mut rig, ai, changes);
    let undo = &mut rig.session.undo[0].settings;
    undo.before =
        json!({ "background": "mica", "micaBlur": 60, "image": { "blur": 0, "dim": 60 } });
    undo.after =
        json!({ "background": "image", "micaBlur": 80, "image": { "blur": 50, "dim": 40 } });

    let mut rig = rig.reopen();
    let press = json!({ "id": applied["id"], "button": "undo" });
    rig.run("message.act", press);
    let background = rig.state()["settings"]["background"].clone();
    assert_eq!(background["source"], "mica");
    assert_eq!(background["mica"]["blur"], 60.0);
    assert_eq!(
        background["image"],
        json!({ "blur": 0.0, "dim": 60, "saturation": 100 })
    );
}

#[test]
fn 復原資料還沒存好_AI改動先不送出_使用者的調整不必等() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let mic = rig.add("mic", "main");
    let ai = rig.ai();
    rig.is_disk_paused = true;
    let op = json!({ "method": "fader.set", "params": { "id": music, "db": -20 } });
    let update = json!({ "method": "fader.update", "params": { "id": music, "name": "音樂" } });
    accept(&mut rig, ai, json!({ "ops": [op, update] }));
    rig.run("fader.set", json!({ "id": mic, "db": -30 }));
    let value = |rig: &Rig, id: &str| rig.software[MIXER].values[id].clone();
    assert_eq!(value(&rig, "music>main.left"), core::db(-6.0));
    assert_eq!(value(&rig, "mic>main.left"), core::db(-30.0));

    rig.resume_disk();
    assert_eq!(rig.session.undo.len(), 1);
    assert_eq!(value(&rig, "music>main.left"), core::db(-20.0));
}

#[test]
fn AI新建的路由_使用者同意後AI仍不能解除靜音() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let group = rig.group("main");
    let ai = rig.ai();
    let source = format!("{MIXER}/chat");
    let add = json!({ "method": "fader.add", "params": { "group": group, "source": source } });
    let applied = accept(&mut rig, ai, json!({ "ops": [add] }));
    let chat = applied["items"][0]["target"]["id"].clone();

    let unmute = json!({ "id": chat, "mute": false });
    let error = rig.call(ai, "fader.mute", unmute.clone()).unwrap_err();
    assert_eq!(error.code, ErrorCode::LocalOnly);
    rig.run("fader.mute", unmute);
    assert_eq!(rig.software[MIXER].values["chat>main.mute"], on(false));
}

#[test]
fn 插件離線_出現訊息且恢復連線後自動移除() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    rig.start(APPS);
    rig.status(MIXER, Connection::Offline);
    let message = rig.messages("plugin.offline").remove(0);
    assert_eq!(message["level"], "warning");
    assert_eq!(message["attention"], false);

    rig.run("message.dismiss", json!({ "id": message["id"] }));
    rig.status(MIXER, Connection::Offline);
    assert!(rig.messages("plugin.offline").is_empty());
    rig.status(MIXER, Connection::Connected);
    rig.status(MIXER, Connection::Offline);
    assert_eq!(rig.messages("plugin.offline").len(), 1);
    rig.status(MIXER, Connection::Connected);
    assert!(rig.messages("plugin.offline").is_empty());
}

#[test]
fn 插件失敗太多次_跳出說明並提供重新啟動() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    rig.event(MIXER, PluginEvent::Restarting);
    assert!(rig.messages("plugin.failed").is_empty());
    rig.event(MIXER, PluginEvent::Stopped(Phase::Failed));
    let message = rig.messages("plugin.failed").remove(0);
    assert_eq!(message["attention"], true);
    assert!(rig.app.is_empty());

    let window = rig.window;
    let act = json!({ "id": message["id"], "button": "restart" });
    assert_eq!(rig.send(window, "message.act", act), None);
    assert_eq!(
        rig.app[0].1,
        sf_api::AppAction::RestartPlugin(MIXER.to_owned())
    );
}

#[test]
fn 插件提醒_亮黃燈且按鈕執行插件的指令() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let notice = Notice {
        id: "limited".to_owned(),
        level: Level::Warning,
        title: Text::new("notice.limited"),
        buttons: vec![NoticeButton {
            label: Text::new("command.tap"),
            action: NoticeAction::Command {
                id: "tap".to_owned(),
            },
            primary: true,
        }],
        ..Notice::default()
    };
    rig.event(MIXER, PluginEvent::Notice(notice));
    let message = rig.messages("plugin.notice").remove(0);
    assert_eq!(
        message["title"],
        json!({ "key": "notice.limited", "plugin": MIXER })
    );
    assert_eq!(rig.state()["plugins"][MIXER]["warning"], true);

    rig.run("message.act", json!({ "id": message["id"], "button": "0" }));
    assert_eq!(rig.software[MIXER].log, ["tap"]);

    let id = "limited".to_owned();
    rig.event(MIXER, PluginEvent::Withdraw(Withdraw { id }));
    assert!(rig.messages("plugin.notice").is_empty());
}

#[test]
fn 按鈕動作失敗_列出項目並可重試() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let pad = rig.mute_pad(0, &music);
    let refused = "music>main.mute".to_owned();
    let software = rig.software.get_mut(MIXER).unwrap();
    software.refused.insert(refused.clone());
    rig.run("pad.press", json!({ "id": pad }));

    let message = rig.messages("pad.failed").remove(0);
    assert_eq!(message["target"], json!({ "type": "pad", "id": pad }));
    assert_eq!(
        message["items"][0]["body"],
        json!([{ "key": "error.refused", "plugin": MIXER }])
    );
    rig.software
        .get_mut(MIXER)
        .unwrap()
        .refused
        .remove(&refused);
    rig.run(
        "message.act",
        json!({ "id": message["id"], "button": "retry" }),
    );
    assert_eq!(rig.state()["faders"][&music]["mute"], true);
    assert_eq!(rig.messages("pad.failed")[0]["outcome"], "retried");
}

#[test]
fn 按下不是由它開啟的按鈕_同一則訊息說明哪些維持不變() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let mut pad = mute_pad(0, &music);
    pad["function"]["items"] = json!([{ "faders": [music], "db": -20 }]);
    let pad = rig.run("pad.add", pad)["id"].clone();
    rig.run("fader.set", json!({ "id": music, "db": -20 }));
    assert_eq!(rig.state()["pads"][pad.as_str().unwrap()]["lamp"], "on");

    for _ in 0..2 {
        rig.run("pad.press", json!({ "id": pad }));
    }
    let messages = rig.messages("pad.kept");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["attention"], true);
    assert_eq!(messages[0]["target"], json!({ "type": "pad", "id": pad }));
    let target = json!({ "type": "fader", "id": music });
    assert_eq!(messages[0]["items"][0]["target"], target);
}

#[test]
fn 按住的按鈕動作失敗_只說明原因不提供重試() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let mut hold = mute_pad(0, &music);
    hold["function"]["until"] = json!("release");
    let pad = rig.run("pad.add", hold)["id"].clone();
    let software = rig.software.get_mut(MIXER).unwrap();
    software.refused.insert("music>main.mute".to_owned());
    rig.run("pad.press", json!({ "id": pad }));

    let message = rig.messages("pad.failed").remove(0);
    assert_eq!(message["buttons"], json!([]));
    assert_eq!(message["items"].as_array().unwrap().len(), 1);
}

#[test]
fn 按鈕再按一次又失敗_只有最新的訊息可以重試() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let pad = rig.mute_pad(0, &music);
    let software = rig.software.get_mut(MIXER).unwrap();
    software.refused.insert("music>main.mute".to_owned());
    rig.run("pad.press", json!({ "id": pad }));
    rig.time.utc += 1;
    rig.run("pad.press", json!({ "id": pad }));

    let mut messages = rig.messages("pad.failed");
    messages.sort_by_key(|message| message["time"].as_u64());
    let buttons: Vec<_> = messages
        .iter()
        .map(|message| message["buttons"].as_array().unwrap().len())
        .collect();
    assert_eq!(buttons, [0, 1]);
}

/// 讓假軟體拒絕這支推桿的音量。
fn refuse_volume(rig: &mut Rig, source: &str) {
    let software = rig.software.get_mut(MIXER).unwrap();
    for side in ["left", "right"] {
        software.refused.insert(format!("{source}>main.{side}"));
    }
}

#[test]
fn 直接調整失敗_說明原因並可跳到推桿_同一支只留最新一則() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let faders = ["music", "mic"].map(|source| rig.add(source, "main"));
    for source in ["music", "mic"] {
        refuse_volume(&mut rig, source);
    }
    for db in [-20, -30] {
        for fader in &faders {
            rig.time.utc += 1;
            rig.run("fader.set", json!({ "id": fader, "db": db }));
            rig.run("message.read", json!({}));
        }
    }
    let mut messages = rig.messages("fader.failed");
    messages.sort_by_key(|message| message["time"].as_u64());
    let targets: Vec<_> = messages.iter().map(|it| it["target"].clone()).collect();
    let expected = faders
        .clone()
        .map(|id| json!({ "type": "fader", "id": id }));
    assert_eq!(targets, expected);
    let refused = json!({ "key": "error.refused", "plugin": MIXER });
    assert!(messages.iter().all(|it| it["body"] == refused));

    // 看過以後又失敗，要重新引起注意
    rig.run("fader.set", json!({ "id": faders[0], "db": -40 }));
    let unread = rig.messages("fader.failed").into_iter();
    let unread: Vec<_> = unread.filter(|it| it["read"] == false).collect();
    assert_eq!(unread.len(), 1);
    assert_eq!(unread[0]["id"], messages[0]["id"]);
}

#[test]
fn 調整總推桿失敗_跳到總推桿() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    rig.add("music", "main");
    refuse_volume(&mut rig, "music");
    let main = rig.master("main");
    rig.run("fader.set", json!({ "id": main, "db": -20 }));
    let message = rig.messages("fader.failed").remove(0);
    assert_eq!(message["target"], json!({ "type": "fader", "id": main }));
}

#[test]
fn 插件的提醒已經說明同一個原因_不再說一次() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    refuse_volume(&mut rig, "music");
    let notice = |title: &str| {
        PluginEvent::Notice(Notice {
            id: "limited".to_owned(),
            title: Text::new(title),
            ..Notice::default()
        })
    };
    rig.event(MIXER, notice("error.refused"));
    rig.run("fader.set", json!({ "id": music, "db": -20 }));
    assert!(rig.messages("fader.failed").is_empty());

    rig.event(MIXER, notice("other"));
    rig.run("fader.set", json!({ "id": music, "db": -20 }));
    assert_eq!(rig.messages("fader.failed").len(), 1);
}

#[test]
fn 重新開啟程式_失敗的訊息只留紀錄且狀況重新判斷() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let pad = rig.mute_pad(0, &music);
    let software = rig.software.get_mut(MIXER).unwrap();
    software.refused.insert("music>main.mute".to_owned());
    rig.run("pad.press", json!({ "id": pad }));
    rig.event(MIXER, PluginEvent::Stopped(Phase::Failed));

    let mut rig = rig.reopen();
    assert_eq!(rig.messages("pad.failed")[0]["buttons"], json!([]));
    assert!(rig.messages("plugin.failed").is_empty());
}

#[test]
fn 保存的訊息_最多100則且不超過30天() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let pad = rig.mute_pad(0, &music);
    let software = rig.software.get_mut(MIXER).unwrap();
    software.refused.insert("music>main.mute".to_owned());
    let start = rig.time.utc;
    for day in 0..=130 {
        rig.time.utc = start + day * DAY_MS / 4;
        rig.run("pad.press", json!({ "id": pad }));
    }
    let messages = rig.api.messages_file().messages;
    assert_eq!(messages.len(), 100);

    let settings = rig.api.settings_file();
    let mut rig = Rig::open(Files {
        settings,
        messages: MessagesFile {
            version: 1,
            messages: messages
                .into_iter()
                .map(|mut message| {
                    message.time -= 45 * DAY_MS;
                    message
                })
                .collect(),
        },
        ..Files::default()
    });
    let now = rig.time.utc;
    let kept = rig.messages("pad.failed");
    assert!(!kept.is_empty() && kept.len() < 100);
    assert!(
        kept.iter()
            .all(|message| message["time"].as_u64().unwrap() + 30 * DAY_MS > now)
    );
}

#[test]
fn 清除訊息_留下還成立的狀況與還沒決定的提案() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let ai = rig.ai();
    let rename = |name: &str| json!({ "ops": [{ "method": "fader.update", "params": { "id": music, "name": name } }] });
    accept(&mut rig, ai, rename("音樂"));
    rig.call(ai, "changes.apply", rename("歌")).unwrap();
    rig.event(APPS, PluginEvent::Stopped(Phase::Failed));

    rig.run("message.clear", json!({}));
    let state = rig.state();
    let mut kinds: Vec<_> = state["messages"]
        .as_object()
        .unwrap()
        .values()
        .map(|message| message["kind"].as_str().unwrap())
        .collect();
    kinds.sort_unstable();
    assert_eq!(kinds, ["change.proposal", "plugin.failed"]);
    assert_eq!(state["faders"][&music]["name"], "音樂");
    assert!(rig.session.undo.is_empty());
}

#[test]
fn AI新增一層層的按鈕_同意視窗逐層列出步驟與要確認的地方() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let music = rig.add("music", "main");
    let ai = rig.ai();
    let pad = json!({
        "x": 0, "y": 0, "w": 1, "h": 1, "text": "睡前",
        "function": { "type": "sequence", "steps": [
            { "type": "command", "command": format!("{MIXER}/restart") },
            { "type": "wait", "seconds": 1800 },
            { "type": "choose", "next": true, "choices": [{ "name": "安靜", "function":
                { "type": "set", "until": "press", "items": [{ "faders": [music], "mute": true }] } }] },
        ] },
    });
    let change = json!({ "ops": [{ "method": "pad.add", "params": pad }] });
    rig.call(ai, "changes.apply", change).unwrap();
    let message = rig.messages("change.proposal").remove(0);
    let lines: Vec<(String, String)> = message["items"][0]["body"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| {
            let text = |json: &Json| json.as_str().unwrap_or_default().to_owned();
            if line["key"] == "function.at" {
                (
                    text(&line["args"]["at"]),
                    text(&line["args"]["what"]["key"]),
                )
            } else {
                (String::new(), text(&line["key"]))
            }
        })
        .collect();
    let lines: Vec<(&str, &str)> = lines
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            ("", "function.sequence"),
            ("1", "action.command"),
            ("1", "function.confirm"),
            ("1", "function.person"),
            ("2", "function.wait.minutes"),
            ("3", "function.choose.next"),
            ("3.1", "function.choice"),
            ("3.1", "action.mute.on"),
            ("3.1", "function.until.press"),
        ]
    );
}

#[test]
fn 舊版沒有按鈕使用的場景_開啟時放到按鈕並說明() {
    let layout = json!({ "unplaced": [
        { "name": "日常", "function": { "type": "set" } },
        { "name": "夜間", "function": { "type": "set" } },
    ] });
    let mut rig = Rig::open(sf_api::Files {
        layout: serde_json::from_value(layout).unwrap(),
        ..sf_api::Files::default()
    });
    let message = rig.messages("scenes.converted").remove(0);
    let pad = message["target"]["id"].as_str().unwrap().to_owned();
    let choices = rig.state()["pads"][pad]["function"]["choices"].clone();
    assert_eq!(
        (&choices[0]["name"], &choices[1]["name"]),
        (&json!("日常"), &json!("夜間"))
    );
}

#[test]
fn 等待中的按鈕_結束時間和狀態附上的時間是同一個時鐘() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    let pad = json!({
        "x": 0, "y": 0, "w": 1, "h": 1, "function": { "type": "wait", "seconds": 90 },
    });
    let pad = rig.run("pad.add", pad)["id"].as_str().unwrap().to_owned();
    rig.run("pad.press", json!({ "id": pad }));
    rig.time.ticks += 30_000;
    let state = rig.state();
    let wait = &state["pads"][&pad]["wait"];
    assert_eq!(wait["seconds"], 90);
    let left = wait["ends"].as_u64().unwrap() - state["ticks"].as_u64().unwrap();
    assert_eq!(left, 60_000);
}
