//! 更新的時機與權限：檢查、提示、下載、安裝，以及什麼時候不能重新啟動。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::{ErrorCode, Files, Release, UpdateAction, UpdateEvent, UpdateProblem, UpdateSetup};
use support::*;

const MINUTE: u64 = 60 * 1000;
const HOUR: u64 = 60 * MINUTE;

const CHECK: UpdateAction = UpdateAction::Check { beta: false };
const CHECK_ALL: UpdateAction = UpdateAction::Check { beta: true };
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
    rig.run("settings.update", json!({ "updateMode": mode }));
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
    found(version, false)
}

fn beta(version: &str) -> UpdateEvent {
    found(version, true)
}

fn found(version: &str, beta: bool) -> UpdateEvent {
    UpdateEvent::Checked(Ok(Some(Release {
        version: version.to_owned(),
        notes: "- 新功能".to_owned(),
        beta,
    })))
}

/// 切換「接收測試版」。回傳馬上要主程式做的工作。
fn receive_beta(rig: &mut Rig, on: bool) -> Vec<UpdateAction> {
    rig.run("settings.update", json!({ "betaUpdates": on }));
    std::mem::take(&mut rig.updates)
}

/// 開啟後的檢查找到這一版。
fn find(rig: &mut Rig, version: &str) -> Vec<UpdateAction> {
    assert_eq!(pass(rig, 2 * MINUTE), [CHECK]);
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
    assert_eq!(pass(&mut rig, MINUTE), [CHECK]);
    report(&mut rig, UpdateEvent::Checked(Ok(None)));
    assert_eq!(view(&mut rig)["state"], "latest");
    assert_eq!(pass(&mut rig, 23 * HOUR), []);
    assert_eq!(pass(&mut rig, 2 * HOUR), [CHECK]);
}

#[test]
fn 電腦睡眠超過一天_恢復後檢查一次() {
    let mut rig = rig("ask");
    pass(&mut rig, 2 * MINUTE);
    report(&mut rig, UpdateEvent::Checked(Ok(None)));
    // 睡眠期間沒有執行，計時器也可能停住，只有時鐘繼續走
    rig.time.utc += 30 * HOUR;
    assert_eq!(pass(&mut rig, 5 * MINUTE), [CHECK]);
}

#[test]
fn 不檢查更新_不自動檢查但仍可手動檢查() {
    let mut rig = rig("off");
    assert_eq!(pass(&mut rig, 48 * HOUR), []);
    rig.run("update.check", json!({}));
    assert_eq!(std::mem::take(&mut rig.updates), [CHECK]);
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
    let update = view(&mut rig);
    assert_eq!(update["state"], "idle");
    assert_eq!(update["problem"]["key"], "update.unreachable");
    assert_eq!(rig.state()["messages"], json!({}));
    assert_eq!(pass(&mut rig, 20 * MINUTE), []);
    assert_eq!(pass(&mut rig, 15 * MINUTE), [CHECK]);
}

#[test]
fn 手動檢查失敗_只在關於頁說明原因() {
    let mut rig = rig("ask");
    rig.run("update.check", json!({}));
    report(
        &mut rig,
        UpdateEvent::Checked(Err(UpdateProblem::Unreachable)),
    );
    let update = view(&mut rig);
    assert_eq!(update["state"], "failed");
    assert_eq!(update["problem"]["key"], "update.unreachable");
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
        rig.run("settings.update", json!({ "updateMode": mode }));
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
                pad["function"]["until"] = "release".into();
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
fn 外部連線_不能檢查安裝或直接更改更新方式() {
    let mut rig = rig("ask");
    find(&mut rig, "1.1.0");
    let ai = rig.ai();
    let message = rig.messages("update.available")[0]["id"].clone();
    for (method, params) in [
        ("update.check", json!({})),
        ("update.install", json!({})),
        ("page.activity", json!({ "busy": true })),
        ("message.act", json!({ "id": message, "button": "install" })),
        ("message.act", json!({ "id": message, "button": "skip" })),
    ] {
        let refused = rig.call(ai, method, params.clone()).unwrap_err();
        assert_eq!(refused.code, ErrorCode::LocalOnly, "{method} {params}");
    }
    // 也不能放進請使用者同意的提案
    let updates = json!({ "updates": { "version": "1.1.0", "step": "installing" } });
    let ops = json!({ "ops": [{ "method": "settings.update", "params": updates }] });
    assert!(rig.call(ai, "changes.apply", ops).is_err());
    assert_eq!(rig.updates, []);
    assert_eq!(rig.state()["settings"]["updateMode"], "ask");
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
    rig.run("settings.update", json!({ "updateMode": "auto" }));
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
    rig.run("settings.update", json!({ "updateMode": "auto" }));
    assert_eq!(pass(&mut rig, 48 * HOUR), []);
    rig.run("update.check", json!({}));
    assert_eq!(std::mem::take(&mut rig.updates), [CHECK]);
    assert_eq!(report(&mut rig, release("1.1.0")), []);
}

#[test]
fn 舊的設定檔沒有更新方式_使用預設值() {
    let settings = saved_settings(json!({ "version": 1, "plugins": [] }));
    let mut rig = Rig::open(Files {
        settings,
        ..Files::default()
    });
    assert_eq!(rig.state()["settings"]["updateMode"], "ask");
}

#[test]
fn 舊的設定檔_沿用更新方式且不接收測試版() {
    let settings = json!({ "version": 1, "updates": { "mode": "onQuit" } });
    let mut rig = Rig::open(Files {
        settings: saved_settings(settings),
        ..Files::default()
    });
    let settings = rig.state()["settings"].clone();
    assert_eq!(settings["updateMode"], "onQuit");
    assert_eq!(settings["betaUpdates"], false);
}

#[test]
fn 更新方式與測試版_重開後保留() {
    let mut rig = rig("ask");
    let change = json!({ "updateMode": "auto", "betaUpdates": true });
    rig.run("settings.update", change);
    let mut rig = rig.reopen();
    open(&mut rig, installed("1.0.0"));
    assert_eq!(rig.state()["settings"]["updateMode"], "auto");
    assert_eq!(pass(&mut rig, 2 * MINUTE), [CHECK_ALL]);
}

/// 舊版每種結果各記一個版本；只有最近找到的那一版還有作用。
#[test]
fn 舊的更新紀錄_轉成最近一版走到哪一步() {
    // 分別是有沒有提示、會不會自動下載
    for (old, asks, downloads) in [
        (json!({ "announced": "1.1.0" }), 1, true),
        (
            json!({ "announced": "1.1.0", "skipped": "1.1.0" }),
            0,
            false,
        ),
        (json!({ "announced": "1.1.0", "failed": "1.1.0" }), 1, false),
        (json!({ "announced": "1.1.0", "failed": "1.0.5" }), 1, true),
    ] {
        let open_old = |mode: &str| {
            let mut updates = old.clone();
            updates["mode"] = mode.into();
            let mut rig = Rig::open(Files {
                settings: saved_settings(json!({ "version": 1, "updates": updates })),
                ..Files::default()
            });
            open(&mut rig, installed("1.0.0"));
            rig
        };
        let mut rig = open_old("ask");
        find(&mut rig, "1.1.0");
        let messages = rig.messages("update.available");
        assert_eq!(messages.len(), asks, "{old}");
        assert!(messages.iter().all(|message| message["read"] == true));

        let expected: &[_] = if downloads {
            &[UpdateAction::Download]
        } else {
            &[]
        };
        assert_eq!(find(&mut open_old("onQuit"), "1.1.0"), expected, "{old}");
    }
}

#[test]
fn 自動下載失敗_等下次檢查才再試() {
    let mut rig = rig("onQuit");
    assert_eq!(find(&mut rig, "1.1.0"), [UpdateAction::Download]);
    let failed = UpdateEvent::Downloaded(Err(UpdateProblem::Download));
    assert_eq!(report(&mut rig, failed), []);
    assert_eq!(rig.messages("update.failed"), [Json::Null; 0]);
    assert_eq!(pass(&mut rig, 25 * MINUTE), []);
    assert_eq!(pass(&mut rig, 10 * MINUTE), [CHECK]);
    assert_eq!(report(&mut rig, release("1.1.0")), [UpdateAction::Download]);
}

#[test]
fn 打開接收測試版_重新檢查並標示找到的是測試版() {
    let mut rig = rig("ask");
    assert_eq!(pass(&mut rig, 2 * MINUTE), [CHECK]);
    report(&mut rig, UpdateEvent::Checked(Ok(None)));
    assert_eq!(receive_beta(&mut rig, true), []);
    assert_eq!(view(&mut rig)["state"], "idle", "還沒找過測試版");
    assert_eq!(pass(&mut rig, 2 * MINUTE), [CHECK_ALL]);
    report(&mut rig, beta("1.1.0"));
    let update = view(&mut rig);
    assert_eq!(update["version"], "1.1.0");
    assert_eq!(update["beta"], true);
    let title = &rig.messages("update.available")[0]["title"];
    let version = json!({ "key": "update.beta", "args": { "version": "1.1.0" } });
    assert_eq!(title["args"]["version"], version);
}

#[test]
fn 來回切換接收測試版_換回上次檢查的那一種時不再檢查() {
    let mut rig = rig("ask");
    pass(&mut rig, 2 * MINUTE);
    report(&mut rig, UpdateEvent::Checked(Ok(None)));
    for on in [true, false, true, false] {
        assert_eq!(receive_beta(&mut rig, on), []);
    }
    assert_eq!(pass(&mut rig, 5 * HOUR), []);
    assert_eq!(view(&mut rig)["state"], "latest");
    // 真的換成另一種才檢查，而且只檢查一次
    receive_beta(&mut rig, true);
    assert_eq!(pass(&mut rig, 2 * MINUTE), [CHECK_ALL]);
    report(&mut rig, UpdateEvent::Checked(Ok(None)));
    assert_eq!(pass(&mut rig, 5 * HOUR), []);
}

#[test]
fn 找到測試版後來回切換_作廢後會重新檢查() {
    let mut rig = downloading_beta();
    assert_eq!(receive_beta(&mut rig, false), [UpdateAction::Discard]);
    receive_beta(&mut rig, true);
    assert_eq!(view(&mut rig)["state"], "idle");
    assert_eq!(pass(&mut rig, 2 * MINUTE), [CHECK_ALL]);
}

#[test]
fn 不檢查更新時打開接收測試版_不自動連線_手動檢查包含測試版() {
    let mut rig = rig("off");
    assert_eq!(receive_beta(&mut rig, true), []);
    assert_eq!(pass(&mut rig, 48 * HOUR), []);
    rig.run("update.check", json!({}));
    assert_eq!(rig.updates, [CHECK_ALL]);
}

/// 結束時更新，並找到測試版 1.1.0，正在下載。
fn downloading_beta() -> Rig {
    let mut rig = rig("onQuit");
    receive_beta(&mut rig, true);
    assert_eq!(pass(&mut rig, 2 * MINUTE), [CHECK_ALL]);
    assert_eq!(report(&mut rig, beta("1.1.0")), [UpdateAction::Download]);
    rig
}

#[test]
fn 下載好測試版後關閉接收_作廢且結束時不安裝_之後改找正式版() {
    let mut rig = downloading_beta();
    report(&mut rig, UpdateEvent::Downloaded(Ok(())));
    assert_eq!(rig.messages("update.ready").len(), 1);
    assert_eq!(receive_beta(&mut rig, false), [UpdateAction::Discard]);
    assert!(!rig.api.installs_on_quit(true));
    assert_eq!(rig.messages("update.ready"), [Json::Null; 0]);
    let update = view(&mut rig);
    assert_eq!(update["state"], "idle");
    assert_eq!(update["version"], Json::Null);
    // 同一版後來轉成正式版
    assert_eq!(pass(&mut rig, 2 * MINUTE), [CHECK]);
    let after = report(&mut rig, release("1.1.0"));
    assert_eq!(after, [UpdateAction::Download]);
}

#[test]
fn 下載測試版途中關閉接收_停止下載_剛好完成的也不安裝() {
    let mut rig = downloading_beta();
    assert_eq!(receive_beta(&mut rig, false), [UpdateAction::Discard]);
    report(&mut rig, UpdateEvent::Progress(90));
    report(&mut rig, UpdateEvent::Downloaded(Ok(())));
    assert_eq!(view(&mut rig)["state"], "idle");
    assert!(!rig.api.installs_on_quit(true));
}

#[test]
fn 正要安裝測試版時關閉接收_不安裝也不說明失敗() {
    let mut rig = rig("ask");
    receive_beta(&mut rig, true);
    pass(&mut rig, 2 * MINUTE);
    report(&mut rig, beta("1.1.0"));
    press(&mut rig, "update.available", "install");
    assert_eq!(std::mem::take(&mut rig.updates), [UpdateAction::Download]);
    assert_eq!(report(&mut rig, UpdateEvent::Downloaded(Ok(()))), [INSTALL]);
    receive_beta(&mut rig, false);
    assert!(!rig.api.installs_on_quit(true));
    let mut rig = rig.reopen();
    open(&mut rig, installed("1.0.0"));
    assert_eq!(rig.messages("update.failed"), [Json::Null; 0]);
}

#[test]
fn 下載好正式版後關閉接收測試版_仍在結束時安裝() {
    let mut rig = rig("onQuit");
    receive_beta(&mut rig, true);
    pass(&mut rig, 2 * MINUTE);
    report(&mut rig, release("1.1.0"));
    report(&mut rig, UpdateEvent::Downloaded(Ok(())));
    assert_eq!(receive_beta(&mut rig, false), []);
    assert!(rig.api.installs_on_quit(true));
}

#[test]
fn 檢查途中關閉接收測試版_結果不使用_手動的馬上重新檢查() {
    let mut rig = rig("onQuit");
    receive_beta(&mut rig, true);
    rig.run("update.check", json!({}));
    assert_eq!(receive_beta(&mut rig, false), [CHECK_ALL]);
    assert_eq!(report(&mut rig, beta("1.1.0")), [CHECK]);
    assert_eq!(view(&mut rig)["version"], Json::Null);
    report(&mut rig, UpdateEvent::Checked(Ok(None)));
    assert_eq!(view(&mut rig)["state"], "latest");

    let mut rig = self::rig("onQuit");
    receive_beta(&mut rig, true);
    assert_eq!(pass(&mut rig, 2 * MINUTE), [CHECK_ALL]);
    receive_beta(&mut rig, false);
    assert_eq!(report(&mut rig, beta("1.1.0")), []);
    assert_eq!(view(&mut rig)["state"], "idle");
}

#[test]
fn 測試版轉成正式版_不重新下載並改掉標示() {
    let mut rig = downloading_beta();
    report(&mut rig, UpdateEvent::Downloaded(Ok(())));
    assert_eq!(pass(&mut rig, 25 * HOUR), [CHECK_ALL]);
    assert_eq!(report(&mut rig, release("1.1.0")), []);
    let update = view(&mut rig);
    assert_eq!(update["state"], "ready");
    assert_eq!(update["beta"], false);
    let title = &rig.messages("update.ready")[0]["title"];
    assert_eq!(title["args"]["version"], "1.1.0");
    assert!(rig.api.installs_on_quit(true));
}

#[test]
fn 外部連線提出更新方式與測試版_使用者同意後才改變_不會直接安裝() {
    let mut rig = rig("ask");
    find(&mut rig, "1.1.0");
    let ai = rig.ai();
    let change = json!({ "updateMode": "onQuit", "betaUpdates": true });
    let ops = json!({ "ops": [{ "method": "settings.update", "params": change }] });
    let result = rig.call(ai, "changes.apply", ops).unwrap();
    assert_eq!(result["status"], "pending");
    let settings = rig.state()["settings"].clone();
    assert_eq!(settings["updateMode"], "ask");
    assert_eq!(settings["betaUpdates"], false);
    assert_eq!(rig.updates, []);

    press(&mut rig, "change.proposal", "accept");
    let settings = rig.state()["settings"].clone();
    assert_eq!(settings["updateMode"], "onQuit");
    assert_eq!(settings["betaUpdates"], true);
    assert_eq!(rig.updates, [UpdateAction::Download]);
}
