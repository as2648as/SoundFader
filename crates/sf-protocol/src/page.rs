//! 插件的設定頁：要顯示的資訊，以及可以調整的設定。畫面一律由 SoundFader 產生。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Label, NoticeAction, is_default};

/// 設定頁與主畫面要顯示的資訊；再送一次會取代全部內容。離線時要不要清空由插件決定。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Info {
    /// 正在控制的軟體名稱與版本，例如 `Mixer 2.0`
    #[serde(skip_serializing_if = "is_default")]
    pub software: Option<Label>,
    /// 顯示在狀態列的一小段內容，使用者可以關掉
    #[serde(skip_serializing_if = "is_default")]
    pub summary: Option<Box<Summary>>,
    #[serde(skip_serializing_if = "is_default")]
    pub sections: Vec<InfoSection>,
}

/// 狀態列的小工具，畫面由 `SoundFader` 產生。想自己畫時，在 `plugin.json` 寫 `widgets`。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Summary {
    /// 說明這是什麼，例如「取樣率」；使用者選擇要顯示哪些小工具時看到的名稱
    pub name: Label,
    /// 要短，例如 `48 kHz · 1.3 ms`
    pub value: Label,
    /// 16 x 16 的 SVG path，用線條畫
    #[serde(default, skip_serializing_if = "is_default")]
    pub icon: Option<String>,
    /// 滑鼠停在上面時的提示；沒寫時用 `name`
    #[serde(default, skip_serializing_if = "is_default")]
    pub note: Option<Label>,
    /// 按下時要做什麼；沒寫時不能按
    #[serde(default, skip_serializing_if = "is_default")]
    pub action: Option<NoticeAction>,
}

/// 一段資訊。沒有標題的列在「狀態」，有標題的放在頁面最後。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct InfoSection {
    #[serde(default, skip_serializing_if = "is_default")]
    pub title: Option<Label>,
    pub rows: Vec<InfoRow>,
    /// 這一段下方的說明
    #[serde(default, skip_serializing_if = "is_default")]
    pub note: Option<Label>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct InfoRow {
    pub name: Label,
    /// 名稱下方的小字
    #[serde(default, skip_serializing_if = "is_default")]
    pub note: Option<Label>,
    pub value: Label,
    /// 值下方的小字
    #[serde(default, skip_serializing_if = "is_default")]
    pub detail: Option<Label>,
}

/// 可以調整的設定；再送一次會取代全部內容。值由 SoundFader 存檔，並用 `configure` 送給插件。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Form {
    #[serde(skip_serializing_if = "is_default")]
    pub groups: Vec<FieldGroup>,
    /// 用 `run` 執行這個指令時，插件會開啟自己的視窗；不必列在 `list`
    #[serde(skip_serializing_if = "is_default")]
    pub window: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FieldGroup {
    #[serde(default, skip_serializing_if = "is_default")]
    pub title: Option<Label>,
    /// 有寫時整組收在這個按鈕裡，按下後用對話框填寫，按「套用」才一次送出；沒寫時改了就送出
    #[serde(default, skip_serializing_if = "is_default")]
    pub button: Option<Label>,
    pub fields: Vec<Field>,
}

/// 一個設定。裝置的設定頁，以及排法、樣式與小工具的選項都用這種寫法。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Field {
    /// 存檔時使用，所以更新插件後，同一個設定要用同一個代號
    pub id: String,
    pub name: Label,
    #[serde(default, skip_serializing_if = "is_default")]
    pub note: Option<Label>,
    /// 其他設定是這些值時才列出來；沒列出來的仍保留原本的值
    #[serde(default, skip_serializing_if = "is_default")]
    pub when: SettingValues,
    #[serde(flatten)]
    pub kind: FieldKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum FieldKind {
    Switch {
        default: bool,
    },
    Choice {
        default: String,
        items: Vec<FieldChoice>,
    },
    Number {
        default: NumberDefault,
        min: f64,
        max: f64,
        /// 從 `min` 開始，每一格差多少
        #[serde(default = "one", skip_serializing_if = "is_one")]
        step: f64,
        #[serde(default, skip_serializing_if = "is_default")]
        unit: Option<Label>,
        /// 可以改成自動，值是 `auto`；內容是勾選框的文字
        #[serde(default, skip_serializing_if = "is_default")]
        auto: Option<Label>,
    },
    Text {
        default: String,
        /// 最多幾個字
        #[serde(
            rename = "maxLength",
            default = "max_length",
            skip_serializing_if = "is_max_length"
        )]
        max_length: u16,
    },
}

/// 數字的預設值；有 `auto` 時可以是 `auto`。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum NumberDefault {
    Number(f64),
    Auto(Auto),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Auto {
    Auto,
}

const AUTO: &str = "auto";

impl<T: Into<f64>> From<T> for NumberDefault {
    fn from(value: T) -> Self {
        Self::Number(value.into())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FieldChoice {
    pub id: String,
    pub name: Label,
    /// 選中時顯示在下方的說明
    #[serde(default, skip_serializing_if = "is_default")]
    pub note: Option<Label>,
    /// 16 x 16 的 SVG path，用線條畫。每一項都有時，只顯示圖示
    #[serde(default, skip_serializing_if = "is_default")]
    pub icon: Option<String>,
}

fn one() -> f64 {
    1.0
}

fn is_one(value: &f64) -> bool {
    *value == 1.0
}

fn max_length() -> u16 {
    1000
}

fn is_max_length(value: &u16) -> bool {
    *value == max_length()
}

/// 一個設定的值。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum SettingValue {
    Switch(bool),
    Number(f64),
    /// 文字，或選單項目的代號
    Text(String),
}

/// 設定的代號與值。
pub type SettingValues = BTreeMap<String, SettingValue>;

impl Field {
    pub fn default_value(&self) -> SettingValue {
        match &self.kind {
            FieldKind::Switch { default } => SettingValue::Switch(*default),
            FieldKind::Number { default, .. } => match default {
                NumberDefault::Number(number) => SettingValue::Number(*number),
                NumberDefault::Auto(_) => SettingValue::Text(AUTO.to_owned()),
            },
            FieldKind::Choice { default, .. } | FieldKind::Text { default, .. } => {
                SettingValue::Text(default.clone())
            }
        }
    }

    /// 類型與範圍是否正確。
    pub fn accepts(&self, value: &SettingValue) -> bool {
        match (&self.kind, value) {
            (FieldKind::Switch { .. }, SettingValue::Switch(_)) => true,
            (FieldKind::Choice { items, .. }, SettingValue::Text(id)) => {
                items.iter().any(|item| item.id == *id)
            }
            (FieldKind::Number { min, max, step, .. }, SettingValue::Number(number)) => {
                let steps = (number - min) / step;
                (min..=max).contains(&number) && (steps - steps.round()).abs() < 1e-6
            }
            (FieldKind::Number { auto, .. }, SettingValue::Text(text)) => {
                auto.is_some() && text == AUTO
            }
            (FieldKind::Text { max_length, .. }, SettingValue::Text(text)) => {
                text.chars().count() <= usize::from(*max_length)
            }
            _ => false,
        }
    }
}

/// 套用設定。`initialize` 之後一定會先送一次使用者改過的設定，沒改過時是空的；之後改變時再送。
///
/// 每次都是全部的設定：沒寫的用預設值，不認得的略過。不能接受時回覆錯誤並附上原因，
/// 維持原本的設定；第一次就不能接受時用預設值。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Configure {
    pub values: SettingValues,
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    fn number(min: f64, max: f64, step: f64) -> Field {
        Field {
            id: "number".into(),
            name: Label::default(),
            note: None,
            when: SettingValues::new(),
            kind: FieldKind::Number {
                default: min.into(),
                min,
                max,
                step,
                unit: None,
                auto: None,
            },
        }
    }

    #[test]
    fn 數字設定_只接受範圍內且符合間隔的值() {
        let port = number(1.0, 65535.0, 1.0);
        let gain = number(-0.3, 0.6, 0.1);
        for (field, value, accepted) in [
            (&port, 65535.0, true),
            (&port, 0.0, false),
            (&port, 80.5, false),
            (&port, f64::NAN, false),
            (&gain, 0.3, true),
            (&gain, 0.35, false),
        ] {
            assert_eq!(
                field.accepts(&SettingValue::Number(value)),
                accepted,
                "{value}"
            );
        }
        assert!(!port.accepts(&SettingValue::Text("80".into())));
    }

    #[test]
    fn 排法的選項寫法_讀得出自動與條件和各種語言() {
        let field: Field = serde_json::from_value(serde_json::json!({
            "id": "height", "name": { "en": "Height", "zh-TW": "高度" }, "type": "number",
            "min": 80, "max": 600, "step": 1, "unit": "px", "bar": true, "measure": "faderHeight",
            "default": "auto", "auto": { "key": "height.auto" }, "when": { "direction": "vertical" },
        }))
        .unwrap();
        assert!(matches!(&field.name, Label::Languages(name) if name.en == "Height"));
        assert_eq!(field.default_value(), SettingValue::Text("auto".into()));
        assert!(field.accepts(&field.default_value()));
        assert!(!field.accepts(&SettingValue::Number(700.0)));
        assert!(!field.accepts(&SettingValue::Text("Auto".into())));
        assert_eq!(
            field.when["direction"],
            SettingValue::Text("vertical".into())
        );
    }
}
