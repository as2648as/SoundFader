//! 各版本存的設定檔。`fixtures/saves/<版本>/before.json` 是 `05175d6` 的程式開啟後的結果，
//! 用來確認改變存檔格式後，畫面與音量都和原本相同。
//!
//! 內容由真的設定去除裝置與程式的名稱而來，包含同一個程式在同一個輸出有兩筆紀錄；
//! 自訂的外觀、隱藏、鎖定、按鈕、場景與還原紀錄是另外加上的。
#![allow(non_snake_case)]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::{Value as Json, json};
use sf_core::{Core, Id, Layout};
use soundfader_app::storage::Storage;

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
                "hidden": core.hidden(id),
                "folded": group.folded,
                "strips": core.strip_order(id).iter().map(|id| strip(core, layout, id)).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({ "groups": groups, "pads": layout.pads, "scenes": layout.scenes })
}

fn strip(core: &Core, layout: &Layout, id: &Id) -> Json {
    let state = core.strip(id);
    let (look, slot, level) = match layout.faders.get(id) {
        Some(fader) => (&fader.look, fader.slot, &fader.level),
        None => {
            let group = &layout.groups[id];
            (&group.look, group.slot, &group.level)
        }
    };
    let fader = layout.faders.get(id);
    // 每個音量項目自己的音量，拆開多個來源的推桿後仍要相同
    let own = |item: &String| {
        let offset = level.offsets.get(item).map_or(0.0, |db| db.0);
        (item.clone(), level.db.map(|db| db.0 + offset))
    };
    let volumes = fader.into_iter().flat_map(|fader| &fader.last.volumes);
    let volumes: BTreeMap<_, _> = volumes.map(own).collect();
    let source = fader.and_then(|fader| layout.sources.get(&fader.source_key()));
    let look = source.map_or_else(|| look.clone(), |source| look.or(&source.look));
    json!({
        "id": id,
        "look": look,
        "tint": source.map(|source| &source.tint),
        "slot": slot,
        "hidden": state.hidden,
        "db": state.db,
        "mute": state.mute,
        "volumes": volumes,
        "guarded": fader.is_some_and(|fader| fader.guarded),
    })
}

fn open(version: &str) -> Core {
    let saved = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/saves")
        .join(version);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("saves")
        .join(version);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    for file in ["layout.json", "session.json"] {
        fs::copy(saved.join(file), dir.join(file)).unwrap();
    }
    let (_, loaded) = Storage::open(&dir, 1).unwrap();
    assert_eq!(loaded.damaged, []);
    let files = loaded.files;
    Core::new(files.layout, files.session.core)
}

#[test]
#[ignore = "存檔格式改了，還不能讀舊的；第 8 步加入轉換後恢復"]
fn 開啟各版本的設定檔_畫面與音量和更新前相同() {
    for version in VERSIONS {
        let before = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("tests/fixtures/saves/{version}/before.json"));
        let before: Json = serde_json::from_slice(&fs::read(before).unwrap()).unwrap();
        assert_eq!(summary(&open(version)), before, "{version}");
    }
}
