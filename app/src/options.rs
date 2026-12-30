//! 啟動參數。正常開啟不用任何參數；測試用它們連到假的軟體，並把設定存到別的地方。

use std::path::{Path, PathBuf};

use crate::autostart::{self, Startup};
use crate::storage;

pub const USAGE: &str = "\
可用的參數：
  --data <資料夾>         設定、版面與紀錄檔放在這裡，預設是 %APPDATA%/SoundFader
  --plugins <資料夾>      內建插件的位置，預設是執行檔旁邊的 plugins
  --matrix-port <連接埠>  Matrix 插件連到假的 Matrix，不連真的
  --tray                  這一次開啟後留在系統匣，不顯示視窗
  --show                  這一次開啟後顯示視窗；兩個都沒有時由設定決定";

pub const TRAY: &str = "--tray";
pub const SHOW: &str = "--show";

/// 這一次開啟要不要顯示視窗。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// 由設定的「開啟時隱藏到系統匣」決定
    BySetting,
    Hidden,
    Shown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub data: PathBuf,
    pub plugins: PathBuf,
    pub matrix_port: Option<u16>,
    /// WebView2 的資料放在哪裡；沒有指定 `--data` 時用系統預設的位置
    pub webview: Option<PathBuf>,
    pub start: Start,
}

impl Options {
    /// 使用另外指定的資料夾，例如測試。這時不能更改電腦的設定。
    pub fn is_isolated(&self) -> bool {
        self.webview.is_some()
    }

    /// 要在顯示任何視窗之前呼叫。
    pub fn is_hidden(&self) -> bool {
        match self.start {
            Start::BySetting => storage::starts_hidden(&self.data),
            Start::Hidden => true,
            Start::Shown => false,
        }
    }

    /// 更換 0.1.0 寫入的開機啟動。這一次就是由它開啟的，所以不照它帶的 [`TRAY`]，改由設定決定。
    pub fn upgrade_startup(&mut self, startup: &impl Startup, program: &Path) {
        if !self.is_isolated()
            && autostart::upgrade(startup, program)
            && self.start == Start::Hidden
        {
            self.start = Start::BySetting;
        }
    }
}

impl Options {
    /// `app_data` 是目前使用者的 `%APPDATA%`，`program_dir` 是執行檔所在的資料夾。
    pub fn parse(
        arguments: impl IntoIterator<Item = String>,
        app_data: &Path,
        program_dir: &Path,
    ) -> Result<Self, String> {
        let mut options = Self {
            data: app_data.join("SoundFader"),
            plugins: program_dir.join("plugins"),
            matrix_port: None,
            webview: None,
            start: Start::BySetting,
        };
        let mut arguments = arguments.into_iter();
        while let Some(name) = arguments.next() {
            let mut value = || {
                let value = arguments.next().filter(|value| !value.is_empty());
                value.ok_or_else(|| format!("{name} 後面要有內容"))
            };
            match name.as_str() {
                "--data" => {
                    options.data = value()?.into();
                    options.webview = Some(options.data.join("webview"));
                }
                "--plugins" => options.plugins = value()?.into(),
                "--matrix-port" => {
                    let port = value()?;
                    let port = port
                        .parse()
                        .map_err(|_| format!("--matrix-port 的「{port}」不是連接埠"))?;
                    options.matrix_port = Some(port);
                }
                TRAY => options.start = Start::Hidden,
                SHOW => options.start = Start::Shown,
                _ => return Err(format!("不認得的參數 {name}")),
            }
        }
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::autostart::tests::Journal;
    use crate::update::restart_arguments;

    fn parse(arguments: &[&str]) -> Result<Options, String> {
        Options::parse(
            arguments.iter().map(|text| (*text).to_owned()),
            Path::new("C:/Users/me/AppData/Roaming"),
            Path::new("C:/SoundFader"),
        )
    }

    #[test]
    fn 沒有參數_使用使用者的設定與執行檔旁邊的插件() {
        assert_eq!(
            parse(&[]).unwrap(),
            Options {
                data: "C:/Users/me/AppData/Roaming/SoundFader".into(),
                plugins: "C:/SoundFader/plugins".into(),
                matrix_port: None,
                webview: None,
                start: Start::BySetting,
            }
        );
    }

    #[test]
    fn 指定假的軟體與資料夾_不使用預設位置() {
        let arguments = [
            "--data",
            "D:/t",
            "--matrix-port",
            "50123",
            "--plugins",
            "D:/p",
            "--tray",
        ];
        assert_eq!(
            parse(&arguments).unwrap(),
            Options {
                data: "D:/t".into(),
                plugins: "D:/p".into(),
                matrix_port: Some(50123),
                webview: Some("D:/t/webview".into()),
                start: Start::Hidden,
            }
        );
    }

    #[test]
    fn 參數寫錯_不啟動() {
        // 寫錯時若照預設執行，測試會連到真的軟體
        for wrong in [
            &["--matrix-prot", "50123"][..],
            &["--matrix-port", "abc"],
            &["--data"],
        ] {
            assert!(parse(wrong).is_err(), "{wrong:?}");
        }
    }

    const ON: &str = r#"{"version":1,"settings":{"startHidden":true}}"#;
    const OFF: &str = r#"{"version":1,"settings":{"startHidden":false}}"#;

    /// 每個測試各自的 `%APPDATA%`，裡面是這份設定檔。
    fn app_data(test: &str, settings: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../target/tmp/options")
            .join(test);
        fs::create_dir_all(dir.join("SoundFader")).unwrap();
        fs::write(dir.join("SoundFader/settings.json"), settings).unwrap();
        dir
    }

    fn open(app_data: &Path, arguments: impl IntoIterator<Item = String>) -> Options {
        Options::parse(arguments, app_data, Path::new("C:/SoundFader")).unwrap()
    }

    #[test]
    fn 一般開啟_依設定隱藏或顯示() {
        assert!(open(&app_data("by-setting-on", ON), []).is_hidden());
        assert!(!open(&app_data("by-setting-off", OFF), []).is_hidden());
    }

    #[test]
    fn 設定關閉時指定留在系統匣_這一次隱藏() {
        let app_data = app_data("tray", OFF);
        assert!(open(&app_data, [TRAY.to_owned()]).is_hidden());
    }

    #[test]
    fn 重新開啟自己_維持原本顯示或隱藏_不受設定影響() {
        for (name, settings) in [("restart-on", ON), ("restart-off", OFF)] {
            let app_data = app_data(name, settings);
            for is_hidden in [true, false] {
                // 上一次也是重新開啟的，參數相反
                let before = restart_arguments([], !is_hidden);
                let again = open(&app_data, restart_arguments(before, is_hidden));
                assert_eq!(again.is_hidden(), is_hidden, "{name}");
            }
        }
    }

    const PROGRAM: &str = "C:/SoundFader/SoundFader.exe";
    const OLD_STARTUP: &str = "\"C:/SoundFader/SoundFader.exe\" --tray";

    #[test]
    fn 舊版留下的開機啟動_換成現在的寫法_這一次也由設定決定() {
        for (name, settings, is_hidden) in [("old-on", ON, true), ("old-off", OFF, false)] {
            let journal = Journal::with(OLD_STARTUP);
            let mut options = open(&app_data(name, settings), [TRAY.to_owned()]);
            options.upgrade_startup(&&journal, Path::new(PROGRAM));
            assert_eq!(options.is_hidden(), is_hidden, "{name}");
            assert_eq!(journal.changes(), ["\"C:/SoundFader/SoundFader.exe\""]);
        }
    }

    #[test]
    fn 開機啟動已經更新後指定留在系統匣_仍然隱藏() {
        let journal = Journal::with("\"C:/SoundFader/SoundFader.exe\"");
        let mut options = open(&app_data("upgraded", OFF), [TRAY.to_owned()]);
        options.upgrade_startup(&&journal, Path::new(PROGRAM));
        assert!(options.is_hidden());
    }

    #[test]
    fn 使用測試用的資料夾_不更改開機啟動() {
        let journal = Journal::with(OLD_STARTUP);
        let mut options = parse(&["--data", "D:/t", "--tray"]).unwrap();
        options.upgrade_startup(&&journal, Path::new(PROGRAM));
        assert!(journal.changes().is_empty());
        assert!(options.is_hidden());
    }
}
