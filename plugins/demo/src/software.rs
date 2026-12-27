//! 假的音訊軟體：只有記憶體裡的數字，不碰任何音效裝置。

use std::collections::BTreeMap;

use sf_protocol::{
    Availability, Catalog, Channel, Choice, ChoiceItem, Command, Db, Direction, Fader, Group,
    Master, OnReturn, Range, Scope, SetItem, Source, Switch, SystemDevice, Text, Value, WhenAbsent,
};

pub const MUSIC_ICON: &str = "music-1";
pub const MUSIC_OUTPUT: &str = "music.output";
pub const SAMPLE_RATE: &str = "sampleRate";
const MUSIC_VOLUMES: [&str; 2] = ["music.volume.left", "music.volume.right"];
const ROUTE_VOLUME: &str = "guitar-stream.volume";
const ROUTE_MUTE: &str = "guitar-stream.mute";
const GUITAR_METER: &str = "guitar.meter";

/// 電平代號，以及決定它大小的音量與靜音。
const METERS: [(&str, &str, &str); 6] = [
    ("speakers.meter.left", "speakers.volume", "speakers.mute"),
    ("speakers.meter.right", "speakers.volume", "speakers.mute"),
    ("music.meter.left", "music.volume.left", "music.mute.left"),
    (
        "music.meter.right",
        "music.volume.right",
        "music.mute.right",
    ),
    ("microphone.meter", "microphone.volume", "microphone.mute"),
    ("guitar-stream.meter", ROUTE_VOLUME, ROUTE_MUTE),
];

pub struct Software {
    /// 每個項目目前的值；沒有 `guitar-stream` 代表那條路由還沒建立
    values: BTreeMap<String, Value>,
    limited: bool,
}

impl Software {
    pub fn new() -> Self {
        let level = |db| Value::Level(Db(db));
        let choice = |item: &str| Value::Choice(item.to_owned());
        let values = [
            ("speakers.volume", level(-10.0)),
            ("speakers.mute", Value::Switch(false)),
            ("speakers.effect", choice("off")),
            ("music.volume.left", level(-6.0)),
            ("music.volume.right", level(-8.0)),
            ("music.mute.left", Value::Switch(false)),
            ("music.mute.right", Value::Switch(false)),
            (MUSIC_OUTPUT, choice("speakers")),
            ("browser.volume", level(0.0)),
            ("browser.mute", Value::Switch(false)),
            ("browser-stream.volume", level(-20.0)),
            ("browser-stream.mute", Value::Switch(true)),
            ("updater.volume", level(0.0)),
            ("updater.mute", Value::Switch(false)),
            ("microphone.volume", level(3.0)),
            ("microphone.mute", Value::Switch(false)),
            ("night", Value::Switch(false)),
            (SAMPLE_RATE, choice("48000")),
        ];
        Self {
            values: values
                .into_iter()
                .map(|(id, value)| (id.to_owned(), value))
                .collect(),
            limited: false,
        }
    }

    pub fn value(&self, id: &str) -> Option<&Value> {
        self.values.get(id)
    }

    pub fn sample_rate(&self) -> Option<u32> {
        match self.value(SAMPLE_RATE)? {
            Value::Choice(rate) => rate.parse().ok(),
            _ => None,
        }
    }

    pub fn max_volume(&self) -> Db {
        Db(if self.limited { 0.0 } else { 12.0 })
    }

    /// 限制或解除增益，回傳因此改變音量的項目。
    pub fn limit(&mut self, limited: bool) -> Vec<String> {
        self.limited = limited;
        let max = self.max_volume();
        let mut changed = Vec::new();
        for (id, value) in &mut self.values {
            if let Value::Level(level) = value
                && *level > max
            {
                *level = max;
                changed.push(id.clone());
            }
        }
        changed
    }

    /// 設定一個項目；做不到時回傳原因。
    pub fn set(&mut self, item: SetItem) -> Result<(), Text> {
        let max = match item.id.as_str() {
            "browser.volume" | "browser-stream.volume" | "updater.volume" | "speakers.volume" => {
                Db(0.0)
            }
            _ => self.max_volume(),
        };
        if !self.values.contains_key(&item.id) {
            if !(item.create && [ROUTE_VOLUME, ROUTE_MUTE].contains(&item.id.as_str())) {
                return Err(Text::new("error.missing"));
            }
            // 先靜音再接通，使用者才不會突然聽到聲音
            self.values
                .insert(ROUTE_MUTE.to_owned(), Value::Switch(true));
            self.values
                .insert(ROUTE_VOLUME.to_owned(), Value::Level(Db::SILENCE));
        }
        let supported = match &item.value {
            Value::Choice(choice) => self.catalog().options.iter().any(|option| {
                option.id == item.id && option.items.iter().any(|item| item.id == *choice)
            }),
            _ => true,
        };
        let Some(current) = self.values.get_mut(&item.id).filter(|_| supported) else {
            return Err(Text::new("error.value"));
        };
        match (current, item.value) {
            (Value::Level(current), Value::Level(level)) => {
                *current = if level > max { max } else { level };
            }
            (Value::Switch(current), Value::Switch(on)) => *current = on,
            (Value::Choice(current), Value::Choice(choice)) => *current = choice,
            _ => return Err(Text::new("error.value")),
        }
        Ok(())
    }

    /// 某個時間點的電平，用正弦波假裝有聲音。
    pub fn level(&self, meter: &str, seconds: f64) -> Option<Db> {
        let wave = 8.0 * (seconds * 3.0).sin();
        if meter == GUITAR_METER {
            return Some(Db(wave - 12.0));
        }
        let (_, volume, mute) = METERS.iter().find(|(id, ..)| *id == meter)?;
        let muted = self.value(mute) == Some(&Value::Switch(true));
        match self.value(volume) {
            Some(Value::Level(volume)) if !muted => Some(Db(volume.0 - 12.0 + wave)),
            _ => Some(Db::SILENCE),
        }
    }

    pub fn catalog(&self) -> Catalog {
        let boosted = Range {
            max: self.max_volume(),
            ..Range::default()
        };
        let music_group = match self.value(MUSIC_OUTPUT) {
            Some(Value::Choice(group)) => group.clone(),
            _ => "speakers".to_owned(),
        };
        Catalog {
            groups: vec![
                Group {
                    id: "speakers".into(),
                    name: Text::new("group.speakers").into(),
                    master: Some(Master::Plugin {
                        volume: "speakers.volume".into(),
                        mute: Some("speakers.mute".into()),
                        range: Range::default(),
                    }),
                    meters: vec!["speakers.meter.left".into(), "speakers.meter.right".into()],
                    system_device: Some(SystemDevice {
                        id: "demo-speakers".into(),
                        direction: Direction::Playback,
                    }),
                    ..Group::default()
                },
                Group {
                    id: "stream".into(),
                    name: Text::new("group.stream").into(),
                    master: Some(Master::Host),
                    channels: vec![channel("left"), channel("right")],
                    ..Group::default()
                },
                // 沒有總音量也沒有音量表的群組
                Group {
                    id: "inputs".into(),
                    name: Text::new("group.inputs").into(),
                    ..Group::default()
                },
            ],
            faders: vec![
                Fader {
                    id: "music".into(),
                    group: music_group,
                    name: Text::new("fader.music").into(),
                    icon: Some(MUSIC_ICON.into()),
                    range: boosted,
                    volumes: MUSIC_VOLUMES.map(String::from).to_vec(),
                    mutes: vec!["music.mute.left".into(), "music.mute.right".into()],
                    meters: vec!["music.meter.left".into(), "music.meter.right".into()],
                    ..Fader::default()
                },
                // 同一個程式出現在兩組：identity 相同，隱藏時一起隱藏
                Fader {
                    identity: Some("browser".into()),
                    availability: Availability::Idle,
                    ..program("browser", "speakers", "Browser")
                },
                Fader {
                    identity: Some("browser".into()),
                    availability: Availability::Idle,
                    ..program("browser-stream", "stream", "Browser")
                },
                Fader {
                    hidden: true,
                    ..program("updater", "speakers", "Updater")
                },
                Fader {
                    id: "microphone".into(),
                    group: "inputs".into(),
                    name: Text::new("fader.microphone").into(),
                    range: boosted,
                    volumes: vec!["microphone.volume".into()],
                    mutes: vec!["microphone.mute".into()],
                    meters: vec!["microphone.meter".into()],
                    ..Fader::default()
                },
            ],
            sources: vec![Source {
                id: "guitar".into(),
                name: Text::new("source.guitar").into(),
                channels: vec![channel("mono")],
                meters: vec![GUITAR_METER.into()],
            }],
            switches: vec![Switch {
                id: "night".into(),
                name: Text::new("switch.night").into(),
            }],
            options: vec![
                Choice {
                    id: "speakers.effect".into(),
                    name: Text::new("option.effect").into(),
                    scope: Scope::Group {
                        id: "speakers".into(),
                    },
                    items: ["off", "hall", "studio"]
                        .map(|id| ChoiceItem {
                            id: id.into(),
                            name: Text::new(format!("option.effect.{id}")).into(),
                            ..ChoiceItem::default()
                        })
                        .to_vec(),
                    in_title: true,
                    ..Choice::default()
                },
                Choice {
                    id: MUSIC_OUTPUT.into(),
                    name: Text::new("option.output").into(),
                    scope: Scope::Fader { id: "music".into() },
                    items: ["speakers", "stream"]
                        .map(|id| ChoiceItem {
                            id: id.into(),
                            name: Text::new(format!("group.{id}")).into(),
                            ..ChoiceItem::default()
                        })
                        .to_vec(),
                    moves: true,
                    on_return: OnReturn::Reapply,
                    ..Choice::default()
                },
                Choice {
                    id: SAMPLE_RATE.into(),
                    name: Text::new("option.sampleRate").into(),
                    items: ["44100", "48000", "96000"]
                        .map(|rate| ChoiceItem {
                            id: rate.into(),
                            name: format!("{rate} Hz").into(),
                            ..ChoiceItem::default()
                        })
                        .to_vec(),
                    risky: true,
                    ..Choice::default()
                },
            ],
            commands: vec![
                Command {
                    id: "restart".into(),
                    name: Text::new("command.restart").into(),
                    risky: true,
                },
                Command {
                    id: "limit".into(),
                    name: Text::new("command.limit").into(),
                    risky: false,
                },
                Command {
                    id: "unlimit".into(),
                    name: Text::new("command.unlimit").into(),
                    risky: false,
                },
            ],
        }
    }

    /// 吉他接到直播混音的推桿，以及還沒建立的項目。
    pub fn guitar_route(&self) -> (Fader, Vec<String>) {
        let fader = Fader {
            id: "guitar-stream".into(),
            group: "stream".into(),
            name: Text::new("source.guitar").into(),
            range: Range {
                max: self.max_volume(),
                ..Range::default()
            },
            volumes: vec![ROUTE_VOLUME.into()],
            mutes: vec![ROUTE_MUTE.into()],
            meters: vec!["guitar-stream.meter".into()],
            ..Fader::default()
        };
        let missing = [ROUTE_VOLUME, ROUTE_MUTE]
            .into_iter()
            .filter(|id| self.value(id).is_none())
            .map(String::from)
            .collect();
        (fader, missing)
    }
}

fn channel(id: &str) -> Channel {
    Channel {
        id: id.into(),
        name: Text::new(format!("channel.{id}")).into(),
    }
}

/// 一個程式的推桿：不能放大，關閉後不列出。
fn program(id: &str, group: &str, name: &str) -> Fader {
    Fader {
        id: id.into(),
        group: group.into(),
        name: name.into(),
        volumes: vec![format!("{id}.volume")],
        mutes: vec![format!("{id}.mute")],
        when_absent: WhenAbsent::Unlisted,
        ..Fader::default()
    }
}
