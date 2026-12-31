//! 設定頁的資訊與設定。

use std::collections::BTreeMap;

use sf_protocol::plugin::Result;
use sf_protocol::{
    Configure, Field, FieldGroup, FieldKind, Form, Info, InfoRow, InfoSection, Label, RpcError,
    SettingValue, SettingValues, Summary, Text,
};

use crate::devices::Devices;
use crate::split::{self, Spans, Splits};
use crate::vban::{EngineInfo, Side};
use crate::{MATRIX_PORT, Target};

const PORT: &str = "port";
const RECOVER: &str = "restartOnReturn";
/// 後面接插槽的一側，例如 `split.ASIO32.OUT`
const SPLIT: &str = "split.";

/// 使用者的設定。
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub port: u16,
    /// 裝置恢復時自動重啟音訊
    pub recovers: bool,
    /// 接孔怎麼切成來源與輸出
    pub splits: Splits,
}

impl Settings {
    pub fn new(target: Target) -> Self {
        Self {
            port: target.port,
            recovers: false,
            splits: Splits::new(),
        }
    }
}

/// 沒有連線過時還不知道有哪些接孔可以切。
pub fn form(target: Target, devices: &Devices, splits: &Splits) -> Form {
    let fields: Vec<Field> = devices
        .sides
        .iter()
        .filter(|active| can_split(&active.side, splits))
        .map(|active| Field {
            id: split_id(&active.side),
            name: devices.side_name(active),
            note: Some(text(if active.side.is_input {
                "settings.split.input"
            } else {
                "settings.split.output"
            })),
            when: SettingValues::new(),
            kind: FieldKind::Split {
                size: active.channels,
                auto: split::auto(active, splits).map(|spans| spans.to_string()),
            },
        })
        .collect();
    let splits = (!fields.is_empty()).then(|| FieldGroup {
        fields,
        ..FieldGroup::default()
    });
    Form {
        groups: [
            FieldGroup {
                fields: vec![Field {
                    id: RECOVER.into(),
                    name: text("settings.restartOnReturn"),
                    note: Some(text("settings.restartOnReturn.note")),
                    // 直播或通話時不能自行中斷聲音，由使用者決定
                    when: SettingValues::new(),
                    kind: FieldKind::Switch { default: false },
                }],
                ..FieldGroup::default()
            },
            FieldGroup {
                title: Some(text("settings.connection.title")),
                button: Some(text("settings.connection")),
                fields: vec![Field {
                    id: PORT.into(),
                    name: text("settings.port"),
                    note: Some(text("settings.port.note")),
                    when: SettingValues::new(),
                    kind: FieldKind::Number {
                        default: target.port.into(),
                        min: 1.0,
                        max: u16::MAX.into(),
                        step: 1.0,
                        unit: None,
                        auto: None,
                    },
                }],
            },
        ]
        .into_iter()
        .chain(splits)
        .collect(),
        window: None,
    }
}

/// 只有 ASIO 的接孔要切；其他的插槽整組是一個聲音，使用者切過的才列出來。
fn can_split(side: &Side, splits: &Splits) -> bool {
    let chosen = splits.get(side).map(|split| &split.chosen);
    side.is_asio() || chosen.is_some_and(|chosen| *chosen != Spans::default())
}

fn split_id(side: &Side) -> String {
    format!("{SPLIT}{side}")
}

fn splits(configure: &Configure) -> Result<Splits> {
    let mut splits = Splits::new();
    let side = |id: &str| id.strip_prefix(SPLIT).and_then(Side::parse);
    let parse = |id: &str, text: &str| {
        let spans = Spans::parse(text);
        spans.ok_or_else(|| RpcError::invalid_params(format!("{id} must look like 1,2,3-4")))
    };
    for (id, value) in &configure.values {
        if let (Some(side), SettingValue::Text(text)) = (side(id), value) {
            splits.entry(side).or_default().chosen = parse(id, text)?;
        }
    }
    for (id, text) in &configure.learned {
        if let Some(side) = side(id).filter(Side::is_asio) {
            splits.entry(side).or_default().learned = Some(parse(id, text)?);
        }
    }
    Ok(splits)
}

/// 有一項不能接受時全部不套用。
pub fn settings(target: Target, configure: &Configure) -> Result<Settings> {
    let values = &configure.values;
    Ok(Settings {
        port: port(target, values)?,
        recovers: match values.get(RECOVER) {
            None => false,
            Some(SettingValue::Switch(on)) => *on,
            Some(_) => {
                return Err(RpcError::invalid_params(format!(
                    "{RECOVER} must be true or false"
                )));
            }
        },
        splits: splits(configure)?,
    })
}

/// 要連到哪個連接埠。
pub fn port(target: Target, values: &SettingValues) -> Result<u16> {
    let port = match values.get(PORT) {
        None => return Ok(target.port),
        Some(SettingValue::Number(port)) if (1.0..=65535.0).contains(port) => *port as u16,
        Some(_) => return Err(RpcError::invalid_params("port must be 1 to 65535")),
    };
    // 用假的 Matrix 開發與測試時，不能從設定頁連到使用中的 Matrix
    if port == MATRIX_PORT && !target.is_real {
        return Err(RpcError::failed(
            "the real port is not allowed here",
            Text::new("error.realPort").arg("port", f64::from(port)),
        ));
    }
    Ok(port)
}

/// `engine` 沒有值代表沒有連線，這時不顯示舊的數字。
pub fn info(
    software: Option<&str>,
    engine: Option<&EngineInfo>,
    devices: &Devices,
    delays: &BTreeMap<Side, f64>,
) -> Info {
    let rate = engine.and_then(|engine| engine.sample_rate).map(f64::from);
    let buffer = engine.and_then(|engine| engine.buffer_size);
    let latency = rate
        .zip(buffer)
        .filter(|(rate, _)| *rate > 0.0)
        .map(|(rate, buffer)| f64::from(buffer) / rate * 1000.0);
    let khz = rate.map(|rate| format!("{} kHz", rate / 1000.0));
    let outputs = || devices.sides.iter().filter(|active| !active.side.is_input);
    // Windows 插槽的代號可能包含方向
    let master = engine.and_then(|engine| engine.master.as_deref());
    let master = master.and_then(|master| {
        outputs().find(|active| active.side.slot() == master || active.side.to_string() == master)
    });

    let latency_row = InfoRow {
        note: Some(text("info.latency.note")),
        ..row(
            "info.latency",
            latency.map(|latency| {
                Text::new("info.latency.value")
                    .arg("ms", (latency * 10.0).round() / 10.0)
                    .into()
            }),
        )
    };
    let status = vec![
        row("info.sampleRate", khz.clone().map(Label::from)),
        row(
            "info.buffer",
            buffer.map(|buffer| format!("{buffer} samples").into()),
        ),
        latency_row,
        row(
            "info.masterClock",
            master.map(|active| devices.side_name(active)),
        ),
    ];
    let devices: Vec<InfoRow> = outputs()
        .map(|active| {
            let is_running = engine.is_some() && active.running;
            let delay = delays.get(&active.side).filter(|_| is_running);
            let name = devices.side_name(active);
            // 使用者另外取名時，才需要列出是哪個裝置
            let device = active.device.as_deref();
            let device = device.filter(|device| name != Label::from(*device));
            let slot = active.side.slot();
            InfoRow {
                note: Some(
                    device
                        .map_or_else(|| slot.into(), |device| format!("{slot} · {device}").into()),
                ),
                name,
                value: text(if is_running {
                    "info.running"
                } else {
                    "info.stopped"
                }),
                detail: delay.map(|delay| Text::new("info.delay").arg("ms", *delay).into()),
            }
        })
        .collect();
    let mut sections = vec![InfoSection {
        title: None,
        rows: status,
        note: None,
    }];
    if !devices.is_empty() {
        sections.push(InfoSection {
            title: Some(text("info.outputs")),
            rows: devices,
            note: None,
        });
    }
    let summary = khz.zip(latency);
    let summary = summary.map(|(khz, latency)| format!("{khz} · {latency:.1} ms"));
    Info {
        software: software.map(Label::from),
        summary: Some(Box::new(Summary {
            name: text("info.summary"),
            value: summary.map_or_else(unknown, Label::from),
            icon: Some("M1.5 8h2.5l2-5 3.5 10 2-5h3".to_owned()),
            hidden: true,
            ..Summary::default()
        })),
        sections,
    }
}

fn row(name: &str, value: Option<Label>) -> InfoRow {
    InfoRow {
        name: text(name),
        value: value.unwrap_or_else(unknown),
        ..InfoRow::default()
    }
}

fn unknown() -> Label {
    "—".into()
}

fn text(key: &str) -> Label {
    Text::new(key).into()
}
