//! 更新的時機與權限：檢查、提示、下載、安裝，以及什麼時候不能重新啟動。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::{
    ErrorCode, Files, Release, SettingsFile, UpdateAction, UpdateEvent, UpdateProblem, UpdateSetup,
};
use support::*;

const MINUTE: u64 = 60 * 1000;
const HOUR: u64 = 60 * MINUTE;

const INSTALL: UpdateAction = UpdateAction::Install { quiet: false };
const INSTALL_QUIETLY: UpdateAction = UpdateAction::Install { quiet: true };

fn installed(version: &str) -> UpdateSetup {
    UpdateSetup {
        version: version.to_owned(),
        can_install: true,
        automatic: true,
    }
}

fn open(rig: &mut Rig, setup: UpdateSetup) {
    let outputs = rig.api.set_updater(setup, rig.time);
    rig.perform(outputs);
}

/// 已經安裝 1.0.0，並選好更新方式。
fn rig(mode: &str) -> Rig {
    let mut rig = Rig::new();
    open(&mut rig, installed("1.0.0"));
    rig.run("update.mode", json!({ "mode": mode }));
    rig
}

/// 經過這段時間，期間該做的事照常執行。回傳這段期間要主程式做的工作。
fn pass(rig: &mut Rig, ms: u64) -> Vec<UpdateAction> {
    let end = rig.time.ticks + ms;
    while let Some(at) = rig.api.next_deadline().filter(|at| *at <= end) {
        let at = at.max(rig.time.ticks);
        rig.time.utc += at - rig.time.ticks;
        rig.time.ticks = at;
        let outputs = rig.api.tick(rig.time);
        rig.perform(outputs);
    }
    rig.time.utc += end - rig.time.ticks;
    rig.time.ticks = end;
    std::mem::take(&mut rig.updates)
}

fn report(rig: &mut Rig, event: UpdateEvent) -> Vec<UpdateAction> {
    let outputs = rig.api.update_event(event, rig.time);
    rig.perform(outputs);
    std::mem::take(&mut rig.updates)
}

fn release(version: &str) -> UpdateEvent {
    UpdateEvent::Checked(Ok(Some(Release {
        version: version.to_owned(),
        notes: "- 新功能".to_owned(),
    })))
}

/// 開啟後的檢查找到這一版。
fn find(rig: &mut Rig, version: &str) -> Vec<UpdateAction> {
    assert_eq!(pass(rig, 2 * MINUTE), [UpdateAction::Check]);
    report(rig, release(version))
}

fn view(rig: &mut Rig) -> Json {
    rig.state()["update"].clone()
}

fn press(rig: &mut Rig, kind: &str, button: &str) {
    let id = rig.messages(kind)[0]["id"].clone();
    rig.run("message.act", json!({ "id": id, "button": button }));
}

#[test]
fn 開啟後過一段時間才檢查_之後每天一次() {
    let mut rig = rig("ask");
    assert_eq!(pass(&mut rig, 30 * 1000), []);
    assert_eq!(pass(&mut rig, MINUTE), [UpdateAction::Check]);
    report(&mut rig, UpdateEvent::Checked(Ok(None)));
    assert_eq!(view(&mut rig)["state"], "latest");
    assert_eq!(pass(&mut rig, 23 * HOUR), []);
    assert_eq!(pass(&mut rig, 2 * HOUR), [UpdateAction::Check]);
}

#[test]
fn 電腦睡眠超過一天_恢復後檢查一次() {
    let mut rig = rig("ask");
    pass(&mut rig, 2 * MINUTE);
    report(&mut rig, UpdateEvent::Checked(Ok(None)));
    // 睡眠期間沒有執行，計時器也可能停住，只有時鐘繼續走
    rig.time.utc += 30 * HOUR;
    assert_eq!(pass(&mut rig, 5 * MINUTE), [UpdateAction::Check]);
}

#[test]
fn 不檢查更新_不自動檢查但仍可手動檢查() {
    let mut rig = rig("off");
    assert_eq!(pass(&mut rig, 48 * HOUR), []);
    rig.run("update.check", json!({}));
    assert_eq!(std::mem::take(&mut rig.updates), [UpdateAction::Check]);
    assert_eq!(report(&mut rig, release("1.1.0")), []);
    let update = view(&mut rig);
    assert_eq!(update["state"], "available");
    assert_eq!(update["version"], "1.1.0");
    assert_eq!(update["notes"], "- 新功能");
}

#[test]
fn 自動檢查失敗_不打擾使用者並稍後再試() {
    let mut rig = rig("ask");
    pass(&mut rig, 2 * MINUTE);
    let failed = UpdateEvent::Checked(Err(UpdateProblem::Unreachable));
    report(&mut rig, failed);
    assert_eq!(view(&mut rig)["state"], "idle");
    assert_eq!(rig.state()["messages"], json!({}));
    assert_eq!(pass(&mut rig, 20 * MINUTE), []);
    assert_eq!(pass(&mut rig, 15 * MINUTE), [UpdateAction::Check]);
}

#[test]
fn 手動檢查失敗_只在關於頁說明原因() {
    let mut rig = rig("ask");
    rig.run("update.check", json!({}));
    report(
        &mut rig,
        UpdateEvent::Checked(Err(UpdateProblem::NoRelease)),
    );
    let update = view(&mut rig);
    assert_eq!(update["state"], "failed");
    assert_eq!(update["problem"]["key"], "update.noRelease");
    assert_eq!(rig.state()["messages"], json!({}));
}

#[test]
fn 有新版_提示一次_重開後不再跳出() {
    let mut rig = rig("ask");
    assert_eq!(find(&mut rig, "1.1.0"), []);
    let message = &rig.messages("update.available")[0];
    assert_eq!(message["read"], false);
    assert_eq!(message["attention"], true);
    assert_eq!(message["body"], "- 新功能");

    let mut rig = rig.reopen();
    open(&mut rig, installed("1.0.0"));
    find(&mut rig, "1.1.0");
    assert_eq!(rig.messages("update.available")[0]["read"], true);
    // 更新的版本是新的消息
    pass(&mut rig, 25 * HOUR);
    report(&mut rig, release("1.2.0"));
    let messages = rig.messages("update.available");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["read"], false);
}

#[test]
fn 略過這一版_重開後也不再提示_更新的版本仍會提示() {
    let mut rig = rig("ask");
    find(&mut rig, "1.1.0");
    press(&mut rig, "update.available", "skip");
    assert_eq!(rig.messages("update.available"), [Json::Null; 0]);

    let mut rig = rig.reopen();
    open(&mut rig, installed("1.0.0"));
    find(&mut rig, "1.1.0");
    assert_eq!(rig.messages("update.available"), [Json::Null; 0]);
    pass(&mut rig, 25 * HOUR);
    report(&mut rig, release("1.2.0"));
    assert_eq!(rig.messages("update.available").len(), 1);
}

#[test]
fn 按下更新_下載完成才安裝() {
    let mut rig = rig("ask");
    find(&mut rig, "1.1.0");
    press(&mut rig, "update.available", "install");
    assert_eq!(std::mem::take(&mut rig.updates), [UpdateAction::Download]);
    report(&mut rig, UpdateEvent::Progress(40));
    let update = view(&mut rig);
    assert_eq!(update["state"], "downloading");
    assert_eq!(update["percent"], 40);
    assert_eq!(report(&mut rig, UpdateEvent::Downloaded(Ok(()))), [INSTALL]);
}

#[test]
fn 下載失敗或簽章不符_不安裝並說明原因_可以再試一次() {
    let mut rig = rig("ask");
    find(&mut rig, "1.1.0");
    for (problem, reason) in [
        (UpdateProblem::Download, "update.interrupted"),
        (UpdateProblem::Invalid, "update.invalid"),
    ] {
        press(&mut rig, "update.available", "install");
        assert_eq!(std::mem::take(&mut rig.updates), [UpdateAction::Download]);
        let after = report(&mut rig, UpdateEvent::Downloaded(Err(problem)));
        assert_eq!(after, []);
        assert!(!rig.api.installs_on_quit(true));
        let failed = rig.messages("update.failed");
        assert_eq!(failed.last().unwrap()["body"]["key"], reason);
    }
}

#[test]
fn 下次關閉時安裝_自動下載並等到結束才安裝() {
    let mut rig = rig("onQuit");
    assert_eq!(find(&mut rig, "1.1.0"), [UpdateAction::Download]);
    assert!(!rig.api.installs_on_quit(true), "還沒下載完");
    assert_eq!(report(&mut rig, UpdateEvent::Downloaded(Ok(()))), []);
    assert_eq!(rig.messages("update.ready")[0]["attention"], false);
    assert!(!pass(&mut rig, 23 * HOUR).contains(&INSTALL_QUIETLY));
    assert!(!rig.api.installs_on_quit(false), "電腦正在關機");
    assert!(rig.api.installs_on_quit(true));
}

#[test]
fn 下載後改成按了才更新或不檢查_結束時不安裝() {
    for mode in ["ask", "off"] {
        let mut rig = rig("onQuit");
        find(&mut rig, "1.1.0");
        report(&mut rig, UpdateEvent::Downloaded(Ok(())));
        rig.run("update.mode", json!({ "mode": mode }));
        assert!(!rig.api.installs_on_quit(true), "{mode}");
    }
}

/// 選擇全部自動，並已經下載好新版。
fn downloaded() -> Rig {
    let mut rig = rig("auto");
    rig.start(MIXER);
    find(&mut rig, "1.1.0");
    assert_eq!(report(&mut rig, UpdateEvent::Downloaded(Ok(()))), []);
    rig
}

#[test]
fn 全部自動_十分鐘沒有操作才重新啟動() {
    let mut rig = downloaded();
    let mic = rig.add("mic", "main");
    pass(&mut rig, 9 * MINUTE);
    rig.run("fader.set", json!({ "id": mic, "db": -5 }));
    assert_eq!(pass(&mut rig, 9 * MINUTE), []);
    // 只是捲動畫面也算
    rig.run("page.activity", json!({ "busy": false }));
    assert_eq!(pass(&mut rig, 9 * MINUTE), []);
    assert_eq!(pass(&mut rig, 3 * MINUTE), [INSTALL_QUIETLY]);
}

#[test]
fn 全部自動_使用者正在做的事結束前不重新啟動() {
    type Step = fn(&mut Rig, &str);
    let cases: [(&str, Step, Step); 5] = [
        (
            "編輯版面或開著對話框",
            |rig, _| drop(rig.run("page.activity", json!({ "busy": true }))),
            |rig, _| drop(rig.run("page.activity", json!({ "busy": false }))),
        ),
        (
            "獨奏",
            |rig, mic| drop(rig.run("fader.solo", json!({ "id": mic, "solo": true }))),
            |rig, mic| drop(rig.run("fader.solo", json!({ "id": mic, "solo": false }))),
        ),
        (
            "拖曳推桿",
            |rig, mic| drop(rig.run("fader.hold", json!({ "id": mic, "held": true }))),
            |rig, mic| drop(rig.run("fader.hold", json!({ "id": mic, "held": false }))),
        ),
        (
            "按住按鈕",
            |rig, mic| {
                let mut pad = mute_pad(0, mic);
                pad["mode"] = "hold".into();
                let id = rig.run("pad.add", pad)["id"].clone();
                rig.run("pad.press", json!({ "id": id }));
            },
            |rig, _| {
                let id = rig.state()["pads"]
                    .as_object()
                    .unwrap()
                    .keys()
                    .next()
                    .cloned();
                rig.run("pad.release", json!({ "id": id }));
            },
        ),
        (
            "開著選檔視窗",
            |rig, _| drop(rig.send(rig.window, "image.choose", json!({}))),
            |rig, _| {
                let (ticket, _) = rig.app.pop().unwrap();
                let outputs = rig
                    .api
                    .finish(ticket, Ok(json!({ "name": null })), rig.time);
                rig.perform(outputs);
            },
        ),
    ];
    for (name, begin, end) in cases {
        let mut rig = downloaded();
        let mic = rig.add("mic", "main");
        begin(&mut rig, &mic);
        assert_eq!(pass(&mut rig, 60 * MINUTE), [], "{name}");
        end(&mut rig, &mic);
        assert_eq!(pass(&mut rig, 12 * MINUTE), [INSTALL_QUIETLY], "{name}");
    }
}

#[test]
fn 全部自動_電腦剛從睡眠恢復時不重新啟動() {
    // 睡眠期間計時器可能繼續走，也可能停住
    for ticks in [8 * HOUR, 0] {
        let mut rig = downloaded();
        pass(&mut rig, 5 * MINUTE);
        rig.time.ticks += ticks;
        rig.time.utc += 8 * HOUR;
        assert_eq!(pass(&mut rig, 9 * MINUTE), [], "{ticks}");
        assert_eq!(pass(&mut rig, 3 * MINUTE), [INSTALL_QUIETLY], "{ticks}");
    }
}

#[test]
fn 全部自動_沒有安裝成功時說明原因並不再自動重試() {
    let mut rig = downloaded();
    assert_eq!(pass(&mut rig, 12 * MINUTE), [INSTALL_QUIETLY]);
    assert!(rig.api.installs_on_quit(true));

    // 開啟的仍是舊版
    let mut rig = rig.reopen();
    open(&mut rig, installed("1.0.0"));
    assert_eq!(rig.messages("update.failed").len(), 1);
    assert_eq!(find(&mut rig, "1.1.0"), []);
    assert_eq!(pass(&mut rig, 23 * HOUR), []);
    // 使用者仍可自己再試一次
    press(&mut rig, "update.available", "install");
    assert_eq!(rig.updates, [UpdateAction::Download]);
}

#[test]
fn 安裝成功_重開後說明已經更新() {
    let mut rig = downloaded();
    pass(&mut rig, 12 * MINUTE);
    let mut rig = rig.reopen();
    open(&mut rig, installed("1.1.0"));
    assert_eq!(rig.messages("update.done").len(), 1);
    assert_eq!(rig.messages("update.failed"), [Json::Null; 0]);
    let mut rig = rig.reopen();
    open(&mut rig, installed("1.1.0"));
    assert_eq!(rig.messages("update.done").len(), 1, "只說明一次");
}

#[test]
fn 外部連線_不能檢查安裝或更改更新方式() {
    let mut rig = rig("ask");
    find(&mut rig, "1.1.0");
    let ai = rig.ai();
    let message = rig.messages("update.available")[0]["id"].clone();
    for (method, params) in [
        ("update.check", json!({})),
        ("update.install", json!({})),
        ("update.mode", json!({ "mode": "auto" })),
        ("page.activity", json!({ "busy": true })),
        ("message.act", json!({ "id": message, "button": "install" })),
        ("message.act", json!({ "id": message, "button": "skip" })),
    ] {
        let refused = rig.call(ai, method, params.clone()).unwrap_err();
        assert_eq!(refused.code, ErrorCode::LocalOnly, "{method} {params}");
    }
    // 也不能放進請使用者同意的提案
    for ops in [
        json!([{ "method": "update.mode", "params": { "mode": "auto" } }]),
        json!([{ "method": "settings.update", "params": { "updates": { "mode": "auto" } } }]),
    ] {
        let params = json!({ "ops": ops });
        assert!(rig.call(ai, "changes.apply", params).is_err(), "{ops}");
    }
    assert_eq!(rig.updates, []);
    assert_eq!(view(&mut rig)["mode"], "ask");
    assert_eq!(rig.messages("update.available").len(), 1);
}

#[test]
fn 免安裝版_只提示並開啟下載頁_不下載也不安裝() {
    let mut rig = Rig::new();
    let portable = UpdateSetup {
        can_install: false,
        ..installed("1.0.0")
    };
    open(&mut rig, portable);
    // 和安裝版共用設定，可能已經選了自動
    rig.run("update.mode", json!({ "mode": "auto" }));
    assert_eq!(find(&mut rig, "1.1.0"), []);
    press(&mut rig, "update.available", "openPage");
    rig.run("update.install", json!({}));
    let opened = [UpdateAction::OpenPage, UpdateAction::OpenPage];
    assert_eq!(std::mem::take(&mut rig.updates), opened);
    assert_eq!(pass(&mut rig, 12 * HOUR), []);
    assert!(!rig.api.installs_on_quit(true));
}

#[test]
fn 開發版與測試_不自動檢查() {
    let mut rig = Rig::new();
    let isolated = UpdateSetup {
        automatic: false,
        ..installed("1.0.0")
    };
    open(&mut rig, isolated);
    rig.run("update.mode", json!({ "mode": "auto" }));
    assert_eq!(pass(&mut rig, 48 * HOUR), []);
    rig.run("update.check", json!({}));
    assert_eq!(std::mem::take(&mut rig.updates), [UpdateAction::Check]);
    assert_eq!(report(&mut rig, release("1.1.0")), []);
}

#[test]
fn 舊的設定檔沒有更新方式_使用預設值() {
    let settings: SettingsFile =
        serde_json::from_value(json!({ "version": 1, "plugins": [] })).unwrap();
    let mut rig = Rig::open(Files {
        settings,
        ..Files::default()
    });
    assert_eq!(view(&mut rig)["mode"], "ask");
}
