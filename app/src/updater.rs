//! 用 Tauri 的更新功能檢查、下載與核對簽章，並執行安裝檔。
//!
//! 發布的位置與公鑰寫在 `tauri.conf.json`。

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use std::{env, fs, io};

use sf_api::{Release, UpdateProblem, UpdateSetup};
use sf_host::PluginLog;
use soundfader_app::update::{Updater, Work, installer_arguments};
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Runtime};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

use crate::browser;

const CHECK_LIMIT: Duration = Duration::from_secs(30);
const CONNECT_LIMIT: Duration = Duration::from_secs(15);
/// 這麼久沒有收到任何內容就算中斷。下載的總時間沒有限制。
const READ_LIMIT: Duration = Duration::from_secs(60);
/// 更新內容太長時只顯示開頭。
const MAX_NOTES: usize = 2000;

pub struct AppUpdater<R: Runtime> {
    app: AppHandle<R>,
    setup: UpdateSetup,
    log: Arc<PluginLog>,
    restart: Box<dyn Fn(bool) + Send + Sync>,
    found: Arc<Mutex<Option<Update>>>,
    /// 已經核對過簽章的安裝檔。留在記憶體，等待安裝的期間不會被換掉
    package: Arc<Mutex<Option<Vec<u8>>>>,
}

impl<R: Runtime> AppUpdater<R> {
    /// `is_isolated` 是測試用的設定資料夾，不自動檢查。
    pub fn new(
        app: AppHandle<R>,
        is_isolated: bool,
        log: PluginLog,
        restart: impl Fn(bool) + Send + Sync + 'static,
    ) -> Self {
        let setup = UpdateSetup {
            version: app.package_info().version.to_string(),
            // 打包安裝檔時才會寫進執行檔，免安裝版沒有
            can_install: bundle_type() == Some(BundleType::Nsis),
            automatic: !is_isolated && !cfg!(debug_assertions),
        };
        Self {
            app,
            setup,
            log: Arc::new(log),
            restart: Box::new(restart),
            found: Arc::default(),
            package: Arc::default(),
        }
    }

    /// 執行下載好的安裝檔。要在所有事情都結束後才呼叫，之後程式要馬上結束。
    pub fn install(&self, quiet: bool, restart: Option<&[String]>) -> io::Result<()> {
        let result = self.launch(quiet, restart);
        if let Err(error) = &result {
            self.log.write("install", &explain(error));
        }
        result
    }

    fn launch(&self, quiet: bool, restart: Option<&[String]>) -> io::Result<()> {
        let package = lock(&self.package).take();
        let package = package.ok_or_else(|| io::Error::other("沒有下載好的更新"))?;
        let folder = folder();
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder)?;
        let file = folder.join("SoundFader-setup.exe");
        fs::write(&file, package)?;
        Command::new(file)
            .raw_arg(installer_arguments(quiet, restart))
            .spawn()?;
        Ok(())
    }
}

impl<R: Runtime> Updater for AppUpdater<R> {
    fn setup(&self) -> UpdateSetup {
        self.setup.clone()
    }

    fn check(&self) -> Work<Option<Release>> {
        // 上次更新留下的安裝檔
        let _ = fs::remove_dir_all(folder());
        let updater = self
            .app
            .updater_builder()
            .timeout(CHECK_LIMIT)
            .configure_client(|client| {
                client
                    .connect_timeout(CONNECT_LIMIT)
                    .read_timeout(READ_LIMIT)
            })
            .build();
        let (found, log) = (self.found.clone(), self.log.clone());
        Box::pin(async move {
            let checked = async { updater?.check().await }.await;
            let update = checked.map_err(|error| {
                log.write("check", &explain(&error));
                match error {
                    Error::ReleaseNotFound => UpdateProblem::NoRelease,
                    _ => UpdateProblem::Unreachable,
                }
            })?;
            let release = update.as_ref().map(|update| Release {
                version: update.version.clone(),
                notes: shorten(update.body.as_deref().unwrap_or_default().trim()),
            });
            *lock(&found) = update;
            Ok(release)
        })
    }

    fn download(&self, progress: Box<dyn Fn(u8) + Send + Sync>) -> Work<()> {
        *lock(&self.package) = None;
        let update = lock(&self.found).clone();
        let (package, log) = (self.package.clone(), self.log.clone());
        Box::pin(async move {
            let update = update.ok_or(UpdateProblem::Download)?;
            let (mut received, mut shown) = (0, 0);
            let on_chunk = |length: usize, total: Option<u64>| {
                received += length as u64;
                let total = total.filter(|total| *total > 0);
                let percent = total.map_or(0, |total| (received * 100 / total).min(100) as u8);
                if percent != shown {
                    shown = percent;
                    progress(percent);
                }
            };
            // 返回前已經核對過簽章與版本
            let content = update.download(on_chunk, || {}).await.map_err(|error| {
                log.write("download", &explain(&error));
                match error {
                    Error::Minisign(_)
                    | Error::Base64(_)
                    | Error::SignatureUtf8(_)
                    | Error::SignedVersionMismatch { .. }
                    | Error::MissingSignedVersion => UpdateProblem::Invalid,
                    _ => UpdateProblem::Download,
                }
            })?;
            *lock(&package) = Some(content);
            Ok(())
        })
    }

    fn restart(&self, quiet: bool) {
        (self.restart)(quiet);
    }

    fn open_page(&self) {
        browser::open_downloads();
    }
}

fn lock<T>(value: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 真正的原因通常在最裡面，例如憑證不對或找不到主機。
fn explain(error: &dyn std::error::Error) -> String {
    let causes = std::iter::successors(Some(error), |error| error.source());
    let causes: Vec<String> = causes.map(ToString::to_string).collect();
    causes.join("：")
}

fn folder() -> PathBuf {
    env::temp_dir().join("SoundFader-update")
}

fn shorten(notes: &str) -> String {
    match notes.char_indices().nth(MAX_NOTES) {
        Some((end, _)) => format!("{}…", &notes[..end]),
        None => notes.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::{Ipv6Addr, TcpListener, TcpStream};
    use std::thread;

    use serde_json::{Value as Json, json};
    use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};

    use super::*;

    /// 由 `tauri signer` 以測試金鑰簽章，簽的版本是 9.9.9。
    const PACKAGE: &[u8] = include_bytes!("../tests/fixtures/update/package.txt");
    const SIGNATURE: &str = include_str!("../tests/fixtures/update/package.sig");
    const KEY: &str = include_str!("../tests/fixtures/update/key.pub");

    /// 只用 IPv6：廣告過濾等軟體會攔截 127.0.0.1 的 HTTP，連線時好時壞。
    const HOST: &str = "[::1]";

    /// 假的更新伺服器：`latest.json` 與安裝檔。`None` 是沒有這個檔案。
    struct Server {
        version: &'static str,
        manifest: Option<&'static str>,
        package: &'static [u8],
        /// 宣稱的長度；比實際的長時，內容會在中途斷掉
        length: usize,
    }

    impl Default for Server {
        fn default() -> Self {
            Self {
                version: "9.9.9",
                manifest: Some(""),
                package: PACKAGE,
                length: PACKAGE.len(),
            }
        }
    }

    impl Server {
        fn start(self) -> u16 {
            let listener = TcpListener::bind((Ipv6Addr::LOCALHOST, 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            thread::spawn(move || {
                for stream in listener.incoming() {
                    self.serve(stream.unwrap(), port).unwrap();
                }
            });
            port
        }

        fn serve(&self, mut stream: TcpStream, port: u16) -> io::Result<()> {
            let mut lines = BufReader::new(stream.try_clone()?).lines();
            let first = lines.next().unwrap()?;
            while lines
                .next()
                .transpose()?
                .is_some_and(|line| !line.is_empty())
            {}
            let (status, length, content) = self.answer(&first, port);
            let head = format!(
                "HTTP/1.1 {status}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n"
            );
            stream.write_all(head.as_bytes())?;
            stream.write_all(&content)
        }

        fn answer(&self, request: &str, port: u16) -> (&str, usize, Vec<u8>) {
            if request.starts_with("GET /package ") {
                return ("200 OK", self.length, self.package.to_vec());
            }
            let Some(manifest) = self.manifest else {
                return ("404 Not Found", 0, Vec::new());
            };
            let content = if manifest.is_empty() {
                let url = format!("http://{HOST}:{port}/package");
                json!({
                    "version": self.version,
                    "notes": "- 新功能\n",
                    "platforms": { "windows-x86_64": { "url": url, "signature": SIGNATURE } },
                })
                .to_string()
            } else {
                manifest.to_owned()
            };
            ("200 OK", content.len(), content.into_bytes())
        }
    }

    /// 執行中的版本是 0.1.0。
    fn updater(port: u16) -> AppUpdater<MockRuntime> {
        let mut context = mock_context(noop_assets());
        let config: Json = json!({
            "endpoints": [format!("http://{HOST}:{port}/latest.json")],
            "pubkey": KEY,
            "requireSignedVersion": true,
            "dangerousInsecureTransportProtocol": true,
        });
        let plugins = &mut context.config_mut().plugins.0;
        plugins.insert("updater".to_owned(), config);
        let app = mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(context)
            .unwrap();
        let logs = concat!(env!("CARGO_MANIFEST_DIR"), "/../target/tmp/updater");
        fs::create_dir_all(logs).unwrap();
        let log = PluginLog::new(logs.as_ref(), "updates");
        AppUpdater::new(app.handle().clone(), true, log, |_| {})
    }

    fn check(updater: &AppUpdater<MockRuntime>) -> Result<Option<Release>, UpdateProblem> {
        tauri::async_runtime::block_on(updater.check())
    }

    fn download(updater: &AppUpdater<MockRuntime>) -> Result<Vec<u8>, UpdateProblem> {
        let shown = Arc::new(Mutex::new(Vec::new()));
        let progress = shown.clone();
        let work = updater.download(Box::new(move |percent| lock(&progress).push(percent)));
        tauri::async_runtime::block_on(work)?;
        Ok(std::mem::take(&mut *lock(&shown)))
    }

    #[test]
    fn 有新版_取得更新內容_下載並核對簽章() {
        let updater = updater(Server::default().start());
        let release = check(&updater).unwrap().unwrap();
        assert_eq!(release.version, "9.9.9");
        assert_eq!(release.notes, "- 新功能");
        assert_eq!(download(&updater).unwrap().last(), Some(&100));
        assert_eq!(lock(&updater.package).as_deref(), Some(PACKAGE));
    }

    #[test]
    fn 發布的不比目前新_沒有新版() {
        for version in ["0.1.0", "0.0.9"] {
            let server = Server {
                version,
                ..Server::default()
            };
            assert_eq!(check(&updater(server.start())), Ok(None), "{version}");
        }
    }

    #[test]
    fn 沒有發布_內容看不懂或連不上_分別回報() {
        let missing = Server {
            manifest: None,
            ..Server::default()
        };
        let broken = Server {
            manifest: Some("<html>"),
            ..Server::default()
        };
        // 沒有人在等的連接埠
        let closed = {
            let listener = TcpListener::bind((Ipv6Addr::LOCALHOST, 0)).unwrap();
            listener.local_addr().unwrap().port()
        };
        for (port, problem) in [
            (missing.start(), UpdateProblem::NoRelease),
            (broken.start(), UpdateProblem::Unreachable),
            (closed, UpdateProblem::Unreachable),
        ] {
            assert_eq!(check(&updater(port)), Err(problem));
        }
    }

    #[test]
    fn 下載中斷_簽章或版本不符_都沒有可以安裝的檔案() {
        let interrupted = Server {
            length: PACKAGE.len() * 2,
            ..Server::default()
        };
        let changed = Server {
            package: b"changed",
            length: 7,
            ..Server::default()
        };
        // 用新的版本號搭配別的版本的安裝檔
        let other = Server {
            version: "9.9.10",
            ..Server::default()
        };
        for (server, problem) in [
            (interrupted, UpdateProblem::Download),
            (changed, UpdateProblem::Invalid),
            (other, UpdateProblem::Invalid),
        ] {
            let updater = updater(server.start());
            check(&updater).unwrap();
            assert_eq!(download(&updater), Err(problem));
            assert!(lock(&updater.package).is_none());
        }
    }
}
