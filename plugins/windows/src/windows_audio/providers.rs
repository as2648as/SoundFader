//! 哪些已安裝的 App 宣告提供虛擬音效格式。
//!
//! 只在啟動時與安裝、更新或移除 App 之後查詢，平常不耗用 CPU。查詢要讀每個 App 的宣告，
//! 所以在自己的執行緒執行，不會拖慢啟動與音量的操作。

use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use windows::ApplicationModel::{
    Package, PackageCatalog, PackageInstallingEventArgs, PackageStatusChangedEventArgs,
    PackageUninstallingEventArgs, PackageUpdatingEventArgs,
};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::Management::Deployment::{PackageManager, PackageTypes};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_NOT_FOUND, ERROR_PATH_NOT_FOUND};
use windows::core::{HSTRING, Result, h};

use super::Signal;
use crate::audio::{OpenApp, Provider};
use crate::worker::Signals;

/// 一次安裝會收到好幾個通知，安靜這麼久之後才查詢。
const SETTLE: Duration = Duration::from_millis(500);
/// 插件要在 5 秒內回覆；還沒有結果時當成正在開啟。
const OPEN_TIMEOUT: Duration = Duration::from_secs(4);
const EXTENSION: &str = "windows.mediaPlayback";

/// 開始查詢；第一次的結果與之後的改變都用 [`Signal::ProvidersChanged`] 送出。
pub fn watch(signals: Arc<Signals<Signal>>) {
    thread::spawn(move || {
        let (changed, changes) = mpsc::channel();
        // 先登記再查詢，才不會漏掉中間的改變。要留著，放掉就收不到通知
        let _catalog = subscribe(&changed)
            .inspect_err(|error| eprintln!("安裝或移除 App 後不會更新虛擬音效的清單：{error}"));
        loop {
            let providers = scan()
                .inspect_err(|error| eprintln!("無法查詢提供虛擬音效的 App：{error}"))
                .ok();
            signals.send(Signal::ProvidersChanged(providers));
            if changes.recv().is_err() {
                return;
            }
            while changes.recv_timeout(SETTLE).is_ok() {}
        }
    });
}

fn subscribe(changed: &Sender<()>) -> Result<PackageCatalog> {
    let catalog = PackageCatalog::OpenForCurrentUser()?;
    // 進度的通知很多，只看完成的那一次
    macro_rules! when_done {
        ($add:ident, $arguments:ty) => {{
            let changed = changed.clone();
            catalog.$add(&TypedEventHandler::<PackageCatalog, $arguments>::new(
                move |_, arguments| {
                    if arguments.ok()?.IsComplete()? {
                        let _ = changed.send(());
                    }
                    Ok(())
                },
            ))?;
        }};
    }
    when_done!(PackageInstalling, PackageInstallingEventArgs);
    when_done!(PackageUninstalling, PackageUninstallingEventArgs);
    when_done!(PackageUpdating, PackageUpdatingEventArgs);
    let changed = changed.clone();
    catalog.PackageStatusChanged(&TypedEventHandler::<
        PackageCatalog,
        PackageStatusChangedEventArgs,
    >::new(move |_, _| {
        let _ = changed.send(());
        Ok(())
    }))?;
    Ok(catalog)
}

/// 目前使用者安裝的 App。其中一個讀不到就算失敗，否則會誤以為它沒有安裝。
fn scan() -> Result<Vec<Provider>> {
    let mut providers = Vec::new();
    let packages = PackageManager::new()?
        .FindPackagesByUserSecurityIdWithPackageTypes(&HSTRING::new(), PackageTypes::Main)?;
    for package in packages {
        let formats = match declared_formats(&package) {
            Ok(formats) => formats,
            // 檔案已經不在，等於沒有安裝
            Err(error) if is_missing(&error) => continue,
            Err(error) => return Err(error),
        };
        if formats.is_empty() {
            continue;
        }
        providers.push(Provider {
            id: package.Id()?.FamilyName()?.to_string_lossy(),
            name: package.DisplayName()?.to_string_lossy(),
            formats,
            can_open: package
                .GetAppListEntries()
                .and_then(|entries| entries.Size())
                .is_ok_and(|count| count > 0),
        });
    }
    Ok(providers)
}

fn is_missing(error: &windows::core::Error) -> bool {
    [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_NOT_FOUND]
        .iter()
        .any(|missing| error.code() == missing.to_hresult())
}

fn declared_formats(package: &Package) -> Result<Vec<String>> {
    let folder = package.InstalledPath()?.to_string_lossy();
    let manifest = match fs::read_to_string(Path::new(&folder).join("AppxManifest.xml")) {
        Ok(manifest) => manifest,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    // 大部分的 App 都沒有，不必解析
    if !manifest.contains(EXTENSION) {
        return Ok(Vec::new());
    }
    formats_in(&manifest)
}

/// 宣告裡也有一般的解碼器，只留下格式的 GUID。
fn formats_in(manifest: &str) -> Result<Vec<String>> {
    let document = XmlDocument::new()?;
    document.LoadXml(&HSTRING::from(manifest.trim_start_matches('\u{feff}')))?;
    let names = document.SelectNodes(h!(
        "//*[local-name()='Extension'][@Category='windows.mediaPlayback']//*[local-name()='Codec']/@Name"
    ))?;
    let mut formats = Vec::new();
    for name in names {
        let name = name.InnerText()?.to_string_lossy();
        if name.starts_with('{') {
            formats.push(name);
        }
    }
    Ok(formats)
}

pub fn open(family: &str) -> OpenApp {
    let family = HSTRING::from(family);
    Box::new(move || {
        let start = || -> Result<_> {
            let packages = PackageManager::new()?
                .FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &family)?;
            let package = packages.First()?.Current()?;
            let (done, result) = mpsc::channel();
            package
                .GetAppListEntries()?
                .GetAt(0)?
                .LaunchAsync()?
                .when(move |result| drop(done.send(result)))?;
            Ok(result)
        };
        let result = start().map_err(|error| error.to_string())?;
        match result.recv_timeout(OPEN_TIMEOUT) {
            Ok(Ok(true)) | Err(_) => Ok(()),
            Ok(Ok(false)) => Err("Windows 沒有開啟它".to_owned()),
            Ok(Err(error)) => Err(error.to_string()),
        }
    })
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    #[test]
    fn 套件宣告播放格式與其他擴充_只取得格式的GUID() {
        let manifest = "\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\"?>
            <Package xmlns=\"http://schemas.microsoft.com/appx/manifest/foundation/windows10\"
                xmlns:uap=\"http://schemas.microsoft.com/appx/manifest/uap/windows10\">
              <Applications><Application><Extensions>
                <uap:Extension Category=\"windows.mediaPlayback\"><uap:MediaPlayback>
                  <uap:Codec Name=\"decoder\" /><uap:Codec Name=\"{A-1}\" /><uap:Codec Name=\"{B-2}\" />
                </uap:MediaPlayback></uap:Extension>
                <uap:Extension Category=\"windows.protocol\"><uap:Codec Name=\"{C-3}\" /></uap:Extension>
              </Extensions></Application></Applications>
            </Package>";
        assert_eq!(formats_in(manifest).unwrap(), ["{A-1}", "{B-2}"]);
    }
}
