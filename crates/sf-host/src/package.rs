use std::fmt;
use std::path::{Component, Path, PathBuf};

use sf_protocol::{Manifest, is_compatible};

/// 檢查過的插件資料夾。
#[derive(Clone, Debug)]
pub struct PluginPackage {
    pub manifest: Manifest,
    pub dir: PathBuf,
    pub(crate) program: PathBuf,
}

#[derive(Debug)]
pub enum PackageError {
    /// 讀不到 `plugin.json`
    Unreadable(std::io::Error),
    /// `plugin.json` 的內容不正確
    Invalid(String),
    /// 協定版本不相容，要更新插件
    Incompatible { protocol: String },
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(error) => write!(f, "讀不到 plugin.json：{error}"),
            Self::Invalid(reason) => write!(f, "plugin.json 不正確：{reason}"),
            Self::Incompatible { protocol } => write!(
                f,
                "插件使用協定 {protocol}，和目前的 {} 不相容",
                sf_protocol::PROTOCOL_VERSION
            ),
        }
    }
}

impl std::error::Error for PackageError {}

impl PluginPackage {
    pub fn load(dir: &Path) -> Result<Self, PackageError> {
        // 啟動時會切換到插件資料夾，相對路徑會因此指到別的地方
        let dir = std::path::absolute(dir).map_err(PackageError::Unreadable)?;
        let json = std::fs::read(dir.join("plugin.json")).map_err(PackageError::Unreadable)?;
        let manifest = Manifest::parse(&json).map_err(PackageError::Invalid)?;
        if !is_compatible(&manifest.protocol) {
            return Err(PackageError::Incompatible {
                protocol: manifest.protocol,
            });
        }
        let program = find_program(&dir, &manifest.run).map_err(PackageError::Invalid)?;
        Ok(Self {
            manifest,
            dir,
            program,
        })
    }
}

fn find_program(dir: &Path, run: &[String]) -> Result<PathBuf, String> {
    let name = run.first().ok_or("run 不能是空的")?;
    let outside = || format!("run 的「{name}」必須是插件資料夾內的檔案");

    if !Path::new(name)
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
    {
        return Err(outside());
    }
    let program = dir.join(name);
    // 連結可能指到資料夾外，所以比對實際位置
    let (Ok(real_dir), Ok(real_program)) = (dir.canonicalize(), program.canonicalize()) else {
        return Err(format!("找不到 run 的「{name}」"));
    };
    if real_program.starts_with(real_dir) && real_program.is_file() {
        Ok(program)
    } else {
        Err(outside())
    }
}
