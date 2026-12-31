//! Windows 的選檔視窗與檔案總管。

use std::io;
use std::path::{Path, PathBuf};

use soundfader_app::pick::Picker;
use tauri::{AppHandle, Manager};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FILEOPENDIALOGOPTIONS, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog,
    IFileDialog, SIGDN_FILESYSPATH, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{GUID, HSTRING, Result, w};

use crate::desktop::MAIN;

pub struct SystemPicker(pub AppHandle);

impl Picker for SystemPicker {
    fn image(&self) -> Option<PathBuf> {
        self.pick(&FileOpenDialog, FILEOPENDIALOGOPTIONS(0), |dialog| {
            let pictures = COMDLG_FILTERSPEC {
                pszName: w!("*.jpg; *.png; *.webp; *.heic; …"),
                pszSpec: w!(
                    "*.jpg;*.jpeg;*.jpe;*.jfif;*.png;*.bmp;*.gif;*.webp;*.heic;*.heif;*.avif;*.tif;*.tiff;*.jxl"
                ),
            };
            // SAFETY: 內容都是常數，在呼叫期間有效。
            unsafe { dialog.SetFileTypes(&[pictures]) }
        })
    }

    fn folder(&self) -> Option<PathBuf> {
        self.pick(&FileOpenDialog, FOS_PICKFOLDERS, |_| Ok(()))
    }

    fn save(&self, name: &str) -> Option<PathBuf> {
        let name = HSTRING::from(name);
        // 選到已經有的檔案時，視窗會先問要不要取代
        self.pick(&FileSaveDialog, FILEOPENDIALOGOPTIONS(0), move |dialog| {
            let archive = COMDLG_FILTERSPEC {
                pszName: w!("*.zip"),
                pszSpec: w!("*.zip"),
            };
            // SAFETY: 文字在呼叫期間有效。
            unsafe {
                dialog.SetFileTypes(&[archive])?;
                dialog.SetDefaultExtension(w!("zip"))?;
                dialog.SetFileName(&name)
            }
        })
    }

    fn show(&self, folder: &Path) -> io::Result<()> {
        let folder = HSTRING::from(folder);
        // SAFETY: 文字在呼叫期間有效。
        let result =
            unsafe { ShellExecuteW(None, w!("explore"), &folder, None, None, SW_SHOWNORMAL) };
        // 32 以下是錯誤代號
        match result.0 as usize {
            0..=32 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        }
    }
}

impl SystemPicker {
    /// 在另外的執行緒開啟，主視窗仍會繼續更新。
    fn pick(
        &self,
        kind: &'static GUID,
        options: FILEOPENDIALOGOPTIONS,
        prepare: impl FnOnce(&IFileDialog) -> Result<()> + Send + 'static,
    ) -> Option<PathBuf> {
        let owner = self.0.get_webview_window(MAIN)?.hwnd().ok()?.0 as usize;
        // 選檔視窗需要單執行緒的 COM，不能和共用的執行緒混用
        let picking = std::thread::spawn(move || {
            // SAFETY: COM 在這個執行緒啟動與結束；系統配置的路徑讀完後才釋放。
            unsafe {
                CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
                let pick = || -> Result<PathBuf> {
                    let dialog: IFileDialog = CoCreateInstance(kind, None, CLSCTX_INPROC_SERVER)?;
                    dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM | options)?;
                    prepare(&dialog)?;
                    dialog.Show(Some(windows::Win32::Foundation::HWND(owner as _)))?;
                    let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
                    let chosen = path.to_hstring().to_os_string().into();
                    CoTaskMemFree(Some(path.0.cast()));
                    Ok(chosen)
                };
                let chosen = pick();
                CoUninitialize();
                chosen
            }
        });
        picking.join().ok()?.ok()
    }
}
