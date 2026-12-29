//! 虛擬音效，使用 Windows 公開的介面。

use std::sync::Arc;

use windows::Foundation::TypedEventHandler;
use windows::Media::Audio::{
    SetDefaultSpatialAudioFormatStatus as Status, SpatialAudioDeviceConfiguration,
    SpatialAudioFormatSubtype as Format,
};
use windows::core::{HSTRING, Result};

use super::{Signal, device_path};
use crate::audio::{FormatKind, Spatial, SpatialError, SpatialFormat};
use crate::worker::Signals;

/// 沒有開啟虛擬音效時的格式。
const OFF: &str = "{00000000-0000-0000-0000-000000000000}";

type Subtype = fn() -> Result<HSTRING>;

/// Windows 提供的格式。名稱是產品名稱，所以不翻譯。
struct KnownFormat {
    subtype: Subtype,
    name: &'static str,
    /// 顯示在標題；同一個裝置只會用到其中一種，所以不寫用途
    short: &'static str,
    kind: FormatKind,
}

const FORMATS: [KnownFormat; 7] = [
    KnownFormat {
        subtype: Format::WindowsSonic,
        name: "Windows Sonic for Headphones",
        short: "Windows Sonic",
        kind: FormatKind::Builtin,
    },
    KnownFormat {
        subtype: Format::DolbyAtmosForHeadphones,
        name: "Dolby Atmos for Headphones",
        short: "Dolby Atmos",
        kind: FormatKind::App,
    },
    KnownFormat {
        subtype: Format::DolbyAtmosForHomeTheater,
        name: "Dolby Atmos for home theater",
        short: "Dolby Atmos",
        kind: FormatKind::App,
    },
    KnownFormat {
        subtype: Format::DolbyAtmosForSpeakers,
        name: "Dolby Atmos for built-in speakers",
        short: "Dolby Atmos",
        kind: FormatKind::Manufacturer,
    },
    KnownFormat {
        subtype: Format::DTSHeadphoneX,
        name: "DTS Headphone:X",
        short: "DTS Headphone:X",
        kind: FormatKind::App,
    },
    KnownFormat {
        subtype: Format::DTSXUltra,
        name: "DTS:X Ultra",
        short: "DTS:X Ultra",
        kind: FormatKind::Manufacturer,
    },
    KnownFormat {
        subtype: Format::DTSXForHomeTheater,
        name: "DTS:X for home theater",
        short: "DTS:X",
        kind: FormatKind::App,
    },
];

pub struct SpatialDevice {
    id: String,
    device: SpatialAudioDeviceConfiguration,
    changed: i64,
    signals: Arc<Signals<Signal>>,
}

impl SpatialDevice {
    pub fn open(id: &str, signals: Arc<Signals<Signal>>) -> Result<Self> {
        let device = SpatialAudioDeviceConfiguration::GetForDeviceId(&device_path(id))?;
        let changed = device.ConfigurationChanged(&TypedEventHandler::new({
            let (id, signals) = (id.to_owned(), signals.clone());
            move |_, _| {
                signals.send(Signal::SpatialChanged(id.clone()));
                Ok(())
            }
        }))?;
        Ok(Self {
            id: id.to_owned(),
            device,
            changed,
            signals,
        })
    }

    /// 裝置不支援時回傳 `None`。
    pub fn status(&self) -> Option<Spatial> {
        self.read()
            .inspect_err(|error| eprintln!("無法讀取虛擬音效：{error}"))
            .ok()
            .flatten()
    }

    fn read(&self) -> Result<Option<Spatial>> {
        if !self.device.IsSpatialAudioSupported()? {
            return Ok(None);
        }
        let mut formats = Vec::new();
        for known in FORMATS {
            // 較舊的 Windows 沒有某些格式，讀取時會失敗
            let Ok(format) = (known.subtype)() else {
                continue;
            };
            // Windows 不檢查提供格式的 App 有沒有安裝，由 `mixer` 另外比對
            if known.kind == FormatKind::Builtin
                || self.device.IsSpatialAudioFormatSupported(&format)?
            {
                formats.push(SpatialFormat {
                    id: format.to_string_lossy(),
                    name: Some(known.name.to_owned()),
                    short_name: Some(known.short.into()),
                    kind: known.kind,
                });
            }
        }
        let current = self.device.DefaultSpatialAudioFormat()?.to_string_lossy();
        let is_off = current.is_empty() || current == OFF;
        Ok(Some(Spatial {
            // 大小寫可能不同，統一成清單裡的寫法
            current: (!is_off).then(|| {
                formats
                    .iter()
                    .find(|format| format.id.eq_ignore_ascii_case(&current))
                    .map_or(current.clone(), |format| format.id.clone())
            }),
            formats,
        }))
    }

    /// 開始切換，完成時送出通知。
    pub fn start_change(&self, format: Option<&str>) -> Result<()> {
        let requested = format.map(str::to_owned);
        let format = HSTRING::from(format.unwrap_or(OFF));
        let (id, signals) = (self.id.clone(), self.signals.clone());
        self.device
            .SetDefaultSpatialAudioFormatAsync(&format)?
            .when(move |result| {
                let result = match result.and_then(|result| result.Status()) {
                    Ok(Status::Succeeded) => Ok(()),
                    Ok(Status::AccessDenied) => Err(SpatialError::Denied),
                    Ok(Status::LicenseExpired | Status::LicenseNotValidForAudioEndpoint) => {
                        Err(SpatialError::License)
                    }
                    Ok(Status::NotSupportedOnAudioEndpoint) => Err(SpatialError::Unsupported),
                    Ok(_) | Err(_) => Err(SpatialError::Failed),
                };
                signals.send(Signal::SpatialFinished(id, requested, result));
            })
    }
}

impl Drop for SpatialDevice {
    fn drop(&mut self) {
        // 裝置移除後會失敗，不需要處理
        let _ = self.device.RemoveConfigurationChanged(self.changed);
    }
}
