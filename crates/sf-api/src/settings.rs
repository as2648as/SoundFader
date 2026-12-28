//! 外觀與操作設定。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use sf_core::Title;

use crate::ApiError;

macro_rules! choices {
    ($($(#[$doc:meta])* $name:ident { $($(#[$attr:meta])* $variant:ident),* $(,)? })*) => {
        $($(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase")]
        pub enum $name { $($(#[$attr])* $variant),* })*
    };
}

choices! {
    Language {
        System,
        #[serde(rename = "zh-TW")] TraditionalChinese,
        #[serde(rename = "zh-CN")] SimplifiedChinese,
        #[serde(rename = "ja")] Japanese,
        #[serde(rename = "en")] English,
    }
    /// 哪些訊息會主動跳出
    Popup { Needed, All, None }
    AiMark { Flash, Tag, None }
    ViewMode { Single, Overview }
    Direction { Vertical, Horizontal }
    Side { Left, Center, Right }
    /// 單一輸出切換輸出的方式；自動依視窗寬度選用左側清單或上方的選擇列
    OutputPosition { Auto, Top, Left, Right }
    /// 插件提供的摘要顯示在主畫面的哪裡。`statusBar` 是舊存檔的寫法
    SummaryPlace { Off, #[serde(alias = "statusBar")] Lamp, Group }
    Background { Solid, Mica, Acrylic, Image }
    Fit { Fill, Contain }
    Effects { Full, Subtle, Off }
    FaderStyle { Split, MeterInside, MeterFirst }
    Knob { Glass, Line, Arrows }
    MeterChannels { Merged, Split }
    /// 外部連線能做什麼，由少到多。沒有「自動套用」：改版面一律由使用者同意
    AccessLevel { Off, View, Control, Ask }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub first_run: bool,
    pub language: Language,
    pub start_with_windows: bool,
    pub close_to_tray: bool,
    /// 第一次關閉視窗時說明過會留在系統匣
    pub tray_notice_shown: bool,
    pub always_on_top: bool,
    pub popup: Popup,
    pub ai_mark: AiMark,

    pub view: ViewMode,
    pub directions: Directions,
    pub columns: Option<u8>,
    pub heights: Heights,
    pub align: Side,
    pub pads_open: bool,
    /// 每個插件的摘要顯示在哪裡；沒有選過的不顯示
    pub summaries: BTreeMap<String, SummaryPlace>,
    /// 舊存檔的設定，沒有分插件；第一個提供摘要的內建插件沿用後就移除
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine_info: Option<SummaryPlace>,
    pub output_position: OutputPosition,
    pub output_list_width: u16,

    pub background: Background,
    pub mica_blur: u8,
    pub acrylic_transparency: u8,
    pub image: Image,
    pub accent: String,
    pub effects: Effects,
    pub title: Option<Title>,
    pub fader_style: FaderStyle,
    pub knob: Knob,
    pub meter_channels: MeterChannels,
    pub ticks: bool,
    pub solo_button: bool,
    pub preview_open: bool,

    pub step: f64,
    pub fine_step: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Directions {
    pub single: Direction,
    pub overview: Direction,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Heights {
    pub vertical: Option<u16>,
    pub horizontal: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Image {
    pub name: Option<String>,
    pub fit: Fit,
    pub zoom: u16,
    pub x: f64,
    pub y: f64,
    pub blur: u8,
    pub dim: u8,
    pub saturation: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            first_run: true,
            language: Language::System,
            start_with_windows: false,
            close_to_tray: true,
            tray_notice_shown: false,
            always_on_top: false,
            popup: Popup::Needed,
            ai_mark: AiMark::Flash,
            view: ViewMode::Single,
            directions: Directions::default(),
            columns: None,
            heights: Heights::default(),
            align: Side::Center,
            pads_open: true,
            summaries: BTreeMap::new(),
            engine_info: None,
            output_position: OutputPosition::Auto,
            output_list_width: 190,
            background: Background::Mica,
            mica_blur: 60,
            acrylic_transparency: 35,
            image: Image::default(),
            accent: "#35e0c2".to_owned(),
            effects: Effects::Full,
            title: None,
            fader_style: FaderStyle::MeterInside,
            knob: Knob::Glass,
            meter_channels: MeterChannels::Merged,
            ticks: true,
            solo_button: true,
            preview_open: true,
            step: 1.0,
            fine_step: 0.5,
        }
    }
}

impl Default for Directions {
    fn default() -> Self {
        Self {
            single: Direction::Vertical,
            overview: Direction::Horizontal,
        }
    }
}

impl Default for Image {
    fn default() -> Self {
        Self {
            name: None,
            fit: Fit::Fill,
            zoom: 100,
            x: 50.0,
            y: 50.0,
            blur: 0,
            dim: 60,
            saturation: 100,
        }
    }
}

impl Settings {
    /// 只改有寫的欄位，並檢查範圍；不正確時原本的設定不變。
    pub(crate) fn patched(&self, patch: &Json) -> Result<Self, ApiError> {
        let mut json = serde_json::to_value(self).map_err(ApiError::invalid)?;
        // 還沒選過的插件沒有欄位可以合併，先補上
        if let (Some(places), Some(changed)) = (
            json["summaries"].as_object_mut(),
            patch["summaries"].as_object(),
        ) {
            for plugin in changed.keys() {
                places.entry(plugin.clone()).or_insert("off".into());
            }
        }
        merge(&mut json, patch)?;
        let settings: Self = serde_json::from_value(json).map_err(ApiError::invalid)?;
        settings.check()?;
        Ok(settings)
    }

    fn check(&self) -> Result<(), ApiError> {
        fn within<T: PartialOrd>(name: &str, value: T, min: T, max: T) -> Result<(), ApiError> {
            if value >= min && value <= max {
                Ok(())
            } else {
                Err(ApiError::invalid(format!("{name} 超出範圍")))
            }
        }
        within("step", self.step, 0.1, 6.0)?;
        within("fineStep", self.fine_step, 0.1, 6.0)?;
        within("columns", self.columns.unwrap_or(1), 1, 4)?;
        within(
            "heights.vertical",
            self.heights.vertical.unwrap_or(80),
            80,
            600,
        )?;
        within(
            "heights.horizontal",
            self.heights.horizontal.unwrap_or(46),
            46,
            110,
        )?;
        within("outputListWidth", self.output_list_width, 64, 320)?;
        within("micaBlur", self.mica_blur, 0, 100)?;
        within("acrylicTransparency", self.acrylic_transparency, 0, 75)?;
        within("image.zoom", self.image.zoom, 100, 300)?;
        within("image.x", self.image.x, 0.0, 100.0)?;
        within("image.y", self.image.y, 0.0, 100.0)?;
        within("image.blur", self.image.blur, 0, 100)?;
        within("image.dim", self.image.dim, 20, 90)?;
        within("image.saturation", self.image.saturation, 0, 200)?;
        let hex = self.accent.strip_prefix('#').unwrap_or_default();
        if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(ApiError::invalid("accent 要寫成 #rrggbb"));
        }
        Ok(())
    }
}

fn merge(target: &mut Json, patch: &Json) -> Result<(), ApiError> {
    match (target, patch) {
        (Json::Object(target), Json::Object(patch)) => {
            for (name, value) in patch {
                let field = target
                    .get_mut(name)
                    .ok_or_else(|| ApiError::invalid(format!("沒有 {name} 這個欄位")))?;
                merge(field, value)?;
            }
        }
        (target, patch) => target.clone_from(patch),
    }
    Ok(())
}
