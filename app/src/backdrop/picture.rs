//! 用 Windows 內建的解碼讀圖，支援 JPEG、PNG、WebP、HEIC 等電腦上打得開的格式。

use std::path::Path;

use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat24bppRGB, IWICBitmapSource, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICBitmapTransformFlipHorizontal, WICBitmapTransformFlipVertical, WICBitmapTransformOptions,
    WICBitmapTransformRotate90, WICBitmapTransformRotate180, WICBitmapTransformRotate270,
    WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::core::{Interface, Result, h};

/// 目前執行緒可以使用 COM；丟棄時結束。
pub struct Com {
    is_started: bool,
}

impl Com {
    pub fn start() -> Self {
        // SAFETY: 成功時由 drop 對應結束；執行緒已經用別的方式啟動時不必結束。
        let started = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self {
            is_started: started.is_ok(),
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.is_started {
            // SAFETY: 和 start 在同一個執行緒，一次對應一次。
            unsafe { CoUninitialize() };
        }
    }
}

/// 每個像素依序是紅、綠、藍。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Picture {
    pub fn filled(width: u32, height: u32, color: [u8; 3]) -> Self {
        Self {
            width,
            height,
            pixels: color.repeat(width as usize * height as usize),
        }
    }

    /// 把 `other` 放在 (x, y)，超出範圍的部分略過。
    pub fn paste(&mut self, other: &Self, x: i64, y: i64) {
        let from = (-x).max(0);
        let to = (i64::from(self.width) - x).min(i64::from(other.width));
        if from >= to {
            return;
        }
        for row in 0..i64::from(other.height) {
            let target = y + row;
            if target < 0 || target >= i64::from(self.height) {
                continue;
            }
            let source = (row * i64::from(other.width) + from) as usize * 3;
            let target = (target * i64::from(self.width) + x + from) as usize * 3;
            let length = (to - from) as usize * 3;
            self.pixels[target..target + length]
                .copy_from_slice(&other.pixels[source..source + length]);
        }
    }
}

/// 打開的圖片。需要時才解碼，並直接縮放到要用的大小。
pub struct Source {
    // 放在 _com 前面，才會先釋放
    factory: IWICImagingFactory,
    image: IWICBitmapSource,
    pub width: u32,
    pub height: u32,
    _com: Com,
}

impl Source {
    pub fn open(path: &Path) -> Result<Self> {
        let com = Com::start();
        // SAFETY: COM 已經啟動；所有參數在呼叫期間有效。
        unsafe {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let decoder = factory.CreateDecoderFromFilename(
                &windows::core::HSTRING::from(path),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )?;
            let frame = decoder.GetFrame(0)?;
            let mut turn = WICBitmapTransformOptions(0);
            if let Ok(metadata) = frame.GetMetadataQueryReader() {
                let mut value = PROPVARIANT::default();
                if metadata
                    .GetMetadataByName(h!("System.Photo.Orientation"), &mut value)
                    .is_ok()
                {
                    turn = upright(u16::try_from(&value).unwrap_or(1));
                }
            }
            let converter = factory.CreateFormatConverter()?;
            converter.Initialize(
                &frame,
                &GUID_WICPixelFormat24bppRGB,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let mut image: IWICBitmapSource = converter.cast()?;
            if turn.0 != 0 {
                let rotator = factory.CreateBitmapFlipRotator()?;
                rotator.Initialize(&image, turn)?;
                image = rotator.cast()?;
            }
            let (mut width, mut height) = (0, 0);
            image.GetSize(&mut width, &mut height)?;
            Ok(Self {
                factory,
                image,
                width,
                height,
                _com: com,
            })
        }
    }

    /// 等比例縮小到長邊不超過 `side`；比較小的維持原本的大小。
    pub fn fit_within(&self, side: u32) -> Result<Picture> {
        let scale = f64::from(side) / f64::from(self.width.max(self.height));
        let scaled = |size: u32| ((f64::from(size) * scale.min(1.0)).round() as u32).max(1);
        let all = [0, 0, self.width, self.height];
        self.region(all, scaled(self.width), scaled(self.height))
    }

    /// 取出 [左, 上, 寬, 高] 的部分，縮放成指定的大小。
    pub fn region(&self, area: [u32; 4], width: u32, height: u32) -> Result<Picture> {
        let mut picture = Picture::filled(width, height, [0; 3]);
        // SAFETY: 緩衝區大小是寬 × 高 × 3，和每列的長度一致。
        unsafe {
            let mut image = self.image.clone();
            if area != [0, 0, self.width, self.height] {
                let clipper = self.factory.CreateBitmapClipper()?;
                let [x, y, w, h] = area.map(|value| value as i32);
                let area = WICRect {
                    X: x,
                    Y: y,
                    Width: w,
                    Height: h,
                };
                clipper.Initialize(&image, &area)?;
                image = clipper.cast()?;
            }
            if [area[2], area[3]] != [width, height] {
                let scaler = self.factory.CreateBitmapScaler()?;
                scaler.Initialize(&image, width, height, WICBitmapInterpolationModeFant)?;
                image = scaler.cast()?;
            }
            image.CopyPixels(std::ptr::null(), width * 3, &mut picture.pixels)?;
        }
        Ok(picture)
    }
}

/// 照片記錄的方向 (EXIF) 要怎麼轉正；1 是不必轉。
fn upright(orientation: u16) -> WICBitmapTransformOptions {
    let [horizontal, vertical] = [
        WICBitmapTransformFlipHorizontal,
        WICBitmapTransformFlipVertical,
    ];
    match orientation {
        2 => horizontal,
        3 => WICBitmapTransformRotate180,
        4 => vertical,
        5 => WICBitmapTransformOptions(WICBitmapTransformRotate270.0 | horizontal.0),
        6 => WICBitmapTransformRotate90,
        7 => WICBitmapTransformOptions(WICBitmapTransformRotate90.0 | horizontal.0),
        8 => WICBitmapTransformRotate270,
        _ => WICBitmapTransformOptions(0),
    }
}
