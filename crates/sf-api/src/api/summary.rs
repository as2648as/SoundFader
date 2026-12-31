//! 診斷資料用的設定摘要。使用者自己填的文字不列出，也不列出背景圖片的檔名、推桿與按鈕的內容。

use serde_json::{Map, Value as Json, json};
use sf_protocol::{Ability, FieldKind, SettingValue};

use super::Api;
use super::configure::fields;

/// 取代使用者填的文字。
const TEXT: &str = "(文字)";

impl Api {
    pub fn summary(&self) -> Json {
        let mut settings = json!(self.state.settings);
        for (name, ability) in [
            ("layoutOptions", Ability::Layouts),
            ("styleOptions", Ability::Styles),
            ("widgetOptions", Ability::Widgets),
        ] {
            let items = settings[name].as_object_mut().into_iter().flatten();
            for (item, options) in items {
                for (option, value) in options.as_object_mut().into_iter().flatten() {
                    // 停用的排法或樣式不知道選項是哪一種，也當成文字
                    let field = self.state.declared.field(ability, item, option);
                    if value.is_string() && field.is_none_or(|field| is_text(&field.kind)) {
                        *value = json!(TEXT);
                    }
                }
            }
        }
        let layout = self.layout();
        json!({
            "settings": settings,
            "plugins": self.plugins.values().map(|plugin| json!({
                "id": plugin.id,
                "version": plugin.version,
                "enabled": self.enabled.contains(&plugin.id),
                "settings": self.configured_summary(&plugin.id),
            })).collect::<Vec<_>>(),
            "access": self.access,
            "outputs": layout.groups.len(),
            "faders": layout.faders.len(),
            "pads": layout.pads.len(),
        })
    }

    fn configured_summary(&self, plugin: &str) -> Map<String, Json> {
        let form = self.state.core.page(plugin).map(|(_, form)| form);
        let values = self.configured.get(plugin).into_iter().flatten();
        let values = values.map(|(id, value)| {
            let field = form.and_then(|form| fields(form).find(|field| field.id == *id));
            let hides = matches!(value, SettingValue::Text(_))
                && field.is_none_or(|field| is_text(&field.kind));
            let value = if hides { json!(TEXT) } else { json!(value) };
            (id.clone(), value)
        });
        values.collect()
    }
}

fn is_text(kind: &FieldKind) -> bool {
    matches!(kind, FieldKind::Text { .. })
}
