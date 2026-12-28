//! 把 Matrix 的插槽換成群組、來源與推桿。

use std::collections::BTreeMap;

use sf_protocol::{
    Availability, Catalog, Channel as CatalogChannel, ChannelPair, Command, Db, Direction, Fader,
    Group, Label, Master, Range, Source, SystemDevice, Text,
};

use crate::system::System;
use crate::vban::{Channel, Point, Side, parse_channel_number};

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
/// 群組的音量表最多顯示幾個聲道。虛擬裝置固定有 8 個聲道，通常只用到左右兩個。
const GROUP_METERS: u16 = 2;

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
    system_devices: BTreeMap<Side, SystemDevice>,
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

    /// 找出群組對應的 Windows 裝置，其他插件才能替它補上選項。
    pub fn find_system_devices(&mut self, system: &impl System) {
        self.system_devices.clear();
        let mut playback = None;
        let mut recording = None;
        for active in self.sides.iter().filter(|active| !active.side.is_input) {
            let slot = active.side.slot();
            let found = if let (true, Some(name)) = (slot.starts_with("WIN"), &active.device) {
                // 用 MME 開啟的裝置，名稱只有前 31 個字元
                playback
                    .get_or_insert_with(|| system.audio_devices(Direction::Playback))
                    .iter()
                    .find(|(device, _)| device.starts_with(name.as_str()))
                    .map(|(_, id)| (id, Direction::Playback))
            } else if let Some(number) = slot.strip_prefix("VAIO") {
                // Matrix 的虛擬輸出，在 Windows 是名稱固定的錄音裝置
                let name = format!("VBMatrix Out {number} (");
                recording
                    .get_or_insert_with(|| system.audio_devices(Direction::Recording))
                    .iter()
                    .find(|(device, _)| device.starts_with(&name))
                    .map(|(_, id)| (id, Direction::Recording))
            } else {
                None
            };
            if let Some((id, direction)) = found {
                let id = id.clone();
                self.system_devices
                    .insert(active.side.clone(), SystemDevice { id, direction });
            }
        }
    }

    pub fn catalog(&self, features: Features) -> Catalog {
        let sides = |is_input| {
            self.sides
                .iter()
                .filter(move |active| active.side.is_input == is_input)
        };
        let mut commands = vec![Command {
            id: "restart".into(),
            name: Text::new("command.restart").into(),
            risky: true,
        }];
        if features.limited {
            commands.push(Command {
                id: "recheckLimit".into(),
                name: Text::new("command.recheckLimit").into(),
                risky: false,
            });
        }
        Catalog {
            groups: sides(false)
                .map(|active| Group {
                    id: active.side.to_string(),
                    name: self.side_name(active),
                    master: Some(Master::Host),
                    meters: meters("o", active, active.channels.min(GROUP_METERS), features),
                    channels: self.catalog_channels(active),
                    system_device: self.system_devices.get(&active.side).cloned(),
                    availability: if active.running {
                        Availability::Active
                    } else {
                        Availability::Absent
                    },
                    ..Group::default()
                })
                .collect(),
            // 來源沒有可用狀態的欄位，停止時不列出
            sources: sides(true)
                .filter(|active| active.running)
                .map(|active| Source {
                    id: active.side.to_string(),
                    name: self.side_name(active),
                    channels: self.catalog_channels(active),
                    meters: meters("i", active, active.channels, features),
                })
                .collect(),
            commands,
            ..Catalog::default()
        }
    }

    /// 群組的名稱，也用在設定頁。
    pub fn side_name(&self, active: &ActiveSide) -> Label {
        self.name(active, 1, || active.side.to_string())
    }

    /// 依序採用 Matrix 內的名稱、裝置名稱，都沒有時用插槽代號。
    fn name(&self, active: &ActiveSide, channel: u16, fallback: impl FnOnce() -> String) -> Label {
        self.names
            .get(&active.side.channel(channel))
            .or(active.device.as_ref())
            .cloned()
            .unwrap_or_else(fallback)
            .into()
    }

    fn catalog_channels(&self, active: &ActiveSide) -> Vec<CatalogChannel> {
        (1..=active.channels)
            .map(|number| CatalogChannel {
                id: number.to_string(),
                name: match self.names.get(&active.side.channel(number)) {
                    Some(name) => name.clone().into(),
                    None if number == 1 && active.channels > 1 => Text::new("channel.left").into(),
                    None if number == 2 => Text::new("channel.right").into(),
                    None => Text::new("channel.number")
                        .arg("number", f64::from(number))
                        .into(),
                },
            })
            .collect()
    }

    /// 把「來源 → 群組」換成一支推桿，以及它包含的路由。來源或群組不是 Matrix 的寫法時回傳 `None`。
    pub fn fader(
        &self,
        source: &str,
        group: &str,
        channels: &[ChannelPair],
        features: Features,
    ) -> Option<(Fader, Vec<Point>)> {
        let input = Side::parse(source).filter(|side| side.is_input)?;
        let output = Side::parse(group).filter(|side| !side.is_input)?;
        let count = |side: &Side| self.find(side).map_or(2, |active| active.channels);
        let pairs: Vec<(u16, u16)> = if channels.is_empty() {
            match (count(&input), count(&output)) {
                (1, 1) => vec![(1, 1)],
                (1, _) => vec![(1, 1), (1, 2)],
                (_, 1) => vec![(1, 1), (2, 1)],
                _ => vec![(1, 1), (2, 2)],
            }
        } else {
            channels
                .iter()
                .map(|pair| {
                    Some((
                        parse_channel_number(&pair.from)?,
                        parse_channel_number(&pair.to)?,
                    ))
                })
                .collect::<Option<_>>()?
        };
        let mut points: Vec<Point> = pairs
            .iter()
            .map(|(from, to)| Point {
                input: input.channel(*from),
                output: output.channel(*to),
            })
            .collect();
        // 順序不同的同一組聲道是同一支推桿
        points.sort();
        points.dedup();

        let ids = |prefix: &str| -> Vec<String> {
            points
                .iter()
                .map(|point| format!("{prefix}:{point}"))
                .collect()
        };
        let mut numbers: Vec<u16> = points.iter().map(|point| point.input.number).collect();
        numbers.dedup();
        let fallback = || {
            let numbers: Vec<String> = numbers.iter().map(u16::to_string).collect();
            format!("{input} {}", numbers.join("+"))
        };
        let name = match self.find(&input) {
            Some(active) => self.name(active, numbers[0], fallback),
            None => fallback().into(),
        };
        let routes: Vec<String> = points.iter().map(Point::to_string).collect();
        let fader = Fader {
            id: format!("r:{}", routes.join("+")),
            group: output.to_string(),
            name,
            range: features.range(),
            volumes: ids("g"),
            mutes: ids("m"),
            meters: if features.meters { ids("e") } else { vec![] },
            availability: self.availability(&points),
            ..Fader::default()
        };
        Some((fader, points))
    }

    pub fn availability(&self, points: &[Point]) -> Availability {
        if points.iter().all(|point| self.has_point(point)) {
            Availability::Active
        } else {
            Availability::Absent
        }
    }
}

fn meters(prefix: &str, active: &ActiveSide, count: u16, features: Features) -> Vec<String> {
    if !features.meters {
        return Vec::new();
    }
    (1..=count)
        .map(|number| format!("{prefix}:{}", active.side.channel(number)))
        .collect()
}
