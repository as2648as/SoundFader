//! 匯出診斷資料：環境、設定摘要與所有紀錄檔，存成一個壓縮檔。
//!
//! 更新前留下的紀錄檔還沒有拿掉個人內容，所以放進來時全部再處理一次。

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use flate2::Compression;
use flate2::write::DeflateEncoder;
use serde_json::Value as Json;
use sf_host::Logs;
use windows::Win32::System::SystemInformation::GetLocalTime;

/// 建議的檔名。
pub fn file_name() -> String {
    // SAFETY: 沒有參數，只讀取目前時間。
    let now = unsafe { GetLocalTime() };
    format!(
        "SoundFader-{:04}{:02}{:02}-{:02}{:02}.zip",
        now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute
    )
}

/// 先寫到旁邊的暫存檔，完成後才換成 `target`；失敗時不留下檔案，原本的 `target` 也不變。
pub fn export(target: &Path, logs: &Logs, environment: &str, settings: &Json) -> io::Result<()> {
    let mut draft = OsString::from(target);
    draft.push(".tmp");
    let result = File::create(&draft).and_then(|file| {
        write(file, logs, environment, settings)?;
        fs::rename(&draft, target)
    });
    if result.is_err() {
        let _ = fs::remove_file(&draft);
    }
    result
}

fn write(file: File, logs: &Logs, environment: &str, settings: &Json) -> io::Result<()> {
    let mut zip = Zip::new(file);
    zip.add("environment.txt", &logs.clean(environment))?;
    // 摘要本來就不列出使用者填的文字；再處理一次會換掉和設定值相同的代號
    zip.add("settings.json", &format!("{settings:#}"))?;
    let mut files = match fs::read_dir(logs.dir()) {
        Ok(files) => files.collect::<io::Result<Vec<_>>>()?,
        // 還沒有任何紀錄
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error),
    };
    files.sort_by_key(fs::DirEntry::file_name);
    for file in files {
        let path = file.path();
        if path.extension().is_some_and(|extension| extension == "log") {
            let text = fs::read(&path)?;
            let name = format!("logs/{}", file.file_name().to_string_lossy());
            zip.add(&name, &logs.clean(&String::from_utf8_lossy(&text)))?;
        }
    }
    zip.finish()
}

/// ZIP 的最小寫法：每個檔案先壓縮好，知道大小後才寫入。內容都遠小於 4 GB，不需要 ZIP64。
struct Zip {
    file: File,
    offset: u32,
    count: u16,
    /// 最後才寫入的目錄
    directory: Vec<u8>,
    /// 所有檔案都用匯出的時間，格式是 DOS 的時間與日期
    time: [u16; 2],
}

const LOCAL_HEADER: u32 = 0x0403_4b50;
const DIRECTORY_HEADER: u32 = 0x0201_4b50;
const DIRECTORY_END: u32 = 0x0605_4b50;
/// 解壓縮需要的版本：2.0，支援 deflate。
const VERSION: u16 = 20;
/// 檔名是 UTF-8。
const IS_UTF8: u16 = 1 << 11;
const DEFLATE: u16 = 8;

impl Zip {
    fn new(file: File) -> Self {
        // SAFETY: 沒有參數，只讀取目前時間。
        let now = unsafe { GetLocalTime() };
        let time = now.wHour << 11 | now.wMinute << 5 | (now.wSecond / 2);
        let date = now.wYear.saturating_sub(1980) << 9 | now.wMonth << 5 | now.wDay;
        Self {
            file,
            offset: 0,
            count: 0,
            directory: Vec::new(),
            time: [time, date],
        }
    }

    fn add(&mut self, name: &str, content: &str) -> io::Result<()> {
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(content.as_bytes())?;
        let packed = encoder.finish()?;
        let mut crc = flate2::Crc::new();
        crc.update(content.as_bytes());

        // 兩個檔頭共同的部分
        let mut common = Vec::new();
        for field in [VERSION, IS_UTF8, DEFLATE, self.time[0], self.time[1]] {
            common.extend(field.to_le_bytes());
        }
        for field in [crc.sum(), size(packed.len())?, size(content.len())?] {
            common.extend(field.to_le_bytes());
        }
        common.extend((name.len() as u16).to_le_bytes());
        // 沒有額外欄位
        common.extend([0; 2]);

        self.directory.extend(DIRECTORY_HEADER.to_le_bytes());
        self.directory.extend(VERSION.to_le_bytes());
        self.directory.extend(&common);
        // 沒有註解，在第一個磁碟，沒有屬性
        self.directory.extend([0; 10]);
        self.directory.extend(self.offset.to_le_bytes());
        self.directory.extend(name.as_bytes());

        let mut header = LOCAL_HEADER.to_le_bytes().to_vec();
        header.extend(common);
        header.extend(name.as_bytes());
        self.file.write_all(&header)?;
        self.file.write_all(&packed)?;
        self.offset += size(header.len() + packed.len())?;
        self.count += 1;
        Ok(())
    }

    fn finish(mut self) -> io::Result<()> {
        let mut end = DIRECTORY_END.to_le_bytes().to_vec();
        end.extend([0; 4]);
        end.extend(self.count.to_le_bytes());
        end.extend(self.count.to_le_bytes());
        end.extend(size(self.directory.len())?.to_le_bytes());
        end.extend(self.offset.to_le_bytes());
        end.extend([0; 2]);
        self.file.write_all(&self.directory)?;
        self.file.write_all(&end)?;
        self.file.sync_all()
    }
}

fn size(length: usize) -> io::Result<u32> {
    u32::try_from(length).map_err(io::Error::other)
}
