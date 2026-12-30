//! 把 Matrix 的插槽換成群組、來源與推桿。

use std::collections::{BTreeMap, BTreeSet};

use sf_protocol::{
    Availability, Catalog, Command, Db, Fader, Group, KnownRoute, Label, Range, Source, Text,
};

use crate::split::{Route, Sound, Sounds};
use crate::vban::{Channel, Point, Side};

/// Matrix 與 Matrix Coconut 可能有的插槽，順序和路由表相同。沒有的會回覆錯誤，不影響其他插槽。
const SLOTS: [&str; 43] = [
    "ASIO128",
    "ASIO64A",
    "ASIO64B",
    "ASIO32",
    "ASIO256A",
    "ASIO256B",
    "ASIO512",
    "WIN1",
    "WIN2",
    "WIN3",
    "WIN4",
    "WIN5",
    "WIN6",
    "WIN7",
    "WIN8",
    "WIN32",
    "WIN64",
    "VAIO1",
    "VAIO2",
    "VAIO3",
    "VAIO4",
    "VAIO5",
    "VAIO6",
    "VAIO7",
    "VAIO8",
    "VBAN1",
    "VBAN2",
    "VBAN3",
    "VBAN4",
    "VBAN5",
    "VBAN6",
    "VBAN7",
    "VBAN8",
    "VBAN64",
    "VBAN128",
    "VASIO8",
    "VASIO128",
    "VASIO64A",
    "VASIO64B",
    "VASIO256A",
    "VASIO256B",
    "VASIO32",
    "VASIO512",
];
/// Matrix 的最低音量；真的 Matrix 也用它表示沒有聲音。
pub const SILENT_GAIN: f64 = -100.0;
const MAX_GAIN: f64 = 12.0;

/// 要查詢的插槽名稱。Windows 插槽的輸入與輸出要分開查。
pub fn slot_names() -> impl Iterator<Item = String> {
    SLOTS.iter().flat_map(|slot| {
        if slot.starts_with("WIN") {
            vec![format!("{slot}.IN"), format!("{slot}.OUT")]
        } else {
            vec![(*slot).to_owned()]
        }
    })
}

/// 有聲道的一側，例如 `ASIO32.OUT`。
#[derive(Clone, Debug, PartialEq)]
pub struct ActiveSide {
    pub side: Side,
    pub channels: u16,
    /// 裝置停止時仍列出聲道，但路由讀起來像沒有接通，也不能設定
    pub running: bool,
    /// 選用的裝置；VAIO 與 VBAN 沒有
    pub device: Option<String>,
}

/// 目前的裝置與名稱。
#[derive(Default)]
pub struct Devices {
    pub sides: Vec<ActiveSide>,
    pub names: BTreeMap<Channel, String>,
}

/// 影響清單內容的狀態。
#[derive(Clone, Copy)]
pub struct Features {
    pub meters: bool,
    pub limited: bool,
}

impl Features {
    fn range(self) -> Range {
        Range {
            min: Db(SILENT_GAIN),
            max: Db(self.max_gain()),
        }
    }

    pub fn max_gain(self) -> f64 {
        if self.limited { 0.0 } else { MAX_GAIN }
    }

    /// 要送給 Matrix 的音量。核心也會限制上限，這裡再檢查一次。
    pub fn clamp(self, gain: f64) -> f64 {
        let gain = gain.clamp(SILENT_GAIN, self.max_gain());
        // Matrix 的指令只到小數一位
        (gain * 10.0).round() / 10.0
    }
}

impl Devices {
    pub fn find(&self, side: &Side) -> Option<&ActiveSide> {
        self.sides.iter().find(|active| active.side == *side)
    }

    /// 這個聲道存在，而且裝置在執行。
    pub fn has(&self, channel: &Channel) -> bool {
        self.find(&channel.side)
            .is_some_and(|side| side.running && channel.number <= side.channels)
    }

    pub fn has_point(&self, point: &Point) -> bool {
        self.has(&point.input) && self.has(&point.output)
    }

    /// 所有聲道，包含停止的裝置。
    pub fn channels(&self) -> impl Iterator<Item = Channel> {
        self.sides
            .iter()
            .flat_map(|side| (1..=side.channels).map(|number| side.side.channel(number)))
    }

    /// `known` 是 SoundFader 已經有的推桿；沒有接通的也要說明狀態。
    /// `is_read` 是有沒有向 Matrix 查過；沒有查過的不能說成沒有接通。
    pub fn catalog(
        &self,
        sounds: &Sounds,
        known: &[KnownRoute],
        is_read: bool,
        features: Features,
    ) -> Catalog {
        let mut commands = vec![Command {
            id: "restart".into(),
            name: Text::new("command.restart").into(),
            risky: true,
            ..Command::default()
        }];
        if features.limited {
            commands.push(Command {
                id: "recheckLimit".into(),
                name: Text::new("command.recheckLimit").into(),
                assignable: false,
                ..Command::default()
            });
        }
        let is_active = |route: &KnownRoute| {
            sounds
                .ends(route)
                .is_some_and(|(source, output)| source.is_active && output.is_active)
        };
        let linked = sounds.routes.iter().map(|route| {
            let ends = KnownRoute {
                group: route.output.clone(),
                source: route.source.clone(),
            };
            let availability = if is_active(&ends) {
                Availability::Active
            } else {
                Availability::Absent
            };
            fader(&ends, &route.points, availability, features)
        });
        let missing = known.iter().filter(|route| sounds.find(route).is_none());
        let missing = missing.filter_map(|route| {
            // 切分改變後可能沒有這個來源或輸出了
            let (source, output) = sounds.ends(route)?;
            let availability = if is_active(route) && is_read {
                Availability::Unlinked
            } else {
                Availability::Absent
            };
            let points = source.connect(output);
            Some(fader(route, &points, availability, features))
        });
        // Matrix 沒有總音量與總靜音，由 SoundFader 計算
        let totals = sounds.outputs.iter().map(|sound| Fader {
            id: format!("{}:total", sound.id()),
            group: sound.id(),
            meters: wired_meters(&sounds.routes, &sound.id(), features),
            ..Fader::default()
        });
        Catalog {
            groups: sounds
                .outputs
                .iter()
                .map(|sound| Group {
                    id: sound.id(),
                    name: self.sound_name(sound),
                    routable: true,
                    availability: availability(sound),
                    ..Group::default()
                })
                .collect(),
            sources: sounds
                .sources
                .iter()
                .map(|sound| Source {
                    id: sound.id(),
                    name: self.sound_name(sound),
                    routable: true,
                    meters: if features.meters {
                        let channels = sound.jacks().map(|jack| sound.side.channel(jack));
                        channels.map(|channel| format!("i:{channel}")).collect()
                    } else {
                        Vec::new()
                    },
                    availability: availability(sound),
                    ..Source::default()
                })
                .collect(),
            faders: linked.chain(missing).chain(totals).collect(),
            commands,
            ..Catalog::default()
        }
    }

    /// 在 Matrix 替第一個接孔取的名稱；沒有取名時是插槽的名稱，加上用到哪些接孔。
    fn sound_name(&self, sound: &Sound) -> Label {
        let first = sound.first();
        if let Some(name) = self.names.get(&first) {
            return name.clone().into();
        }
        let device = self
            .find(&sound.side)
            .and_then(|active| active.device.clone());
        let name = device.unwrap_or_else(|| sound.side.default_name());
        match &sound.suffix {
            Some(suffix) => format!("{name} {suffix}").into(),
            None => name.into(),
        }
    }

    /// 設定頁上插槽的名稱。依序採用 Matrix 內的名稱、裝置名稱，都沒有時用預設名稱。
    pub fn side_name(&self, active: &ActiveSide) -> Label {
        let name = self.names.get(&active.side.channel(1));
        let name = name.or(active.device.as_ref()).cloned();
        name.unwrap_or_else(|| active.side.default_name()).into()
    }
}

fn availability(sound: &Sound) -> Availability {
    if sound.is_active {
        Availability::Active
    } else {
        Availability::Absent
    }
}

/// 音量與靜音的代號只看接點，所以改變切分時，每個接點的值仍對得回來。
fn fader(
    route: &KnownRoute,
    points: &[Point],
    availability: Availability,
    features: Features,
) -> Fader {
    let ids = |prefix: &str| -> Vec<String> {
        let ids = points.iter().map(|point| format!("{prefix}:{point}"));
        ids.collect()
    };
    Fader {
        id: format!("{}>{}", route.source, route.group),
        group: route.group.clone(),
        source: Some(route.source.clone()),
        range: features.range(),
        volumes: ids("g"),
        mutes: ids("m"),
        meters: if features.meters { ids("e") } else { vec![] },
        availability,
        ..Fader::default()
    }
}

/// 輸出只列有接線的接孔。
fn wired_meters(routes: &[Route], output: &str, features: Features) -> Vec<String> {
    let routes = routes.iter().filter(|route| route.output == output);
    let wired: BTreeSet<&Channel> = routes
        .flat_map(|route| &route.points)
        .map(|point| &point.output)
        .collect();
    let wired = wired.into_iter().filter(|_| features.meters);
    wired.map(|channel| format!("o:{channel}")).collect()
}
