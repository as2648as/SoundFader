use std::collections::BTreeMap;
use std::fmt;
use std::path::{Component, Path, PathBuf};

use sf_protocol::{Ability, Manifest, is_compatible};

/// 檢查過的插件資料夾。
#[derive(Clone, Debug)]
pub struct PluginPackage {
    pub manifest: Manifest,
    pub dir: PathBuf,
    /// 在畫面裡執行的檔案
    pub modules: BTreeMap<Ability, PathBuf>,
    /// 沒有裝置能力時沒有
    pub(crate) program: Option<PathBuf>,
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
        let json = std::fs::read(dir.join("plugin.json")).map_err(PackageError::Unreadable)?;
        Self::parse(dir, &json)
    }

    /// 和 [`Self::load`] 相同，但使用已經讀好的 `plugin.json`。
    pub fn parse(dir: &Path, json: &[u8]) -> Result<Self, PackageError> {
        // 啟動時會切換到插件資料夾，相對路徑會因此指到別的地方
        let dir = std::path::absolute(dir).map_err(PackageError::Unreadable)?;
        let manifest = Manifest::parse(json).map_err(PackageError::Invalid)?;
        // 只有獨立執行的程式使用協定；排法與樣式各自宣告接口的版本
        if let Some(protocol) = &manifest.protocol
            && !manifest.run.is_empty()
            && !is_compatible(protocol)
        {
            return Err(PackageError::Incompatible {
                protocol: protocol.clone(),
            });
        }
        let find = |name: &str| find_file(&dir, name).map_err(PackageError::Invalid);
        let program = manifest.run.first().map(|name| find(name)).transpose()?;
        let modules = manifest.modules().into_iter();
        let modules = modules
            .map(|(ability, name)| Ok((ability, find(name)?)))
            .collect::<Result<_, PackageError>>()?;
        Ok(Self {
            manifest,
            dir,
            modules,
            program,
        })
    }

    /// 有獨立執行的程式要啟動。
    pub fn has_device(&self) -> bool {
        self.program.is_some()
    }
}

/// `plugin.json` 提到的檔案。
fn find_file(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let outside = || format!("「{name}」必須是插件資料夾內的檔案");

    if !Path::new(name)
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
    {
        return Err(outside());
    }
    let file = dir.join(name);
    // 連結可能指到資料夾外，所以比對實際位置
    let (Ok(real_dir), Ok(real_file)) = (dir.canonicalize(), file.canonicalize()) else {
        return Err(format!("找不到「{name}」"));
    };
    if real_file.starts_with(real_dir) && real_file.is_file() {
        Ok(file)
    } else {
        Err(outside())
    }
}
