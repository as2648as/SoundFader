//! 啟動參數。正常開啟不用任何參數；測試用它們連到假的軟體，並把設定存到別的地方。

use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
可用的參數：
  --data <資料夾>         設定、版面與紀錄檔放在這裡，預設是 %APPDATA%/SoundFader
  --plugins <資料夾>      內建插件的位置，預設是執行檔旁邊的 plugins
  --matrix-port <連接埠>  Matrix 插件連到假的 Matrix，不連真的
  --tray                  開啟後留在系統匣，不顯示視窗；開機啟動時使用";

/// 開機啟動時使用的參數。
pub const TRAY: &str = "--tray";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub data: PathBuf,
    pub plugins: PathBuf,
    pub matrix_port: Option<u16>,
    /// WebView2 的資料放在哪裡；沒有指定 `--data` 時用系統預設的位置
    pub webview: Option<PathBuf>,
    pub starts_in_tray: bool,
}

impl Options {
    /// 使用另外指定的資料夾，例如測試。這時不能更改電腦的設定。
    pub fn is_isolated(&self) -> bool {
        self.webview.is_some()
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
            starts_in_tray: false,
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
                TRAY => options.starts_in_tray = true,
                _ => return Err(format!("不認得的參數 {name}")),
            }
        }
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
                starts_in_tray: false,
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
                starts_in_tray: true,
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
}
