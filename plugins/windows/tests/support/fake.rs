//! 假的 Windows 音效：只有記憶體裡的資料，不碰電腦的設定。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use sf_plugin_windows::audio::{
    Assigned, Audio, Device, DeviceStatus, Event, FormatKind, Lost, OpenApp, Program, Provider,
    Role, Session, SessionId, SessionStatus, Spatial, SpatialError, SpatialFormat,
};
use sf_plugin_windows::worker::Signals;

pub const SPEAKERS: &str = "{0.0.0.00000000}.{speakers}";
pub const HEADPHONES: &str = "{0.0.0.00000000}.{headphones}";
pub const SONIC: &str = "{sonic}";

pub struct FakeDevice {
    pub device: Device,
    pub status: DeviceStatus,
    pub spatial: Option<Spatial>,
    pub peaks: Vec<f32>,
}

pub struct FakeSession {
    pub session: Session,
    pub status: SessionStatus,
    pub peaks: Vec<f32>,
}

pub type OnWrite = Box<dyn FnMut(&str) + Send>;

/// 可以直接修改，用來做出各種狀況。
pub struct FakeWindows {
    pub devices: Vec<FakeDevice>,
    pub default: Option<String>,
    pub sessions: BTreeMap<SessionId, FakeSession>,
    pub assigned: BTreeMap<u32, Assigned>,
    /// 接受指定，但不會移動的程式
    pub stubborn: BTreeSet<u32>,
    /// 更改指定時會失敗的程式
    pub protected: BTreeSet<u32>,
    pub ended: BTreeSet<u32>,
    /// Windows 還記得名稱的裝置，不在 `devices` 裡
    pub remembered: BTreeMap<String, String>,
    /// 通訊用途的預設裝置
    pub communications: Option<String>,
    pub ignores_default: bool,
    pub ignores_communications: bool,
    pub spatial_result: Option<Result<(), SpatialError>>,
    /// 提供虛擬音效格式的 App；`None` 是查詢失敗
    pub providers: Option<Vec<Provider>>,
    /// 這個版本的 Windows 沒有未公開的介面
    pub is_unknown_version: bool,
    pub next_session: SessionId,
    /// 介面已經失效的裝置，以及還要重新取得幾次才有效。Windows 重建音訊需要時間，太早取得的仍會失效
    pub stale: BTreeMap<String, usize>,
    /// 總共重新取得幾次
    pub reopened: usize,
    /// 下次列出裝置時當掉，模擬插件的程式錯誤
    pub is_broken: bool,
    /// 收到的每一次寫入，欄位以 tab 分隔
    pub writes: Vec<String>,
    /// 收到寫入時通知，用來另外保存
    pub on_write: Option<OnWrite>,
    /// 開啟 App 時，過這麼久才失敗
    pub open_failure: Option<std::time::Duration>,
    /// 每次讀裝置的音量表要花多久
    pub meter_time: std::time::Duration,
}

impl Default for FakeWindows {
    /// 喇叭是預設裝置；瀏覽器正在播放，聊天程式閒置。
    fn default() -> Self {
        let mut windows = Self {
            devices: Vec::new(),
            default: Some(SPEAKERS.to_owned()),
            sessions: BTreeMap::new(),
            assigned: BTreeMap::new(),
            stubborn: BTreeSet::new(),
            protected: BTreeSet::new(),
            ended: BTreeSet::new(),
            remembered: BTreeMap::new(),
            communications: Some(SPEAKERS.to_owned()),
            ignores_default: false,
            ignores_communications: false,
            spatial_result: Some(Ok(())),
            providers: Some(Vec::new()),
            is_unknown_version: false,
            next_session: 1,
            stale: BTreeMap::new(),
            reopened: 0,
            is_broken: false,
            writes: Vec::new(),
            on_write: None,
            open_failure: None,
            meter_time: std::time::Duration::ZERO,
        };
        windows.add_device(SPEAKERS, "Speakers");
        windows.add_device(HEADPHONES, "Headphones");
        windows.add_session(SPEAKERS, 10, "browser.exe", true);
        windows.add_session(SPEAKERS, 20, "chat.exe", false);
        windows
    }
}

impl FakeWindows {
    pub fn add_device(&mut self, id: &str, name: &str) {
        self.devices.push(FakeDevice {
            device: Device {
                id: id.to_owned(),
                name: name.to_owned(),
            },
            status: DeviceStatus {
                volume: -10.0,
                scalar: 0.52,
                muted: false,
                min: -65.25,
                max: 0.0,
                channels: 2,
            },
            spatial: Some(Spatial {
                formats: vec![SpatialFormat {
                    id: SONIC.to_owned(),
                    name: Some("Windows Sonic for Headphones".to_owned()),
                    short_name: Some("Windows Sonic".into()),
                    kind: FormatKind::Builtin,
                }],
                current: None,
            }),
            peaks: vec![0.5, 0.25],
        });
    }

    pub fn add_session(
        &mut self,
        device: &str,
        process_id: u32,
        program: &str,
        playing: bool,
    ) -> Session {
        let id = self.next_session;
        self.next_session += 1;
        let session = Session {
            id,
            device: device.to_owned(),
            process_id,
            program: Program {
                id: program.to_owned(),
                name: Some(program.trim_end_matches(".exe").to_owned()),
                icon: Some((PathBuf::from(program), 7)),
            },
        };
        self.sessions.insert(
            id,
            FakeSession {
                session: session.clone(),
                status: SessionStatus {
                    playing,
                    volume: 1.0,
                    muted: false,
                    channels: 2,
                },
                peaks: vec![0.5, 0.25],
            },
        );
        session
    }

    /// 失效的介面讀不到也改不了任何東西。
    fn check(&self, device: &str) -> Result<(), String> {
        if self.stale.contains_key(device) {
            return Err("介面已經失效".to_owned());
        }
        Ok(())
    }

    fn record(&mut self, fields: &[&str]) {
        let line = fields.join("\t");
        if let Some(notify) = &mut self.on_write {
            notify(&line);
        }
        self.writes.push(line);
    }

    pub fn device(&mut self, id: &str) -> &mut FakeDevice {
        self.devices
            .iter_mut()
            .find(|device| device.device.id == id)
            .expect("沒有這個假裝置")
    }
}

pub struct FakeAudio {
    pub windows: Arc<Mutex<FakeWindows>>,
    pub signals: Signals<Event>,
}

impl FakeAudio {
    fn lock(&self) -> MutexGuard<'_, FakeWindows> {
        self.windows.lock().unwrap()
    }
}

impl Audio for FakeAudio {
    type Signal = Event;

    fn translate(&mut self, signal: Event) -> Option<Event> {
        Some(signal)
    }

    fn devices(&mut self) -> Vec<Device> {
        let windows = self.lock();
        assert!(!windows.is_broken, "測試要求當掉");
        windows
            .devices
            .iter()
            .map(|device| device.device.clone())
            .collect()
    }

    fn device_name(&self, device: &str) -> Option<String> {
        self.lock().remembered.get(device).cloned()
    }

    fn reopen(&mut self, device: &str) {
        let mut windows = self.lock();
        windows.reopened += 1;
        if let Some(left) = windows.stale.get_mut(device) {
            *left -= 1;
            if *left == 0 {
                windows.stale.remove(device);
            }
        }
    }

    fn device_status(&self, id: &str) -> Option<DeviceStatus> {
        let windows = self.lock();
        windows.check(id).ok()?;
        windows
            .devices
            .iter()
            .find(|device| device.device.id == id)
            .map(|device| device.status)
    }

    fn default_device(&self, role: Role) -> Option<String> {
        let windows = self.lock();
        match role {
            Role::General => windows.default.clone(),
            Role::Communications => windows.communications.clone(),
        }
    }

    fn sessions(&mut self, device: &str) -> Vec<Session> {
        let windows = self.lock();
        if windows.check(device).is_err() {
            return Vec::new();
        }
        windows
            .sessions
            .values()
            .filter(|session| session.session.device == device)
            .map(|session| session.session.clone())
            .collect()
    }

    fn session_status(&mut self, id: SessionId) -> Result<SessionStatus, Lost> {
        let windows = self.lock();
        let session = windows.sessions.get(&id).ok_or(Lost::Ended)?;
        let checked = windows.check(&session.session.device);
        checked.map_err(|_| Lost::Invalidated)?;
        Ok(session.status)
    }

    fn is_running(&self, process_id: u32) -> bool {
        !self.lock().ended.contains(&process_id)
    }

    fn set_device_volume(&mut self, id: &str, volume: f64) -> Result<(), String> {
        let mut windows = self.lock();
        windows.check(id)?;
        windows.record(&["device-volume", id, &volume.to_string()]);
        windows.device(id).status.volume = volume;
        self.signals.send(Event::DeviceChanged(id.to_owned()));
        Ok(())
    }

    fn set_device_mute(&mut self, id: &str, muted: bool) -> Result<(), String> {
        let mut windows = self.lock();
        windows.check(id)?;
        windows.record(&["device-mute", id, &muted.to_string()]);
        windows.device(id).status.muted = muted;
        self.signals.send(Event::DeviceChanged(id.to_owned()));
        Ok(())
    }

    fn set_session_volume(&mut self, id: SessionId, volume: f32) -> Result<(), String> {
        let mut windows = self.lock();
        windows.record(&["session-volume", &id.to_string(), &volume.to_string()]);
        windows
            .sessions
            .get_mut(&id)
            .ok_or("已經結束")?
            .status
            .volume = volume;
        self.signals.send(Event::SessionChanged(id));
        Ok(())
    }

    fn set_session_mute(&mut self, id: SessionId, muted: bool) -> Result<(), String> {
        let mut windows = self.lock();
        windows.record(&["session-mute", &id.to_string(), &muted.to_string()]);
        windows
            .sessions
            .get_mut(&id)
            .ok_or("已經結束")?
            .status
            .muted = muted;
        self.signals.send(Event::SessionChanged(id));
        Ok(())
    }

    fn device_peaks(&self, id: &str) -> Vec<f32> {
        let time = self.lock().meter_time;
        std::thread::sleep(time);
        let mut windows = self.lock();
        if windows.check(id).is_err() {
            return Vec::new();
        }
        windows.device(id).peaks.clone()
    }

    /// 連線結束後、通知送達前也可能讀取，和真的 Windows 一樣沒有內容。
    fn session_peaks(&self, id: SessionId) -> Vec<f32> {
        let windows = self.lock();
        let session = windows.sessions.get(&id);
        session.map_or_else(Vec::new, |session| session.peaks.clone())
    }

    fn can_set_default(&self) -> bool {
        !self.lock().is_unknown_version
    }

    fn set_default_device(&mut self, id: &str, role: Role) -> Result<(), String> {
        let mut windows = self.lock();
        match role {
            Role::General => {
                windows.record(&["default-device", id]);
                if !windows.ignores_default {
                    windows.default = Some(id.to_owned());
                }
            }
            Role::Communications => {
                windows.record(&["communications-device", id]);
                if !windows.ignores_communications {
                    windows.communications = Some(id.to_owned());
                }
            }
        }
        self.signals.send(Event::DevicesChanged);
        Ok(())
    }

    fn assigned_device(&self, process_id: u32) -> Option<Assigned> {
        let windows = self.lock();
        let assigned = windows.assigned.get(&process_id).cloned();
        (!windows.is_unknown_version).then(|| assigned.unwrap_or(Assigned::Default))
    }

    /// 播放中的程式會離開原本的裝置，並在新裝置建立連線；舊連線留在原處但不再播放。
    fn assign_device(&mut self, process_id: u32, assigned: &Assigned) -> Result<(), String> {
        let mut windows = self.lock();
        let target = match assigned {
            Assigned::Default => "default",
            Assigned::Device(id) => id,
        };
        windows.record(&["assign", &process_id.to_string(), target]);
        if windows.protected.contains(&process_id) {
            return Err("拒絕存取".to_owned());
        }
        windows.assigned.insert(process_id, assigned.clone());
        let target = match assigned {
            Assigned::Default => windows.default.clone().expect("測試都有預設裝置"),
            Assigned::Device(id) => id.clone(),
        };
        if windows.stubborn.contains(&process_id) {
            return Ok(());
        }
        let moving: Vec<Session> = windows
            .sessions
            .values_mut()
            .filter(|state| {
                state.session.process_id == process_id
                    && state.session.device != target
                    && state.status.playing
            })
            .map(|state| {
                state.status.playing = false;
                state.session.clone()
            })
            .collect();
        for old in moving {
            let new = windows.add_session(&target, process_id, &old.program.id, true);
            self.signals.send(Event::SessionAdded(new));
            self.signals.send(Event::SessionChanged(old.id));
        }
        Ok(())
    }

    fn spatial(&self, id: &str) -> Option<Spatial> {
        let windows = self.lock();
        windows.check(id).ok()?;
        let device = windows.devices.iter().find(|device| device.device.id == id);
        device?.spatial.clone()
    }

    fn set_spatial(&mut self, id: &str, format: Option<&str>) {
        let mut windows = self.lock();
        windows.record(&["spatial", id, format.unwrap_or("off")]);
        let Some(result) = windows.spatial_result else {
            return;
        };
        if result.is_ok()
            && let Some(spatial) = &mut windows.device(id).spatial
        {
            spatial.current = format.map(str::to_owned);
        }
        self.signals.send(Event::SpatialFinished(
            id.to_owned(),
            format.map(str::to_owned),
            result,
        ));
    }

    fn providers(&self) -> Option<Vec<Provider>> {
        self.lock().providers.clone()
    }

    fn open_app(&self, id: &str) -> OpenApp {
        let (windows, id) = (self.windows.clone(), id.to_owned());
        Box::new(move || {
            let failure = {
                let mut windows = windows.lock().unwrap();
                windows.record(&["open", &id]);
                windows.open_failure
            };
            failure.map_or(Ok(()), |time| {
                std::thread::sleep(time);
                Err("測試要求失敗".to_owned())
            })
        })
    }

    fn icon(&self, _: &Path) -> Option<Vec<u8>> {
        Some(b"\x89PNG\r\n\x1a\n".to_vec())
    }
}
