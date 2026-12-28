//! 開機啟動：只在使用者更改設定時寫入，開啟程式時不寫入。

use std::path::Path;

use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW,
};
use windows::core::{HSTRING, PCWSTR, Result, w};

use crate::options::TRAY;

/// 開機時要執行的指令放在哪裡；測試不寫入真的登錄檔。
pub trait Startup {
    fn write(&self, command: &str) -> Result<()>;
    fn remove(&self) -> Result<()>;
}

/// 目前使用者的開機啟動清單，不需要系統管理員權限。
pub struct UserStartup;

const LIST: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("SoundFader");

impl Startup for UserStartup {
    fn write(&self, command: &str) -> Result<()> {
        let command = HSTRING::from(command);
        // 長度要包含結尾的 0
        let bytes = (command.len() + 1) * size_of::<u16>();
        // SAFETY: command 在呼叫期間有效，HSTRING 一定以 0 結尾，長度與內容相符。
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                LIST,
                NAME,
                REG_SZ.0,
                Some(command.as_ptr().cast()),
                bytes as u32,
            )
            .ok()
        }
    }

    fn remove(&self) -> Result<()> {
        // SAFETY: 名稱都是常數。
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, LIST, NAME).ok() }
    }
}

pub struct Autostart<S> {
    startup: S,
    command: String,
    is_on: bool,
}

impl<S: Startup> Autostart<S> {
    /// `is_on` 是開啟程式時的設定，不會因此寫入。
    pub fn new(startup: S, program: &Path, is_on: bool) -> Self {
        Self {
            startup,
            command: format!("\"{}\" {TRAY}", program.display()),
            is_on,
        }
    }

    /// 設定改變時才寫入。失敗時維持原本的狀態。
    pub fn set(&mut self, is_on: bool) -> Result<()> {
        if is_on == self.is_on {
            return Ok(());
        }
        if is_on {
            self.startup.write(&self.command)?;
        } else {
            self.startup.remove()?;
        }
        self.is_on = is_on;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[derive(Default)]
    struct Journal(RefCell<Vec<String>>);

    impl Startup for &Journal {
        fn write(&self, command: &str) -> Result<()> {
            self.0.borrow_mut().push(command.to_owned());
            Ok(())
        }

        fn remove(&self) -> Result<()> {
            self.0.borrow_mut().push("移除".to_owned());
            Ok(())
        }
    }

    #[test]
    fn 使用者打開與關閉設定_才寫入開機啟動() {
        let journal = Journal::default();
        let program = Path::new("C:/Program Files/SoundFader.exe");
        let mut autostart = Autostart::new(&journal, program, false);
        // 其他設定改變時也會呼叫
        autostart.set(false).unwrap();
        assert!(journal.0.borrow().is_empty());

        autostart.set(true).unwrap();
        autostart.set(true).unwrap();
        autostart.set(false).unwrap();
        assert_eq!(
            *journal.0.borrow(),
            ["\"C:/Program Files/SoundFader.exe\" --tray", "移除"]
        );
    }

    #[test]
    fn 設定原本就打開_開啟程式時不重新寫入() {
        let journal = Journal::default();
        let mut autostart = Autostart::new(&journal, Path::new("a.exe"), true);
        autostart.set(true).unwrap();
        assert!(journal.0.borrow().is_empty());
    }
}
