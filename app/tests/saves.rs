//! 各版本存的設定檔。`fixtures/saves/<版本>/before.json` 是 `05175d6` 的程式開啟後的結果，
//! 用來確認轉換存檔格式後，畫面與音量都和原本相同。
//!
//! 內容由真的設定去除裝置與程式的名稱而來，包含同一個程式在同一個輸出有兩筆紀錄；
//! 自訂的外觀、隱藏、鎖定、按鈕、場景與還原紀錄是另外加上的。
#![allow(non_snake_case)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value as Json, json};
use sf_core::{Core, Id, Layout, Screen};
use soundfader_app::storage::{Content, Converted, Loaded, Storage};

const VERSIONS: [&str; 3] = ["0.1.0", "e422279", "05175d6"];

/// 還沒連上任何軟體時的樣子，和存檔的結構無關。
fn summary(core: &Core) -> Json {
    let layout = core.layout();
    let groups: Vec<Json> = layout
        .group_order
        .iter()
        .map(|id| {
            let group = &layout.groups[id];
            json!({
                "id": id,
                "plugin": group.plugin,
                "code": group.last.id,
                "name": group.name,
                "hidden": core.is_group_hidden(id, Screen::Main),
                "folded": group.seen.main.folded,
                "strips": core.strip_order(id, Screen::Main).iter().map(|id| strip(core, layout, id)).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({ "groups": groups })
}

fn strip(core: &Core, layout: &Layout, id: &Id) -> Json {
    let state = core.strip(id);
    let fader = &layout.faders[id];
    let level = &fader.level;
    // 每個音量項目自己的音量，拆開多個來源的推桿後仍要相同
    let own = |item: &String| {
        let offset = level.offsets.get(item).map_or(0.0, |db| db.0);
        (item.clone(), level.db.map(|db| db.0 + offset))
    };
    let volumes: BTreeMap<_, _> = fader.last.volumes.iter().map(own).collect();
    let source = fader.source_key();
    let source = source.and_then(|key| layout.sources.get(&key));
    let look = source.map_or_else(|| fader.look.clone(), |source| fader.look.or(&source.look));
    json!({
        "id": id,
        "look": look,
        "tint": source.map(|source| &source.tint),
        "slot": fader.slot,
        "hidden": core.hidden(id, Screen::Main),
        "db": state.db,
        "mute": state.mute,
        "volumes": volumes,
        "guarded": fader.guarded,
    })
}

fn open(version: &str) -> Core {
    let (_, loaded) = load(version);
    let files = loaded.files;
    Core::new(files.layout, files.session.core)
}

fn load(version: &str) -> (PathBuf, Loaded) {
    let dir = copy("opened", version);
    let (_, loaded) = Storage::open(&dir, 1).unwrap();
    assert_eq!(loaded.damaged, []);
    (dir, loaded)
}

/// 每個測試用自己的副本。
fn copy(test: &str, version: &str) -> PathBuf {
    let saved = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/saves")
        .join(version);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("saves")
        .join(test)
        .join(version);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    for file in ["layout.json", "session.json"] {
        fs::copy(saved.join(file), dir.join(file)).unwrap();
    }
    fs::write(dir.join("settings.json"), SETTINGS).unwrap();
    dir
}

const SETTINGS: &str = r#"{"version":1,"settings":{},"plugins":["soundfader.matrix"]}"#;

fn on_disk(dir: &Path, name: &str) -> Json {
    serde_json::from_slice(&fs::read(dir.join(name)).unwrap()).unwrap()
}

#[test]
fn 開啟舊版的設定檔_只轉換一次_轉換前的檔案一直保留() {
    for version in VERSIONS {
        let dir = copy("once", version);
        let old = fs::read(dir.join("layout.json")).unwrap();
        let (_, first) = Storage::open(&dir, 1).unwrap();
        for (name, current) in [
            ("layout.json", 2),
            ("session.json", 2),
            ("settings.json", 3),
        ] {
            assert_eq!(on_disk(&dir, name)["version"], current, "{version} {name}");
        }
        for time in 2..=9 {
            let (mut storage, loaded) = Storage::open(&dir, time).unwrap();
            assert_eq!(loaded.unsaved, []);
            assert_eq!(loaded.converted, Converted::default());
            let mut layout = loaded.files.layout;
            if time == 2 {
                assert_eq!(layout, first.files.layout);
                assert_eq!(loaded.files.session, first.files.session);
            }
            layout.next_id += 1;
            storage.write(&Content::layout(&layout).unwrap()).unwrap();
        }
        assert_eq!(fs::read(dir.join("backups/layout.1.json")).unwrap(), old);
        assert_eq!(
            fs::read_to_string(dir.join("backups/settings.1.json")).unwrap(),
            SETTINGS
        );
    }
}

/// 用同名的資料夾擋住暫存檔，和磁碟滿了的結果相同。
#[test]
fn 轉換時任何一個檔案寫不進去_下次開啟的結果相同() {
    // 收合側欄換成清單時，版面也要跟著改，不能只做一半
    const SIDE: &str = r#"{"version":1,"settings":{"layout":"soundfader.layouts/side","pinnedLayouts":[]},"plugins":["soundfader.matrix"]}"#;
    let whole = copy("whole", "0.1.0");
    fs::write(whole.join("settings.json"), SIDE).unwrap();
    let expected = Storage::open(&whole, 1).unwrap().1.files;
    let shown = &expected.layout.saved.main.layout_shared["soundfader.layouts/list"]["open"];
    assert!(shown.as_array().unwrap().contains(&json!("g29")));
    for name in ["session", "settings", "layout"] {
        let dir = copy(name, "0.1.0");
        let old = fs::read(dir.join("layout.json")).unwrap();
        let blocked = dir.join(format!("{name}.json.tmp"));
        fs::write(dir.join("settings.json"), SIDE).unwrap();
        fs::create_dir(&blocked).unwrap();
        let (mut storage, loaded) = Storage::open(&dir, 1).unwrap();
        assert_eq!(loaded.files.layout, expected.layout, "{name}");
        assert!(loaded.unsaved.contains(&sf_api::File::Layout));
        // 其他檔案還沒寫好時，不能先寫版面
        let layout = Content::layout(&loaded.files.layout).unwrap();
        assert!(storage.write(&layout).is_err());
        assert_eq!(fs::read(dir.join("layout.json")).unwrap(), old);
        drop(storage);

        fs::remove_dir(&blocked).unwrap();
        let (_, loaded) = Storage::open(&dir, 2).unwrap();
        assert_eq!(loaded.damaged, [], "{name}");
        assert_eq!(loaded.files.layout, expected.layout, "{name}");
        assert_eq!(loaded.files.session, expected.session, "{name}");
        assert_eq!(loaded.files.settings, expected.settings, "{name}");
        assert_eq!(on_disk(&dir, "layout.json")["version"], 2);
    }
}

#[test]
fn 轉換前的檔案沒辦法備份時_不蓋掉它() {
    let dir = copy("no-backup", "0.1.0");
    let old = fs::read(dir.join("layout.json")).unwrap();
    fs::create_dir_all(dir.join("backups/layout.1.json.tmp")).unwrap();
    let (mut storage, loaded) = Storage::open(&dir, 1).unwrap();
    assert_eq!(fs::read(dir.join("layout.json")).unwrap(), old);
    fs::remove_dir(dir.join("backups/layout.1.json.tmp")).unwrap();
    storage
        .write(&Content::layout(&loaded.files.layout).unwrap())
        .unwrap();
    assert_eq!(fs::read(dir.join("backups/layout.1.json")).unwrap(), old);
}

#[test]
fn 舊的版面損壞_用舊的備份轉換_原檔另外保留() {
    let dir = copy("damaged", "0.1.0");
    let old = fs::read(dir.join("layout.json")).unwrap();
    let expected = Storage::open(&copy("undamaged", "0.1.0"), 1)
        .unwrap()
        .1
        .files
        .layout;
    fs::create_dir_all(dir.join("backups")).unwrap();
    fs::write(dir.join("backups/layout.1.json"), &old).unwrap();
    fs::write(dir.join("layout.json"), &old[..old.len() / 2]).unwrap();
    let (_, loaded) = Storage::open(&dir, 5).unwrap();
    assert!(
        loaded
            .damaged
            .iter()
            .any(|it| it.file == "layout.json" && it.restored)
    );
    assert_eq!(loaded.files.layout, expected);
    assert!(dir.join("layout.damaged-5.json").exists());
    assert_eq!(fs::read(dir.join("backups/layout.1.json")).unwrap(), old);
}

#[test]
fn 舊的還原紀錄損壞_版面照常轉換() {
    let dir = copy("damaged-session", "05175d6");
    fs::write(dir.join("session.json"), b"{").unwrap();
    let (_, loaded) = Storage::open(&dir, 5).unwrap();
    assert_eq!(loaded.damaged.len(), 1);
    assert_eq!(loaded.files.session.core, sf_core::Session::default());
    assert_eq!(on_disk(&dir, "layout.json")["version"], 2);
}

/// 真的設定裡同一個程式在同一個輸出有兩筆紀錄；每一筆的音量、靜音與獨奏紀錄都要對得上插件的新代號。
#[test]
fn 同一個程式的兩筆舊紀錄_合成一筆_位置與名稱是畫面上的那一筆() {
    let (_, loaded) = load("05175d6");
    let layout = &loaded.files.layout;
    let mut seen = std::collections::BTreeSet::new();
    for fader in layout.faders.values() {
        assert!(seen.insert((&fader.plugin, &fader.group, &fader.source)));
    }
    for gone in ["f11", "f16", "f20", "f26", "f6", "f8"] {
        assert!(!layout.faders.contains_key(gone), "{gone}");
    }
    let look = |id: &str| {
        let fader = &layout.faders[id];
        fader
            .look
            .or(&layout.sources[&fader.source_key().unwrap()].look)
    };
    assert_eq!(look("f10").name.as_deref(), Some("通訊軟體"));
    assert_eq!(look("f13").name.as_deref(), Some("瀏覽器"));
    assert_eq!(look("f14").name.as_deref(), Some("瀏覽器 (第二個裝置)"));
    // 沒有自己名稱的那一支跟著主要的
    assert_eq!(look("f15").name.as_deref(), Some("瀏覽器"));
    assert_eq!(layout.faders["f13"].level.db.unwrap().0, -5.0);
    for id in ["f17", "f18", "f19"] {
        assert_eq!(layout.faders[id].seen.main.shown, Some(false), "{id}");
    }
    let item = &loaded.files.session.core.restore;
    let item = item
        .iter()
        .find(|it| it.item.plugin == "soundfader.windows")
        .unwrap();
    assert_eq!(layout.faders["f10"].last.mutes.first(), Some(&item.item.id));
}

#[test]
fn 開啟各版本的設定檔_畫面與音量和更新前相同() {
    for version in VERSIONS {
        let before = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("tests/fixtures/saves/{version}/before.json"));
        let mut before: Json = serde_json::from_slice(&fs::read(before).unwrap()).unwrap();
        // 按鈕與場景的格式不同，另外比對
        for name in ["pads", "scenes"] {
            before.as_object_mut().unwrap().remove(name);
        }
        let mut after = summary(&open(version));
        align(&mut before, &mut after);
        let mut changed = Vec::new();
        differences("", &before, &after, &mut changed);
        assert!(changed.is_empty(), "{version}\n{}", changed.join("\n"));
    }
}

/// 去掉預期的差別：控制好幾個來源的推桿拆開後多出來的，以及以前離線時不算的總輸出。
fn align(before: &mut Json, after: &mut Json) {
    let groups = |state: &mut Json| state["groups"].as_array_mut().unwrap().clone();
    let (mut old, mut new) = (groups(before), groups(after));
    for (old, new) in old.iter_mut().zip(&mut new) {
        let volumes = |group: &Json| {
            let strips = group["strips"].as_array().unwrap().iter();
            let items = strips.filter(|strip| strip["id"] != group["id"]);
            let items = items.flat_map(|strip| strip["volumes"].as_object().unwrap().clone());
            items.collect::<serde_json::Map<_, _>>()
        };
        // 每個項目的音量都要相同，不論現在屬於哪一支
        let all = [volumes(old), volumes(new)];
        let ids: Vec<Json> = old["strips"]
            .as_array()
            .unwrap()
            .iter()
            .map(|it| it["id"].clone())
            .collect();
        new["strips"]
            .as_array_mut()
            .unwrap()
            .retain(|strip| ids.contains(&strip["id"]));
        for (group, volumes) in [&mut *old, &mut *new].into_iter().zip(all) {
            let id = group["id"].clone();
            for strip in group["strips"].as_array_mut().unwrap() {
                strip["volumes"] = Json::Null;
                if strip["id"] == id {
                    strip["hidden"] = Json::Null;
                    if strip["mute"] == false {
                        strip["mute"] = Json::Null;
                    }
                }
            }
            group["volumes"] = volumes.into();
        }
    }
    before["groups"] = old.into();
    after["groups"] = new.into();
}

/// 只列出不同的欄位，整份內容太長，看不出差在哪裡。
fn differences(path: &str, before: &Json, after: &Json, changed: &mut Vec<String>) {
    match (before, after) {
        (Json::Object(a), Json::Object(b)) if a.keys().eq(b.keys()) => {
            for (name, value) in a {
                differences(&format!("{path}.{name}"), value, &b[name], changed);
            }
        }
        (Json::Array(a), Json::Array(b)) if a.len() == b.len() => {
            for (index, (a, b)) in a.iter().zip(b).enumerate() {
                differences(&format!("{path}[{index}]"), a, b, changed);
            }
        }
        _ if before != after => changed.push(format!("{path}：{before} → {after}")),
        _ => {}
    }
}
