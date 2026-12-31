//! 使用者打開「記錄記憶體與 CPU 用量」時，定時寫進紀錄檔。關閉時只等設定改變，沒有計時器。

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use sf_api::Settings;
use sf_host::Log;
use tokio::sync::watch;
use tokio::time::{Instant, MissedTickBehavior, interval_at};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

pub const INTERVAL: Duration = Duration::from_secs(60);

/// 依設定開始與停止，直到程式結束。
pub async fn follow(mut settings: watch::Receiver<Settings>, log: Log, interval: Duration) {
    while settings
        .wait_for(|settings| settings.log_usage)
        .await
        .is_ok()
    {
        let mut usage = Usage::start();
        let mut timer = interval_at(Instant::now() + interval, interval);
        // 電腦睡眠後不補記
        timer.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                changed = settings.wait_for(|settings| !settings.log_usage) => {
                    if changed.is_err() {
                        return;
                    }
                    break;
                }
                _ = timer.tick() => log.write("usage", &usage.measure()),
            }
        }
    }
}

/// 一個程序；編號會重複使用，所以加上開始的時間。
type Process = (u32, u64);

/// 上一次量測的結果，用來計算這段時間用了多少處理器。
struct Usage {
    measured: std::time::Instant,
    used: HashMap<Process, u64>,
}

/// 同一個執行檔的合計。
#[derive(Default)]
struct Total {
    count: usize,
    memory: usize,
    /// 單位是 100 奈秒
    used: u64,
}

struct Measured {
    program: String,
    process: Process,
    used: u64,
    memory: usize,
}

impl Usage {
    fn start() -> Self {
        let used = own_processes().into_iter();
        Self {
            measured: std::time::Instant::now(),
            used: used.map(|one| (one.process, one.used)).collect(),
        }
    }

    /// 主程式、畫面與插件各用多少，依執行檔合計。CPU 以整台電腦為 100%，和工作管理員相同。
    fn measure(&mut self) -> String {
        let before = std::mem::replace(self, Self::start_empty());
        let mut totals: BTreeMap<String, Total> = BTreeMap::new();
        for one in own_processes() {
            let earlier = before.used.get(&one.process).copied().unwrap_or(0);
            let total = totals.entry(one.program).or_default();
            total.count += 1;
            total.memory += one.memory;
            total.used += one.used.saturating_sub(earlier);
            self.used.insert(one.process, one.used);
        }
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let whole = (self.measured - before.measured).as_secs_f64() * cores as f64;
        let programs = totals.into_iter().map(|(program, total)| {
            let count = if total.count > 1 {
                format!(" × {}", total.count)
            } else {
                String::new()
            };
            let memory = total.memory as f64 / f64::from(1 << 20);
            let percent = total.used as f64 / 1e7 / whole * 100.0;
            format!("{program}{count} {memory:.0} MB {percent:.1}%")
        });
        programs.collect::<Vec<_>>().join("，")
    }

    fn start_empty() -> Self {
        Self {
            measured: std::time::Instant::now(),
            used: HashMap::new(),
        }
    }
}

/// 自己與自己開啟的所有程序。
fn own_processes() -> Vec<Measured> {
    let all = list();
    let mut own: Vec<Measured> = Vec::new();
    let mut waiting: Vec<(u32, u64)> = vec![(std::process::id(), 0)];
    while let Some((id, opened)) = waiting.pop() {
        let Some((_, program)) = all.get(&id) else {
            continue;
        };
        // 比開啟它的程式更早開始，代表原本的程式已經結束，編號被別的程式使用
        let Some(measured) = measure(id, program).filter(|one| one.process.1 >= opened) else {
            continue;
        };
        let children = all
            .iter()
            .filter(|(child, (parent, _))| *parent == id && **child != id);
        waiting.extend(children.map(|(child, _)| (*child, measured.process.1)));
        own.push(measured);
    }
    own
}

/// 編號 → 由誰開啟，以及執行檔的名稱。
fn list() -> HashMap<u32, (u32, String)> {
    let mut found = HashMap::new();
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..PROCESSENTRY32W::default()
    };
    // SAFETY: entry 在呼叫期間有效，並寫明了大小；清單用完後關閉。
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return found;
        };
        let mut next = Process32FirstW(snapshot, &mut entry);
        while next.is_ok() {
            let name = entry.szExeFile.split(|unit| *unit == 0).next();
            let name = String::from_utf16_lossy(name.unwrap_or_default());
            found.insert(entry.th32ProcessID, (entry.th32ParentProcessID, name));
            next = Process32NextW(snapshot, &mut entry);
        }
        let _ = CloseHandle(snapshot);
    }
    found
}

/// 已經結束，或不能讀取的是 `None`。
fn measure(id: u32, program: &str) -> Option<Measured> {
    // SAFETY: 只要求讀取的權限，用完後關閉。
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) }.ok()?;
    let measured = read(handle);
    // SAFETY: handle 由上面開啟，之後不再使用。
    let _ = unsafe { CloseHandle(handle) };
    let (started, used, memory) = measured.ok()?;
    Some(Measured {
        program: program.to_owned(),
        process: (id, started),
        used,
        memory,
    })
}

/// 開始的時間、用掉的處理器時間與記憶體。
fn read(handle: HANDLE) -> windows::core::Result<(u64, u64, usize)> {
    let [mut started, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
    let mut memory = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    // SAFETY: 所有指標在呼叫期間有效；EX 的開頭和一般的相同，由 size 說明是哪一種。
    unsafe {
        GetProcessTimes(handle, &mut started, &mut ended, &mut kernel, &mut user)?;
        let counters = (&raw mut memory).cast::<PROCESS_MEMORY_COUNTERS>();
        GetProcessMemoryInfo(handle, counters, size)?;
    }
    let ticks =
        |time: FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    // 只算自己配置的；共用的部分每個程序都會重複算到
    Ok((
        ticks(started),
        ticks(kernel) + ticks(user),
        memory.PrivateUsage,
    ))
}
