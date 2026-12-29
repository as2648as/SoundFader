//! 向 Windows 查詢的內容。只讀取，不會改變任何設定。

use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::core::{Owned, Result};

pub trait System {
    /// Matrix 的程式是否在執行，不代表它會回應。
    fn is_matrix_running(&self) -> bool;
}

pub struct Windows;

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
