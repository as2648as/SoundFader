//! 插件提供的排法：檔案只在使用中時開放給畫面，壞掉時不影響裝置。
#![allow(non_snake_case)]

mod support;

use std::fs;

use serde_json::{Value as Json, json};
use support::*;

const ROUTES: usize = 2;

fn layouts<'a>(app: &'a App, plugin: &str) -> &'a Json {
    &app.state["plugins"][plugin]["layouts"]
}

/// 目前開放的內容。
fn served(app: &App, plugin: &str) -> Option<String> {
    app.module(plugin, &layouts(app, plugin)["load"])
}

/// 0.1.0 存的設定檔：沒有排法，也不知道有內建的排法插件。
fn old_settings(columns: Json) -> Json {
    json!({
        "version": 1,
        "settings": {
            "firstRun": true, "language": "zh-TW", "view": "overview", "columns": columns,
            "directions": { "single": "vertical", "overview": "horizontal" },
            "heights": { "vertical": 240, "horizontal": null }, "align": "left",
        },
        "plugins": [MATRIX, WINDOWS], "approved": {}, "configured": {}, "access": { "ai": "view" },
        "updates": { "mode": "off" },
    })
}

#[test]
fn 更新前的設定檔_啟用內建排法並轉換每列幾組_停用後重開仍是停用() {
    let world = World::new("layouts-upgrade");
    let write = |columns: Json| {
        fs::create_dir_all(world.dir.join("data")).unwrap();
        let settings = old_settings(columns).to_string();
        fs::write(world.dir.join("data/settings.json"), settings).unwrap();
    };
    write(json!(3));
    let mut app = world.open();
    app.until_ready(ROUTES);
    let settings = &app.state["settings"];
    assert_eq!(settings["layout"], "soundfader.layouts/pack");
    let options = json!({ "soundfader.layouts/pack": { "columns": "3" } });
    assert_eq!(settings["layoutOptions"], options);
    assert_eq!(settings["heights"]["vertical"], 240);
    assert_eq!(app.state["access"]["ai"], "view");
    assert_eq!(app.state["plugins"][LAYOUTS]["enabled"], true);
    app.run("plugin.disable", json!({ "id": LAYOUTS }));
    app.close();
    let mut app = world.open();
    app.until_ready(ROUTES);
    assert_eq!(app.state["plugins"][LAYOUTS]["enabled"], false);
    assert_eq!(app.state["settings"]["layoutOptions"], options);
    app.close();

    write(Json::Null);
    let app = world.open();
    assert_eq!(app.state["settings"]["layout"], "soundfader.layouts/fill");
    assert_eq!(app.state["settings"]["layoutOptions"], json!({}));
    app.close();
    world.assert_no_writes();
}

#[test]
fn 內建排法_使用中才開放檔案_每次啟用的編號都不同() {
    let world = World::new("layouts-builtin");
    let mut app = world.open();
    let first = layouts(&app, LAYOUTS)["load"].clone();
    assert_eq!(served(&app, LAYOUTS).as_deref(), Some("export default []"));
    // 裝置插件沒有檔案可以拿
    assert_eq!(app.module(MATRIX, &first), None);
    assert_eq!(app.state["plugins"][MATRIX]["layouts"], Json::Null);

    app.run("plugin.disable", json!({ "id": LAYOUTS }));
    assert_eq!(app.module(LAYOUTS, &first), None);
    assert_eq!(layouts(&app, LAYOUTS)["state"], "disabled");
    app.run("plugin.enable", json!({ "id": LAYOUTS }));
    assert_ne!(layouts(&app, LAYOUTS)["load"], first);
    assert!(served(&app, LAYOUTS).is_some());
    // 舊的網址不能再用
    assert_eq!(app.module(LAYOUTS, &first), None);
    app.close();
}

#[test]
fn 內建排法的檔案不見_標成失敗_修好後重新啟動就能用() {
    let world = World::new("layouts-missing");
    let script = world.plugin("layouts").join("layouts.js");
    fs::remove_file(&script).unwrap();
    let mut app = world.open();
    app.until(|state| state["plugins"][LAYOUTS]["state"] == "failed");
    app.until_ready(ROUTES);

    fs::write(script, "export default [1]").unwrap();
    app.run("plugin.restart", json!({ "id": LAYOUTS }));
    assert_eq!(app.state["plugins"][LAYOUTS]["state"], "active");
    assert_eq!(served(&app, LAYOUTS).as_deref(), Some("export default [1]"));
    assert!(entries(&app.state, "messages").is_empty());
    app.close();
}
