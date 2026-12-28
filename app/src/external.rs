//! 外部插件的檔案：加入時複製一份，啟用後內容改變就要重新同意。

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use sf_host::{PackageError, PluginPackage};
use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

/// 每個插件一個資料夾，資料夾名稱就是識別碼。
pub fn folder(data: &Path) -> PathBuf {
    data.join("plugins")
}

/// 已經加入的插件，依識別碼排列。
pub fn list(data: &Path) -> Vec<(String, PathBuf)> {
    let entries = fs::read_dir(folder(data)).into_iter().flatten().flatten();
    let mut found: Vec<_> = entries
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.path())))
        // 複製到一半的資料夾
        .filter(|(id, _)| !id.starts_with('.'))
        .collect();
    found.sort();
    found
}

/// 複製到插件區，取代同一個插件的舊版。中途失敗時舊版不變。
///
/// 呼叫前要先停止舊版，否則執行中的檔案無法取代。
pub fn copy(data: &Path, package: &PluginPackage) -> io::Result<PathBuf> {
    let id = &package.manifest.id;
    let target = folder(data).join(id);
    // 選到已經複製進來的那一份
    if fs::canonicalize(&package.dir).ok() == fs::canonicalize(&target).ok() {
        return Ok(target);
    }
    let draft = folder(data).join(format!(".{id}"));
    if draft.exists() {
        fs::remove_dir_all(&draft)?;
    }
    let copied = copy_folder(&package.dir, &draft).and_then(|()| {
        // 之後執行的是複製的這一份，所以再檢查一次
        PluginPackage::load(&draft)
            .map_err(|error: PackageError| io::Error::other(error.to_string()))?;
        if target.exists() {
            fs::remove_dir_all(&target)?;
        }
        fs::rename(&draft, &target)
    });
    if copied.is_err() {
        let _ = fs::remove_dir_all(&draft);
    }
    copied.map(|()| target)
}

fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (kind, target) = (entry.file_type()?, to.join(entry.file_name()));
        if kind.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else if kind.is_file() {
            // 不複製唯讀屬性，之後才能更新與移除
            io::copy(&mut File::open(entry.path())?, &mut File::create(target)?)?;
        } else {
            // 連結可能指到資料夾外，內容改變時也看不出來
            return Err(io::Error::other(format!("不能包含連結：{target:?}")));
        }
    }
    Ok(())
}

/// 整個資料夾的內容，包含檔名；任何檔案增減或改變都會不同。
pub fn fingerprint(dir: &Path) -> io::Result<String> {
    let mut files = Vec::new();
    collect(dir, "", &mut files)?;
    files.sort();
    let mut summary = String::new();
    for (name, path) in files {
        summary += &format!("{name}\0{}\n", sha256(&fs::read(path)?)?);
    }
    sha256(summary.as_bytes())
}

fn collect(dir: &Path, prefix: &str, files: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            collect(&entry.path(), &format!("{name}/"), files)?;
        } else {
            files.push((name, entry.path()));
        }
    }
    Ok(())
}

fn sha256(content: &[u8]) -> io::Result<String> {
    let mut hash = [0; 32];
    // SAFETY: 輸入與輸出在呼叫期間有效，輸出長度是 SHA-256 需要的 32 bytes。
    let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, content, &mut hash) };
    status.ok()?;
    Ok(hash.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 檔案內容或名稱改變_指紋不同() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/tmp/fingerprint");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("locales")).unwrap();
        fs::write(dir.join("plugin.json"), "{}").unwrap();
        fs::write(dir.join("locales/en.json"), "a").unwrap();
        let first = fingerprint(&dir).unwrap();
        assert_eq!(fingerprint(&dir).unwrap(), first);

        fs::write(dir.join("locales/en.json"), "b").unwrap();
        let changed = fingerprint(&dir).unwrap();
        assert_ne!(changed, first);
        fs::rename(dir.join("locales/en.json"), dir.join("locales/ja.json")).unwrap();
        assert_ne!(fingerprint(&dir).unwrap(), changed);
        assert_eq!(
            sha256(b"abc").unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
