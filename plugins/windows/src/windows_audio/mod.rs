//! 真的 Windows 音效。
//!
//! 增減與變更都由 Windows 通知，不輪詢；通知只排進佇列，實際讀取都在工作執行緒。

mod notifications;
mod policy;
mod program;
mod providers;
mod spatial;

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioMeterInformation,
};
use windows::Win32::Media::Audio::{
    AUDCLNT_E_DEVICE_INVALIDATED, AudioSessionStateActive, AudioSessionStateExpired,
    DEVICE_STATE_ACTIVE, IAudioSessionControl, IAudioSessionControl2, IAudioSessionEvents,
    IAudioSessionManager2, IAudioSessionNotification, IMMDevice, IMMDeviceEnumerator,
    IMMNotificationClient, ISimpleAudioVolume, MMDeviceEnumerator, eCommunications, eMultimedia,
    eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, STGM_READ,
};
use windows::core::{IUnknown, Interface, PCWSTR, PWSTR, Result};
use windows_core::HSTRING;

use crate::audio::{
    Assigned, Audio, Device, DeviceStatus, Event, Lost, OpenApp, Provider, Role, Session,
    SessionId, SessionStatus, Spatial, SpatialError,
};
use crate::worker::Signals;
use notifications::{DeviceEvents, SessionEvents, SessionsEvents, VolumeEvents};
use policy::Policy;
use spatial::SpatialDevice;

/// 從通知執行緒交給工作執行緒的連線。
pub struct NewSession(IAudioSessionControl);

// SAFETY: 通知執行緒與工作執行緒都在多執行緒 apartment，COM 物件可以直接跨執行緒使用
unsafe impl Send for NewSession {}

pub enum Signal {
    DevicesChanged,
    DeviceChanged(String),
    DeviceReset(String),
    SessionCreated(String, NewSession),
    SessionChanged(SessionId),
    SessionEnded(SessionId),
    SpatialChanged(String),
    ProvidersChanged(Option<Vec<Provider>>),
    SpatialFinished(
        String,
        Option<String>,
        std::result::Result<(), SpatialError>,
    ),
}

pub struct WindowsAudio {
    enumerator: IMMDeviceEnumerator,
    client: IMMNotificationClient,
    policy: Policy,
    signals: Arc<Signals<Signal>>,
    devices: HashMap<String, DeviceHandle>,
    sessions: HashMap<SessionId, SessionHandle>,
    next_session: SessionId,
    providers: Option<Vec<Provider>>,
}

/// 裝置的格式改變後這些都會失效，要由 [`Audio::reopen`] 全部換掉。
struct DeviceHandle {
    volume: IAudioEndpointVolume,
    volume_events: IAudioEndpointVolumeCallback,
    meter: IAudioMeterInformation,
    manager: IAudioSessionManager2,
    sessions_events: IAudioSessionNotification,
    spatial: Option<SpatialDevice>,
}

struct SessionHandle {
    device: String,
    /// Windows 給這條連線的識別碼，用來避免同一條列兩次
    instance: String,
    control: IAudioSessionControl2,
    volume: ISimpleAudioVolume,
    meter: IAudioMeterInformation,
    events: IAudioSessionEvents,
}

fn friendly_name(device: &IMMDevice) -> Result<String> {
    // SAFETY: 只使用 COM 介面，內容由 PROPVARIANT 自己釋放
    let name = unsafe {
        device
            .OpenPropertyStore(STGM_READ)?
            .GetValue(&PKEY_Device_FriendlyName)?
    };
    Ok(name.to_string())
}

/// 裝置的音訊重建時，舊的介面全部失效，每個都會讀不到；重新取得後由 [`crate::mixer`] 記一次，這裡不逐個記。
fn note(what: &str, error: &windows::core::Error) {
    if error.code() != AUDCLNT_E_DEVICE_INVALIDATED {
        eprintln!("{what}：{error}");
    }
}

impl WindowsAudio {
    /// 要在使用它的執行緒呼叫。
    pub fn open(signals: Signals<Signal>) -> std::result::Result<Self, String> {
        let signals = Arc::new(signals);
        // SAFETY: 介面由 COM 建立；通知物件由 COM 計算參考次數，並在 Drop 時取消登記
        let open = || unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let client: IMMNotificationClient = DeviceEvents(signals.clone()).into();
            enumerator.RegisterEndpointNotificationCallback(&client)?;
            providers::watch(signals.clone());
            Ok(Self {
                enumerator,
                client,
                policy: Policy::open(),
                signals: signals.clone(),
                devices: HashMap::new(),
                sessions: HashMap::new(),
                next_session: 1,
                providers: None,
            })
        };
        open().map_err(|error: windows::core::Error| error.to_string())
    }

    fn list_devices(&mut self) -> Result<Vec<Device>> {
        // SAFETY: 只使用 COM 傳回的介面
        let devices = unsafe {
            let devices = self
                .enumerator
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            (0..devices.GetCount()?)
                .map(|index| devices.Item(index))
                .collect::<Result<Vec<_>>>()?
        };
        let mut found = Vec::new();
        for device in devices {
            // 列出後才移除的裝置會失敗，略過它就好，移除時會再收到通知
            match self.open_device(&device) {
                Ok(device) => found.push(device),
                Err(error) => eprintln!("略過一個播放裝置：{error}"),
            }
        }
        let is_present = |id: &String| found.iter().any(|device| device.id == *id);
        self.sessions
            .retain(|_, session| is_present(&session.device));
        self.devices.retain(|id, _| is_present(id));
        Ok(found)
    }

    fn open_device(&mut self, device: &IMMDevice) -> Result<Device> {
        // SAFETY: GetId 傳回的字串由 take_string 釋放，其他都是 COM 介面
        unsafe {
            let id = take_string(device.GetId()?);
            let name = friendly_name(device)?;
            if !self.devices.contains_key(&id) {
                // 正在重建時打不開，仍要列出，之後才會再試
                match DeviceHandle::open(device, &id, &self.signals) {
                    Ok(handle) => drop(self.devices.insert(id.clone(), handle)),
                    Err(error) => note(&format!("暫時無法讀取裝置 {name}"), &error),
                }
            }
            Ok(Device { id, name })
        }
    }

    fn list_sessions(&mut self, device: &str) -> Result<Vec<Session>> {
        let Some(handle) = self.devices.get(device) else {
            return Ok(Vec::new());
        };
        // SAFETY: 只使用 COM 傳回的介面
        let controls = unsafe {
            let sessions = handle.manager.GetSessionEnumerator()?;
            (0..sessions.GetCount()?)
                .map(|index| sessions.GetSession(index))
                .collect::<Result<Vec<_>>>()?
        };
        let found: Vec<Session> = controls
            .into_iter()
            .filter_map(|control| {
                self.open_session(device, &control)
                    .inspect_err(|error| note("略過一條音訊連線", error))
                    .ok()?
            })
            .collect();
        // 裝置重建前的連線已經失效，但 Windows 不一定會說它結束了
        self.sessions.retain(|id, session| {
            session.device != device || found.iter().any(|found| found.id == *id)
        });
        Ok(found)
    }

    /// 已經結束的連線回傳 `None`。
    fn open_session(
        &mut self,
        device: &str,
        control: &IAudioSessionControl,
    ) -> Result<Option<Session>> {
        let control: IAudioSessionControl2 = control.cast()?;
        // SAFETY: 字串由 take_string 釋放；events 在 SessionHandle 的 Drop 取消登記
        unsafe {
            if control.GetState()? == AudioSessionStateExpired {
                return Ok(None);
            }
            let instance = take_string(control.GetSessionInstanceIdentifier()?);
            let is_system = control.IsSystemSoundsSession().0 == 0;
            // 跨程序的連線會用錯誤碼表示，但仍會傳回編號，這裡不需要它
            let process_id = if is_system {
                0
            } else {
                control.GetProcessId().unwrap_or_default()
            };
            let known = self
                .sessions
                .iter()
                .find(|(_, session)| session.device == device && session.instance == instance)
                .map(|(id, session)| (*id, session.is_same(&control)));
            let id = match known {
                Some((id, true)) => id,
                known => {
                    // 裝置重建後識別碼可能相同，但舊的介面已經失效，所以換成新的
                    let id = known.map_or(self.next_session, |(id, _)| id);
                    let events: IAudioSessionEvents = SessionEvents {
                        id,
                        device: device.to_owned(),
                        signals: self.signals.clone(),
                    }
                    .into();
                    let handle = SessionHandle {
                        device: device.to_owned(),
                        instance,
                        volume: control.cast()?,
                        meter: control.cast()?,
                        control,
                        events,
                    };
                    handle
                        .control
                        .RegisterAudioSessionNotification(&handle.events)?;
                    self.sessions.insert(id, handle);
                    self.next_session = self.next_session.max(id + 1);
                    id
                }
            };
            Ok(Some(Session {
                id,
                device: device.to_owned(),
                process_id,
                program: program::describe(process_id),
            }))
        }
    }
}

impl SessionHandle {
    /// 是不是同一個 COM 物件。COM 規定比較 `IUnknown` 才準確。
    fn is_same(&self, control: &IAudioSessionControl2) -> bool {
        let identity = |control: &IAudioSessionControl2| control.cast::<IUnknown>().ok();
        identity(&self.control) == identity(control)
    }
}

impl DeviceHandle {
    fn open(device: &IMMDevice, id: &str, signals: &Arc<Signals<Signal>>) -> Result<Self> {
        // SAFETY: 只使用 COM 傳回的介面；登記的通知在 Drop 取消
        unsafe {
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            let meter = device.Activate(CLSCTX_ALL, None)?;
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let volume_events: IAudioEndpointVolumeCallback = VolumeEvents {
                device: id.to_owned(),
                signals: signals.clone(),
            }
            .into();
            let sessions_events: IAudioSessionNotification = SessionsEvents {
                device: id.to_owned(),
                signals: signals.clone(),
            }
            .into();
            volume.RegisterControlChangeNotify(&volume_events)?;
            // 先登記再列出，才不會漏掉中間建立的連線；重複的由識別碼排除
            if let Err(error) = manager.RegisterSessionNotification(&sessions_events) {
                let _ = volume.UnregisterControlChangeNotify(&volume_events);
                return Err(error);
            }
            Ok(Self {
                volume,
                volume_events,
                meter,
                manager,
                sessions_events,
                spatial: SpatialDevice::open(id, signals.clone())
                    .inspect_err(|error| eprintln!("無法讀取虛擬音效：{error}"))
                    .ok(),
            })
        }
    }

    fn status(&self) -> Result<DeviceStatus> {
        let (mut min, mut max, mut step) = (0.0, 0.0, 0.0);
        // SAFETY: 三個指標在呼叫期間有效
        unsafe {
            self.volume.GetVolumeRange(&mut min, &mut max, &mut step)?;
            Ok(DeviceStatus {
                volume: self.volume.GetMasterVolumeLevel()?.into(),
                scalar: self.volume.GetMasterVolumeLevelScalar()?,
                muted: self.volume.GetMute()?.as_bool(),
                min: min.into(),
                max: max.into(),
                channels: self.meter.GetMeteringChannelCount()? as usize,
            })
        }
    }
}

// 裝置移除或程式結束後，取消登記會失敗，不需要處理

impl Drop for DeviceHandle {
    fn drop(&mut self) {
        // SAFETY: 都是 open 時登記的通知
        unsafe {
            let _ = self
                .volume
                .UnregisterControlChangeNotify(&self.volume_events);
            let _ = self
                .manager
                .UnregisterSessionNotification(&self.sessions_events);
        }
    }
}

impl Drop for SessionHandle {
    fn drop(&mut self) {
        // SAFETY: open_session 登記的通知
        unsafe {
            let _ = self
                .control
                .UnregisterAudioSessionNotification(&self.events);
        }
    }
}

impl Drop for WindowsAudio {
    fn drop(&mut self) {
        // SAFETY: open 登記的通知
        unsafe {
            let _ = self
                .enumerator
                .UnregisterEndpointNotificationCallback(&self.client);
        }
    }
}

impl Audio for WindowsAudio {
    type Signal = Signal;

    fn translate(&mut self, signal: Signal) -> Option<Event> {
        Some(match signal {
            Signal::DevicesChanged => Event::DevicesChanged,
            Signal::DeviceChanged(id) => Event::DeviceChanged(id),
            Signal::DeviceReset(id) => Event::DeviceReset(id),
            Signal::SessionCreated(device, NewSession(control)) => {
                if !self.devices.contains_key(&device) {
                    return None;
                }
                let session = self
                    .open_session(&device, &control)
                    .inspect_err(|error| note("略過新的音訊連線", error))
                    .ok()??;
                Event::SessionAdded(session)
            }
            // 這條連線可能已經換成重建後的新介面，所以結束與否由之後的讀取判斷
            Signal::SessionChanged(id) | Signal::SessionEnded(id) => Event::SessionChanged(id),
            Signal::SpatialChanged(id) => Event::SpatialChanged(id),
            Signal::ProvidersChanged(providers) => {
                self.providers = providers;
                Event::ProvidersChanged
            }
            Signal::SpatialFinished(id, format, result) => {
                Event::SpatialFinished(id, format, result)
            }
        })
    }

    fn devices(&mut self) -> Vec<Device> {
        self.list_devices().unwrap_or_else(|error| {
            eprintln!("無法列出播放裝置：{error}");
            Vec::new()
        })
    }

    fn device_name(&self, id: &str) -> Option<String> {
        let path = wide(id);
        // SAFETY: path 以零結尾，並在呼叫期間有效
        let device = unsafe { self.enumerator.GetDevice(pcwstr(&path)) };
        let name = device.and_then(|device| friendly_name(&device));
        name.inspect_err(|error| eprintln!("查不到已移除的裝置名稱：{error}"))
            .ok()
            .filter(|name| !name.is_empty())
    }

    fn reopen(&mut self, id: &str) {
        let path = wide(id);
        // SAFETY: path 以零結尾，並在呼叫期間有效
        let opened = unsafe { self.enumerator.GetDevice(pcwstr(&path)) }
            .and_then(|device| DeviceHandle::open(&device, id, &self.signals));
        match opened {
            // 先開新的才放掉舊的，中間不會漏掉通知
            Ok(handle) => {
                self.devices.insert(id.to_owned(), handle);
            }
            Err(error) => note("暫時無法重新取得裝置", &error),
        }
    }

    fn device_status(&self, device: &str) -> Option<DeviceStatus> {
        self.devices
            .get(device)?
            .status()
            .inspect_err(|error| note("無法讀取裝置音量", error))
            .ok()
    }

    fn default_device(&self, role: Role) -> Option<String> {
        let role = match role {
            Role::General => eMultimedia,
            Role::Communications => eCommunications,
        };
        // SAFETY: 字串由 take_string 釋放。沒有播放裝置時會傳回錯誤
        unsafe {
            let device = self
                .enumerator
                .GetDefaultAudioEndpoint(eRender, role)
                .ok()?;
            Some(take_string(device.GetId().ok()?))
        }
    }

    fn sessions(&mut self, device: &str) -> Vec<Session> {
        self.list_sessions(device).unwrap_or_else(|error| {
            note("無法列出裝置上的程式", &error);
            Vec::new()
        })
    }

    fn session_status(&mut self, session: SessionId) -> std::result::Result<SessionStatus, Lost> {
        let handle = self.sessions.get(&session).ok_or(Lost::Ended)?;
        // SAFETY: 只使用 COM 介面
        let status = unsafe {
            handle.control.GetState().and_then(|state| {
                if state == AudioSessionStateExpired {
                    return Ok(None);
                }
                Ok(Some(SessionStatus {
                    playing: state == AudioSessionStateActive,
                    volume: handle.volume.GetMasterVolume()?,
                    muted: handle.volume.GetMute()?.as_bool(),
                    channels: handle.meter.GetMeteringChannelCount()? as usize,
                }))
            })
        };
        let status = match status {
            Ok(status) => status.ok_or(Lost::Ended),
            Err(error) => {
                note("無法讀取程式音量", &error);
                let is_invalidated = error.code() == AUDCLNT_E_DEVICE_INVALIDATED;
                Err(if is_invalidated {
                    Lost::Invalidated
                } else {
                    Lost::Ended
                })
            }
        };
        if status.is_err() {
            self.sessions.remove(&session);
        }
        status
    }

    fn is_running(&self, process_id: u32) -> bool {
        program::is_running(process_id)
    }

    fn set_device_volume(&mut self, device: &str, volume: f64) -> std::result::Result<(), String> {
        let handle = self.devices.get(device).ok_or("裝置已經移除")?;
        // SAFETY: 事件來源可以是空指標
        unsafe {
            handle
                .volume
                .SetMasterVolumeLevel(volume as f32, std::ptr::null())
        }
        .map_err(|error| error.to_string())
    }

    fn set_device_mute(&mut self, device: &str, muted: bool) -> std::result::Result<(), String> {
        let handle = self.devices.get(device).ok_or("裝置已經移除")?;
        // SAFETY: 事件來源可以是空指標
        unsafe { handle.volume.SetMute(muted, std::ptr::null()) }.map_err(|error| error.to_string())
    }

    fn set_session_volume(
        &mut self,
        session: SessionId,
        volume: f32,
    ) -> std::result::Result<(), String> {
        let handle = self.sessions.get(&session).ok_or("連線已經結束")?;
        // SAFETY: 事件來源可以是空指標
        unsafe { handle.volume.SetMasterVolume(volume, std::ptr::null()) }
            .map_err(|error| error.to_string())
    }

    fn set_session_mute(
        &mut self,
        session: SessionId,
        muted: bool,
    ) -> std::result::Result<(), String> {
        let handle = self.sessions.get(&session).ok_or("連線已經結束")?;
        // SAFETY: 事件來源可以是空指標
        unsafe { handle.volume.SetMute(muted, std::ptr::null()) }.map_err(|error| error.to_string())
    }

    fn device_peaks(&self, device: &str) -> Vec<f32> {
        self.devices
            .get(device)
            .map(|handle| peaks(&handle.meter))
            .unwrap_or_default()
    }

    fn session_peaks(&self, session: SessionId) -> Vec<f32> {
        self.sessions
            .get(&session)
            .map(|handle| peaks(&handle.meter))
            .unwrap_or_default()
    }

    fn can_set_default(&self) -> bool {
        self.policy.can_set_default()
    }

    fn set_default_device(&mut self, device: &str, role: Role) -> std::result::Result<(), String> {
        self.policy
            .set_default_device(device, role)
            .map_err(|error| error.to_string())
    }

    fn assigned_device(&self, process_id: u32) -> Option<Assigned> {
        self.policy.assigned_device(process_id)
    }

    fn assign_device(
        &mut self,
        process_id: u32,
        assigned: &Assigned,
    ) -> std::result::Result<(), String> {
        self.policy
            .assign_device(process_id, assigned)
            .map_err(|error| error.to_string())
    }

    fn spatial(&self, device: &str) -> Option<Spatial> {
        self.devices.get(device)?.spatial.as_ref()?.status()
    }

    fn set_spatial(&mut self, device: &str, format: Option<&str>) {
        let started = self
            .devices
            .get(device)
            .and_then(|handle| handle.spatial.as_ref())
            .is_some_and(|spatial| {
                spatial
                    .start_change(format)
                    .inspect_err(|error| eprintln!("無法切換虛擬音效：{error}"))
                    .is_ok()
            });
        if !started {
            self.signals.send(Signal::SpatialFinished(
                device.to_owned(),
                format.map(str::to_owned),
                Err(SpatialError::Failed),
            ));
        }
    }

    fn providers(&self) -> Option<Vec<Provider>> {
        self.providers.clone()
    }

    fn open_app(&self, id: &str) -> OpenApp {
        providers::open(id)
    }

    fn icon(&self, program: &Path) -> Option<Vec<u8>> {
        program::icon(program)
            .inspect_err(|error| eprintln!("無法讀取圖示：{error}"))
            .ok()
    }
}

fn peaks(meter: &IAudioMeterInformation) -> Vec<f32> {
    // SAFETY: 陣列長度和聲道數相同
    unsafe {
        let Ok(count) = meter.GetMeteringChannelCount() else {
            return Vec::new();
        };
        let mut peaks = vec![0.0; count as usize];
        match meter.GetChannelsPeakValues(&mut peaks) {
            Ok(()) => peaks,
            Err(_) => Vec::new(),
        }
    }
}

/// 複製 COM 配置的字串並釋放它。
///
/// # Safety
///
/// `text` 必須是 COM 配置、以零結尾的字串，而且之後不能再使用。
unsafe fn take_string(text: PWSTR) -> String {
    // SAFETY: 由呼叫端保證
    unsafe {
        let copied = String::from_utf16_lossy(text.as_wide());
        CoTaskMemFree(Some(text.as_ptr().cast()));
        copied
    }
}

/// Windows 在執行期介面使用的裝置路徑，內含裝置識別碼。
const PATH_PREFIX: &str = r"\\?\SWD#MMDEVAPI#";
const PATH_SUFFIX: &str = "#{e6327cad-dcec-4949-ae8a-991e976a79d2}";

fn device_path(id: &str) -> HSTRING {
    HSTRING::from(format!("{PATH_PREFIX}{id}{PATH_SUFFIX}"))
}

fn device_id(path: &str) -> &str {
    let path = path.strip_prefix(PATH_PREFIX).unwrap_or(path);
    path.strip_suffix(PATH_SUFFIX).unwrap_or(path)
}

/// 以零結尾的 UTF-16 字串。
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn pcwstr(text: &[u16]) -> PCWSTR {
    PCWSTR(text.as_ptr())
}
