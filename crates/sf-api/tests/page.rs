//! 插件的設定頁：資訊、設定值與摘要的顯示位置。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::{ErrorCode, Files, PluginRequest, SettingsFile};
use sf_core::{Phase, PluginEvent};
use sf_protocol::{Form, Info, Text};
use support::*;

fn form() -> Form {
    serde_json::from_value(json!({
        "groups": [{ "fields": [
            { "id": "fast", "name": "快速", "type": "switch", "default": false },
            { "id": "mode", "name": "模式", "type": "choice", "default": "a",
              "items": [{ "id": "a", "name": "A" }, { "id": "b", "name": "B" }] },
            { "id": "port", "name": "連接埠", "type": "number", "default": 80, "min": 1, "max": 99 },
        ]}],
        "window": "show",
    }))
    .unwrap()
}

fn info() -> Info {
    serde_json::from_value(json!({
        "software": "Mixer 2",
        "summary": { "name": "取樣率", "value": "48 kHz" },
        "sections": [{ "rows": [{ "name": "取樣率", "value": "48 kHz" }] }],
    }))
    .unwrap()
}

/// 插件開始執行並送出設定頁。
fn run_plugin(rig: &mut Rig) {
    rig.event(MIXER, PluginEvent::Starting);
    rig.event(MIXER, PluginEvent::Running);
    rig.event(MIXER, PluginEvent::Info(info()));
    rig.event(MIXER, PluginEvent::Form(form()));
}

fn values(state: &Json) -> Vec<Json> {
    let fields = state["plugins"][MIXER]["settings"][0]["fields"].as_array();
    let fields = fields.into_iter().flatten();
    fields.map(|field| field["value"].clone()).collect()
}

/// 送給插件的最後一個設定，以及回覆要用的編號。
fn sent(rig: &mut Rig) -> (Option<u64>, Json) {
    match rig.asked.pop() {
        Some(PluginRequest::Configure { ticket, request }) => (ticket, json!(request.values)),
        other => panic!("沒有送出設定：{other:?}"),
    }
}

fn configure(rig: &mut Rig, values: Json) -> u64 {
    let params = json!({ "id": MIXER, "values": values });
    assert_eq!(rig.send(rig.window, "plugin.configure", params), None);
    let Some(PluginRequest::Configure { ticket, .. }) = rig.asked.last() else {
        panic!("沒有送出設定");
    };
    ticket.unwrap()
}

fn answer(rig: &mut Rig, ticket: u64, result: Result<(), Option<Text>>) -> Json {
    let ticket = Some(ticket);
    rig.event(MIXER, PluginEvent::Answered { ticket, result });
    rig.replies.pop().unwrap().1.unwrap()
}

#[test]
fn 插件接受設定後才存檔_重新啟動時送出改過的值() {
    let mut rig = Rig::new();
    run_plugin(&mut rig);
    assert_eq!(sent(&mut rig), (None, json!({})));
    assert_eq!(
        values(&rig.state()),
        [json!(false), json!("a"), json!(80.0)]
    );

    let ticket = configure(&mut rig, json!({ "port": 90 }));
    assert_eq!(values(&rig.state())[2], 80.0);
    assert_eq!(answer(&mut rig, ticket, Ok(()))["status"], "done");
    assert_eq!(values(&rig.state())[2], 90.0);

    let ticket = configure(&mut rig, json!({ "port": 91 }));
    let refused = answer(&mut rig, ticket, Err(Some(Text::new("busy"))));
    assert_eq!(refused["status"], "refused");
    assert_eq!(refused["reason"]["plugin"], MIXER);
    assert_eq!(values(&rig.state())[2], 90.0);

    let mut rig = rig.reopen();
    run_plugin(&mut rig);
    assert_eq!(sent(&mut rig), (None, json!({ "port": 90.0 })));
    assert_eq!(values(&rig.state())[2], 90.0);
}

#[test]
fn 連續更改兩個設定_回覆順序顛倒也都保留() {
    let mut rig = Rig::new();
    run_plugin(&mut rig);
    let first = configure(&mut rig, json!({ "fast": true }));
    let second = configure(&mut rig, json!({ "mode": "b" }));
    assert_eq!(sent(&mut rig).1, json!({ "fast": true, "mode": "b" }));
    answer(&mut rig, second, Ok(()));
    answer(&mut rig, first, Ok(()));
    assert_eq!(values(&rig.state()), [json!(true), json!("b"), json!(80.0)]);
}

#[test]
fn 不正確的設定與外部連線_不送給插件() {
    let mut rig = Rig::new();
    run_plugin(&mut rig);
    rig.asked.clear();
    let ai = rig.ai();
    for (connection, changed, code) in [
        (rig.window, json!({ "port": 100 }), ErrorCode::InvalidParams),
        (rig.window, json!({ "port": 1.5 }), ErrorCode::InvalidParams),
        (rig.window, json!({ "mode": "c" }), ErrorCode::InvalidParams),
        (rig.window, json!({ "none": true }), ErrorCode::NotFound),
        (ai, json!({ "port": 90 }), ErrorCode::LocalOnly),
    ] {
        let params = json!({ "id": MIXER, "values": changed });
        let refused = rig.call(connection, "plugin.configure", params);
        assert_eq!(refused.unwrap_err().code, code, "{changed}");
    }
    let refused = rig.call(ai, "plugin.window", json!({ "id": MIXER }));
    assert_eq!(refused.unwrap_err().code, ErrorCode::LocalOnly);
    assert_eq!(rig.asked, []);
}

#[test]
fn 插件中途結束_還沒回覆的設定回報失敗且不存檔() {
    let mut rig = Rig::new();
    run_plugin(&mut rig);
    configure(&mut rig, json!({ "port": 90 }));
    rig.event(MIXER, PluginEvent::Restarting);
    let error = rig.replies.pop().unwrap().1.unwrap_err();
    assert_eq!(error.code, ErrorCode::Offline);
    assert_eq!(rig.api.settings_file().configured.len(), 0);
    // 沒有執行時沒有設定頁
    let state = rig.state();
    assert_eq!(state["plugins"][MIXER]["settings"], json!([]));
    assert_eq!(state["plugins"][MIXER]["summary"], Json::Null);
}

#[test]
fn 啟動時不接受存檔的設定_設定頁說明原因() {
    let mut rig = Rig::new();
    run_plugin(&mut rig);
    let ticket = configure(&mut rig, json!({ "port": 90 }));
    answer(&mut rig, ticket, Ok(()));
    let mut rig = rig.reopen();
    run_plugin(&mut rig);
    let refuse = |rig: &mut Rig| {
        let result = Err(Some(Text::new("busy")));
        rig.event(
            MIXER,
            PluginEvent::Answered {
                ticket: None,
                result,
            },
        );
    };
    refuse(&mut rig);
    assert_eq!(rig.state()["plugins"][MIXER]["refused"]["key"], "busy");
    let ticket = configure(&mut rig, json!({ "port": 80 }));
    answer(&mut rig, ticket, Ok(()));
    assert_eq!(rig.state()["plugins"][MIXER]["refused"], Json::Null);
}

#[test]
fn 開啟插件視窗_執行插件指定的指令() {
    let mut rig = Rig::new();
    run_plugin(&mut rig);
    rig.asked.clear();
    rig.send(rig.window, "plugin.window", json!({ "id": MIXER }));
    let Some(PluginRequest::Open { ticket, request }) = rig.asked.pop() else {
        panic!("沒有送出指令");
    };
    assert_eq!(request.command, "show");
    assert_eq!(answer(&mut rig, ticket, Ok(()))["status"], "done");
    assert_eq!(rig.api.settings_file().configured.len(), 0);
}

fn summaries(rig: &mut Rig) -> Json {
    rig.state()["settings"]["summaries"].clone()
}

#[test]
fn 舊存檔的Hz顯示位置_由提供摘要的插件沿用_之後可以更改() {
    let old = json!({ "version": 1, "plugins": [MIXER, APPS], "settings": { "engineInfo": "statusBar", "step": 2 } });
    let settings: SettingsFile = serde_json::from_value(old).unwrap();
    let mut rig = Rig::open(Files {
        settings,
        ..Files::default()
    });
    rig.event(APPS, PluginEvent::Starting);
    rig.event(APPS, PluginEvent::Info(Info::default()));
    assert_eq!(summaries(&mut rig), json!({}));
    run_plugin(&mut rig);
    assert_eq!(summaries(&mut rig), json!({ (MIXER): "lamp" }));
    let mut rig = rig.reopen();
    assert_eq!(summaries(&mut rig), json!({ (MIXER): "lamp" }));
    assert_eq!(rig.state()["settings"]["step"], 2.0);
    assert_eq!(rig.state()["settings"]["engineInfo"], Json::Null);
    // 停用後再啟用，不會又變回舊的
    let change = json!({ "summaries": { (MIXER): "group", (APPS): "off" } });
    rig.run("settings.update", change);
    rig.event(MIXER, PluginEvent::Stopped(Phase::Disabled));
    run_plugin(&mut rig);
    assert_eq!(
        summaries(&mut rig),
        json!({ (MIXER): "group", (APPS): "off" })
    );
    let bad = json!({ "summaries": { (MIXER): "nowhere" } });
    assert!(rig.call(rig.window, "settings.update", bad).is_err());
}
