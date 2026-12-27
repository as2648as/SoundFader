//! 虛擬音效，使用 Windows 公開的介面。

use std::sync::Arc;

use sf_protocol::{Label, Text};
use windows::Foundation::TypedEventHandler;
use windows::Media::Audio::{
    SetDefaultSpatialAudioFormatStatus as Status, SpatialAudioDeviceConfiguration,
    SpatialAudioFormatSubtype as Format,
};
use windows::core::{HSTRING, Result};

use super::{Signal, device_path};
use crate::audio::{Spatial, SpatialError, SpatialFormat};
use crate::worker::Signals;

/// 沒有開啟虛擬音效時的格式。
const OFF: &str = "{00000000-0000-0000-0000-000000000000}";

type Subtype = fn() -> Result<HSTRING>;

/// Windows 提供的格式。名稱是產品名稱，所以不翻譯。
struct KnownFormat {
    subtype: Subtype,
    name: &'static str,
    short: Short,
}

/// 同一個品牌有多種格式時，用括號裡翻譯過的文字區分。
enum Short {
    Name(&'static str),
    Text(&'static str),
}

const FORMATS: [KnownFormat; 7] = [
    KnownFormat {
        subtype: Format::WindowsSonic,
        name: "Windows Sonic for Headphones",
        short: Short::Name("Windows Sonic"),
    },
    KnownFormat {
        subtype: Format::DolbyAtmosForHeadphones,
        name: "Dolby Atmos for Headphones",
        short: Short::Text("spatial.dolby.headphones"),
    },
    KnownFormat {
        subtype: Format::DolbyAtmosForHomeTheater,
        name: "Dolby Atmos for home theater",
        short: Short::Text("spatial.dolby.homeTheater"),
    },
    KnownFormat {
        subtype: Format::DolbyAtmosForSpeakers,
        name: "Dolby Atmos for built-in speakers",
        short: Short::Text("spatial.dolby.speakers"),
    },
    KnownFormat {
        subtype: Format::DTSHeadphoneX,
        name: "DTS Headphone:X",
        short: Short::Name("DTS Headphone:X"),
    },
    KnownFormat {
        subtype: Format::DTSXUltra,
        name: "DTS:X Ultra",
        short: Short::Name("DTS:X Ultra"),
    },
    KnownFormat {
        subtype: Format::DTSXForHomeTheater,
        name: "DTS:X for home theater",
        short: Short::Text("spatial.dts.homeTheater"),
    },
];

impl Short {
    fn label(&self) -> Label {
        match self {
            Self::Name(name) => (*name).into(),
            Self::Text(key) => Text::new(*key).into(),
        }
    }
}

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
            if self.device.IsSpatialAudioFormatSupported(&format)? {
                formats.push(SpatialFormat {
                    id: format.to_string_lossy(),
                    name: Some(known.name.to_owned()),
                    short_name: Some(known.short.label()),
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

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    #[test]
    fn 每個格式的短名稱_四種語言都有文字() {
        for locale in ["en", "ja", "zh-CN", "zh-TW"] {
            let path = format!("{}/locales/{locale}.json", env!("CARGO_MANIFEST_DIR"));
            let texts = std::fs::read(path).unwrap();
            let texts: serde_json::Value = serde_json::from_slice(&texts).unwrap();
            for format in FORMATS {
                if let Short::Text(key) = format.short {
                    assert!(texts[key].is_string(), "{locale} 沒有 {key}");
                }
            }
        }
    }
}
