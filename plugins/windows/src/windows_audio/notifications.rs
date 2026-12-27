//! Windows 呼叫的通知介面。只把發生的事排進佇列，不在這裡讀取或等待，否則可能卡住系統。

use std::sync::Arc;

use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    AUDIO_VOLUME_NOTIFICATION_DATA, AudioSessionDisconnectReason, AudioSessionState,
    AudioSessionStateExpired, DEVICE_STATE, DisconnectReasonDeviceRemoval,
    DisconnectReasonSessionLogoff, EDataFlow, ERole, IAudioSessionControl, IAudioSessionEvents,
    IAudioSessionEvents_Impl, IAudioSessionNotification, IAudioSessionNotification_Impl,
    IMMNotificationClient, IMMNotificationClient_Impl, PKEY_AudioEngine_DeviceFormat,
    eCommunications, eMultimedia, eRender,
};
use windows::core::{BOOL, GUID, PCWSTR, Ref, Result};
use windows_core::implement;

use super::{NewSession, Signal};
use crate::audio::SessionId;
use crate::worker::Signals;

/// 裝置增減、改名與預設裝置。
#[implement(IMMNotificationClient)]
pub struct DeviceEvents(pub Arc<Signals<Signal>>);

impl IMMNotificationClient_Impl for DeviceEvents_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        self.0.send(Signal::DevicesChanged);
        Ok(())
    }

    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        self.0.send(Signal::DevicesChanged);
        Ok(())
    }

    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        self.0.send(Signal::DevicesChanged);
        Ok(())
    }

    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        // 每種用途各通知一次；一般與多媒體一起設定，只看其中一種
        if flow == eRender && (role == eMultimedia || role == eCommunications) {
            self.0.send(Signal::DevicesChanged);
        }
        Ok(())
    }

    fn OnPropertyValueChanged(&self, device: &PCWSTR, key: &PROPERTYKEY) -> Result<()> {
        // 其他屬性經常改變，和畫面無關
        if *key == PKEY_Device_FriendlyName {
            self.0.send(Signal::DevicesChanged);
        } else if *key == PKEY_AudioEngine_DeviceFormat {
            // SAFETY: 由 Windows 提供，在這次呼叫期間有效
            let device = String::from_utf16_lossy(unsafe { device.as_wide() });
            self.0.send(Signal::DeviceReset(device));
        }
        Ok(())
    }
}

/// 裝置的音量與靜音。
#[implement(IAudioEndpointVolumeCallback)]
pub struct VolumeEvents {
    pub device: String,
    pub signals: Arc<Signals<Signal>>,
}

impl IAudioEndpointVolumeCallback_Impl for VolumeEvents_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        self.signals
            .send(Signal::DeviceChanged(self.device.clone()));
        Ok(())
    }
}

/// 裝置上新增的連線。
#[implement(IAudioSessionNotification)]
pub struct SessionsEvents {
    pub device: String,
    pub signals: Arc<Signals<Signal>>,
}

impl IAudioSessionNotification_Impl for SessionsEvents_Impl {
    fn OnSessionCreated(&self, session: Ref<IAudioSessionControl>) -> Result<()> {
        let session = NewSession(session.ok()?.clone());
        self.signals
            .send(Signal::SessionCreated(self.device.clone(), session));
        Ok(())
    }
}

/// 一條連線的音量、靜音、播放狀態與結束。
#[implement(IAudioSessionEvents)]
pub struct SessionEvents {
    pub id: SessionId,
    pub device: String,
    pub signals: Arc<Signals<Signal>>,
}

impl IAudioSessionEvents_Impl for SessionEvents_Impl {
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }

    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }

    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> Result<()> {
        self.signals.send(Signal::SessionChanged(self.id));
        Ok(())
    }

    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> {
        Ok(())
    }

    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> {
        Ok(())
    }

    fn OnStateChanged(&self, state: AudioSessionState) -> Result<()> {
        self.signals.send(if state == AudioSessionStateExpired {
            Signal::SessionEnded(self.id)
        } else {
            Signal::SessionChanged(self.id)
        });
        Ok(())
    }

    fn OnSessionDisconnected(&self, reason: AudioSessionDisconnectReason) -> Result<()> {
        // 除了裝置移除與登出，其他都是格式改變這類裝置仍在的情況，程式通常會重新連線
        if reason != DisconnectReasonDeviceRemoval && reason != DisconnectReasonSessionLogoff {
            self.signals.send(Signal::DeviceReset(self.device.clone()));
        }
        self.signals.send(Signal::SessionEnded(self.id));
        Ok(())
    }
}
