//! 插件提供的排法與推桿樣式：檔案只在使用中時開放給畫面，壞掉時不影響裝置。
#![allow(non_snake_case)]

mod support;

use std::fs;

use serde_json::{Value as Json, json};
use sf_api::ErrorCode;
use support::*;

const ROUTES: usize = 2;
const STUDIO: &str = "com.example.studio";
const OTHER: &str = "com.example.other";

fn layouts<'a>(app: &'a App, plugin: &str) -> &'a Json {
    &app.state["plugins"][plugin]["layouts"]
}

/// 目前開放的內容。
fn served(app: &App, plugin: &str) -> Option<String> {
    app.module(plugin, "layouts", &layouts(app, plugin)["load"])
}

/// 0.1.0 存的設定檔：沒有排法，也不知道有內建的排法插件。
fn old_settings(columns: Json) -> Json {
    json!({
        "version": 1,
        "settings": {
            "firstRun": true, "language": "zh-TW", "view": "overview", "columns": columns,
            "directions": { "single": "vertical", "overview": "horizontal" },
            "heights": { "vertical": 240, "horizontal": null }, "align": "left",
            "faderStyle": "split", "knob": "line",
        },
        "plugins": [MATRIX, WINDOWS], "approved": {}, "configured": {}, "access": { "ai": "view" },
        "updates": { "mode": "off" },
    })
}

#[test]
fn 更新前的設定檔_啟用內建排法並轉換檢視與每列幾組_停用後重開仍是停用() {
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
    let options = settings["layoutOptions"].clone();
    assert_eq!(
        options["soundfader.layouts/pack"],
        json!({ "columns": "3", "direction": "horizontal", "faderAlign": "left", "verticalHeight": 240 })
    );
    assert_eq!(
        options["soundfader.layouts/single"]["direction"],
        "vertical"
    );
    assert_eq!(settings["style"], "soundfader.styles/beside");
    assert_eq!(
        settings["styleOptions"]["soundfader.styles/beside"],
        json!({ "cap": "line" })
    );
    assert_eq!(app.state["plugins"][STYLES]["state"], "active");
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
    app.close();
    world.assert_no_writes();
}

/// 第一次開啟新版時檔案壞掉，要用備份裡的舊設定，而且一樣會轉換。
#[test]
fn 設定檔壞掉而備份是舊格式_用備份轉換_原檔都還在() {
    let world = World::new("layouts-upgrade-damaged");
    let data = world.dir.join("data");
    fs::create_dir_all(data.join("backups")).unwrap();
    let old = old_settings(json!(2)).to_string();
    fs::write(data.join("backups/settings.1.json"), &old).unwrap();
    fs::write(data.join("settings.json"), &old[..old.len() / 2]).unwrap();
    let app = world.open();
    let settings = &app.state["settings"];
    assert_eq!(settings["layout"], "soundfader.layouts/pack");
    let pack = &settings["layoutOptions"]["soundfader.layouts/pack"];
    assert_eq!(pack["columns"], "2");
    assert_eq!(pack["verticalHeight"], 240);
    app.close();
    // 轉換前的內容留在備份，壞掉的檔案也留著
    let kept = |name: &str| {
        let entries = fs::read_dir(data.join(name)).unwrap().flatten();
        let files = entries.map(|entry| fs::read_to_string(entry.path()).unwrap_or_default());
        files.collect::<Vec<_>>()
    };
    assert!(kept("backups").contains(&old));
    assert!(kept("").iter().any(|text| *text == old[..old.len() / 2]));
}

#[test]
fn 內建排法_使用中才開放檔案_每次啟用的編號都不同() {
    let world = World::new("layouts-builtin");
    let mut app = world.open();
    let first = layouts(&app, LAYOUTS)["load"].clone();
    assert_eq!(served(&app, LAYOUTS).as_deref(), Some("export default []"));
    let order = |id: &str| app.state["plugins"][id]["order"].as_u64();
    assert!(order(WINDOWS) < order(MATRIX) && order(MATRIX) < order(LAYOUTS));
    // 裝置插件沒有檔案可以拿
    assert_eq!(app.module(MATRIX, "layouts", &first), None);
    assert_eq!(app.state["plugins"][MATRIX]["layouts"], Json::Null);

    app.run("plugin.disable", json!({ "id": LAYOUTS }));
    assert_eq!(app.module(LAYOUTS, "layouts", &first), None);
    assert_eq!(layouts(&app, LAYOUTS)["state"], "disabled");
    app.run("plugin.enable", json!({ "id": LAYOUTS }));
    assert_ne!(layouts(&app, LAYOUTS)["load"], first);
    assert!(served(&app, LAYOUTS).is_some());
    // 舊的網址不能再用
    assert_eq!(app.module(LAYOUTS, "layouts", &first), None);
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

/// 使用者下載的排法插件，並選它的資料夾加入。
fn add(world: &World, app: &mut App, id: &str, script: &str) {
    let folder = world.dir.join("下載").join(id);
    write_layouts(&folder, id, script);
    *world.chosen.0.lock().unwrap() = Some(folder);
    assert_eq!(app.run("plugin.add", json!({}))["id"], id);
}

/// 畫面載入後回報有一種排法 `grid`。
fn report_grid(app: &mut App, id: &str) {
    let load = layouts(app, id)["load"].clone();
    let items = json!([{ "id": format!("{id}/grid"), "name": { "en": "Grid" } }]);
    let report = json!({ "plugin": id, "ability": "layouts", "load": load, "items": items });
    app.run("page.module", report);
}

fn trial(app: &mut App, id: &str, running: bool) {
    app.run("page.trial", json!({ "plugin": id, "running": running }));
}

/// 加入後的檔案在這裡，原本的資料夾不再使用。
fn installed(world: &World, id: &str) -> std::path::PathBuf {
    world.dir.join("data/plugins").join(id)
}

#[test]
fn 只有排法的外部插件_加入同意使用停用再啟用_設定保留() {
    let world = World::new("layouts-external");
    let mut app = world.open();
    app.until_ready(ROUTES);
    add(&world, &mut app, STUDIO, "studio");
    let view = &app.state["plugins"][STUDIO];
    assert_eq!(view["provides"], json!(["layouts"]));
    assert_eq!(view["state"], "disabled");
    assert_eq!(served(&app, STUDIO), None);

    app.run("plugin.enable", json!({ "id": STUDIO }));
    assert_eq!(app.state["plugins"][STUDIO]["state"], "active");
    assert_eq!(served(&app, STUDIO).as_deref(), Some("studio"));
    report_grid(&mut app, STUDIO);
    let grid = format!("{STUDIO}/grid");
    let group = app.group("Speakers");
    let chosen = json!({ "layout": grid, "layoutOptions": { &grid: { "size": 3 } } });
    app.run("settings.update", chosen);
    let place = json!({ "layout": grid, "data": { &group: { "x": 4 } }, "shared": [1] });
    app.run("group.arrange", place);
    let kept = |app: &App| {
        json!([
            app.state["settings"]["layout"],
            app.state["settings"]["layoutOptions"][&grid],
            app.state["groups"][&group]["layoutData"][&grid],
            app.state["layoutShared"][&grid],
        ])
    };
    let expected = json!([grid, { "size": 3 }, { "x": 4 }, [1]]);
    assert_eq!(kept(&app), expected);

    app.run("plugin.disable", json!({ "id": STUDIO }));
    assert_eq!(served(&app, STUDIO), None);
    assert_eq!(layouts(&app, STUDIO)["items"], json!([]));
    assert_eq!(kept(&app), expected);
    app.close();

    let mut app = world.open();
    app.until_ready(ROUTES);
    assert_eq!(app.state["plugins"][STUDIO]["enabled"], false);
    app.run("plugin.enable", json!({ "id": STUDIO }));
    assert!(served(&app, STUDIO).is_some());
    assert_eq!(kept(&app), expected);
    // 移除後檔案不見，設定仍然留著
    app.run("plugin.remove", json!({ "id": STUDIO }));
    assert_eq!(app.state["plugins"][STUDIO], Json::Null);
    assert!(!installed(&world, STUDIO).exists());
    assert_eq!(kept(&app), expected);
    app.close();
    world.assert_no_writes();
}

#[test]
fn 啟用後檔案改變_畫面只拿得到同意的內容_重新啟動時要再同意() {
    let world = World::new("layouts-changed");
    let mut app = world.open();
    add(&world, &mut app, STUDIO, "同意的");
    app.run("plugin.enable", json!({ "id": STUDIO }));
    let old = layouts(&app, STUDIO)["load"].clone();
    let script = installed(&world, STUDIO).join("layouts.js");

    // 核對之後、載入之前改變
    fs::write(&script, "換掉的").unwrap();
    assert_eq!(served(&app, STUDIO).as_deref(), Some("同意的"));
    app.run("plugin.restart", json!({ "id": STUDIO }));
    app.until(|state| state["plugins"][STUDIO]["enabled"] == false);
    assert_eq!(app.module(STUDIO, "layouts", &old), None);
    assert_eq!(served(&app, STUDIO), None);
    let messages = entries(&app.state, "messages");
    assert!(
        messages
            .iter()
            .any(|message| message["kind"] == "plugin.changed")
    );

    app.run("plugin.enable", json!({ "id": STUDIO }));
    assert_eq!(served(&app, STUDIO).as_deref(), Some("換掉的"));
    app.close();
    // 沒有開啟的期間改變，開啟後也不提供
    fs::write(&script, "又換掉的").unwrap();
    let mut app = world.open();
    app.until(|state| state["plugins"][STUDIO]["enabled"] == false);
    assert_eq!(served(&app, STUDIO), None);
    app.close();
}

#[test]
fn 排法的檔案指到資料夾外_不能加入_加入後改掉也拿不到() {
    let world = World::new("layouts-outside");
    let mut app = world.open();
    let folder = world.dir.join("下載").join(STUDIO);
    write_layouts(&folder, STUDIO, "studio");
    fs::write(folder.join("../secret.js"), "secret").unwrap();
    let manifest = |dir: &std::path::Path, file: &str| {
        let path = dir.join("plugin.json");
        let mut json: Json = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        json["layouts"] = file.into();
        fs::write(path, json.to_string()).unwrap();
    };
    *world.chosen.0.lock().unwrap() = Some(folder.clone());
    let absolute = world.dir.join("下載/secret.js");
    for file in ["../secret.js", absolute.to_str().unwrap(), "none.js"] {
        manifest(&folder, file);
        let refused = app.call("plugin.add", json!({}));
        assert_eq!(refused.unwrap_err().code, ErrorCode::InvalidParams);
    }
    manifest(&folder, "layouts.js");
    app.run("plugin.add", json!({}));

    // 使用者同意的當下就已經指到外面
    let target = installed(&world, STUDIO);
    fs::write(target.join("../secret.js"), "secret").unwrap();
    manifest(&target, "../secret.js");
    app.run("plugin.enable", json!({ "id": STUDIO }));
    assert_eq!(served(&app, STUDIO), None);
    // 網址也不能走到其他檔案
    let load = layouts(&app, LAYOUTS)["load"].clone();
    assert_eq!(
        app.module(&format!("{LAYOUTS}/../{STUDIO}"), "layouts", &load),
        None
    );
    app.close();
}

#[test]
fn 兩個插件有相同的排法代號_停用其中一個不影響另一個() {
    let world = World::new("layouts-same-code");
    let mut app = world.open();
    app.until_ready(ROUTES);
    for id in [STUDIO, OTHER] {
        add(&world, &mut app, id, id);
        app.run("plugin.enable", json!({ "id": id }));
        report_grid(&mut app, id);
    }
    assert_eq!(served(&app, STUDIO).as_deref(), Some(STUDIO));
    assert_eq!(served(&app, OTHER).as_deref(), Some(OTHER));
    let group = app.group("Speakers");
    for (id, x) in [(STUDIO, 1), (OTHER, 2)] {
        let grid = format!("{id}/grid");
        app.run(
            "settings.update",
            json!({ "layoutOptions": { &grid: { "size": x } } }),
        );
        app.run(
            "group.arrange",
            json!({ "layout": grid, "data": { &group: x } }),
        );
    }
    app.run("plugin.disable", json!({ "id": STUDIO }));
    assert_eq!(served(&app, STUDIO), None);
    assert_eq!(served(&app, OTHER).as_deref(), Some(OTHER));
    assert_eq!(
        layouts(&app, OTHER)["items"][0]["id"],
        format!("{OTHER}/grid")
    );
    for (id, x) in [(STUDIO, 1), (OTHER, 2)] {
        let grid = format!("{id}/grid");
        assert_eq!(app.state["settings"]["layoutOptions"][&grid]["size"], x);
        assert_eq!(app.state["groups"][&group]["layoutData"][&grid], x);
    }
    app.close();
}

#[test]
fn 外部排法執行到一半就結束_下次不載入_重新啟動後才再試() {
    let world = World::new("layouts-stuck");
    let mut app = world.open();
    app.until_ready(ROUTES);
    for id in [STUDIO, OTHER] {
        add(&world, &mut app, id, id);
        app.run("plugin.enable", json!({ "id": id }));
    }
    trial(&mut app, OTHER, true);
    trial(&mut app, OTHER, false);
    // 畫面停住時主程式仍在執行，所以設定會照常存檔
    let settings = world.dir.join("data/settings.json");
    app.until(|_| fs::read_to_string(&settings).is_ok_and(|text| text.contains(STUDIO)));
    trial(&mut app, STUDIO, true);
    app.kill();

    for _ in 0..2 {
        let mut app = world.open();
        assert_eq!(layouts(&app, STUDIO)["state"], "failed");
        assert_eq!(layouts(&app, STUDIO)["problem"], "stuck");
        assert_eq!(app.state["plugins"][STUDIO]["state"], "failed");
        assert_eq!(served(&app, STUDIO), None);
        // 其他插件照常使用
        assert!(served(&app, OTHER).is_some());
        app.until_ready(ROUTES);
        // 正常結束也不會自己恢復
        app.close();
    }
    let mut app = world.open();
    app.run("plugin.restart", json!({ "id": STUDIO }));
    assert_eq!(served(&app, STUDIO).as_deref(), Some(STUDIO));
    assert_eq!(app.state["plugins"][STUDIO]["enabled"], true);
    app.close();
    let app = world.open();
    assert!(served(&app, STUDIO).is_some());
    app.close();
}

#[test]
fn 同時提供排法與樣式的外部插件_兩個檔案分開提供_停住後兩個都不載入() {
    let world = World::new("layouts-and-styles");
    let mut app = world.open();
    let folder = world.dir.join("下載").join(STUDIO);
    write_layouts(&folder, STUDIO, "排法");
    fs::write(folder.join("styles.js"), "樣式").unwrap();
    let manifest = folder.join("plugin.json");
    let mut json: Json = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    json["styles"] = "styles.js".into();
    fs::write(&manifest, json.to_string()).unwrap();
    *world.chosen.0.lock().unwrap() = Some(folder);
    app.run("plugin.add", json!({}));
    app.run("plugin.enable", json!({ "id": STUDIO }));

    let styles = |app: &App| {
        let load = &app.state["plugins"][STUDIO]["styles"]["load"];
        app.module(STUDIO, "styles", load)
    };
    assert_eq!(served(&app, STUDIO).as_deref(), Some("排法"));
    assert_eq!(styles(&app).as_deref(), Some("樣式"));
    // 只改樣式也要重新同意
    fs::write(installed(&world, STUDIO).join("styles.js"), "換掉的").unwrap();
    app.run("plugin.restart", json!({ "id": STUDIO }));
    app.until(|state| state["plugins"][STUDIO]["enabled"] == false);
    assert_eq!(styles(&app), None);
    app.run("plugin.enable", json!({ "id": STUDIO }));
    assert_eq!(styles(&app).as_deref(), Some("換掉的"));

    let settings = world.dir.join("data/settings.json");
    app.until(|_| fs::read_to_string(&settings).is_ok_and(|text| text.contains(STUDIO)));
    trial(&mut app, STUDIO, true);
    app.kill();
    let app = world.open();
    for ability in ["layouts", "styles"] {
        let problem = &app.state["plugins"][STUDIO][ability]["problem"];
        assert_eq!(problem, "stuck", "{ability}");
    }
    assert_eq!(styles(&app), None);
    app.close();
}
