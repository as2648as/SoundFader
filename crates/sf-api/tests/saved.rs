//! 舊版存的 `settings.json`：三個版本實際的格式，轉換後使用者看到的設定不變。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::{Files, SettingsFile, show_opened};
use support::*;

/// 每次修改格式時，比對整份內容，才看得出有沒有遺漏。
fn converts(old: &str, expected: &str) {
    let expected: Json = serde_json::from_str(expected).unwrap();
    let mut settings = SettingsFile::read(old.as_bytes()).unwrap();
    for _ in 0..2 {
        let rig = Rig::open(Files {
            settings,
            ..Files::default()
        });
        let mut file = rig.api.settings_file();
        // 測試的插件和正式版不同
        file.known = None;
        let json = serde_json::to_value(&file).unwrap();
        assert_eq!(json, expected);
        // 再讀一次不會又轉換
        settings = SettingsFile::read(json.to_string().as_bytes()).unwrap();
        assert!(!settings.is_converted());
    }
}

#[test]
fn 第一次使用_關閉視窗時直接結束() {
    let settings = Rig::new().state()["settings"].clone();
    assert_eq!(settings["closeToTray"], false);
}

#[test]
fn 由0_1_0開啟_設定相同() {
    converts(
        include_str!("fixtures/settings/0.1.0.json"),
        include_str!("fixtures/settings/0.1.0.converted.json"),
    );
}

#[test]
fn 由改成排法的開發版開啟_設定相同() {
    converts(
        include_str!("fixtures/settings/e422279.json"),
        include_str!("fixtures/settings/e422279.converted.json"),
    );
}

#[test]
fn 由改格式前的最後一版開啟_設定相同() {
    converts(
        include_str!("fixtures/settings/05175d6.json"),
        include_str!("fixtures/settings/05175d6.converted.json"),
    );
}

/// 清單替同時顯示的輸出存的內容。
fn opened(rig: &mut Rig) -> Json {
    let mut layout = rig.api.layout().clone();
    show_opened(&mut layout);
    let shared = layout.layout_shared.get("soundfader.layouts/list");
    shared.map_or(Json::Null, |it| it["open"].clone())
}

#[test]
fn 由收合側欄轉換_清單同時顯示原本展開的輸出_全部收合時不記() {
    let mut rig = Rig::new();
    rig.start(MIXER);
    rig.add("music", "main");
    rig.add("music", "phones");
    let (main, phones) = (rig.group("main"), rig.group("phones"));
    assert_eq!(opened(&mut rig), json!([main, phones]));

    let fold = |id: &str| json!({ "id": id, "folded": true });
    rig.run("group.update", fold(&main));
    assert_eq!(opened(&mut rig), json!([phones]));
    rig.run("group.update", fold(&phones));
    assert_eq!(opened(&mut rig), Json::Null);
}

#[test]
fn 只有正在用收合側欄的存檔_才要顯示原本展開的輸出() {
    let read = |version: u32, layout: &str| {
        let file =
            json!({ "version": version, "settings": { "layout": layout, "pinnedLayouts": [] } });
        SettingsFile::read(file.to_string().as_bytes()).unwrap()
    };
    assert!(read(1, "soundfader.layouts/side").was_side);
    assert!(read(1, "soundfader.layouts/rail").was_side);
    assert!(!read(1, "soundfader.layouts/fill").was_side);
    assert!(!read(2, "soundfader.layouts/list").was_side);
}
