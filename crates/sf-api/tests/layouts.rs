//! 插件提供的排法：狀態、清單與失敗時的處理。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_api::PluginInfo;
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
        provides: vec![Ability::Layouts],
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
