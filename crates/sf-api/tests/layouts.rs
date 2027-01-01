//! 插件提供的排法與推桿樣式：狀態、清單與失敗時的處理。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::{ErrorCode, ModuleFile, ModuleProblem, PluginInfo};
use sf_protocol::Ability;
use support::*;

const STUDIO: &str = "com.example.studio";

/// 只有排法的外部插件。
fn studio() -> PluginInfo {
    PluginInfo {
        id: STUDIO.to_owned(),
        name: "Studio".into(),
        version: "1.0.0".to_owned(),
        builtin: false,
        order: 0,
        provides: vec![Ability::Layouts],
        detect: Vec::new(),
    }
}

fn install(rig: &mut Rig, plugin: PluginInfo) {
    let outputs = rig.api.install(plugin, rig.time);
    rig.perform(outputs);
}

fn plugin(rig: &mut Rig, id: &str) -> Json {
    rig.state()["plugins"][id].clone()
}

#[test]
fn 只有排法的插件_啟用後是使用中而不是離線() {
    let mut rig = Rig::new();
    install(&mut rig, studio());
    assert_eq!(plugin(&mut rig, STUDIO)["state"], "disabled");
    assert_eq!(plugin(&mut rig, STUDIO)["provides"], json!(["layouts"]));
    assert_eq!(plugin(&mut rig, MIXER)["provides"], json!(["device"]));

    rig.send(rig.window, "plugin.enable", json!({ "id": STUDIO }));
    assert_eq!(plugin(&mut rig, STUDIO)["state"], "active");
    assert_eq!(rig.state()["messages"], json!({}));
}

/// 主程式準備好檔案，編號是 `load`。
fn publish(rig: &mut Rig, id: &str, load: u64) {
    let file = ModuleFile::Ready(load);
    let outputs = rig.api.set_module(id, Ability::Layouts, file, rig.time);
    rig.perform(outputs);
}

fn report(id: &str, load: u64, items: Json) -> Json {
    json!({ "plugin": id, "ability": "layouts", "load": load, "items": items })
}

/// 裝置正常，也提供排法的插件。
fn with_layouts(rig: &mut Rig) {
    rig.start(MIXER);
    let both = PluginInfo {
        provides: vec![Ability::Device, Ability::Layouts],
        builtin: true,
        ..PluginInfo {
            id: MIXER.to_owned(),
            ..studio()
        }
    };
    install(rig, both);
    publish(rig, MIXER, 1);
}

#[test]
fn 畫面載入後回報_列出排法與選項_舊的回報不算() {
    let mut rig = Rig::new();
    with_layouts(&mut rig);
    assert_eq!(plugin(&mut rig, MIXER)["layouts"]["state"], "loading");
    let grid = json!({ "id": format!("{MIXER}/grid"), "name": { "en": "Grid" } });
    rig.run("page.module", report(MIXER, 1, json!([grid])));
    let layouts = plugin(&mut rig, MIXER)["layouts"].clone();
    assert_eq!(layouts["state"], "ready");
    assert_eq!(layouts["items"], json!([grid]));

    publish(&mut rig, MIXER, 2);
    rig.run("page.module", report(MIXER, 1, Json::Null));
    assert_eq!(plugin(&mut rig, MIXER)["layouts"]["state"], "loading");
    // 不能冒用別的插件的識別碼
    let window = rig.window;
    let other = json!([{ "id": "test.other/grid", "name": {} }]);
    let error = rig.call(window, "page.module", report(MIXER, 2, other));
    assert_eq!(error.unwrap_err().code, ErrorCode::InvalidParams);
    let ai = rig.ai();
    let denied = rig.call(ai, "page.module", report(MIXER, 2, json!([])));
    assert_eq!(denied.unwrap_err().code, ErrorCode::LocalOnly);
}

#[test]
fn 改排法的選項_不符合宣告的不接受_AI提案時就知道_存檔原有的內容不變() {
    let mut rig = Rig::new();
    with_layouts(&mut rig);
    let grid = format!("{MIXER}/grid");
    let set = |option: &str, value: Json| json!({ "layoutOptions": { &grid: { option: value } } });
    // 還沒載入時不知道有哪些選項，先收下
    rig.run("settings.update", set("height", 700.into()));
    rig.run("settings.update", set("old", "x".into()));
    let options = json!([
        { "id": "height", "name": { "en": "Height" }, "type": "number", "min": 80, "max": 600,
          "step": 1, "default": "auto", "auto": { "en": "Fill" }, "measure": "faderHeight" },
        { "id": "side", "name": "Side", "type": "choice", "default": "left",
          "items": [{ "id": "left", "name": "Left" }, { "id": "right", "name": "Right" }] },
    ]);
    let item = json!({ "id": grid, "name": { "en": "Grid" }, "options": options });
    rig.run("page.module", report(MIXER, 1, json!([item])));

    let (window, ai) = (rig.window, rig.ai());
    for (option, value) in [
        ("height", json!(701)),
        ("height", json!(80.5)),
        ("height", json!("tall")),
        ("side", json!("top")),
        ("missing", json!(true)),
    ] {
        let change = set(option, value.clone());
        let error = rig.call(window, "settings.update", change.clone());
        assert_eq!(
            error.unwrap_err().code,
            ErrorCode::InvalidParams,
            "{option} {value}"
        );
        let ops = json!({ "ops": [{ "method": "settings.update", "params": change }] });
        let error = rig.call(ai, "changes.apply", ops);
        assert_eq!(
            error.unwrap_err().code,
            ErrorCode::InvalidParams,
            "{option} {value}"
        );
    }
    let saved = |rig: &mut Rig| rig.state()["settings"]["layoutOptions"][&grid].clone();
    assert_eq!(saved(&mut rig), json!({ "height": 700, "old": "x" }));

    // 其他選項不受存檔裡不適用的內容影響
    rig.run("settings.update", set("side", "right".into()));
    rig.run("settings.update", set("height", "auto".into()));
    let now = json!({ "height": "auto", "old": "x", "side": "right" });
    assert_eq!(saved(&mut rig), now);

    // 停用後不再有宣告
    rig.send(window, "plugin.disable", json!({ "id": MIXER }));
    rig.run("settings.update", set("height", 700.into()));
}

#[test]
fn 回報的選項寫法不正確_不接受() {
    let mut rig = Rig::new();
    with_layouts(&mut rig);
    let window = rig.window;
    let old =
        json!({ "key": "side", "label": { "en": "Side" }, "type": "toggle", "default": true });
    let item = json!({ "id": format!("{MIXER}/grid"), "name": { "en": "Grid" }, "options": [old] });
    let error = rig.call(window, "page.module", report(MIXER, 1, json!([item])));
    assert_eq!(error.unwrap_err().code, ErrorCode::InvalidParams);
}

#[test]
fn 排法不能用_裝置照常連線_訊息可以重新啟動_停用後移除訊息() {
    let mut rig = Rig::new();
    with_layouts(&mut rig);
    rig.run("page.module", report(MIXER, 1, Json::Null));
    let view = plugin(&mut rig, MIXER);
    assert_eq!(view["layouts"]["state"], "failed");
    assert_eq!(view["state"], "connected");
    let messages = rig.messages("layouts.failed");
    assert_eq!(messages[0]["buttons"][0]["id"], "restart");

    // 裝置離線時，排法不受影響
    publish(&mut rig, MIXER, 2);
    assert!(rig.messages("layouts.failed").is_empty());
    rig.status(MIXER, sf_protocol::Connection::Offline);
    assert_eq!(plugin(&mut rig, MIXER)["layouts"]["state"], "loading");
}

#[test]
fn 同時提供排法與樣式_各自回報_一種不能用時另一種照常() {
    let mut rig = Rig::new();
    let both = PluginInfo {
        provides: vec![Ability::Layouts, Ability::Styles],
        ..studio()
    };
    install(&mut rig, both);
    rig.send(rig.window, "plugin.enable", json!({ "id": STUDIO }));
    publish(&mut rig, STUDIO, 1);
    let outputs = rig
        .api
        .set_module(STUDIO, Ability::Styles, ModuleFile::Ready(2), rig.time);
    rig.perform(outputs);

    let grid = json!([{ "id": format!("{STUDIO}/grid"), "name": { "en": "Grid" } }]);
    rig.run("page.module", report(STUDIO, 1, grid));
    let failed = json!({ "plugin": STUDIO, "ability": "styles", "load": 2, "items": null });
    rig.run("page.module", failed);
    let view = plugin(&mut rig, STUDIO);
    assert_eq!(view["layouts"]["state"], "ready");
    assert_eq!(view["styles"]["problem"], "invalid");
    assert_eq!(view["state"], "failed");
    assert!(rig.messages("layouts.failed").is_empty());
    let messages = rig.messages("styles.failed");
    assert_eq!(messages[0]["buttons"][0]["id"], "restart");
}

#[test]
fn 先不載入的插件_依原因各合成一則說明_外部連線不能再試一次() {
    let mut rig = Rig::new();
    let other = "com.example.other";
    let withheld = [
        (STUDIO, ModuleProblem::Stuck),
        (other, ModuleProblem::Skipped),
    ];
    for (id, problem) in withheld {
        let provides = vec![Ability::Layouts, Ability::Styles];
        let info = PluginInfo {
            id: id.to_owned(),
            provides: provides.clone(),
            ..studio()
        };
        install(&mut rig, info);
        rig.send(rig.window, "plugin.enable", json!({ "id": id }));
        for ability in provides {
            let file = ModuleFile::Failed(problem);
            let outputs = rig.api.set_module(id, ability, file, rig.time);
            rig.perform(outputs);
        }
    }
    assert!(rig.messages("layouts.failed").is_empty());
    let messages = rig.messages("views.withheld");
    let reasons: Vec<_> = messages.iter().map(|it| &it["body"]["key"]).collect();
    assert_eq!(reasons, ["views.withheld.stuck", "views.withheld.skipped"]);
    // 兩種能力寫在同一個插件底下
    assert_eq!(messages[0]["items"][0]["body"].as_array().unwrap().len(), 2);

    let press = json!({ "id": messages[0]["id"], "button": "tryViews" });
    let ai = rig.ai();
    let denied = rig.call(ai, "message.act", press);
    assert!(denied.is_err());

    // 其中一種載入後，說明跟著減少
    publish(&mut rig, STUDIO, 1);
    let left = rig.messages("views.withheld");
    let stuck = left
        .iter()
        .find(|it| it["body"]["key"] == "views.withheld.stuck");
    assert_eq!(
        stuck.unwrap()["items"][0]["body"].as_array().unwrap().len(),
        1
    );
}
