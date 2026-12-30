//! 設定頁的資訊與設定。

use sf_protocol::plugin::Result;
use sf_protocol::{
    Field, FieldGroup, FieldKind, Form, Info, InfoRow, InfoSection, RpcError, SettingValue,
    SettingValues, Text,
};

const FOLLOW: &str = "communicationsFollowDefault";
/// 沒有改過設定時，通訊裝置跟著預設輸出。
pub const FOLLOWS_DEFAULT: bool = true;

pub fn form() -> Form {
    Form {
        groups: vec![FieldGroup {
            fields: vec![Field {
                id: FOLLOW.into(),
                name: Text::new("settings.followDefault").into(),
                note: Some(Text::new("settings.followDefault.note").into()),
                when: SettingValues::new(),
                kind: FieldKind::Switch {
                    default: FOLLOWS_DEFAULT,
                },
            }],
            ..FieldGroup::default()
        }],
        window: None,
    }
}

/// 在 SoundFader 改預設輸出時，通訊裝置要不要一起改。
pub fn follows_default(values: &SettingValues) -> Result<bool> {
    match values.get(FOLLOW) {
        None => Ok(FOLLOWS_DEFAULT),
        Some(SettingValue::Switch(on)) => Ok(*on),
        Some(_) => Err(RpcError::invalid_params(format!(
            "{FOLLOW} must be true or false"
        ))),
    }
}

/// 目前的預設裝置；電腦沒有播放裝置時沒有名稱。
pub fn info(default: Option<&str>, communications: Option<&str>) -> Info {
    let row = |name: &str, device: Option<&str>| InfoRow {
        name: Text::new(name).into(),
        value: device.unwrap_or("—").into(),
        ..InfoRow::default()
    };
    Info {
        sections: vec![InfoSection {
            rows: vec![
                row("info.default", default),
                row("info.communications", communications),
            ],
            ..InfoSection::default()
        }],
        ..Info::default()
    }
}
