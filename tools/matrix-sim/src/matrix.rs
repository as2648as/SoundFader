use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::RangeInclusive;
use std::time::Duration;

use crate::{HEADER_BYTES, MAX_TEXT_BYTES};

const NO_GAIN: f64 = f64::NEG_INFINITY;

/// 插槽選用的裝置。
#[derive(Clone, Debug, PartialEq)]
pub enum Device {
    /// VAIO、VBAN 這類沒有裝置的插槽
    Unsupported,
    /// 可以選裝置，但還沒選
    Empty,
    Selected {
        kind: &'static str,
        name: String,
    },
}

/// 一個插槽。Windows 插槽的輸入與輸出是兩個獨立的插槽，例如 `WIN1.OUT`。
#[derive(Clone, Debug)]
pub struct Slot {
    pub inputs: usize,
    pub outputs: usize,
    pub max: usize,
    pub device: Device,
}

impl Slot {
    pub fn virtual_device(channels: usize) -> Self {
        Self {
            inputs: channels,
            outputs: channels,
            max: 8,
            device: Device::Unsupported,
        }
    }

    pub fn asio(inputs: usize, outputs: usize, max: usize, name: &str) -> Self {
        Self {
            inputs,
            outputs,
            max,
            device: Device::Selected {
                kind: "ASIO",
                name: name.to_owned(),
            },
        }
    }

    pub fn windows_output(channels: usize, name: &str) -> Self {
        Self {
            inputs: 0,
            outputs: channels,
            max: 8,
            device: Device::Selected {
                kind: "WDM",
                name: name.to_owned(),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Point {
    gain: f64,
    muted: bool,
}

/// 還沒接通的路由。
const NO_POINT: Point = Point {
    gain: NO_GAIN,
    muted: false,
};

/// 假的 Matrix。欄位可以直接改，用來做出各種狀況。
#[derive(Debug)]
pub struct Matrix {
    pub slots: BTreeMap<String, Slot>,
    /// 裝置停止的 ASIO 與 Windows 插槽，例如螢幕還沒醒來的 `WIN1.OUT`。插槽仍列出裝置與聲道數，
    /// 路由讀起來像沒有接通。VAIO 與 VBAN 沒有裝置，關閉時是聲道數變成 0
    pub stopped: BTreeSet<String>,
    /// 使用者在 Matrix 取的名稱，例如 `VAIO1.IN[1]`
    pub names: BTreeMap<String, String>,
    /// 輸出另外設定的延遲 (毫秒)，例如 `ASIO32.OUT`；沒有寫的是 0
    pub delays: BTreeMap<String, f64>,
    /// 目前的電平，例如 `VAIO1.IN[1]`；沒有寫的是 −100 dBFS
    pub levels: BTreeMap<String, f64>,
    pub version: [u32; 4],
    /// 音訊引擎是否在執行
    pub running: bool,
    /// 選單的「Limit Remote Gain to 0dBfs」
    pub limited: bool,
    /// 完全不回應
    pub offline: bool,
    /// 收到指令後多久才回覆
    pub delay: Duration,
    /// 接下來幾個回覆封包會遺失
    pub lose_replies: usize,
    /// 每幾個回覆封包遺失一個；0 是不遺失
    pub lose_every: usize,
    /// 回覆超過這個長度就拆成多個封包
    pub max_reply_bytes: usize,
    /// 記下收到的每個封包，用來量測；沒有取出時會一直增加
    pub records_requests: bool,
    /// 只能用方法改變的部分。公開是為了能寫 `..Matrix::default()`
    pub inner: Inner,
}

#[derive(Debug, Default)]
pub struct Inner {
    points: BTreeMap<(String, String), Point>,
    received: Vec<String>,
    level_queries: usize,
    requests: Vec<(Duration, String)>,
    reply_count: usize,
    replies: VecDeque<(Duration, Vec<u8>)>,
    restarting_until: Option<Duration>,
}

impl Default for Matrix {
    /// 常見的配置：一個 ASIO 輸出、一個麥克風輸入、一個 Windows 輸出、三個虛擬裝置與一個網路插槽。
    fn default() -> Self {
        let empty = |inputs, outputs, max, device| Slot {
            inputs,
            outputs,
            max,
            device,
        };
        let slots = [
            ("ASIO128", empty(0, 0, 128, Device::Empty)),
            ("ASIO64A", Slot::asio(2, 2, 64, "Desk Microphone ASIO")),
            ("ASIO64B", empty(0, 0, 64, Device::Empty)),
            ("ASIO32", Slot::asio(0, 2, 32, "Studio DAC ASIO")),
            ("WIN1.IN", empty(0, 0, 8, Device::Empty)),
            (
                "WIN1.OUT",
                Slot::windows_output(2, "Monitor (Display Audio)"),
            ),
            ("WIN2.OUT", empty(0, 0, 8, Device::Empty)),
            ("VAIO1", Slot::virtual_device(8)),
            ("VAIO2", Slot::virtual_device(8)),
            ("VAIO3", Slot::virtual_device(8)),
            ("VAIO4", Slot::virtual_device(0)),
            ("VBAN1", Slot::virtual_device(8)),
        ];
        let mut matrix = Self {
            slots: slots
                .into_iter()
                .map(|(id, slot)| (id.to_owned(), slot))
                .collect(),
            stopped: BTreeSet::new(),
            names: BTreeMap::new(),
            delays: BTreeMap::new(),
            levels: BTreeMap::new(),
            version: [2, 0, 3, 0],
            running: true,
            limited: false,
            offline: false,
            delay: Duration::ZERO,
            lose_replies: 0,
            lose_every: 0,
            records_requests: false,
            max_reply_bytes: MAX_TEXT_BYTES,
            inner: Inner::default(),
        };
        for (input, output, gain) in [
            ("VAIO1.IN[1]", "ASIO32.OUT[1]", 0.0),
            ("VAIO1.IN[2]", "ASIO32.OUT[2]", 0.0),
            ("VAIO2.IN[1]", "ASIO32.OUT[1]", -6.0),
            ("VAIO2.IN[2]", "ASIO32.OUT[2]", -8.0),
        ] {
            matrix.set_point(input, output, gain, false);
        }
        matrix
    }
}

impl Matrix {
    /// 34 個輸入聲道與 46 個輸出聲道，共 1,564 個交叉點；接通 24 組左右聲道。
    pub fn large() -> Self {
        let mut matrix = Self::default();
        matrix.inner.points.clear();
        for (id, slot) in [
            (
                "WIN1.OUT",
                Slot::windows_output(8, "Monitor (Display Audio)"),
            ),
            ("WIN2.OUT", Slot::windows_output(2, "Speakers (USB Audio)")),
        ] {
            matrix.slots.insert(id.to_owned(), slot);
        }
        for input in ["VAIO1", "VAIO2", "VAIO3", "VBAN1"] {
            for output in ["ASIO32", "WIN1", "WIN2", "ASIO64A", "VAIO1", "VBAN1"] {
                for channel in 1..=2 {
                    matrix.set_point(
                        &format!("{input}.IN[{channel}]"),
                        &format!("{output}.OUT[{channel}]"),
                        -6.0,
                        false,
                    );
                }
            }
        }
        matrix
    }

    /// 模擬使用者直接在 Matrix 改路由。
    pub fn set_point(&mut self, input: &str, output: &str, gain: f64, muted: bool) {
        self.inner
            .points
            .insert((input.to_owned(), output.to_owned()), Point { gain, muted });
    }

    /// 路由目前的音量與靜音；還沒接通時是負無限大。
    pub fn point(&self, input: &str, output: &str) -> (f64, bool) {
        let point = self
            .inner
            .points
            .get(&(input.to_owned(), output.to_owned()))
            .unwrap_or(&NO_POINT);
        (point.gain, point.muted)
    }

    /// 取出到目前為止收到的指令，查詢不算在內。
    pub fn take_commands(&mut self) -> Vec<String> {
        std::mem::take(&mut self.inner.received)
    }

    /// 從上次取出到現在，被查了幾次電平。
    pub fn take_level_queries(&mut self) -> usize {
        std::mem::take(&mut self.inner.level_queries)
    }

    /// 取出 [`Matrix::records_requests`] 記下的封包，內容是收到的時間與文字。
    pub fn take_requests(&mut self) -> Vec<(Duration, String)> {
        std::mem::take(&mut self.inner.requests)
    }

    /// 收到一個封包。
    pub fn receive(&mut self, now: Duration, datagram: &[u8]) {
        if self.offline || datagram.len() < HEADER_BYTES || !datagram.starts_with(b"VBAN") {
            return;
        }
        if self
            .inner
            .restarting_until
            .is_some_and(|until| now >= until)
        {
            self.inner.restarting_until = None;
            self.running = true;
        }
        let mut reply = String::new();
        let text = String::from_utf8_lossy(&datagram[HEADER_BYTES..]).into_owned();
        if self.records_requests {
            self.inner.requests.push((now, text.clone()));
        }
        for statement in text.split([';', '\n']).map(str::trim) {
            let Some((target, value)) = statement.split_once('=') else {
                continue;
            };
            let (target, value) = (target.trim(), value.trim());
            if value == "?" {
                self.inner.level_queries += usize::from(target.ends_with(").Level"));
                reply += &self.answer(target);
            } else {
                self.inner.received.push(format!("{target} = {value};"));
                self.command(now, target, value);
            }
        }
        for part in reply.as_bytes().chunks(self.max_reply_bytes) {
            if self.lose_replies > 0 {
                self.lose_replies -= 1;
                continue;
            }
            self.inner.reply_count += 1;
            if self.lose_every > 0 && self.inner.reply_count.is_multiple_of(self.lose_every) {
                continue;
            }
            let mut packet = b"VBAN\x60\x80\x02\x10Request Reply\0\0\0".to_vec();
            packet.extend_from_slice(&datagram[HEADER_BYTES - 4..HEADER_BYTES]);
            packet.extend_from_slice(part);
            self.inner.replies.push_back((now + self.delay, packet));
        }
    }

    /// 取出一個已經到時間的回覆封包。
    pub fn reply(&mut self, now: Duration) -> Option<Vec<u8>> {
        if self.next_reply()? > now {
            return None;
        }
        self.inner.replies.pop_front().map(|(_, packet)| packet)
    }

    /// 下一個回覆的時間。
    pub fn next_reply(&self) -> Option<Duration> {
        self.inner.replies.front().map(|(at, _)| *at)
    }

    fn command(&mut self, now: Duration, target: &str, value: &str) {
        if target == "Command.Restart" {
            self.running = false;
            self.inner.restarting_until = Some(now + Duration::from_millis(500));
            return;
        }
        let Some((input, output, property)) = parse_point(target) else {
            return;
        };
        if self.channel_state(&input) != Channel::Active
            || self.channel_state(&output) != Channel::Active
            || self.is_stopped(&input)
            || self.is_stopped(&output)
        {
            return;
        }
        let point = self.inner.points.entry((input, output)).or_insert(NO_POINT);
        match (property, value.parse::<f64>()) {
            ("dBGain", Ok(gain)) => {
                let max = if self.limited { 0.0 } else { 24.0 };
                point.gain = (gain.clamp(-100.0, max) * 10.0).round() / 10.0;
            }
            ("Mute", Ok(muted)) => point.muted = muted != 0.0,
            _ => {}
        }
    }

    fn answer(&self, target: &str) -> String {
        if let Some(delay) = self.answer_delay(target) {
            return delay;
        }
        // 只有裝置的回覆會在名稱後面加上種類，等號前也只有一個空格
        let slot = target
            .strip_prefix("Slot(")
            .and_then(|target| target.strip_suffix(").Device"))
            .and_then(|id| self.slots.get(id));
        match slot.map(|slot| &slot.device) {
            Some(Device::Empty) => format!("{target} = \"\";"),
            Some(Device::Selected { kind, name }) => format!("{target}.{kind} = \"{name}\";"),
            _ => format!("{target}  = {};", self.query(target)),
        }
    }

    /// 只有 Windows 插槽的名稱可以加方向，但成功時的回覆都會加上；不適用時和其他錯誤相同。
    fn answer_delay(&self, target: &str) -> Option<String> {
        let ("Slot", slot, "Delay.ms") = parse_target(target)? else {
            return None;
        };
        self.slots.get(slot)?;
        let side = match slot.split_once('.') {
            None => format!("{slot}.OUT"),
            Some((_, "OUT")) => slot.to_owned(),
            Some(_) => return None,
        };
        let delay = self.delays.get(&side).unwrap_or(&0.0);
        Some(format!("Slot({side}).Delay.ms = {delay:.2};"))
    }

    fn query(&self, target: &str) -> String {
        const ERROR: &str = " Err";
        let [major, minor, patch, build] = self.version;
        if target == "Command.Version" {
            return format!(
                "\"VB-Audio Matrix (Version: {major}.{minor}.{patch}.{build} 64 Bits)\""
            );
        }
        if target == "Command.Engine" {
            return if self.running {
                "1 (Running / master:ASIO32 / SR:48000 Hz / buffer: 64 smp)".to_owned()
            } else {
                "0 (Stopped)".to_owned()
            };
        }
        if let Some(values) = self.query_range(target) {
            return values;
        }
        if let Some((input, output, property)) = parse_point(target) {
            return match (self.channel_state(&input), self.channel_state(&output)) {
                (Channel::Active, Channel::Active) => {
                    // 引擎或裝置停止時，真的 Matrix 的回覆和還沒接通的路由相同，不是錯誤
                    let is_stopped =
                        !self.running || self.is_stopped(&input) || self.is_stopped(&output);
                    let (gain, muted) = if is_stopped {
                        (NO_GAIN, false)
                    } else {
                        self.point(&input, &output)
                    };
                    match property {
                        "dBGain" => format_gain(gain),
                        "Mute" => u8::from(muted).to_string(),
                        _ => ERROR.to_owned(),
                    }
                }
                // 插槽在使用中，但沒有這個聲道時，真的 Matrix 回覆空白
                (Channel::Active | Channel::Inactive, Channel::Active | Channel::Inactive) => {
                    String::new()
                }
                _ => ERROR.to_owned(),
            };
        }
        let Some((kind, inner, property)) = parse_target(target) else {
            return ERROR.to_owned();
        };
        match (kind, property) {
            // 兩種狀態各自只適用一種插槽：有裝置的看 RunningStatus，VAIO 與 VBAN 看 Online
            ("Slot", "Online") => match self.slots.get(inner) {
                None => ERROR.to_owned(),
                Some(slot) if slot.device == Device::Unsupported => {
                    u8::from(slot.inputs + slot.outputs > 0).to_string()
                }
                Some(_) => "-".to_owned(),
            },
            ("Slot", "RunningStatus") => match self.slots.get(inner).map(|slot| &slot.device) {
                None | Some(Device::Unsupported) => ERROR.to_owned(),
                Some(Device::Empty) => "0".to_owned(),
                Some(Device::Selected { .. }) => {
                    u8::from(self.running && !self.stopped.contains(inner)).to_string()
                }
            },
            ("Slot", "Info") => match self.slots.get(inner) {
                None => ERROR.to_owned(),
                Some(slot) => {
                    let max_in = if inner.ends_with(".OUT") { 0 } else { slot.max };
                    let max_out = if inner.ends_with(".IN") { 0 } else { slot.max };
                    format!(
                        "\"In:{}, Out:{}, MaxIn:{max_in}, MaxOut:{max_out}\"",
                        slot.inputs, slot.outputs
                    )
                }
            },
            ("Input" | "Output", "Name") => match self.channel_state(inner) {
                Channel::Unknown => ERROR.to_owned(),
                _ => format!(
                    "\"{}\"",
                    self.names.get(inner).map(String::as_str).unwrap_or("")
                ),
            },
            ("Input" | "Output", "Level") if self.version[1..] >= [0, 2, 7][..] => {
                let Some((slot, channels)) = parse_range(inner) else {
                    return ERROR.to_owned();
                };
                let levels: Vec<String> = channels
                    .map(|channel| format!("{slot}[{channel}]"))
                    .filter(|id| self.channel_state(id) == Channel::Active)
                    .map(|id| format!("\"{:.1}\"", self.levels.get(&id).unwrap_or(&-100.0)))
                    .collect();
                if levels.is_empty() {
                    ERROR.to_owned()
                } else {
                    levels.join(" ,")
                }
            }
            _ => ERROR.to_owned(),
        }
    }

    /// 範圍查詢，格式抄自真機：路由只回覆對角線，也就是第一個接第一個、第二個接第二個。
    /// 還沒有確認兩邊長度不同時怎麼回覆，先當成錯誤，才不會不小心用到。
    fn query_range(&self, target: &str) -> Option<String> {
        let (kind, inner, property) = parse_target(target)?;
        let each = |side: &str| -> Option<Vec<String>> {
            let (slot, channels) = parse_range(side.trim())?;
            Some(
                channels
                    .map(|channel| format!("{slot}[{channel}]"))
                    .collect(),
            )
        };
        let targets: Vec<String> = match (kind, property) {
            ("Point", "dBGain" | "Mute") if inner.contains("..") => {
                let (input, output) = inner.split_once(',')?;
                let (inputs, outputs) = (each(input)?, each(output)?);
                if inputs.len() != outputs.len() {
                    return Some(" Err".to_owned());
                }
                let points = inputs.iter().zip(&outputs);
                points
                    .map(|(input, output)| format!("Point({input},{output}).{property}"))
                    .collect()
            }
            ("Input" | "Output", "Name") if inner.contains("..") => each(inner)?
                .iter()
                .map(|channel| format!("{kind}({channel}).Name"))
                .collect(),
            _ => return None,
        };
        let values: Vec<String> = targets.iter().map(|target| self.query(target)).collect();
        Some(values.join(" ,"))
    }

    /// `WIN1.OUT[1]` 這個聲道的裝置是不是停止。
    fn is_stopped(&self, channel: &str) -> bool {
        // Windows 插槽的名稱包含方向，例如 `WIN1.OUT`；其他的不包含
        let side = channel.split('[').next().unwrap_or_default();
        let slot = side.split('.').next().unwrap_or_default();
        self.stopped.contains(side) || self.stopped.contains(slot)
    }

    /// `VAIO1.IN[1]` 這個聲道能不能用。
    fn channel_state(&self, id: &str) -> Channel {
        let Some((side, channels)) = parse_range(id) else {
            return Channel::Unknown;
        };
        let Some((slot, direction)) = side.split_once('.') else {
            return Channel::Unknown;
        };
        // Windows 插槽的輸入與輸出分開
        let Some(slot) = self.slots.get(side).or_else(|| self.slots.get(slot)) else {
            return Channel::Unknown;
        };
        let count = if direction == "IN" {
            slot.inputs
        } else {
            slot.outputs
        };
        match *channels.start() {
            _ if count == 0 => Channel::Unknown,
            channel if channel <= count => Channel::Active,
            _ => Channel::Inactive,
        }
    }
}

#[derive(PartialEq)]
enum Channel {
    Active,
    Inactive,
    Unknown,
}

fn format_gain(gain: f64) -> String {
    if gain == NO_GAIN {
        "-inf".to_owned()
    } else {
        format!("{gain:.1}")
    }
}

/// 把 `Slot(ASIO32).Info` 拆成種類、括號內容與屬性。
fn parse_target(target: &str) -> Option<(&str, &str, &str)> {
    let (kind, rest) = target.split_once('(')?;
    let (inner, property) = rest.split_once(").")?;
    Some((kind, inner, property))
}

fn parse_point(target: &str) -> Option<(String, String, &str)> {
    let ("Point", inner, property) = parse_target(target)? else {
        return None;
    };
    let (input, output) = inner.split_once(',')?;
    Some((input.trim().to_owned(), output.trim().to_owned(), property))
}

/// `VAIO1.IN[1]` 或 `VAIO1.IN[1..8]`。
fn parse_range(id: &str) -> Option<(&str, RangeInclusive<usize>)> {
    let (slot, channels) = id.strip_suffix(']')?.split_once('[')?;
    let (first, last) = channels.split_once("..").unwrap_or((channels, channels));
    Some((slot, first.parse().ok()?..=last.parse().ok()?))
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    fn packet(text: &str) -> Vec<u8> {
        let mut packet = b"VBAN\x52\0\0\x10Command1\0\0\0\0\0\0\0\0\x07\0\0\0".to_vec();
        packet.extend_from_slice(text.as_bytes());
        packet
    }

    /// 送出一個封包，取得每個回覆封包的文字。
    fn ask(matrix: &mut Matrix, text: &str) -> Vec<String> {
        matrix.receive(Duration::ZERO, &packet(text));
        std::iter::from_fn(|| matrix.reply(Duration::ZERO))
            .map(|reply| String::from_utf8(reply[HEADER_BYTES..].to_vec()).unwrap())
            .collect()
    }

    /// 格式抄自真的 Matrix 2.0.3.0 的回覆。
    #[test]
    fn 查詢各種狀態_回覆和真的Matrix相同的格式() {
        let mut matrix = Matrix::default();
        matrix.levels.insert("VAIO1.IN[1]".into(), -25.9);
        let cases = [
            (
                "Command.Engine = ?;",
                "Command.Engine  = 1 (Running / master:ASIO32 / SR:48000 Hz / buffer: 64 smp);",
            ),
            (
                "Slot(ASIO32).Info = ?;",
                r#"Slot(ASIO32).Info  = "In:0, Out:2, MaxIn:32, MaxOut:32";"#,
            ),
            ("Slot(WIN1).Info = ?;", "Slot(WIN1).Info  =  Err;"),
            ("Slot(VAIO1).Device = ?;", "Slot(VAIO1).Device  =  Err;"),
            (
                "Slot(ASIO32).Device = ?;",
                r#"Slot(ASIO32).Device.ASIO = "Studio DAC ASIO";"#,
            ),
            ("Slot(WIN1.IN).Device = ?;", r#"Slot(WIN1.IN).Device = "";"#),
            (
                "Input(VAIO1.IN[1]).Name = ?;",
                r#"Input(VAIO1.IN[1]).Name  = "";"#,
            ),
            (
                "Input(VAIO1.IN[1..2]).Level = ?;",
                r#"Input(VAIO1.IN[1..2]).Level  = "-25.9" ,"-100.0";"#,
            ),
            (
                "Point(VAIO1.IN[1],ASIO32.OUT[1]).dBGain = ?;",
                "Point(VAIO1.IN[1],ASIO32.OUT[1]).dBGain  = 0.0;",
            ),
            (
                "Point(VAIO1.IN[3],ASIO32.OUT[1]).dBGain = ?;",
                "Point(VAIO1.IN[3],ASIO32.OUT[1]).dBGain  = -inf;",
            ),
            (
                "Point(VAIO1.IN[1],WIN1.OUT[3]).Mute = ?;",
                "Point(VAIO1.IN[1],WIN1.OUT[3]).Mute  = ;",
            ),
            (
                "Point(VAIO1.IN[1],WIN2.OUT[1]).Mute = ?;",
                "Point(VAIO1.IN[1],WIN2.OUT[1]).Mute  =  Err;",
            ),
        ];
        for (query, reply) in cases {
            assert_eq!(ask(&mut matrix, query), [reply]);
        }
    }

    /// 抄自真機。回覆的名稱和查詢的不一定相同。
    #[test]
    fn 查詢輸出的延遲_依插槽種類使用不同的名稱() {
        let mut matrix = Matrix::default();
        for (query, reply) in [
            ("ASIO64A", "Slot(ASIO64A.OUT).Delay.ms = 0.00;"),
            ("ASIO64A.OUT", "Slot(ASIO64A.OUT).Delay.ms  =  Err;"),
            ("ASIO64A.IN", "Slot(ASIO64A.IN).Delay.ms  =  Err;"),
            ("ASIO128", "Slot(ASIO128.OUT).Delay.ms = 0.00;"),
            ("VAIO1", "Slot(VAIO1.OUT).Delay.ms = 0.00;"),
            ("VAIO1.OUT", "Slot(VAIO1.OUT).Delay.ms  =  Err;"),
            ("VBAN1", "Slot(VBAN1.OUT).Delay.ms = 0.00;"),
            ("WIN1", "Slot(WIN1).Delay.ms  =  Err;"),
            ("WIN1.OUT", "Slot(WIN1.OUT).Delay.ms = 0.00;"),
            ("WIN2.OUT", "Slot(WIN2.OUT).Delay.ms = 0.00;"),
            ("WIN1.IN", "Slot(WIN1.IN).Delay.ms  =  Err;"),
        ] {
            let query = format!("Slot({query}).Delay.ms = ?;");
            assert_eq!(ask(&mut matrix, &query), [reply]);
        }
    }

    /// 抄自真機。有裝置的插槽停止時，只有 `RunningStatus` 不同；VAIO 與 VBAN 關閉時沒有聲道。
    #[test]
    fn 插槽的狀態_依種類回覆不同的欄位() {
        let mut matrix = Matrix::default();
        matrix.stopped.insert("WIN1.OUT".into());
        for (slot, online, running, info) in [
            ("WIN1.OUT", "-", "0", "\"In:0, Out:2, MaxIn:0, MaxOut:8\""),
            ("WIN1.IN", "-", "0", "\"In:0, Out:0, MaxIn:8, MaxOut:0\""),
            ("WIN2.OUT", "-", "0", "\"In:0, Out:0, MaxIn:0, MaxOut:8\""),
            ("WIN1", " Err", " Err", " Err"),
            ("ASIO64A", "-", "1", "\"In:2, Out:2, MaxIn:64, MaxOut:64\""),
            ("ASIO64B", "-", "0", "\"In:0, Out:0, MaxIn:64, MaxOut:64\""),
            ("ASIO32", "-", "1", "\"In:0, Out:2, MaxIn:32, MaxOut:32\""),
            ("VAIO1", "1", " Err", "\"In:8, Out:8, MaxIn:8, MaxOut:8\""),
            ("VAIO4", "0", " Err", "\"In:0, Out:0, MaxIn:8, MaxOut:8\""),
            ("VBAN1", "1", " Err", "\"In:8, Out:8, MaxIn:8, MaxOut:8\""),
        ] {
            for (property, value) in [
                ("Online", online),
                ("RunningStatus", running),
                ("Info", info),
            ] {
                let target = format!("Slot({slot}).{property}");
                let reply = ask(&mut matrix, &format!("{target} = ?;"));
                assert_eq!(reply, [format!("{target}  = {value};")]);
            }
        }
    }

    /// 抄自螢幕還沒醒來時的真機：查詢都正常回覆，只有路由像沒有接通。
    #[test]
    fn 裝置停止_路由像沒有接通_恢復後不變() {
        let mut matrix = Matrix::default();
        matrix.set_point("VAIO1.IN[1]", "WIN1.OUT[1]", -3.0, true);
        matrix.stopped.insert("WIN1.OUT".into());
        let check = |matrix: &mut Matrix, replies: &[&str]| {
            for reply in replies {
                let target = reply.split(" = ").next().unwrap().trim();
                let query = format!("{} = ?;", target.replace(".Device.WDM", ".Device"));
                assert_eq!(ask(matrix, &query), [*reply]);
            }
        };
        check(
            &mut matrix,
            &[
                r#"Slot(WIN1.OUT).Device.WDM = "Monitor (Display Audio)";"#,
                r#"Output(WIN1.OUT[1]).Name  = "";"#,
                r#"Output(WIN1.OUT[1..2]).Level  = "-100.0" ,"-100.0";"#,
                "Point(VAIO1.IN[1],WIN1.OUT[1]).dBGain  = -inf;",
                "Point(VAIO1.IN[1],WIN1.OUT[1]).Mute  = 0;",
                "Point(VAIO1.IN[1],WIN1.OUT[3]).dBGain  = ;",
            ],
        );
        matrix.stopped.clear();
        check(
            &mut matrix,
            &[
                "Slot(WIN1.OUT).RunningStatus  = 1;",
                "Point(VAIO1.IN[1],WIN1.OUT[1]).dBGain  = -3.0;",
                "Point(VAIO1.IN[1],WIN1.OUT[1]).Mute  = 1;",
            ],
        );
    }

    #[test]
    fn 未接通的路由先靜音_仍沒有音量() {
        let mut matrix = Matrix::default();
        ask(&mut matrix, "Point(VAIO3.IN[1],ASIO32.OUT[1]).Mute = 1;");
        assert_eq!(
            matrix.point("VAIO3.IN[1]", "ASIO32.OUT[1]"),
            (f64::NEG_INFINITY, true)
        );
    }

    #[test]
    fn 限制遠端增益_超過0dB的音量停在0() {
        let mut matrix = Matrix {
            limited: true,
            ..Matrix::default()
        };
        ask(
            &mut matrix,
            "Point(VAIO1.IN[1],ASIO32.OUT[1]).dBGain = 6.0;",
        );
        assert_eq!(matrix.point("VAIO1.IN[1]", "ASIO32.OUT[1]"), (0.0, false));
    }

    #[test]
    fn 回覆超過一個封包_拆成多個且內容完整() {
        let query = "Point(VAIO1.IN[1],ASIO32.OUT[1]).dBGain = ?;".repeat(40);
        let replies = ask(&mut Matrix::default(), &query);
        assert_eq!(replies.len(), 2);
        assert_eq!(
            replies.concat(),
            "Point(VAIO1.IN[1],ASIO32.OUT[1]).dBGain  = 0.0;".repeat(40)
        );
    }

    #[test]
    fn 沒有電平查詢的舊版本_電平回覆錯誤() {
        let mut matrix = Matrix {
            version: [2, 0, 2, 6],
            ..Matrix::default()
        };
        assert_eq!(
            ask(&mut matrix, "Output(ASIO32.OUT[1..2]).Level = ?;"),
            ["Output(ASIO32.OUT[1..2]).Level  =  Err;"]
        );
    }

    #[test]
    fn 大的配置_共1564個交叉點都能查詢() {
        let mut matrix = Matrix::large();
        let channels = |matrix: &Matrix, direction: &str| -> Vec<String> {
            let sides = matrix.slots.iter().flat_map(|(id, slot)| {
                let count = if direction == "IN" {
                    slot.inputs
                } else {
                    slot.outputs
                };
                let slot = id.split('.').next().unwrap();
                (1..=count).map(move |number| format!("{slot}.{direction}[{number}]"))
            });
            sides.collect()
        };
        let (inputs, outputs) = (channels(&matrix, "IN"), channels(&matrix, "OUT"));
        assert_eq!((inputs.len(), outputs.len()), (34, 46));
        let linked = inputs
            .iter()
            .flat_map(|input| outputs.iter().map(move |output| (input, output)))
            .filter(|(input, output)| {
                let query = format!("Point({input},{output}).dBGain = ?;");
                let [reply] = &ask(&mut matrix, &query)[..] else {
                    panic!("沒有回覆");
                };
                assert!(!reply.contains("Err") && !reply.ends_with("= ;"), "{reply}");
                !reply.ends_with("-inf;")
            });
        assert_eq!(linked.count(), 48);
    }

    /// 路由的格式抄自真的 Matrix 2.0.3.0。
    #[test]
    fn 範圍查詢_路由只回覆對角線() {
        let mut matrix = Matrix::default();
        matrix.names.insert("VAIO1.IN[2]".into(), "音樂".into());
        matrix.set_point("VAIO1.IN[1]", "ASIO32.OUT[2]", -3.0, false);
        matrix.set_point("VAIO1.IN[2]", "ASIO32.OUT[2]", -8.0, true);
        for (query, value) in [
            ("Point(VAIO1.IN[1..2],ASIO32.OUT[1..2]).dBGain", "0.0 ,-8.0"),
            ("Point(VAIO1.IN[1..2],ASIO32.OUT[1..2]).Mute", "0 ,1"),
            (
                "Point(VAIO2.IN[2..4],VAIO1.OUT[1..3]).dBGain",
                "-inf ,-inf ,-inf",
            ),
            ("Input(VAIO1.IN[1..3]).Name", "\"\" ,\"音樂\" ,\"\""),
        ] {
            let reply = ask(&mut matrix, &format!("{query} = ?;"));
            assert_eq!(reply, [format!("{query}  = {value};")]);
        }
    }

    #[test]
    fn 範圍查詢兩邊長度不同_回覆錯誤() {
        let query = "Point(VAIO1.IN[1..2],ASIO32.OUT[1..1]).dBGain";
        assert_eq!(
            ask(&mut Matrix::default(), &format!("{query} = ?;")),
            [format!("{query}  =  Err;")]
        );
    }

    #[test]
    fn 每三個回覆遺失一個_其他照常回覆() {
        let mut matrix = Matrix {
            lose_every: 3,
            ..Matrix::default()
        };
        let replies = [(); 7].map(|()| ask(&mut matrix, "Command.Engine = ?;").len());
        assert_eq!(replies, [1, 1, 0, 1, 1, 0, 1]);
    }

    #[test]
    fn 延遲_遺失與離線_依設定影響回覆() {
        let query = packet("Command.Engine = ?;");
        let mut matrix = Matrix {
            delay: Duration::from_millis(20),
            lose_replies: 1,
            ..Matrix::default()
        };
        matrix.receive(Duration::ZERO, &query);
        assert_eq!(matrix.next_reply(), None);
        matrix.receive(Duration::ZERO, &query);
        assert_eq!(matrix.reply(Duration::from_millis(19)), None);
        assert!(matrix.reply(Duration::from_millis(20)).is_some());
        matrix.offline = true;
        matrix.receive(Duration::ZERO, &query);
        assert_eq!(matrix.next_reply(), None);
    }
}
