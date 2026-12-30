//! 假的音訊軟體：只有記憶體裡的數字，不碰任何音效裝置。

use std::collections::BTreeMap;

use sf_protocol::{
    Availability, Catalog, Choice, ChoiceItem, Command, Db, Fader, Field, FieldChoice, FieldGroup,
    FieldKind, Form, Group, Info, InfoRow, InfoSection, KnownRoute, Label, Range, Scope, SetItem,
    SettingValue, SettingValues, Source, Summary, Switch, Text, Value,
};

pub const MUSIC_ICON: &str = "music-1";
pub const MUSIC_OUTPUT: &str = "music.output";
pub const SAMPLE_RATE: &str = "sampleRate";
/// 開啟插件視窗的指令，不列在清單裡
pub const TALKBACK: &str = "talkback";
pub const WINDOW: &str = "window";
const PAUSED: &str = "paused";
const SPEED: &str = "speed";
const NAME: &str = "name";
const BUFFER: &str = "buffer";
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
    engine: Engine,
}

/// 設定頁調整的內容，欄位的預設值也由這裡提供。
struct Engine {
    paused: bool,
    speed: String,
    name: String,
    buffer: f64,
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            paused: false,
            speed: "normal".into(),
            name: "Demo Engine".into(),
            buffer: 64.0,
        }
    }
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
            engine: Engine::default(),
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

    /// 設定頁調整的內容；做不到時回傳原因，並維持原本的設定。
    pub fn configure(&mut self, values: &SettingValues) -> Result<(), Text> {
        // 沒寫的用預設值，所以從預設值開始套用
        let mut engine = Engine::default();
        for (id, value) in values {
            match (id.as_str(), value) {
                (PAUSED, SettingValue::Switch(paused)) => engine.paused = *paused,
                (SPEED, SettingValue::Text(speed)) => engine.speed.clone_from(speed),
                (BUFFER, SettingValue::Number(buffer)) => engine.buffer = *buffer,
                (NAME, SettingValue::Text(name)) => engine.name = name.trim().to_owned(),
                _ => {}
            }
        }
        if engine.name.is_empty() {
            return Err(Text::new("error.name"));
        }
        self.engine = engine;
        Ok(())
    }

    /// 設定頁可以調整的設定。SoundFader 會存檔，插件不必自己存。
    pub fn form() -> Form {
        let engine = Engine::default();
        Form {
            groups: vec![
                // 改了就送出
                FieldGroup {
                    fields: vec![
                        Field {
                            id: PAUSED.into(),
                            name: Text::new("settings.paused").into(),
                            note: None,
                            when: SettingValues::new(),
                            kind: FieldKind::Switch {
                                default: engine.paused,
                            },
                        },
                        Field {
                            id: SPEED.into(),
                            name: Text::new("settings.speed").into(),
                            note: None,
                            when: SettingValues::new(),
                            kind: FieldKind::Choice {
                                default: engine.speed,
                                items: ["slow", "normal", "fast"]
                                    .map(|id| FieldChoice {
                                        id: id.into(),
                                        name: Text::new(format!("settings.speed.{id}")).into(),
                                        ..FieldChoice::default()
                                    })
                                    .to_vec(),
                            },
                        },
                    ],
                    ..FieldGroup::default()
                },
                // 收在按鈕裡，按「套用」才一次送出
                FieldGroup {
                    title: Some(Text::new("settings.engine.title").into()),
                    button: Some(Text::new("settings.engine").into()),
                    fields: vec![
                        Field {
                            id: NAME.into(),
                            name: Text::new("settings.name").into(),
                            note: Some(Text::new("settings.name.note").into()),
                            when: SettingValues::new(),
                            kind: FieldKind::Text {
                                default: engine.name,
                                max_length: 40,
                            },
                        },
                        Field {
                            id: BUFFER.into(),
                            name: Text::new("settings.buffer").into(),
                            note: Some(Text::new("settings.buffer.note").into()),
                            when: SettingValues::new(),
                            kind: FieldKind::Number {
                                default: engine.buffer.into(),
                                min: 32.0,
                                max: 2048.0,
                                step: 32.0,
                                unit: Some("samples".into()),
                                auto: None,
                            },
                        },
                    ],
                },
            ],
            window: Some(WINDOW.into()),
        }
    }

    /// 設定頁要顯示的資訊。
    pub fn info(&self) -> Info {
        let Engine { name, buffer, .. } = &self.engine;
        let rate = self.sample_rate().unwrap_or_default();
        let row = |key: &str, value: Label| InfoRow {
            name: Text::new(key).into(),
            value,
            ..InfoRow::default()
        };
        Info {
            software: Some(name.as_str().into()),
            summary: Some(Box::new(Summary {
                name: Text::new("info.summary").into(),
                value: format!("{} kHz · {buffer}", f64::from(rate) / 1000.0).into(),
                ..Summary::default()
            })),
            sections: vec![
                // 沒有標題的列在「狀態」
                InfoSection {
                    rows: vec![
                        row("info.sampleRate", format!("{rate} Hz").into()),
                        row("info.buffer", format!("{buffer} samples").into()),
                    ],
                    ..InfoSection::default()
                },
                InfoSection {
                    title: Some(Text::new("info.inputs").into()),
                    rows: vec![
                        row("source.microphone", Text::new("info.connected").into()),
                        row("source.guitar", Text::new("info.connected").into()),
                    ],
                    ..InfoSection::default()
                },
            ],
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
            Value::Choice(choice) => self.catalog(&[]).options.iter().any(|option| {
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
        if self.engine.paused {
            return Some(Db::SILENCE);
        }
        let speed = match self.engine.speed.as_str() {
            "slow" => 1.0,
            "fast" => 9.0,
            _ => 3.0,
        };
        let wave = 8.0 * (seconds * speed).sin();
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

    pub fn catalog(&self, known: &[KnownRoute]) -> Catalog {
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
                    ..Group::default()
                },
                Group {
                    id: "stream".into(),
                    name: Text::new("group.stream").into(),
                    routable: true,
                    ..Group::default()
                },
                // 沒有總輸出的群組
                Group {
                    id: "inputs".into(),
                    name: Text::new("group.inputs").into(),
                    ..Group::default()
                },
            ],
            faders: vec![
                // 沒有來源的是總輸出；軟體本身就有總音量與總靜音
                Fader {
                    id: "speakers.total".into(),
                    group: "speakers".into(),
                    volumes: vec!["speakers.volume".into()],
                    mutes: vec!["speakers.mute".into()],
                    meters: vec!["speakers.meter.left".into(), "speakers.meter.right".into()],
                    ..Fader::default()
                },
                // 軟體沒有總音量時不寫項目，由 SoundFader 計算後加到每支推桿
                Fader {
                    id: "stream.total".into(),
                    group: "stream".into(),
                    ..Fader::default()
                },
                Fader {
                    id: format!("music@{music_group}"),
                    group: music_group,
                    source: Some("music".into()),
                    range: boosted,
                    volumes: MUSIC_VOLUMES.map(String::from).to_vec(),
                    mutes: vec!["music.mute.left".into(), "music.mute.right".into()],
                    meters: vec!["music.meter.left".into(), "music.meter.right".into()],
                    ..Fader::default()
                },
                // 同一個程式出現在兩組：來源相同，名稱與圖示共用
                program("browser", "browser", "speakers"),
                program("browser-stream", "browser", "stream"),
                Fader {
                    hidden: true,
                    ..program("updater", "updater", "speakers")
                },
                Fader {
                    id: "microphone@inputs".into(),
                    group: "inputs".into(),
                    source: Some("microphone".into()),
                    range: boosted,
                    volumes: vec!["microphone.volume".into()],
                    mutes: vec!["microphone.mute".into()],
                    meters: vec!["microphone.meter".into()],
                    ..Fader::default()
                },
            ]
            .into_iter()
            .chain(self.guitar_route(known))
            .collect(),
            sources: vec![
                Source {
                    icon: Some(MUSIC_ICON.into()),
                    ..source("music", Text::new("source.music").into())
                },
                Source {
                    availability: Availability::Idle,
                    ..source("browser", "Browser".into())
                },
                source("updater", "Updater".into()),
                source("microphone", Text::new("source.microphone").into()),
                // 使用者可以把它接到有寫 `routable` 的群組
                Source {
                    routable: true,
                    meters: vec![GUITAR_METER.into()],
                    ..source("guitar", Text::new("source.guitar").into())
                },
            ],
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
                    scope: Scope::Source { id: "music".into() },
                    items: ["speakers", "stream"]
                        .map(|id| ChoiceItem {
                            id: id.into(),
                            name: Text::new(format!("group.{id}")).into(),
                            // 推桿可以拖到這個群組
                            group: Some(id.into()),
                            ..ChoiceItem::default()
                        })
                        .to_vec(),
                    moves: true,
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
                    ..Command::default()
                },
                Command {
                    id: "limit".into(),
                    name: Text::new("command.limit").into(),
                    risky: false,
                    ..Command::default()
                },
                Command {
                    id: "unlimit".into(),
                    name: Text::new("command.unlimit").into(),
                    risky: false,
                    ..Command::default()
                },
                // 按住才有作用，並回報目前有沒有在說話
                Command {
                    id: TALKBACK.into(),
                    name: Text::new("command.talkback").into(),
                    hold: true,
                    stateful: true,
                    ..Command::default()
                },
            ],
            searching: false,
        }
    }

    /// 吉他接到直播混音的推桿：建立過，或 `SoundFader` 問到時才列出。
    fn guitar_route(&self, known: &[KnownRoute]) -> Option<Fader> {
        let is_linked = self.value(ROUTE_VOLUME).is_some();
        let mut known = known.iter();
        let is_known =
            known.any(|it| (it.source.as_str(), it.group.as_str()) == ("guitar", "stream"));
        (is_linked || is_known).then(|| Fader {
            id: "guitar@stream".into(),
            group: "stream".into(),
            source: Some("guitar".into()),
            range: Range {
                max: self.max_volume(),
                ..Range::default()
            },
            volumes: vec![ROUTE_VOLUME.into()],
            mutes: vec![ROUTE_MUTE.into()],
            meters: vec!["guitar-stream.meter".into()],
            availability: if is_linked {
                Availability::Active
            } else {
                Availability::Unlinked
            },
            ..Fader::default()
        })
    }
}

fn source(id: &str, name: Label) -> Source {
    Source {
        id: id.into(),
        name,
        ..Source::default()
    }
}

/// 一個程式的推桿：不能放大。`items` 是音量與靜音項目的開頭。
fn program(items: &str, source: &str, group: &str) -> Fader {
    Fader {
        id: format!("{source}@{group}"),
        group: group.into(),
        source: Some(source.into()),
        volumes: vec![format!("{items}.volume")],
        mutes: vec![format!("{items}.mute")],
        ..Fader::default()
    }
}
