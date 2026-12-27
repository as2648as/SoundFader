//! 由程序編號取得程式的名稱與圖示。

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use windows::Win32::Foundation::{HANDLE, WAIT_TIMEOUT};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, IWICImagingFactory, WICBitmapEncoderNoCache,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{SHCreateMemStream, SHDefExtractIconW};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};
use windows::core::{Error, HSTRING, Owned, PWSTR, Result};

use crate::audio::Program;

/// 圖示的邊長；放大到 200% 時仍然清楚。
const ICON_SIZE: u32 = 64;

/// 編號 0 是系統音效。
pub fn describe(process_id: u32) -> Program {
    if process_id == 0 {
        return Program {
            id: "system-sounds".to_owned(),
            name: None,
            icon: None,
        };
    }
    let Ok(path) = executable(process_id) else {
        // 權限較高的程式讀不到路徑，但名稱仍列在執行中的程式裡
        let file = process_name(process_id).unwrap_or_else(|| "unknown".to_owned());
        return Program {
            id: file.to_lowercase(),
            name: Some(file.strip_suffix(".exe").unwrap_or(&file).to_owned()),
            icon: None,
        };
    };
    let text = |part: Option<&std::ffi::OsStr>| {
        part.map(|part| part.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let modified = path
        .metadata()
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok());
    Program {
        id: text(path.file_name()).to_lowercase(),
        name: Some(file_description(&path).unwrap_or_else(|| text(path.file_stem()))),
        icon: modified.map(|modified| (path, modified.as_secs())),
    }
}

pub fn is_running(process_id: u32) -> bool {
    open(process_id, PROCESS_SYNCHRONIZE)
        // SAFETY: handle 由 process 持有
        .is_ok_and(|process| unsafe { WaitForSingleObject(*process, 0) } == WAIT_TIMEOUT)
}

fn open(process_id: u32, access: PROCESS_ACCESS_RIGHTS) -> Result<Owned<HANDLE>> {
    // SAFETY: 傳回的 handle 由 Owned 關閉
    unsafe { Ok(Owned::new(OpenProcess(access, false, process_id)?)) }
}

fn executable(process_id: u32) -> Result<PathBuf> {
    let process = open(process_id, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let mut buffer = vec![0; 32768];
    let mut length = buffer.len() as u32;
    // SAFETY: length 是 buffer 的長度，成功後改成實際寫入的長度
    unsafe {
        QueryFullProcessImageNameW(
            *process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        )?;
    }
    Ok(PathBuf::from(String::from_utf16_lossy(
        &buffer[..length as usize],
    )))
}

fn process_name(process_id: u32) -> Option<String> {
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: entry 的大小已填好，並在呼叫期間有效；snapshot 由 Owned 關閉
    unsafe {
        let snapshot = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?);
        Process32FirstW(*snapshot, &mut entry).ok()?;
        while entry.th32ProcessID != process_id {
            // 列完時也會回傳錯誤
            Process32NextW(*snapshot, &mut entry).ok()?;
        }
    }
    let name = entry.szExeFile.split(|unit| *unit == 0).next()?;
    Some(String::from_utf16_lossy(name))
}

/// 執行檔內容裡的說明，也就是工作管理員顯示的名稱。
fn file_description(path: &Path) -> Option<String> {
    let path = HSTRING::from(path);
    // SAFETY: data 的長度由 Windows 提供；query 傳回的指標指向 data 內部，並在使用期間有效
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0_u8; size as usize];
        GetFileVersionInfoW(&path, None, size, data.as_mut_ptr().cast()).ok()?;
        let query = |block: String| {
            let mut value = std::ptr::null_mut();
            let mut length = 0;
            VerQueryValueW(
                data.as_ptr().cast(),
                &HSTRING::from(block),
                &mut value,
                &mut length,
            )
            .as_bool()
            .then_some((value.cast::<u16>().cast_const(), length as usize))
            .filter(|(value, length)| !value.is_null() && *length > 0)
        };
        let (translation, bytes) = query(r"\VarFileInfo\Translation".to_owned())?;
        if bytes < 4 {
            return None;
        }
        let (language, code_page) = (
            translation.read_unaligned(),
            translation.add(1).read_unaligned(),
        );
        // 這裡的長度以字元計算，包含結尾的零
        let (text, length) = query(format!(
            r"\StringFileInfo\{language:04x}{code_page:04x}\FileDescription"
        ))?;
        let units: Vec<u16> = (0..length)
            .map(|index| text.add(index).read_unaligned())
            .take_while(|unit| *unit != 0)
            .collect();
        let description = String::from_utf16_lossy(&units).trim().to_owned();
        (!description.is_empty()).then_some(description)
    }
}

struct Handle(HICON);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: 由 SHDefExtractIconW 建立，只在這裡釋放
        let _ = unsafe { DestroyIcon(self.0) };
    }
}

/// 執行檔的第一個圖示，轉成 PNG。
pub fn icon(path: &Path) -> Result<Vec<u8>> {
    let mut icon = HICON::default();
    // SAFETY: icon 在呼叫期間有效；取得的圖示由 Handle 釋放。其他都是 COM 介面
    unsafe {
        SHDefExtractIconW(&HSTRING::from(path), 0, 0, Some(&mut icon), None, ICON_SIZE).ok()?;
        if icon.is_invalid() {
            return Err(Error::empty());
        }
        let icon = Handle(icon);
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bitmap = factory.CreateBitmapFromHICON(icon.0)?;
        let stream = SHCreateMemStream(None).ok_or_else(Error::from_thread)?;
        let encoder = factory.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(Error::empty)?;
        frame.Initialize(None)?;
        frame.WriteSource(&bitmap, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()?;

        let mut stat = STATSTG::default();
        stream.Stat(&mut stat, STATFLAG_NONAME)?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut png = vec![0; stat.cbSize as usize];
        let mut read = 0;
        stream
            .Read(png.as_mut_ptr().cast(), png.len() as u32, Some(&mut read))
            .ok()?;
        png.truncate(read as usize);
        Ok(png)
    }
}
