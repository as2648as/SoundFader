//! 接上假 Windows 音效的插件，給檢查工具與主程式的測試執行。
//!
//! 加上 `--journal <檔案>` 時，收到的每一次寫入都記在檔案裡，並在下次啟動時沿用，
//! 就像真的 Windows 不會因為插件重新啟動而忘記音量。測試也可以在檔案後面加上事件：
//!
//! ```text
//! event<tab>start<tab>裝置<tab>程序編號<tab>執行檔
//! event<tab>end<tab>程序編號
//! event<tab>rebuild<tab>裝置
//! event<tab>crash
//! event<tab>freeze<tab>毫秒
//! event<tab>meters<tab>毫秒
//! event<tab>app<tab>名稱<tab>毫秒
//! ```

mod fake;

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use fake::{FakeAudio, FakeWindows};
use sf_plugin_windows::audio::{Assigned, Event, Provider};

fn main() -> std::io::Result<()> {
    let mut journal = None;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--journal" => journal = arguments.next().map(PathBuf::from),
            _ => panic!("不認得的參數 {argument}"),
        }
    }
    sf_plugin_windows::worker::serve(|signals| {
        let windows = Arc::new(Mutex::new(FakeWindows::default()));
        let signals = Arc::new(signals);
        if let Some(path) = journal {
            let mut read = replay(&path, None, &windows, |_| {});
            windows.lock().unwrap().on_write = Some(Box::new({
                let path = path.clone();
                move |line| append(&path, line)
            }));
            let (windows, signals) = (windows.clone(), signals.clone());
            thread::spawn(move || {
                loop {
                    thread::sleep(Duration::from_millis(5));
                    read = replay(&path, Some(read), &windows, |event| signals.send(event));
                }
            });
        }
        Ok(FakeAudio {
            windows,
            signals: sf_plugin_windows::worker::Signals::new(move |event| signals.send(event)),
        })
    })
}

fn append(path: &Path, line: &str) {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    file.write_all(format!("write\t{line}\n").as_bytes())
        .unwrap();
}

/// 套用檔案裡從 `read` 開始的內容，回傳讀到哪裡。啟動時是 `None`，之後只處理測試加上的事件。
fn replay(
    path: &Path,
    read: Option<usize>,
    windows: &Mutex<FakeWindows>,
    mut signal: impl FnMut(Event),
) -> usize {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let is_starting = read.is_none();
    let from = read.unwrap_or(0);
    let new = &text[from..];
    // 最後一行可能還沒寫完
    let end = new.rfind('\n').map_or(0, |at| at + 1);
    for line in new[..end].lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        match fields[..] {
            ["event", "start", device, process, program] => {
                let process = process.parse().unwrap();
                let session = lock(windows).add_session(device, process, program, true);
                signal(Event::SessionAdded(session));
            }
            ["event", "end", process] => {
                let process: u32 = process.parse().unwrap();
                let mut state = lock(windows);
                let ended = state
                    .sessions
                    .extract_if(.., |_, session| session.session.process_id == process);
                let ended: Vec<_> = ended.map(|(id, _)| id).collect();
                state.ended.insert(process);
                drop(state);
                for id in ended {
                    signal(Event::SessionChanged(id));
                }
            }
            // Windows 重建裝置的音訊：連線全部結束，介面要重新取得才有效
            ["event", "rebuild", device] => {
                let mut state = lock(windows);
                let ended = state
                    .sessions
                    .extract_if(.., |_, session| session.session.device == device);
                let ended: Vec<_> = ended.map(|(id, _)| id).collect();
                state.stale.insert(device.to_owned(), 1);
                drop(state);
                for id in ended {
                    signal(Event::SessionChanged(id));
                }
                signal(Event::DeviceReset(device.to_owned()));
            }
            // 例如音訊服務停止：一直不能重新取得
            ["event", "lose", device] => {
                lock(windows).stale.insert(device.to_owned(), 100);
                signal(Event::DeviceChanged(device.to_owned()));
            }
            // 重新啟動後就恢復正常
            ["event", "crash"] if !is_starting => {
                lock(windows).is_broken = true;
                signal(Event::DevicesChanged);
            }
            // Windows 音效卡住，之後的操作都要等它
            ["event", "freeze", time] if !is_starting => {
                let _frozen = lock(windows);
                thread::sleep(Duration::from_millis(time.parse().unwrap()));
            }
            // 讀音量表變慢，之後的事件可以改回 0
            ["event", "meters", time] => {
                lock(windows).meter_time = Duration::from_millis(time.parse().unwrap());
            }
            // 提供一個 App，按下開啟後過這麼久才失敗
            ["event", "app", name, time] => {
                let mut state = lock(windows);
                state.open_failure = Some(Duration::from_millis(time.parse().unwrap()));
                state.providers = Some(vec![Provider {
                    id: name.to_owned(),
                    name: name.to_owned(),
                    formats: Vec::new(),
                    can_open: true,
                }]);
                drop(state);
                signal(Event::ProvidersChanged);
            }
            ["write", ref fields @ ..] if is_starting => apply(&mut lock(windows), fields),
            _ => {}
        }
    }
    from + end
}

/// 沿用上次留下的值。
fn apply(windows: &mut FakeWindows, fields: &[&str]) {
    match *fields {
        ["device-volume", id, value] => windows.device(id).status.volume = value.parse().unwrap(),
        ["device-mute", id, value] => windows.device(id).status.muted = value == "true",
        ["session-volume", id, value] => {
            if let Some(session) = windows.sessions.get_mut(&id.parse().unwrap()) {
                session.status.volume = value.parse().unwrap();
            }
        }
        ["session-mute", id, value] => {
            if let Some(session) = windows.sessions.get_mut(&id.parse().unwrap()) {
                session.status.muted = value == "true";
            }
        }
        ["default-device", id] => windows.default = Some(id.to_owned()),
        ["communications-device", id] => windows.communications = Some(id.to_owned()),
        ["assign", process, target] => {
            let assigned = match target {
                "default" => Assigned::Default,
                device => Assigned::Device(device.to_owned()),
            };
            windows.assigned.insert(process.parse().unwrap(), assigned);
        }
        _ => {}
    }
}

fn lock(windows: &Mutex<FakeWindows>) -> MutexGuard<'_, FakeWindows> {
    windows.lock().unwrap()
}
