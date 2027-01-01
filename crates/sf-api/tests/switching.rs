//! 切換排法與樣式：用過的恢復上次的選項，第一次用的沿用切換前相同的選項。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::{ErrorCode, ModuleFile, PluginInfo};
use sf_protocol::Ability;
use support::*;

const BASE: &str = "test.base";
const EXTRA: &str = "com.example.extra";

fn info(id: &str, builtin: bool) -> PluginInfo {
    PluginInfo {
        id: id.to_owned(),
        name: id.into(),
        version: "1.0.0".to_owned(),
        builtin,
        order: 0,
        provides: vec![Ability::Layouts, Ability::Styles],
        detect: Vec::new(),
    }
}

fn install(rig: &mut Rig, plugin: PluginInfo) {
    let outputs = rig.api.install(plugin, rig.time);
    rig.perform(outputs);
}

/// 主程式提供檔案，畫面回報裡面有什麼。排法與樣式的宣告相同，才能確認是同一條規則。
fn load(rig: &mut Rig, plugin: &str, number: u64, items: &Json) {
    for (ability, name) in [(Ability::Layouts, "layouts"), (Ability::Styles, "styles")] {
        let file = ModuleFile::Ready(number);
        let outputs = rig.api.set_module(plugin, ability, file, rig.time);
        rig.perform(outputs);
        let report = json!({ "plugin": plugin, "ability": name, "load": number, "items": items });
        rig.run("page.module", report);
    }
}

fn enable(rig: &mut Rig, id: &str) {
    rig.send(rig.window, "plugin.enable", json!({ "id": id }));
}

fn direction(default: &str) -> Json {
    let item = |id: &str| json!({ "id": id, "name": id });
    json!({ "id": "direction", "name": "Direction", "type": "choice", "default": default,
            "items": [item("vertical"), item("horizontal")] })
}

fn height(max: u32) -> Json {
    json!({ "id": "height", "name": "Height", "type": "number", "min": 50, "max": max, "default": 100 })
}

fn item(id: &str, options: &[Json]) -> Json {
    json!({ "id": id, "name": { "en": id }, "options": options })
}

/// `tall` 預設直向，`wide` 預設橫向而且比較矮，`plain` 沒有選項。
fn rig() -> Rig {
    let mut rig = Rig::new();
    install(&mut rig, info(BASE, true));
    enable(&mut rig, BASE);
    let own = json!({ "id": "own", "name": "Own", "type": "switch", "default": false });
    let items = json!([
        item("test.base/tall", &[direction("vertical"), height(600), own]),
        item("test.base/wide", &[direction("horizontal"), height(200)]),
        item("test.base/plain", &[]),
    ]);
    load(&mut rig, BASE, 1, &items);
    rig.run(
        "settings.update",
        json!({ "layout": "test.base/tall", "style": "test.base/tall" }),
    );
    rig
}

/// 兩種能力用同樣的步驟：選擇的欄位、選項的欄位。
const KINDS: [(&str, &str); 2] = [("layout", "layoutOptions"), ("style", "styleOptions")];

fn choose(rig: &mut Rig, kind: &str, id: &str) {
    rig.run("settings.update", json!({ (kind): id }));
}

fn set(rig: &mut Rig, options: &str, id: &str, values: Json) {
    rig.run("settings.update", json!({ (options): { (id): values } }));
}

fn saved(rig: &mut Rig, options: &str, id: &str) -> Json {
    rig.state()["settings"][options][id].clone()
}

#[test]
fn 第一次用_沿用相同的選項_包含沒改過的預設值_不接受的用預設值() {
    for (kind, options) in KINDS {
        let mut rig = rig();
        set(
            &mut rig,
            options,
            "test.base/tall",
            json!({ "own": true, "height": 150 }),
        );
        choose(&mut rig, kind, "test.base/wide");
        // 沒改過的直向也要沿用，因為 `wide` 預設是橫向
        let taken = json!({ "direction": "vertical", "height": 150 });
        assert_eq!(saved(&mut rig, options, "test.base/wide"), taken, "{kind}");

        let mut rig = self::rig();
        set(
            &mut rig,
            options,
            "test.base/tall",
            json!({ "height": 500 }),
        );
        choose(&mut rig, kind, "test.base/wide");
        let taken = json!({ "direction": "vertical" });
        assert_eq!(saved(&mut rig, options, "test.base/wide"), taken, "{kind}");
    }
}

#[test]
fn 用過的_恢復上次的選項_沒有改過選項也算用過() {
    for (kind, options) in KINDS {
        let mut rig = rig();
        choose(&mut rig, kind, "test.base/wide");
        set(
            &mut rig,
            options,
            "test.base/wide",
            json!({ "direction": "horizontal", "height": 180 }),
        );
        choose(&mut rig, kind, "test.base/tall");
        assert_eq!(
            saved(&mut rig, options, "test.base/tall"),
            json!({}),
            "{kind}"
        );
        choose(&mut rig, kind, "test.base/wide");
        let own = json!({ "direction": "horizontal", "height": 180 });
        assert_eq!(saved(&mut rig, options, "test.base/wide"), own, "{kind}");
    }
}

#[test]
fn 還原預設值_只清空這一種_再切換回來不會又沿用() {
    for (kind, options) in KINDS {
        let mut rig = rig();
        set(
            &mut rig,
            options,
            "test.base/tall",
            json!({ "height": 150 }),
        );
        choose(&mut rig, kind, "test.base/wide");
        rig.run(
            "settings.update",
            json!({ (options): { "test.base/wide": null } }),
        );
        assert_eq!(
            saved(&mut rig, options, "test.base/wide"),
            json!({}),
            "{kind}"
        );
        choose(&mut rig, kind, "test.base/tall");
        choose(&mut rig, kind, "test.base/wide");
        assert_eq!(
            saved(&mut rig, options, "test.base/wide"),
            json!({}),
            "{kind}"
        );
        let kept = json!({ "height": 150 });
        assert_eq!(saved(&mut rig, options, "test.base/tall"), kept, "{kind}");
    }
}

#[test]
fn 沒有相同的選項_全部用預設值_同時改的選項優先() {
    for (kind, options) in KINDS {
        let mut rig = rig();
        choose(&mut rig, kind, "test.base/plain");
        choose(&mut rig, kind, "test.base/wide");
        assert_eq!(
            saved(&mut rig, options, "test.base/wide"),
            json!({}),
            "{kind}"
        );

        let mut rig = self::rig();
        let change = json!({ (kind): "test.base/wide", (options): { "test.base/wide": { "direction": "horizontal" } } });
        rig.run("settings.update", change);
        let own = json!({ "direction": "horizontal" });
        assert_eq!(saved(&mut rig, options, "test.base/wide"), own, "{kind}");
    }
}

#[test]
fn AI切換後復原_選擇與沿用的選項一起退回() {
    for (kind, options) in KINDS {
        let mut rig = rig();
        set(
            &mut rig,
            options,
            "test.base/tall",
            json!({ "height": 150 }),
        );
        let before = rig.state()["settings"].clone();
        let ai = rig.ai();
        let change = json!({ (kind): "test.base/wide" });
        let pending = rig.call(ai, "settings.update", change).unwrap();
        rig.run(
            "message.act",
            json!({ "id": pending["message"], "button": "accept" }),
        );
        assert_eq!(
            saved(&mut rig, options, "test.base/wide")["height"],
            150,
            "{kind}"
        );
        let applied = rig.messages("change.applied").remove(0);
        rig.run(
            "message.act",
            json!({ "id": applied["id"], "button": "undo" }),
        );
        assert_eq!(rig.state()["settings"], before, "{kind}");
    }
}

#[test]
fn AI還原預設值_說明列出改變的選項() {
    let mut rig = rig();
    set(
        &mut rig,
        "styleOptions",
        "test.base/tall",
        json!({ "height": 150 }),
    );
    let ai = rig.ai();
    let change = json!({ "styleOptions": { "test.base/tall": null } });
    let ops = json!({ "ops": [{ "method": "settings.update", "params": change }] });
    let preview = rig.call(ai, "changes.preview", ops).unwrap();
    let args = &preview["items"][0]["body"][0]["args"];
    let name = &args["name"]["args"];
    assert_eq!(name["of"], json!({ "en": "test.base/tall" }));
    assert_eq!(name["name"], "Height");
    assert_eq!(args["value"]["key"], "field.setting.default");
}

#[test]
fn 推桿或來源單獨指定樣式_從目前的樣式沿用_編輯版面時一次退回() {
    for method in ["fader.update", "source.update"] {
        let mut rig = rig();
        rig.start(MIXER);
        let music = rig.add("music", "main");
        set(
            &mut rig,
            "styleOptions",
            "test.base/tall",
            json!({ "height": 150 }),
        );
        let before = rig.state()["settings"].clone();
        rig.run("edit.begin", json!({}));
        let source = rig.state()["faders"][&music]["source"].clone();
        let id = if method == "source.update" {
            source
        } else {
            json!(music)
        };
        rig.run(method, json!({ "id": id, "style": "test.base/wide" }));
        let taken = json!({ "direction": "vertical", "height": 150 });
        assert_eq!(saved(&mut rig, "styleOptions", "test.base/wide"), taken);
        assert_eq!(rig.state()["settings"]["style"], "test.base/tall");
        rig.run("edit.undo", json!({}));
        assert_eq!(rig.state()["faders"][&music]["style"], Json::Null);
        assert_eq!(rig.state()["settings"], before);
    }
}

#[test]
fn 停用正在使用的外部插件_換回上一個還在的_重新啟用後恢復它的選項() {
    let mut rig = rig();
    install(&mut rig, info(EXTRA, false));
    enable(&mut rig, EXTRA);
    let ours = format!("{EXTRA}/stage");
    let items = json!([item(&ours, &[height(600)])]);
    load(&mut rig, EXTRA, 2, &items);
    for (kind, options) in KINDS {
        choose(&mut rig, kind, "test.base/wide");
        choose(&mut rig, kind, &ours);
        set(&mut rig, options, &ours, json!({ "height": 300 }));
    }
    rig.send(rig.window, "plugin.disable", json!({ "id": EXTRA }));
    for (kind, options) in KINDS {
        assert_eq!(rig.state()["settings"][kind], "test.base/wide");
        assert_eq!(saved(&mut rig, options, &ours), json!({ "height": 300 }));
    }
    enable(&mut rig, EXTRA);
    load(&mut rig, EXTRA, 3, &items);
    for (kind, options) in KINDS {
        assert_eq!(rig.state()["settings"][kind], "test.base/wide");
        choose(&mut rig, kind, &ours);
        assert_eq!(saved(&mut rig, options, &ours), json!({ "height": 300 }));
    }
    // 沒有在用的不受影響
    choose(&mut rig, "layout", "test.base/tall");
    rig.send(rig.window, "plugin.disable", json!({ "id": EXTRA }));
    assert_eq!(rig.state()["settings"]["layout"], "test.base/tall");
}

#[test]
fn 小面板的排法_和主畫面分開選_提供它的插件停用後換回預設的() {
    let mut rig = rig();
    let usual = rig.state()["settings"]["flyout"].clone();
    assert_eq!(usual, "soundfader.layouts/flyout");
    let window = rig.window;
    let error = rig.call(window, "settings.update", json!({ "flyout": "list" }));
    assert_eq!(error.unwrap_err().code, ErrorCode::InvalidParams);

    install(&mut rig, info(EXTRA, false));
    enable(&mut rig, EXTRA);
    let layout = rig.state()["settings"]["layout"].clone();
    rig.run(
        "settings.update",
        json!({ "flyout": format!("{EXTRA}/stage") }),
    );
    let mut rig = rig.reopen();
    assert_eq!(rig.state()["settings"]["flyout"], format!("{EXTRA}/stage"));
    assert_eq!(rig.state()["settings"]["layout"], layout);
    install(&mut rig, info(EXTRA, false));
    rig.send(rig.window, "plugin.disable", json!({ "id": EXTRA }));
    assert_eq!(rig.state()["settings"]["flyout"], usual);
    assert_eq!(rig.state()["settings"]["layout"], layout);
}

#[test]
fn 內建的排法與樣式不能停用_有裝置的內建插件可以() {
    let mut rig = rig();
    let window = rig.window;
    let error = rig.call(window, "plugin.disable", json!({ "id": BASE }));
    assert_eq!(error.unwrap_err().code, ErrorCode::Unsupported);
    assert_eq!(rig.state()["plugins"][BASE]["enabled"], true);
    rig.send(window, "plugin.disable", json!({ "id": MIXER }));
    assert_eq!(rig.state()["plugins"][MIXER]["enabled"], false);
}
