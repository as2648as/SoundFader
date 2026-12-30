//! 把算好的背景交給畫面。計算可能要 0.1 秒以上，所以都在另外的執行緒。

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use serde::Serialize;
use soundfader_app::backdrop::{Desktop as Wallpaper, Look, Screen, UserImage};
use tauri::async_runtime::spawn_blocking;
use tauri::ipc::Response;
use tauri::{State, WebviewWindow};

use crate::window_frame;

pub struct Scenery {
    wallpaper: Arc<Mutex<Wallpaper>>,
    image: Arc<Mutex<UserImage>>,
}

impl Scenery {
    pub fn new(data: &Path) -> Self {
        Self {
            wallpaper: Arc::default(),
            image: Arc::new(Mutex::new(UserImage::new(data))),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Screens {
    screens: Vec<Screen>,
    has_wallpaper: bool,
    /// 視窗內容左上角在桌面上的位置
    origin: (i32, i32),
}

/// 讀取桌布設定。沒有改變時沿用上次的圖。
#[tauri::command]
pub async fn wallpaper_screens(
    window: WebviewWindow,
    scenery: State<'_, Scenery>,
) -> Result<Screens, String> {
    let origin = window_frame::origin(window.hwnd().map_err(|error| error.to_string())?);
    let (screens, has_wallpaper) = work(&scenery.wallpaper, |wallpaper| {
        wallpaper.refresh().map_err(|error| error.to_string())?;
        Ok((wallpaper.screens(), wallpaper.has_wallpaper()))
    })
    .await?;
    Ok(Screens {
        screens,
        has_wallpaper,
        origin,
    })
}

/// 模糊度是 px，飽和度與壓暗是百分比，和設定相同。
fn look(blur: f32, saturation: f32, dim: f32) -> Look {
    Look {
        blur,
        saturation: saturation / 100.0,
        dim: dim / 100.0,
    }
}

/// 一個螢幕調整後的桌布；`blur` 的單位是實際像素。
#[tauri::command]
pub async fn wallpaper_frame(
    scenery: State<'_, Scenery>,
    screen: usize,
    blur: f32,
    saturation: f32,
    dim: f32,
) -> Result<Response, String> {
    let frame = work(&scenery.wallpaper, move |wallpaper| {
        let look = look(blur, saturation, dim);
        wallpaper.render(screen, &look).ok_or("沒有這個螢幕".into())
    });
    frame.await.map(Response::new)
}

/// 使用者的背景圖片，參數和設定相同。
#[tauri::command]
pub async fn image_frame(
    scenery: State<'_, Scenery>,
    blur: f32,
    saturation: f32,
    dim: f32,
) -> Result<Response, String> {
    let frame = work(&scenery.image, move |image| {
        image
            .render(look(blur, saturation, dim))
            .map_err(|error| error.to_string())
    });
    frame.await.map(Response::new)
}

async fn work<S: Send + 'static, T: Send + 'static>(
    state: &Arc<Mutex<S>>,
    run: impl FnOnce(&mut S) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let state = state.clone();
    spawn_blocking(move || run(&mut state.lock().unwrap_or_else(PoisonError::into_inner)))
        .await
        .map_err(|error| error.to_string())?
}
