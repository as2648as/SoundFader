//! 視窗背景的圖片處理：讀取桌布或使用者的圖片，先算好模糊、飽和度與壓暗，畫面只負責擺放。

mod effect;
mod picture;
mod wallpaper;

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub use effect::{Frame, Look, render};
pub use picture::{Picture, Source};
pub use wallpaper::{Desktop, Screen, watch};

/// 複製到設定資料夾的背景圖片；格式由內容判斷，所以沒有副檔名。
const IMAGE: &str = "background";
/// 圖片長邊的上限。再大在視窗裡也看不出差別，只會讓調整變慢。
const MAX_SIDE: u32 = 2560;
/// 模糊度 100 時，以這個寬度的視窗來看約是 60px。
const REFERENCE_WIDTH: f32 = 1180.0;

/// 確認圖片打得開才取代目前的背景，失敗時原本的背景不變。回傳檔名。
pub fn adopt_image(data: &Path, chosen: &Path) -> io::Result<String> {
    let copy = data.join(format!("{IMAGE}.tmp"));
    // 用新建的檔案接內容，才不會連唯讀屬性一起複製，之後無法替換
    std::io::copy(&mut File::open(chosen)?, &mut File::create(&copy)?)?;
    // 檢查複製後的內容，和之後使用的是同一份
    if let Err(error) = load_image(&copy) {
        let _ = std::fs::remove_file(&copy);
        return Err(io::Error::new(io::ErrorKind::InvalidData, error));
    }
    std::fs::rename(&copy, data.join(IMAGE))?;
    let name = chosen.file_name().unwrap_or_default();
    Ok(name.to_string_lossy().into_owned())
}

/// 有沒有複製過來的背景圖片。
pub fn has_image(data: &Path) -> bool {
    data.join(IMAGE).is_file()
}

fn load_image(path: &Path) -> windows::core::Result<Picture> {
    Source::open(path)?.fit_within(MAX_SIDE)
}

/// 使用者的背景圖片；調整時不必重新解碼。
pub struct UserImage {
    path: PathBuf,
    loaded: Option<(SystemTime, Picture)>,
}

impl UserImage {
    pub fn new(data: &Path) -> Self {
        Self {
            path: data.join(IMAGE),
            loaded: None,
        }
    }

    /// 參數和設定相同：模糊度 0 到 100、飽和度 0 到 200、壓暗 20 到 90。
    pub fn render(&mut self, blur: f32, saturation: f32, dim: f32) -> io::Result<Frame> {
        let modified = std::fs::metadata(&self.path)?.modified()?;
        let picture = match &mut self.loaded {
            Some((time, picture)) if *time == modified => picture,
            loaded => {
                let picture = load_image(&self.path).map_err(io::Error::other)?;
                &mut loaded.insert((modified, picture)).1
            }
        };
        let scale = picture.width.max(picture.height) as f32 / REFERENCE_WIDTH;
        let look = Look {
            blur: blur * 0.6 * scale,
            saturation: saturation / 100.0,
            dim: dim / 100.0,
            // 和 tokens.css 的 --bg 相同，「完整顯示」時圖片外的部分才接得起來
            shade: [13.0, 16.0, 23.0],
        };
        Ok(render(picture, &look))
    }
}
