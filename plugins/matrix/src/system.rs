//! 向 Windows 查詢的內容。只讀取，不會改變任何設定。

use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, STGM_READ,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::core::{Owned, Result};

pub trait System {
    /// Matrix 的程式是否在執行，不代表它會回應。
    fn is_matrix_running(&self) -> bool;

    /// 目前啟用的錄音或播放裝置的名稱；查詢失敗時是 `None`，不能當成沒有裝置。
    fn active_devices(&self, is_input: bool) -> Option<Vec<String>>;
}

pub struct Windows(());

impl Windows {
    /// 要在使用它的執行緒建立，因為 COM 以執行緒為單位啟用。
    pub fn open() -> Self {
        // SAFETY: 沒有傳入指標。失敗時之後查詢裝置會回傳錯誤
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self(())
    }
}

impl System for Windows {
    fn is_matrix_running(&self) -> bool {
        any_process(|name| {
            name.get(..13)
                .is_some_and(|name| name.eq_ignore_ascii_case("VBAudioMatrix"))
        })
        .unwrap_or_else(|error| {
            eprintln!("無法列出執行中的程式：{error}");
            false
        })
    }

    fn active_devices(&self, is_input: bool) -> Option<Vec<String>> {
        list_devices(is_input)
            .inspect_err(|error| eprintln!("無法列出 Windows 音效裝置：{error}"))
            .ok()
    }
}

fn any_process(matches: impl Fn(&str) -> bool) -> Result<bool> {
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: entry 的大小已填好，並在呼叫期間有效；snapshot 由 Owned 關閉
    unsafe {
        let snapshot = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?);
        Process32FirstW(*snapshot, &mut entry)?;
        loop {
            let length = entry
                .szExeFile
                .iter()
                .position(|unit| *unit == 0)
                .unwrap_or(entry.szExeFile.len());
            if matches(&String::from_utf16_lossy(&entry.szExeFile[..length])) {
                return Ok(true);
            }
            // 列完時也會回傳錯誤
            if Process32NextW(*snapshot, &mut entry).is_err() {
                return Ok(false);
            }
        }
    }
}

fn list_devices(is_input: bool) -> Result<Vec<String>> {
    let flow = if is_input { eCapture } else { eRender };
    // SAFETY: 介面都由 COM 建立並自動釋放
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let devices = enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        (0..devices.GetCount()?)
            .map(|index| {
                let properties = devices.Item(index)?.OpenPropertyStore(STGM_READ)?;
                Ok(properties.GetValue(&PKEY_Device_FriendlyName)?.to_string())
            })
            .collect()
    }
}
