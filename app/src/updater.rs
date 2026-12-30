//! 用 Tauri 的更新功能檢查、下載與核對簽章，並執行安裝檔。
//!
//! 正式版的位置與公鑰寫在 `tauri.conf.json`。也接收測試版時，先從 GitHub 的發布列表找出版本號最大的，
//! 再用那一版的 `latest.json` 走相同的流程。

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use std::{env, fs, io};

use reqwest::ClientBuilder;
use reqwest::header::ACCEPT;
use semver::Version;
use serde::Deserialize;
use sf_api::{Release, UpdateProblem, UpdateSetup};
use sf_host::PluginLog;
use soundfader_app::update::{Updater, Work, installer_arguments};
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Runtime};
use tauri_plugin_updater::{Error, Update, UpdaterBuilder, UpdaterExt};

use crate::browser;

const CHECK_LIMIT: Duration = Duration::from_secs(30);
const CONNECT_LIMIT: Duration = Duration::from_secs(15);
/// 這麼久沒有收到任何內容就算中斷。下載的總時間沒有限制。
const READ_LIMIT: Duration = Duration::from_secs(60);
/// 更新內容太長時只顯示開頭。
const MAX_NOTES: usize = 2000;

const MANIFEST: &str = "latest.json";
/// 最近的發布，由新到舊。
const RELEASES: &str = "https://api.github.com/repos/as2648as/SoundFader/releases?per_page=30";
/// 後面接標籤與檔名。
const DOWNLOADS: &str = "https://github.com/as2648as/SoundFader/releases/download";

pub struct AppUpdater<R: Runtime> {
    app: AppHandle<R>,
    setup: UpdateSetup,
    log: Arc<PluginLog>,
    restart: Box<dyn Fn(bool) + Send + Sync>,
    found: Arc<Mutex<Option<Update>>>,
    /// 已經核對過簽章的安裝檔。留在記憶體，等待安裝的期間不會被換掉
    package: Arc<Mutex<Option<Vec<u8>>>>,
    source: Source,
}

/// 接收測試版時用的網址；測試換成假的伺服器。
#[derive(Clone)]
struct Source {
    releases: String,
    downloads: String,
}

/// GitHub 發布列表的一項。
#[derive(Deserialize)]
struct Listed {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

/// 可以更新的發布裡，版本號最大的。
struct Newest {
    version: Version,
    beta: bool,
}

/// 檢查沒有結果的原因，以及寫進紀錄的內容。
struct Failure(UpdateProblem, String);

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        let problem = match error {
            Error::ReleaseNotFound => UpdateProblem::NoRelease,
            _ => UpdateProblem::Unreachable,
        };
        Self(problem, explain(&error))
    }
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
            source: Source {
                releases: RELEASES.to_owned(),
                downloads: DOWNLOADS.to_owned(),
            },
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

    fn check(&self, beta: bool) -> Work<Option<Release>> {
        // 上次更新留下的安裝檔
        let _ = fs::remove_dir_all(folder());
        let builder = self
            .app
            .updater_builder()
            .timeout(CHECK_LIMIT)
            .configure_client(limited);
        let current = self.app.package_info().version.clone();
        let (found, log, source) = (self.found.clone(), self.log.clone(), self.source.clone());
        Box::pin(async move {
            let checked = async {
                if beta {
                    check_all(builder, &source, &current).await
                } else {
                    let update = builder.build()?.check().await?;
                    Ok((update, false))
                }
            };
            let (update, beta) = checked.await.map_err(|Failure(problem, reason)| {
                log.write("check", &reason);
                problem
            })?;
            let release = update.as_ref().map(|update| Release {
                version: update.version.clone(),
                notes: shorten(update.body.as_deref().unwrap_or_default().trim()),
                beta,
            });
            *lock(&found) = update;
            Ok(release)
        })
    }

    fn download(&self, progress: Box<dyn Fn(u8) + Send + Sync>) -> Work<()> {
        *lock(&self.package) = None;
        let update = lock(&self.found).clone();
        let (found, package, log) = (self.found.clone(), self.package.clone(), self.log.clone());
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
            // 剛下載完就作廢的不能留下來
            let found = lock(&found);
            if found.as_ref().map(|found| &found.version) != Some(&update.version) {
                return Err(UpdateProblem::Download);
            }
            *lock(&package) = Some(content);
            Ok(())
        })
    }

    fn discard(&self) {
        let mut found = lock(&self.found);
        *found = None;
        *lock(&self.package) = None;
    }

    fn restart(&self, quiet: bool) {
        (self.restart)(quiet);
    }

    fn open_page(&self) {
        let version = lock(&self.found)
            .as_ref()
            .and_then(|found| Version::parse(&found.version).ok());
        if let Some(version) = version {
            browser::open_downloads(&version);
        }
    }
}

fn limited(client: ClientBuilder) -> ClientBuilder {
    client
        .connect_timeout(CONNECT_LIMIT)
        .read_timeout(READ_LIMIT)
}

/// 測試版與正式版一起找。版本號、簽章與下載的檢查都和只看正式版時相同。
async fn check_all(
    builder: UpdaterBuilder,
    source: &Source,
    current: &Version,
) -> Result<(Option<Update>, bool), Failure> {
    let listed = list(&source.releases)
        .await
        .map_err(|error| Failure(UpdateProblem::Unreachable, explain(&error)))?;
    let Some(Newest { version, beta }) = newest(listed) else {
        let reason = format!("發布列表裡沒有附 {MANIFEST} 的版本");
        return Err(Failure(UpdateProblem::NoRelease, reason));
    };
    if version <= *current {
        return Ok((None, false));
    }
    let manifest = format!("{}/v{version}/{MANIFEST}", source.downloads);
    let manifest = manifest.parse().map_err(Error::from)?;
    let update = builder.endpoints(vec![manifest])?.build()?.check().await?;
    if update.as_ref().map(|update| &update.version) != Some(&version.to_string()) {
        let reason = format!("v{version} 的 {MANIFEST} 寫的是別的版本");
        return Err(Failure(UpdateProblem::Unreachable, reason));
    }
    Ok((update, beta))
}

/// 不登入，也不送出任何使用者的資料。
async fn list(url: &str) -> reqwest::Result<Vec<Listed>> {
    let client = limited(ClientBuilder::new())
        .timeout(CHECK_LIMIT)
        // GitHub 規定要有
        .user_agent("SoundFader")
        .build()?;
    let request = client
        .get(url)
        .header(ACCEPT, "application/vnd.github+json");
    request.send().await?.error_for_status()?.json().await
}

fn newest(listed: Vec<Listed>) -> Option<Newest> {
    let usable = listed.into_iter().filter(|release| {
        !release.draft && release.assets.iter().any(|asset| asset.name == MANIFEST)
    });
    let versions = usable.filter_map(|release| {
        let version = Version::parse(release.tag_name.strip_prefix('v')?).ok()?;
        Some(Newest {
            version,
            beta: release.prerelease,
        })
    });
    versions.max_by(|a, b| a.version.cmp(&b.version))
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
        /// 最新的正式版
        version: &'static str,
        manifest: Option<&'static str>,
        /// 發布列表，或失敗時的狀態。每一版的 `latest.json` 都寫自己的版本
        releases: Result<Json, &'static str>,
        package: &'static [u8],
        /// 宣稱的長度；比實際的長時，內容會在中途斷掉
        length: usize,
    }

    impl Default for Server {
        fn default() -> Self {
            Self {
                version: "9.9.9",
                manifest: Some(""),
                releases: Ok(json!([])),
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
            if request.starts_with("GET /releases ") {
                let content = match &self.releases {
                    Ok(releases) => releases.to_string().into_bytes(),
                    Err(status) => return (status, 0, Vec::new()),
                };
                return ("200 OK", content.len(), content);
            }
            let tag = request.strip_prefix("GET /download/v");
            let version = tag.and_then(|tag| Some(tag.split_once('/')?.0));
            if request.starts_with("GET /package ") {
                return ("200 OK", self.length, self.package.to_vec());
            }
            let Some(manifest) = self.manifest else {
                return ("404 Not Found", 0, Vec::new());
            };
            let content = if manifest.is_empty() {
                let url = format!("http://{HOST}:{port}/package");
                json!({
                    "version": version.unwrap_or(self.version),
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
        AppUpdater {
            source: Source {
                releases: format!("http://{HOST}:{port}/releases"),
                downloads: format!("http://{HOST}:{port}/download"),
            },
            ..AppUpdater::new(app.handle().clone(), true, log, |_| {})
        }
    }

    fn check(updater: &AppUpdater<MockRuntime>) -> Result<Option<Release>, UpdateProblem> {
        tauri::async_runtime::block_on(updater.check(false))
    }

    /// 也接收測試版時的檢查。
    fn check_beta(updater: &AppUpdater<MockRuntime>) -> Result<Option<Release>, UpdateProblem> {
        tauri::async_runtime::block_on(updater.check(true))
    }

    fn listing(releases: Json) -> Server {
        Server {
            releases: Ok(releases),
            ..Server::default()
        }
    }

    fn listed(version: &str, prerelease: bool) -> Json {
        json!({
            "tag_name": format!("v{version}"),
            "draft": false,
            "prerelease": prerelease,
            "assets": [{ "name": "SHA256SUMS" }, { "name": "latest.json" }],
        })
    }

    fn beta(version: &str) -> Json {
        listed(version, true)
    }

    fn stable(version: &str) -> Json {
        listed(version, false)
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

    #[test]
    fn 接收測試版_取列表中版本號最大的一版並標示是不是測試版() {
        let draft = {
            let mut release = beta("0.4.0");
            release["draft"] = true.into();
            release
        };
        let without_manifest = {
            let mut release = beta("0.4.0");
            release["assets"] = json!([{ "name": "SHA256SUMS" }]);
            release
        };
        let other_tag = {
            let mut release = beta("0.4.0");
            release["tag_name"] = "nightly".into();
            release
        };
        for (name, releases, version, is_beta) in [
            ("只有測試版", json!([beta("0.2.0")]), "0.2.0", true),
            ("只有正式版", json!([stable("0.2.0")]), "0.2.0", false),
            (
                "測試版較新",
                json!([stable("0.2.0"), beta("0.3.0")]),
                "0.3.0",
                true,
            ),
            (
                "正式版較新",
                json!([beta("0.2.0"), stable("0.3.0")]),
                "0.3.0",
                false,
            ),
            (
                "依數字比較",
                json!([beta("0.9.0"), beta("0.10.0")]),
                "0.10.0",
                true,
            ),
            ("草稿", json!([draft, beta("0.2.0")]), "0.2.0", true),
            (
                "沒有 latest.json",
                json!([without_manifest, stable("0.2.0")]),
                "0.2.0",
                false,
            ),
            (
                "標籤不是版本",
                json!([other_tag, beta("0.2.0")]),
                "0.2.0",
                true,
            ),
        ] {
            let release = check_beta(&updater(listing(releases).start()));
            let release = release.unwrap().unwrap();
            assert_eq!(
                (release.version.as_str(), release.beta),
                (version, is_beta),
                "{name}"
            );
        }
    }

    /// 執行中的 0.1.0 可能就是測試版，之後轉成正式版。
    #[test]
    fn 接收測試版_最大的不比目前新_沒有新版也不降版() {
        for release in [beta("0.1.0"), stable("0.1.0"), stable("0.0.9")] {
            let server = listing(json!([release]));
            assert_eq!(check_beta(&updater(server.start())), Ok(None), "{release}");
        }
    }

    #[test]
    fn 不接收測試版_只看最新的正式版() {
        let server = Server {
            version: "0.1.0",
            ..listing(json!([beta("9.9.9")]))
        };
        assert_eq!(check(&updater(server.start())), Ok(None));
    }

    #[test]
    fn 接收測試版時查詢失敗_次數限制或內容不對_回報原因() {
        let failing = |status| Server {
            releases: Err(status),
            ..Server::default()
        };
        let other_version = r#"{ "version": "9.9.8", "platforms": {
            "windows-x86_64": { "url": "http://localhost/package", "signature": "" } } }"#;
        let mismatched = Server {
            manifest: Some(other_version),
            ..listing(json!([beta("9.9.9")]))
        };
        for (name, server, problem) in [
            (
                "次數限制",
                failing("403 Forbidden"),
                UpdateProblem::Unreachable,
            ),
            (
                "伺服器錯誤",
                failing("500 Internal Server Error"),
                UpdateProblem::Unreachable,
            ),
            (
                "格式不符",
                listing(json!({ "message": "?" })),
                UpdateProblem::Unreachable,
            ),
            ("內容是別的版本", mismatched, UpdateProblem::Unreachable),
            ("沒有任何發布", listing(json!([])), UpdateProblem::NoRelease),
        ] {
            let updater = updater(server.start());
            assert_eq!(check_beta(&updater), Err(problem), "{name}");
        }
    }

    #[test]
    fn 下載測試版_同樣核對簽章與版本() {
        let signed = updater(listing(json!([beta("9.9.9")])).start());
        check_beta(&signed).unwrap();
        download(&signed).unwrap();
        assert_eq!(lock(&signed.package).as_deref(), Some(PACKAGE));

        // 安裝檔簽的是 9.9.9
        let other = updater(listing(json!([beta("9.9.10")])).start());
        check_beta(&other).unwrap();
        assert_eq!(download(&other), Err(UpdateProblem::Invalid));
        assert!(lock(&other.package).is_none());
    }

    #[test]
    fn 作廢後_下載好的與剛好下載完的都不能安裝() {
        let ready = updater(listing(json!([beta("9.9.9")])).start());
        check_beta(&ready).unwrap();
        download(&ready).unwrap();
        ready.discard();
        assert!(lock(&ready.package).is_none());

        let late = Arc::new(updater(listing(json!([beta("9.9.9")])).start()));
        check_beta(&late).unwrap();
        let discarding = late.clone();
        let work = late.download(Box::new(move |_| discarding.discard()));
        assert!(tauri::async_runtime::block_on(work).is_err());
        assert!(lock(&late.package).is_none());
    }
}
