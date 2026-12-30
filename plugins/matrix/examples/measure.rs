//! 量測插件連著大型配置的假 Matrix 時，各種查詢的頻率與延遲。只會連到自己開的假 Matrix。
//!
//! 用法：`measure <soundfader-matrix.exe> <假 Matrix 的回覆延遲，毫秒> <每幾個回覆遺失一個> <秒數> [hidden]`

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::json;
use sf_host::{Logs, PluginEvent, PluginHost, PluginMessage, PluginPackage, Timing};
use sf_matrix_sim::{Matrix, Server};
use sf_protocol::{Configure, Connection, Db, Set, SetItem, Value, Watch};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// 連上後先跑一段時間，不算進結果。
const WARM_UP: Duration = Duration::from_secs(8);
const SET_INTERVAL: Duration = Duration::from_millis(487);
/// 接法改變後，重讀整個插槽最久要多久。
const REVIEW: Duration = Duration::from_secs(20);
/// 新路由最久等多久。
const FIND_LIMIT: Duration = Duration::from_secs(240);
/// 真的 Matrix 使用的連接埠。
const MATRIX_PORT: u16 = 6980;

/// 收到的訊息與時間。
#[derive(Default)]
struct Received {
    connected: bool,
    process: u32,
    meters: Vec<Instant>,
    values: BTreeMap<String, (Value, Instant)>,
    changed: Vec<Instant>,
    offline: usize,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [plugin, delay, lose, seconds, rest @ ..] = &arguments[..] else {
        return Err("用法：measure <插件> <延遲毫秒> <每幾個遺失一個> <秒數> [hidden]".into());
    };
    let is_hidden = rest.iter().any(|argument| argument == "hidden");
    let seconds = Duration::from_secs(seconds.parse()?);
    let server = Server::start(Matrix {
        delay: Duration::from_millis(delay.parse()?),
        lose_every: lose.parse()?,
        records_requests: true,
        ..Matrix::large()
    })?;
    assert_ne!(server.port(), MATRIX_PORT);

    let folder = plugin_folder(Path::new(plugin), server.port())?;
    let mut host = PluginHost::new(Logs::open(folder.join("logs")), Timing::default());
    let (plugin, mut events) = host.start(PluginPackage::load(&folder)?)?;
    let received = Arc::new(Mutex::new(Received::default()));
    tokio::spawn({
        let received = received.clone();
        async move {
            while let Some(event) = events.recv().await {
                record(&mut received.lock().unwrap(), event);
            }
        }
    });
    until(|| received.lock().unwrap().process != 0).await;
    let opened = Instant::now();
    plugin.request(&Configure::default()).await?;
    until(|| received.lock().unwrap().connected).await;

    // 找完後，輸出才會列出每個有接線的電平
    let catalog = loop {
        let catalog = plugin.list(Vec::new()).await?;
        if !catalog.searching {
            break catalog;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    let routes: Vec<String> = ["VAIO1", "VAIO2", "VAIO3", "VBAN1"]
        .iter()
        .flat_map(|input| {
            ["ASIO32", "WIN1", "WIN2", "ASIO64A", "VAIO1", "VBAN1"].map(|output| (input, output))
        })
        .flat_map(|(input, output)| {
            [1, 2].map(|channel| format!("{input}.IN/{channel}>{output}.OUT/{channel}"))
        })
        .collect();
    let totals = catalog.faders.iter().filter(|fader| fader.source.is_none());
    let channels = totals.flat_map(|fader| &fader.meters);
    let channels = channels.chain(catalog.sources.iter().flat_map(|source| &source.meters));
    let meters: Vec<String> = channels
        .cloned()
        .chain(routes.iter().map(|route| format!("e:{route}")))
        .collect();
    let watch = Watch {
        items: routes
            .iter()
            .flat_map(|route| [format!("g:{route}"), format!("m:{route}")])
            .collect(),
        meters: if is_hidden { vec![] } else { meters },
    };
    plugin.request(&watch).await?;
    tokio::time::sleep(WARM_UP).await;
    let first = server.matrix().take_requests();

    let (process, own) = (received.lock().unwrap().process, unsafe {
        GetCurrentProcess()
    });
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process)? };
    let cpu = (cpu_time(process)?, cpu_time(own)?);
    received.lock().unwrap().meters.clear();
    let started = Instant::now();
    let mut settings = Vec::new();
    let mut lost_settings = 0;
    for index in 0.. {
        if started.elapsed() >= seconds {
            break;
        }
        let pair = index % (routes.len() / 2) * 2;
        let gain = -7.0 - f64::from(u8::try_from(index % 200)?) / 10.0;
        let ids = [&routes[pair], &routes[pair + 1]].map(|route| format!("g:{route}"));
        let value = Value::Level(Db(gain));
        let sent = Instant::now();
        let items = ids.iter().map(|id| SetItem {
            id: id.clone(),
            value: value.clone(),
            create: false,
        });
        let items = items.collect();
        plugin.request(&Set { batch: 1, items }).await?;
        let read_back = || {
            let received = received.lock().unwrap();
            let times = ids.iter().map(|id| match received.values.get(id) {
                Some((read, at)) if *read == value => Some(*at),
                _ => None,
            });
            times.collect::<Option<Vec<_>>>()?.into_iter().max()
        };
        loop {
            if let Some(at) = read_back() {
                settings.push(milliseconds(at - sent));
                break;
            }
            if sent.elapsed() > Duration::from_secs(3) {
                lost_settings += 1;
                break;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        tokio::time::sleep(SET_INTERVAL.saturating_sub(sent.elapsed())).await;
    }
    let elapsed = started.elapsed().as_secs_f64();
    let percent =
        |before: Duration, after: Duration| round((after - before).as_secs_f64() / elapsed * 100.0);
    let plugin_cpu = percent(cpu.0, cpu_time(process)?);
    let host_cpu = percent(cpu.1, cpu_time(own)?);
    unsafe { CloseHandle(process)? };
    let requests = server.matrix().take_requests();
    let meter_count = received.lock().unwrap().meters.len();

    // 在 Matrix 接通三支新的，看多久後通知
    let mut found = Vec::new();
    if rest.iter().any(|argument| argument == "find") {
        for links in [
            // 左右接左右
            ["ASIO64A.IN[1]>VAIO2.OUT[1]", "ASIO64A.IN[2]>VAIO2.OUT[2]"],
            // 單聲道接到左右兩邊
            ["ASIO64A.IN[1]>VAIO3.OUT[1]", "ASIO64A.IN[1]>VAIO3.OUT[2]"],
            // 後面的聲道
            ["VBAN1.IN[1]>WIN1.OUT[7]", "VBAN1.IN[2]>WIN1.OUT[8]"],
        ] {
            let count = received.lock().unwrap().changed.len();
            let linked = Instant::now();
            for link in links {
                let (input, output) = link.split_once('>').expect("上面寫的格式");
                server.matrix().set_point(input, output, -9.0, false);
            }
            while received.lock().unwrap().changed.len() == count && linked.elapsed() < FIND_LIMIT {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            let changed = received.lock().unwrap().changed.get(count).copied();
            found.push(changed.map(|at| milliseconds(at - linked) / 1000.0));
            // ASIO 的插槽重讀完會再通知一次，不能算成下一支
            tokio::time::sleep(REVIEW).await;
        }
    }
    let later = server.matrix().take_requests();
    let kinds = |requests: &[(Duration, String)], kind: Kind| -> Vec<f64> {
        let of_kind = requests.iter().filter(|(_, text)| Kind::of(text) == kind);
        of_kind.map(|(at, _)| at.as_secs_f64()).collect()
    };
    let count = |kind| round(kinds(&requests, kind).len() as f64 / elapsed);
    let scans: Vec<f64> = requests
        .iter()
        .filter(|(_, text)| text.contains("Command.Engine"))
        .map(|(at, _)| at.as_secs_f64())
        .collect();
    let finds = kinds(&requests, Kind::Find);
    let all: Vec<_> = first
        .iter()
        .chain(&requests)
        .chain(&later)
        .cloned()
        .collect();
    println!(
        "{}",
        json!({
            "metersPerSecond": round(meter_count as f64 / elapsed),
            "setMs": summary(settings),
            "setsWithoutReply": lost_settings,
            "scanSeconds": summary(gaps(&scans)),
            "queriesPerSecond": {
                "level": count(Kind::Level), "poll": count(Kind::Poll),
                "scan": count(Kind::Scan), "find": count(Kind::Find),
            },
            "queryGapMs": summary(gaps(
                &requests.iter().map(|(at, _)| at.as_secs_f64() * 1000.0).collect::<Vec<_>>()
            )),
            "mostFindsPerSecond": most_per_second(&finds),
            "mostFindsPerSecondAfterFirstRound": most_per_second(&after_first_round(&all)),
            "roundSeconds": rounds(&all),
            "firstRoundSeconds": first_round(&all),
            "foundSeconds": found,
            "offline": received.lock().unwrap().offline,
            "pluginCpuPercentOfOneCore": plugin_cpu,
            "hostAndSimCpuPercentOfOneCore": host_cpu,
            "connectedAfterMs": milliseconds(opened.elapsed()) as u64,
        })
    );
    host.shutdown().await;
    Ok(())
}

fn plugin_folder(executable: &Path, port: u16) -> Result<PathBuf, Box<dyn Error>> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"));
    let folder = executable.with_extension("measure");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("locales"))?;
    fs::copy(executable, folder.join("soundfader-matrix.exe"))?;
    for locale in fs::read_dir(source.join("locales"))? {
        let locale = locale?;
        fs::copy(
            locale.path(),
            folder.join("locales").join(locale.file_name()),
        )?;
    }
    let manifest = fs::read_to_string(source.join("plugin.json"))?;
    let run = format!(r#""soundfader-matrix.exe", "--port", "{port}""#);
    let manifest = manifest.replace(r#""soundfader-matrix.exe""#, &run);
    assert!(manifest.contains("--port"));
    fs::write(folder.join("plugin.json"), manifest)?;
    Ok(folder)
}

fn record(received: &mut Received, event: PluginEvent) {
    let now = Instant::now();
    match event {
        PluginEvent::Running { process_id } => received.process = process_id,
        PluginEvent::Message(PluginMessage::Meter(_)) => received.meters.push(now),
        PluginEvent::Message(PluginMessage::Changed) => received.changed.push(now),
        PluginEvent::Message(PluginMessage::State(state)) => {
            let items = state.items.into_iter();
            received
                .values
                .extend(items.filter_map(|item| Some((item.id, (item.value?, now)))));
        }
        PluginEvent::Message(PluginMessage::Status(status)) => {
            received.connected = status.connection == Connection::Connected;
            received.offline += usize::from(status.connection == Connection::Offline);
        }
        _ => {}
    }
}

async fn until(is_ready: impl Fn() -> bool) {
    while !is_ready() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Level,
    /// 定時讀取推桿，以及寫入後的讀回
    Poll,
    Scan,
    Find,
    Command,
}

impl Kind {
    fn of(text: &str) -> Self {
        if !text.contains("= ?;") {
            Self::Command
        } else if text.contains(").Level") {
            Self::Level
        } else if text.contains(").Mute") {
            Self::Poll
        } else if text.contains(").dBGain") {
            Self::Find
        } else {
            Self::Scan
        }
    }
}

/// 每個點隔多久再查一次，也就是新路由最慢多久查到。
fn rounds(requests: &[(Duration, String)]) -> serde_json::Value {
    let mut last = BTreeMap::new();
    let mut gaps = Vec::new();
    for (at, text) in requests {
        if Kind::of(text) == Kind::Find {
            for point in text.split(';').filter(|point| !point.trim().is_empty()) {
                if let Some(before) = last.insert(point.to_owned(), *at) {
                    gaps.push((*at - before).as_secs_f64());
                }
            }
        }
    }
    summary(gaps)
}

/// 每個點都查過之後的查詢時間。
fn after_first_round(requests: &[(Duration, String)]) -> Vec<f64> {
    let mut seen = BTreeSet::new();
    let mut times = Vec::new();
    for (at, text) in requests
        .iter()
        .filter(|(_, text)| Kind::of(text) == Kind::Find)
    {
        for point in text.split(';').filter(|point| !point.trim().is_empty()) {
            if seen.insert(point) {
                times.clear();
            }
        }
        times.push(at.as_secs_f64());
    }
    times
}

/// 從第一次查詢到每個點都查過，花了幾秒。
fn first_round(requests: &[(Duration, String)]) -> Option<f64> {
    let mut seen = BTreeSet::new();
    let mut finds = requests
        .iter()
        .filter(|(_, text)| Kind::of(text) == Kind::Find)
        .peekable();
    let (started, _) = finds.peek()?;
    let mut last = *started;
    for (at, text) in finds {
        for point in text.split(';').filter(|point| !point.trim().is_empty()) {
            if seen.insert(point) {
                last = *at;
            }
        }
    }
    Some(round((last - *started).as_secs_f64()))
}

fn gaps(times: &[f64]) -> Vec<f64> {
    times.windows(2).map(|pair| pair[1] - pair[0]).collect()
}

fn most_per_second(times: &[f64]) -> usize {
    let within = |start: f64| {
        times
            .iter()
            .filter(move |at| (start..start + 1.0).contains(at))
    };
    times
        .iter()
        .map(|at| within(*at).count())
        .max()
        .unwrap_or(0)
}

fn summary(mut values: Vec<f64>) -> serde_json::Value {
    values.sort_by(f64::total_cmp);
    let at = |part: f64| {
        let index = (values.len().max(1) - 1) as f64 * part;
        values.get(index.round() as usize).copied().map(round)
    };
    json!({
        "count": values.len(), "min": at(0.0), "median": at(0.5), "p95": at(0.95), "max": at(1.0),
    })
}

fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn milliseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

fn cpu_time(process: HANDLE) -> windows::core::Result<Duration> {
    let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
    unsafe { GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user)? };
    let time = |time: FILETIME| {
        let ticks = u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
        Duration::from_nanos(ticks * 100)
    };
    Ok(time(kernel) + time(user))
}
