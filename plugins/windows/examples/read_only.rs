//! 唯讀列出這台電腦的裝置、程式與狀態，並印出之後收到的變更。
//!
//! 所有寫入都會被擋下來，不會更改電腦的音效設定。
//! 用法：`cargo run -p sf-plugin-windows --example read_only -- <秒數>`

use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use sf_plugin_windows::audio::{
    Assigned, Audio, Device, DeviceStatus, Event, OpenApp, Provider, Role, Session, SessionId,
    SessionStatus, Spatial,
};
use sf_plugin_windows::mixer::Mixer;
use sf_plugin_windows::windows_audio::{Signal, WindowsAudio};
use sf_plugin_windows::worker::Signals;
use sf_protocol::plugin::Notifier;
use sf_protocol::{Master, Watch};

struct ReadOnly(WindowsAudio);

type Refused = Result<(), String>;

fn refuse() -> Refused {
    Err("唯讀模式不寫入".to_owned())
}

impl Audio for ReadOnly {
    type Signal = Signal;

    fn translate(&mut self, signal: Signal) -> Option<Event> {
        self.0.translate(signal)
    }
    fn devices(&mut self) -> Vec<Device> {
        self.0.devices()
    }
    fn device_name(&self, device: &str) -> Option<String> {
        self.0.device_name(device)
    }
    fn reopen(&mut self, device: &str) {
        self.0.reopen(device);
    }
    fn device_status(&self, device: &str) -> Option<DeviceStatus> {
        self.0.device_status(device)
    }
    fn default_device(&self, role: Role) -> Option<String> {
        self.0.default_device(role)
    }
    fn sessions(&mut self, device: &str) -> Vec<Session> {
        self.0.sessions(device)
    }
    fn session_status(&mut self, session: SessionId) -> Option<SessionStatus> {
        self.0.session_status(session)
    }
    fn is_running(&self, process_id: u32) -> bool {
        self.0.is_running(process_id)
    }
    fn device_peaks(&self, device: &str) -> Vec<f32> {
        self.0.device_peaks(device)
    }
    fn session_peaks(&self, session: SessionId) -> Vec<f32> {
        self.0.session_peaks(session)
    }
    fn can_set_default(&self) -> bool {
        self.0.can_set_default()
    }
    fn assigned_device(&self, process_id: u32) -> Option<Assigned> {
        self.0.assigned_device(process_id)
    }
    fn spatial(&self, device: &str) -> Option<Spatial> {
        self.0.spatial(device)
    }
    fn providers(&self) -> Option<Vec<Provider>> {
        self.0.providers()
    }
    fn icon(&self, program: &Path) -> Option<Vec<u8>> {
        self.0.icon(program)
    }

    fn set_device_volume(&mut self, _: &str, _: f64) -> Refused {
        refuse()
    }
    fn set_device_mute(&mut self, _: &str, _: bool) -> Refused {
        refuse()
    }
    fn set_session_volume(&mut self, _: SessionId, _: f32) -> Refused {
        refuse()
    }
    fn set_session_mute(&mut self, _: SessionId, _: bool) -> Refused {
        refuse()
    }
    fn set_default_device(&mut self, _: &str, _: Role) -> Refused {
        refuse()
    }
    fn assign_device(&mut self, _: u32, _: &Assigned) -> Refused {
        refuse()
    }
    fn set_spatial(&mut self, _: &str, _: Option<&str>) {}
    fn open_app(&self, _: &str) -> OpenApp {
        Box::new(refuse)
    }
}

fn main() -> Result<(), String> {
    let seconds = std::env::args()
        .nth(1)
        .map_or(Ok(0), |seconds| seconds.parse())
        .map_err(|_| "秒數要是整數")?;
    let (sender, signals) = mpsc::channel();
    let audio = WindowsAudio::open(Signals::new(move |signal| drop(sender.send(signal))))?;
    let mut mixer = Mixer::new(ReadOnly(audio), Notifier::new(std::io::stdout()));

    let catalog = mixer.list();
    println!(
        "{:#}",
        serde_json::to_value(&catalog).expect("清單一定能轉成 JSON")
    );
    for icon in catalog
        .sources
        .iter()
        .filter_map(|source| source.icon.as_ref())
    {
        match mixer.icon(icon).map(|icon| icon.decode()) {
            Ok(Ok(png)) => println!("圖示 {icon}：{} bytes", png.len()),
            result => println!("圖示 {icon} 無法使用：{result:?}"),
        }
    }

    let groups = catalog.groups.iter().flat_map(|group| &group.meters);
    let faders = &catalog.faders;
    let options = catalog.options.iter().map(|option| &option.id);
    let masters = catalog
        .groups
        .iter()
        .filter_map(|group| match &group.master {
            Some(Master::Plugin { volume, .. }) => Some(volume),
            _ => None,
        });
    mixer.watch(Watch {
        items: faders
            .iter()
            .flat_map(|fader| fader.volumes.iter().chain(&fader.mutes))
            .chain(options)
            .chain(masters)
            .cloned()
            .collect(),
        meters: groups
            .chain(faders.iter().flat_map(|fader| &fader.meters))
            .cloned()
            .collect(),
    });
    let started = Instant::now();
    mixer.tick_meters();
    println!("讀取一次所有音量表：{:?}", started.elapsed());

    let end = Duration::from_secs(seconds);
    while let Some(wait) = end.checked_sub(started.elapsed()) {
        if let Ok(signal) = signals.recv_timeout(wait) {
            mixer.signal(started.elapsed(), signal);
        }
    }
    // 提供格式的 App 在背景查詢，開始時還不知道
    let catalog = mixer.list();
    for option in catalog.options.iter().filter(|it| it.display_set.is_some()) {
        println!("{:?}", option.scope);
        for item in &option.items {
            println!(
                "  {} {:?} 說明={:?} 預設隱藏={} 按鈕={:?}",
                item.id,
                item.name,
                item.note,
                item.hidden,
                item.mark.as_ref().and_then(|mark| mark.command.as_ref())
            );
        }
    }
    println!("{:?}", catalog.commands);
    Ok(())
}
