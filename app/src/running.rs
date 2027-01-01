//! 執行中的程式。

use std::collections::HashMap;

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};

/// 編號 → 由誰開啟，以及執行檔的名稱。
pub(crate) fn list() -> HashMap<u32, (u32, String)> {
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

/// 執行檔的名稱，例如 `obs64.exe`。
pub fn programs() -> Vec<String> {
    list().into_values().map(|(_, name)| name).collect()
}

/// 有沒有程式的名稱以其中一個開頭；和 Windows 一樣不分大小寫。
pub(crate) fn is_running(programs: &[String], names: &[String]) -> bool {
    let names: Vec<_> = names.iter().map(|name| name.to_lowercase()).collect();
    programs.iter().any(|program| {
        let program = program.to_lowercase();
        names.iter().any(|name| program.starts_with(name))
    })
}
