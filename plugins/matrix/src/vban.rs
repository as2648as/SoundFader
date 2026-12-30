//! VBAN-TEXT 的指令與回覆。
//!
//! 重設、移除、載入設定檔等指令刻意不提供，所以其他程式碼無法送出它們。

use std::fmt;

/// VBAN 封包的標頭長度。
const HEADER_BYTES: usize = 28;
/// 一個封包最多放多少文字，超過的部分 Matrix 收不到。
const MAX_TEXT_BYTES: usize = 1436;
/// Matrix 的回覆超過約 1,450 bytes 就會拆開；留一些空間，讓回覆通常只有一個封包。
const MAX_REPLY_BYTES: usize = 1200;
/// 尋找路由時的長度。沒有接通的回覆長度都相同，可以估得更準，所以留少一點空間。
pub const MAX_LINK_REPLY_BYTES: usize = 1400;
/// 一次最多查幾條路由。
pub const MAX_POINTS: usize = 8;

/// Matrix 插槽的一側，例如 `VAIO1.IN`。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Side {
    slot: String,
    pub is_input: bool,
}

impl Side {
    pub fn new(slot: &str, is_input: bool) -> Self {
        Self {
            slot: slot.to_owned(),
            is_input,
        }
    }

    /// 代號會放進送給 Matrix 的指令，所以只接受插槽名稱會用到的字元。
    pub fn parse(id: &str) -> Option<Self> {
        let (slot, direction) = id.split_once('.')?;
        let valid = !slot.is_empty()
            && slot
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit());
        let is_input = match direction {
            "IN" => true,
            "OUT" => false,
            _ => return None,
        };
        valid.then(|| Self::new(slot, is_input))
    }

    pub fn slot(&self) -> &str {
        &self.slot
    }

    /// 沒有自訂名稱也沒有裝置時顯示的名稱。VAIO 是 Matrix 自己的虛擬裝置，
    /// Windows 也叫它「VBMatrix In 1」，所以寫成 Matrix。
    pub fn default_name(&self) -> String {
        let direction = if self.is_input { "In" } else { "Out" };
        let numbered = [("VAIO", "Matrix"), ("VBAN", "VBAN"), ("WIN", "WIN")];
        let number = numbered.iter().find_map(|(slot, name)| {
            let number = self.slot.strip_prefix(slot)?;
            Some((*name, number.parse::<u16>().ok()?))
        });
        match number {
            Some((name, number)) => format!("{name} {direction} {number}"),
            None => format!("{} {direction}", self.slot),
        }
    }

    /// ASIO 的每個接孔可能是不同的東西；VAIO、Windows 與 VBAN 的插槽是一個裝置。
    pub fn is_asio(&self) -> bool {
        self.slot.contains("ASIO")
    }

    pub fn channel(&self, number: u16) -> Channel {
        Channel {
            side: self.clone(),
            number,
        }
    }
}

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}.{}",
            self.slot,
            if self.is_input { "IN" } else { "OUT" }
        )
    }
}

/// 一個聲道，從 1 開始。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Channel {
    pub side: Side,
    pub number: u16,
}

impl Channel {
    /// 解讀 `VAIO1.IN/1`。
    fn parse(id: &str) -> Option<Self> {
        let (side, number) = id.split_once('/')?;
        Some(Side::parse(side)?.channel(parse_channel_number(number)?))
    }
}

/// 只接受一種寫法，同一個聲道才不會有多個代號。
pub fn parse_channel_number(text: &str) -> Option<u16> {
    let number: u16 = text.parse().ok()?;
    (number > 0 && number.to_string() == text).then_some(number)
}

impl fmt::Display for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.side, self.number)
    }
}

/// 一條路由：一個輸入聲道接到一個輸出聲道。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Point {
    pub input: Channel,
    pub output: Channel,
}

impl Point {
    /// 解讀 `VAIO1.IN/1>ASIO32.OUT/1`。
    pub fn parse(id: &str) -> Option<Self> {
        let (input, output) = id.split_once('>')?;
        let point = Self {
            input: Channel::parse(input)?,
            output: Channel::parse(output)?,
        };
        (point.input.side.is_input && !point.output.side.is_input).then_some(point)
    }

    fn target(&self) -> String {
        format!(
            "Point({}[{}],{}[{}])",
            self.input.side, self.input.number, self.output.side, self.output.number
        )
    }
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}>{}", self.input, self.output)
    }
}

/// 錯開相同距離的連續路由：第一個輸入接第一個輸出、下一個接下一個。
///
/// Matrix 用範圍查詢時只回覆這些，不是整塊。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Diagonal {
    pub first: Point,
    pub length: u16,
}

impl Diagonal {
    fn point(&self, index: u16) -> Point {
        let Point { input, output } = &self.first;
        Point {
            input: input.side.channel(input.number + index),
            output: output.side.channel(output.number + index),
        }
    }

    pub fn points(&self) -> impl Iterator<Item = Point> {
        (0..self.length).map(|index| self.point(index))
    }

    pub fn last(&self) -> Point {
        self.point(self.length - 1)
    }

    /// 去掉前後不需要的點；全部都不需要時是 `None`。
    pub fn trim(&self, is_wanted: impl Fn(&Point) -> bool) -> Option<Self> {
        let mut wanted = (0..self.length).filter(|index| is_wanted(&self.point(*index)));
        let start = wanted.next()?;
        let end = wanted.next_back().unwrap_or(start);
        Some(Self {
            first: self.point(start),
            length: end - start + 1,
        })
    }

    /// 查詢音量時等號左邊的文字，回覆也相同。
    pub fn gain_target(&self) -> String {
        if self.length == 1 {
            return format!("{}.dBGain", self.first.target());
        }
        let last = self.last();
        let range = |first: &Channel, last: &Channel| {
            format!("{}[{}..{}]", first.side, first.number, last.number)
        };
        format!(
            "Point({},{}).dBGain",
            range(&self.first.input, &last.input),
            range(&self.first.output, &last.output)
        )
    }

    /// 估計回覆的長度；大多是沒有接通的 `-inf ,`。
    pub fn reply_bytes(&self) -> usize {
        self.gain_target().len() + 4 + 6 * usize::from(self.length)
    }

    /// 解讀 `0.0 ,-inf`，得到每個點有沒有接通；Matrix 說沒有這個點時是 `None`。
    /// 數量不對時無法知道是哪一個點，整個不採用。
    pub fn parse_links(&self, value: &str) -> Option<Vec<(Point, Option<bool>)>> {
        if is_error(value) {
            return Some(self.points().map(|point| (point, None)).collect());
        }
        let links: Vec<_> = value
            .split(',')
            .map(|gain| parse_gain(gain.trim()).map(|gain| gain != f64::NEG_INFINITY))
            .collect();
        (links.len() == usize::from(self.length)).then(|| self.points().zip(links).collect())
    }
}

/// 會改變 Matrix 的指令，只有這三種。
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Gain(Point, f64),
    Mute(Point, bool),
    RestartEngine,
}

impl Command {
    fn text(&self) -> String {
        match self {
            Self::Gain(point, gain) => format!("{}.dBGain = {gain:.1};", point.target()),
            Self::Mute(point, muted) => {
                format!("{}.Mute = {};", point.target(), u8::from(*muted))
            }
            Self::RestartEngine => "Command.Restart = 1;".to_owned(),
        }
    }
}

/// 只讀取的查詢。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Query {
    Version,
    Engine,
    /// 插槽的聲道數。Windows 插槽的名稱要包含方向，例如 `WIN1.OUT`
    Info(String),
    /// 裝置是否在執行，只適用有裝置的插槽。停止時 `Info` 的聲道數不會變
    Running(String),
    Device(String),
    /// 使用者替輸出另外設定的延遲，例如 `ASIO32.OUT`
    Delay(Side),
    Name(Channel),
    Gain(Point),
    Mute(Point),
    /// 一條對角線的音量，只用來知道有沒有接通
    Links(Diagonal),
    /// 同一側連續聲道的電平
    Levels(Side, u16, u16),
}

impl Query {
    /// 送出時等號左邊的文字。
    fn request(&self) -> String {
        match self {
            // 只有 Windows 插槽的名稱包含方向，其他的加上方向會變成錯誤
            Self::Delay(side) if !side.slot().starts_with("WIN") => {
                format!("Slot({}).Delay.ms", side.slot())
            }
            _ => self.target(),
        }
    }

    /// 回覆時等號左邊的文字，和 [`take_statement`] 取出的相同。
    pub fn target(&self) -> String {
        match self {
            Self::Version => "Command.Version".to_owned(),
            Self::Engine => "Command.Engine".to_owned(),
            Self::Info(slot) => format!("Slot({slot}).Info"),
            Self::Running(slot) => format!("Slot({slot}).RunningStatus"),
            Self::Device(slot) => format!("Slot({slot}).Device"),
            Self::Delay(side) => format!("Slot({side}).Delay.ms"),
            Self::Name(channel) => format!(
                "{}({}[{}]).Name",
                direction(&channel.side),
                channel.side,
                channel.number
            ),
            Self::Gain(point) => format!("{}.dBGain", point.target()),
            Self::Mute(point) => format!("{}.Mute", point.target()),
            Self::Links(diagonal) => diagonal.gain_target(),
            Self::Levels(side, first, last) => {
                format!("{}({side}[{first}..{last}]).Level", direction(side))
            }
        }
    }

    /// 估計回覆的長度，用來決定一個封包放幾個查詢。
    fn reply_bytes(&self) -> usize {
        let value = match self {
            Self::Links(diagonal) => return diagonal.reply_bytes(),
            Self::Version | Self::Engine | Self::Device(_) => 80,
            Self::Info(_) => 50,
            Self::Name(_) => 40,
            Self::Gain(_) | Self::Mute(_) | Self::Running(_) | Self::Delay(_) => 10,
            Self::Levels(_, first, last) => 10 * usize::from(last - first + 1),
        };
        self.target().len() + value
    }
}

fn direction(side: &Side) -> &'static str {
    if side.is_input { "Input" } else { "Output" }
}

/// 把查詢分成幾批，每一批的回覆通常只有一個封包。
pub fn batches(queries: impl IntoIterator<Item = Query>) -> Vec<Vec<Query>> {
    let mut batches: Vec<Vec<Query>> = Vec::new();
    let mut bytes = MAX_REPLY_BYTES;
    for query in queries {
        let added = query.reply_bytes();
        match batches.last_mut() {
            Some(batch) if bytes + added <= MAX_REPLY_BYTES => batch.push(query),
            _ => {
                batches.push(vec![query]);
                bytes = 0;
            }
        }
        bytes += added;
    }
    batches
}

/// 產生封包並編號。
#[derive(Default)]
pub struct Packets {
    frame: u32,
}

impl Packets {
    pub fn queries(&mut self, queries: &[Query]) -> Vec<u8> {
        let text: String = queries
            .iter()
            .map(|query| format!("{} = ?;", query.request()))
            .collect();
        self.packet(&text)
    }

    /// 依順序送出指令；放不下時分成多個封包。
    pub fn commands(&mut self, commands: &[Command]) -> Vec<Vec<u8>> {
        let mut packets = Vec::new();
        let mut text = String::new();
        for command in commands {
            let command = command.text();
            if text.len() + command.len() > MAX_TEXT_BYTES {
                packets.push(self.packet(&text));
                text.clear();
            }
            text += &command;
        }
        if !text.is_empty() {
            packets.push(self.packet(&text));
        }
        packets
    }

    fn packet(&mut self, text: &str) -> Vec<u8> {
        self.frame = self.frame.wrapping_add(1);
        let mut packet = Vec::with_capacity(HEADER_BYTES + text.len());
        // 0x52 是文字協定，0x10 是 UTF-8；Matrix 預設接收名稱為 Command1 的文字
        packet.extend_from_slice(b"VBAN\x52\0\0\x10Command1\0\0\0\0\0\0\0\0");
        packet.extend_from_slice(&self.frame.to_le_bytes());
        packet.extend_from_slice(text.as_bytes());
        packet
    }
}

/// 取得回覆封包的內容；不是 Matrix 的回覆時回傳 `None`。
pub fn reply_text(packet: &[u8]) -> Option<&[u8]> {
    const PROTOCOL_MASK: u8 = 0xE0;
    const SERVICE: u8 = 0x60;
    let (header, text) = packet.split_at_checked(HEADER_BYTES)?;
    if !header.starts_with(b"VBAN") || header[4] & PROTOCOL_MASK != SERVICE {
        return None;
    }
    let end = text
        .iter()
        .rposition(|byte| *byte != 0)
        .map_or(0, |i| i + 1);
    Some(&text[..end])
}

/// 從累積的內容取出一個完整的回覆，得到等號左右兩邊；內容還不完整時保留下來。
pub fn take_statement(buffer: &mut Vec<u8>) -> Option<(String, String)> {
    loop {
        let mut quoted = false;
        // 裝置名稱可能含有分號，引號內的不算結尾
        let end = buffer.iter().position(|byte| {
            quoted ^= *byte == b'"';
            *byte == b';' && !quoted
        })?;
        let statement = String::from_utf8_lossy(&buffer[..end]).into_owned();
        buffer.drain(..=end);
        if let Some((target, value)) = statement.split_once('=') {
            let mut target: String = target.split_whitespace().collect();
            // 裝置的回覆會加上種類，例如 Slot(WIN1.OUT).Device.WDM
            if let Some(end) = target.find(").Device.") {
                target.truncate(end + ").Device".len());
            }
            // 延遲的回覆成功時會加上方向，錯誤時不會
            let slot = target.strip_prefix("Slot(");
            let slot = slot.and_then(|slot| slot.strip_suffix(").Delay.ms"));
            if let Some(slot) = slot.filter(|slot| !slot.contains('.')) {
                target = format!("Slot({slot}.OUT).Delay.ms");
            }
            return Some((target, value.trim().to_owned()));
        }
    }
}

/// 去掉前後的引號。
pub fn unquote(value: &str) -> &str {
    value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .unwrap_or(value)
}

/// 項目不存在或不適用。
pub fn is_error(value: &str) -> bool {
    value.is_empty() || value == "Err"
}

pub fn parse_gain(value: &str) -> Option<f64> {
    // Rust 認得 -inf；NaN 不是合理的音量
    value.parse().ok().filter(|gain: &f64| !gain.is_nan())
}

/// 引擎的執行狀態。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngineInfo {
    pub running: bool,
    /// 主時脈的插槽
    pub master: Option<String>,
    pub sample_rate: Option<u32>,
    pub buffer_size: Option<u32>,
}

/// 解讀 `1 (Running / master:ASIO32 / SR:48000 Hz / buffer: 64 smp)`。
pub fn parse_engine(value: &str) -> EngineInfo {
    let number = |label: &str| {
        let (_, rest) = value.split_once(label)?;
        rest.split_whitespace().next()?.parse().ok()
    };
    EngineInfo {
        running: value.starts_with('1'),
        master: value.split_once("master:").and_then(|(_, rest)| {
            let master = rest.split([' ', '/', ')']).next()?;
            (!master.is_empty()).then(|| master.to_owned())
        }),
        sample_rate: number("SR:"),
        buffer_size: number("buffer:"),
    }
}

/// 解讀 `"In:8, Out:8, MaxIn:8, MaxOut:8"`，得到輸入與輸出的聲道數。
pub fn parse_info(value: &str) -> Option<(u16, u16)> {
    let count = |label: &str| {
        unquote(value)
            .split(',')
            .find_map(|part| part.trim().strip_prefix(label)?.trim().parse().ok())
    };
    Some((count("In:")?, count("Out:")?))
}

/// 解讀以毫秒表示的延遲；不適用的插槽是 `None`。
pub fn parse_delay(value: &str) -> Option<f64> {
    let number = unquote(value).split_whitespace().next()?;
    number.parse().ok().filter(|delay: &f64| delay.is_finite())
}

/// 解讀 `"-25.9" ,"-100.0"`。
pub fn parse_levels(value: &str) -> Vec<Option<f64>> {
    value
        .split(',')
        .map(|level| parse_gain(unquote(level.trim())))
        .collect()
}

/// 取出 `"VB-Audio Matrix (Version: 2.0.3.0 64 Bits)"` 裡的版本。
pub fn parse_version(value: &str) -> Option<&str> {
    value
        .split_once("Version")?
        .1
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .find(|part| part.contains('.'))
}

/// `VB-Audio Matrix 2.0.3.0`，顯示在設定頁。
pub fn software_name(value: &str) -> Option<String> {
    let (name, _) = unquote(value).split_once("(Version")?;
    Some(format!("{} {}", name.trim(), parse_version(value)?))
}

/// 電平查詢從 x.0.2.7 開始提供；第一碼是產品，不代表新舊。
pub fn supports_levels(version: &str) -> bool {
    is_since(version, [0, 2, 7])
}

/// 一次查一條對角線從 x.0.1.2 開始提供；沒有它就不能找出接通的路由。
pub fn supports_ranges(version: &str) -> bool {
    is_since(version, [0, 1, 2])
}

fn is_since(version: &str, first: [u32; 3]) -> bool {
    let parts: Vec<u32> = version
        .split('.')
        .skip(1)
        .map_while(|part| part.parse().ok())
        .collect();
    parts.as_slice() >= first.as_slice()
}
