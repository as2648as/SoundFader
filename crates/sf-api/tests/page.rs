//! 插件的設定頁：資訊、設定值與摘要的顯示位置。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::{ErrorCode, Files, PluginRequest};
use sf_core::PluginEvent;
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

/// 有切法的設定頁；`auto` 是插件判斷的。
fn split_form(auto: Option<&str>) -> Form {
    let mut field = json!({ "id": "jacks", "name": "接孔", "type": "split", "size": 8 });
    if let Some(auto) = auto {
        field["auto"] = auto.into();
    }
    serde_json::from_value(json!({ "groups": [{ "fields": [field] }] })).unwrap()
}

/// 最後一次送給插件的切法：使用者指定的，以及先前判斷的。
fn split_sent(rig: &mut Rig) -> [Json; 2] {
    match rig.asked.pop() {
        Some(PluginRequest::Configure { request, .. }) => {
            [json!(request.values), json!(request.learned)]
        }
        other => panic!("沒有送出設定：{other:?}"),
    }
}

#[test]
fn 插件判斷的切法_重新開啟後送回_使用者指定的另外存() {
    let mut rig = Rig::new();
    run_plugin(&mut rig);
    rig.event(MIXER, PluginEvent::Form(split_form(Some("1-2,3"))));
    let field = |rig: &mut Rig| {
        let state = rig.state();
        let field = &state["plugins"][MIXER]["settings"][0]["fields"][0];
        json!([field["value"], field["auto"], field["size"]])
    };
    assert_eq!(field(&mut rig), json!(["", "1-2,3", 8]));
    let ticket = configure(&mut rig, json!({ "jacks": "1,2" }));
    answer(&mut rig, ticket, Ok(()));
    assert_eq!(field(&mut rig), json!(["1,2", "1-2,3", 8]));

    // 裝置停止時欄位不見，或還沒重新判斷，都不能忘記
    rig.event(MIXER, PluginEvent::Form(split_form(None)));
    rig.event(MIXER, PluginEvent::Form(Form::default()));
    let mut rig = rig.reopen();
    run_plugin(&mut rig);
    let expected = [json!({ "jacks": "1,2" }), json!({ "jacks": "1-2,3" })];
    assert_eq!(split_sent(&mut rig), expected);
}

#[test]
fn 清空切法_連判斷過的一起忘記_插件重新判斷後存新的() {
    let mut rig = Rig::new();
    run_plugin(&mut rig);
    rig.event(MIXER, PluginEvent::Form(split_form(Some("1-2,3"))));
    let ticket = configure(&mut rig, json!({ "jacks": "1,2" }));
    answer(&mut rig, ticket, Ok(()));

    let ticket = configure(&mut rig, json!({ "jacks": "" }));
    assert_eq!(split_sent(&mut rig), [json!({}), json!({})]);
    // 新的判斷可能比回覆先到
    rig.event(MIXER, PluginEvent::Form(split_form(Some("1,2-3"))));
    answer(&mut rig, ticket, Ok(()));
    let mut rig = rig.reopen();
    run_plugin(&mut rig);
    assert_eq!(
        split_sent(&mut rig),
        [json!({}), json!({ "jacks": "1,2-3" })]
    );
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

/// 用這份設定重新開啟後，選過要不要顯示的小工具。
fn widgets(settings: Json) -> Json {
    let file = json!({ "version": 1, "plugins": [MIXER, APPS], "settings": settings });
    let mut rig = Rig::open(Files {
        settings: saved_settings(file),
        ..Files::default()
    });
    rig.state()["settings"]["widgets"].clone()
}

#[test]
fn 舊存檔的摘要位置_轉成要不要顯示小工具() {
    let places = json!({ (MIXER): "group", (APPS): "off", "com.example.a": "lamp" });
    let expected = json!({ (format!("{MIXER}/summary")): true, (format!("{APPS}/summary")): false, "com.example.a/summary": true });
    assert_eq!(widgets(json!({ "summaries": places })), expected);
    // 已經轉換過的以小工具為準
    let shown = json!({ (format!("{MIXER}/summary")): false });
    let both = json!({ "summaries": { (MIXER): "lamp" }, "widgets": shown });
    assert_eq!(widgets(both), shown);
    // 沒有選過，或內容壞掉
    for broken in [
        json!({}),
        json!({ "summaries": 3 }),
        json!({ "summaries": { "Bad Id": "lamp" } }),
    ] {
        assert_eq!(widgets(broken), json!({}));
    }
}

#[test]
fn 小工具的顯示與選項_各自記住並檢查格式_移除插件後忘記() {
    let mut rig = Rig::new();
    let clock = format!("{MIXER}/clock");
    let change = json!({ "widgets": { (&clock): false }, "widgetOptions": { (&clock): { "seconds": true } } });
    rig.run("settings.update", change);
    rig.run(
        "settings.update",
        json!({ "widgets": { (format!("{APPS}/live")): true } }),
    );
    let mut rig = rig.reopen();
    let settings = rig.state()["settings"].clone();
    let shown = json!({ (&clock): false, (format!("{APPS}/live")): true });
    assert_eq!(settings["widgets"], shown);
    assert_eq!(
        settings["widgetOptions"],
        json!({ (&clock): { "seconds": true } })
    );
    for bad in [
        json!({ "widgets": { (&clock): "lamp" } }),
        json!({ "widgets": { "clock": true } }),
        json!({ "widgetOptions": { "clock": { "a": 1 } } }),
        json!({ "widgetOptions": { (&clock): { "a": [] } } }),
    ] {
        let refused = rig.call(rig.window, "settings.update", bad.clone());
        assert_eq!(refused.unwrap_err().code, ErrorCode::InvalidParams, "{bad}");
    }
    rig.api.uninstall(MIXER, rig.time);
    let widgets = rig.state()["settings"]["widgets"].clone();
    assert_eq!(widgets, json!({ (format!("{APPS}/live")): true }));
}

#[test]
fn 摘要可以附圖示_提示_按下的動作與預設不顯示_動作和按鈕的功能格式相同() {
    let mut rig = Rig::new();
    run_plugin(&mut rig);
    let summary = |rig: &mut Rig| rig.state()["plugins"][MIXER]["summary"].clone();
    let plain = summary(&mut rig);
    assert_eq!(
        plain,
        json!({ "name": "取樣率", "value": "48 kHz", "icon": null, "note": null, "action": null, "hidden": false })
    );
    for (action, expected) in [
        (
            json!({ "type": "command", "id": "restart" }),
            json!({ "type": "command", "command": format!("{MIXER}/restart") }),
        ),
        (
            json!({ "type": "option", "id": "rate", "item": "48" }),
            json!({ "type": "set", "until": "stay", "items": [{ "option": format!("{MIXER}/rate"), "item": "48" }] }),
        ),
    ] {
        let info = json!({ "summary": { "name": "a", "value": "b", "icon": "M1 1h2", "note": "c", "action": action, "hidden": true } });
        let info: Info = serde_json::from_value(info).unwrap();
        rig.event(MIXER, PluginEvent::Info(info));
        let shown = summary(&mut rig);
        assert_eq!(shown["icon"], "M1 1h2");
        assert_eq!(shown["note"], "c");
        assert_eq!(shown["action"], expected);
        assert_eq!(shown["hidden"], true);
    }
}
