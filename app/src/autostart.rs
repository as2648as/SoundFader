//! 開機啟動：只在使用者更改設定時寫入；開啟程式時只把舊版寫入的換成現在的寫法。

use std::path::Path;

use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::core::{HSTRING, PCWSTR, Result, w};

use crate::options::TRAY;
use crate::report;

/// 開機時要執行的指令放在哪裡；測試不寫入真的登錄檔。
pub trait Startup {
    /// 沒有或讀不出來時是 `None`。
    fn read(&self) -> Option<String>;
    fn write(&self, command: &str) -> Result<()>;
    fn remove(&self) -> Result<()>;
}

/// 目前使用者的開機啟動清單，不需要系統管理員權限。
pub struct UserStartup;

const LIST: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("SoundFader");
/// Windows 不執行超過 260 個字的開機指令，所以更長的不必讀。
const LONGEST: usize = 261;

impl Startup for UserStartup {
    fn read(&self) -> Option<String> {
        let mut text = [0u16; LONGEST];
        let mut bytes = size_of_val(&text) as u32;
        // SAFETY: 名稱都是常數；text 與 bytes 在呼叫期間有效，大小相符。
        let result = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                LIST,
                NAME,
                RRF_RT_REG_SZ,
                None,
                Some(text.as_mut_ptr().cast()),
                Some(&mut bytes),
            )
        };
        result.ok().ok()?;
        let end = text.iter().position(|unit| *unit == 0)?;
        String::from_utf16(&text[..end]).ok()
    }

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
            command: command(program),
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

/// 要不要顯示視窗由設定決定，所以不帶參數。
fn command(program: &Path) -> String {
    format!("\"{}\"", program.display())
}

/// 0.1.0 寫入的指令帶著 [`TRAY`]，開機後會一直隱藏。是這個程式的就換成現在的寫法，並回傳 `true`；
/// 指向其他位置的不更改。
pub fn upgrade(startup: &impl Startup, program: &Path) -> bool {
    let now = command(program);
    let old = format!("{now} {TRAY}");
    let is_old = startup
        .read()
        .is_some_and(|command| command.eq_ignore_ascii_case(&old));
    if is_old && let Err(error) = startup.write(&now) {
        report::error(&format!("無法更新開機啟動：{error}"));
    }
    is_old
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::RefCell;

    use super::*;

    /// 假的登錄檔：目前的內容與每次更改。
    #[derive(Default)]
    pub(crate) struct Journal {
        current: RefCell<Option<String>>,
        changes: RefCell<Vec<String>>,
    }

    impl Journal {
        pub(crate) fn with(command: &str) -> Self {
            Self {
                current: RefCell::new(Some(command.to_owned())),
                ..Self::default()
            }
        }

        pub(crate) fn changes(&self) -> Vec<String> {
            self.changes.borrow().clone()
        }
    }

    impl Startup for &Journal {
        fn read(&self) -> Option<String> {
            self.current.borrow().clone()
        }

        fn write(&self, command: &str) -> Result<()> {
            self.current.replace(Some(command.to_owned()));
            self.changes.borrow_mut().push(command.to_owned());
            Ok(())
        }

        fn remove(&self) -> Result<()> {
            self.current.replace(None);
            self.changes.borrow_mut().push("移除".to_owned());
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
        assert!(journal.changes().is_empty());

        autostart.set(true).unwrap();
        autostart.set(true).unwrap();
        autostart.set(false).unwrap();
        assert_eq!(
            journal.changes(),
            ["\"C:/Program Files/SoundFader.exe\"", "移除"]
        );
    }

    #[test]
    fn 設定原本就打開_開啟程式時不重新寫入() {
        let journal = Journal::default();
        let mut autostart = Autostart::new(&journal, Path::new("a.exe"), true);
        autostart.set(true).unwrap();
        assert!(journal.changes().is_empty());
    }

    #[test]
    fn 開機啟動不是舊版為這個程式寫入的_不更改() {
        let program = Path::new("C:/App/SoundFader.exe");
        for other in [
            "\"D:/App/SoundFader.exe\" --tray",
            "\"C:/App/SoundFader.exe\"",
            "\"C:/App/SoundFader.exe\" --tray --matrix-port 1",
        ] {
            let journal = Journal::with(other);
            assert!(!upgrade(&&journal, program), "{other}");
            assert!(journal.changes().is_empty(), "{other}");
        }
        let empty = Journal::default();
        assert!(!upgrade(&&empty, program));
        assert!(empty.changes().is_empty());
    }
}
