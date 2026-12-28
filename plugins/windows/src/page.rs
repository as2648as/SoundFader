//! 設定頁的資訊。

use sf_protocol::{Info, InfoRow, InfoSection, Text};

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
