//! 外觀與操作設定。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json, json};
use sf_core::{Title, is_item_id};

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
    /// 外部連線能做什麼，由少到多。沒有「自動套用」：改版面一律由使用者同意
    AccessLevel { Off, View, Control, Ask }
}

/// 舊存檔只有「每列幾組」：自動用這個，指定組數的改用下面那個
const DEFAULT_LAYOUT: &str = "soundfader.layouts/fill";
const COLUMNS_LAYOUT: &str = "soundfader.layouts/pack";

/// 內建的三種直條樣式；舊存檔的樣式設定都是它們的
const DEFAULT_STYLE: &str = "soundfader.styles/inside";
const BARS: [&str; 3] = [
    "soundfader.styles/beside",
    DEFAULT_STYLE,
    "soundfader.styles/meter",
];

/// 排法或樣式的選項寫成 JSON 的長度，各自全部加起來
const MAX_OPTIONS: usize = 8192;

/// 排法或樣式的識別碼 → 選項 → 值
type Options = BTreeMap<String, BTreeMap<String, Json>>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub first_run: bool,
    /// 看完或略過使用教學。沒有這個欄位的是舊版的存檔，已經用過的人不需要從頭設定
    #[serde(default = "seen")]
    pub tour_seen: bool,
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
    /// 總覽的排法，以及使用者改過的選項。
    /// 有哪些排法與選項由畫面決定；不認得的可能來自別的版本，原樣保留
    pub layout: String,
    pub layout_options: Options,
    /// 舊存檔的「每列幾組」，開啟時轉成排法後就移除
    #[serde(skip_serializing)]
    columns: Option<u8>,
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
    pub title: Option<Title>,
    /// 推桿的樣式，以及使用者改過的選項；和排法一樣，不認得的原樣保留
    pub style: String,
    pub style_options: Options,
    /// 舊存檔的樣式設定，開啟時轉成內建樣式的選項後就移除
    #[serde(skip_serializing)]
    fader_style: Option<String>,
    #[serde(skip_serializing)]
    knob: Option<String>,
    #[serde(skip_serializing)]
    meter_channels: Option<String>,
    #[serde(skip_serializing)]
    ticks: Option<bool>,
    #[serde(skip_serializing)]
    effects: Option<String>,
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
            tour_seen: false,
            language: Language::System,
            start_with_windows: false,
            close_to_tray: true,
            tray_notice_shown: false,
            always_on_top: false,
            popup: Popup::Needed,
            ai_mark: AiMark::Flash,
            view: ViewMode::Single,
            directions: Directions::default(),
            layout: DEFAULT_LAYOUT.to_owned(),
            layout_options: BTreeMap::new(),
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
            title: None,
            style: DEFAULT_STYLE.to_owned(),
            style_options: BTreeMap::new(),
            fader_style: None,
            knob: None,
            meter_channels: None,
            ticks: None,
            effects: None,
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

/// 見 [`Settings::tour_seen`]。
fn seen() -> bool {
    true
}

impl Settings {
    /// 還沒完成第一次開啟。舊版一直把 `first_run` 存成 `true`，但完成之後才會看到教學。
    pub fn is_first_run(&self) -> bool {
        self.first_run && !self.tour_seen
    }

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
        for name in ["layoutOptions", "styleOptions"] {
            let (Some(saved), Some(changed)) =
                (json[name].as_object_mut(), patch[name].as_object())
            else {
                continue;
            };
            for (item, options) in changed {
                let current = saved.entry(item.clone()).or_insert_with(|| json!({}));
                for option in options.as_object().into_iter().flat_map(Map::keys) {
                    if current.get(option).is_none() {
                        current[option] = Json::Null;
                    }
                }
            }
        }
        merge(&mut json, patch)?;
        let settings: Self = serde_json::from_value(json).map_err(ApiError::invalid)?;
        settings.check()?;
        check_choice(
            "排法",
            (&self.layout, &self.layout_options),
            (&settings.layout, &settings.layout_options),
        )?;
        check_choice(
            "樣式",
            (&self.style, &self.style_options),
            (&settings.style, &settings.style_options),
        )?;
        Ok(settings)
    }

    /// 舊存檔固定每列幾組時，改用能指定組數的排法；樣式的設定改成內建樣式的選項。
    pub(crate) fn convert(&mut self) {
        self.first_run = self.is_first_run();
        if let Some(columns) = self.columns.take() {
            COLUMNS_LAYOUT.clone_into(&mut self.layout);
            let options = self.layout_options.entry(COLUMNS_LAYOUT.to_owned());
            let columns = columns.clamp(1, 4).to_string();
            options
                .or_default()
                .insert("columns".to_owned(), columns.into());
        }
        if let Some(style) = self.fader_style.take() {
            let style = match style.as_str() {
                "split" => "beside",
                "meterFirst" => "meter",
                _ => "inside",
            };
            self.style = format!("soundfader.styles/{style}");
        }
        let looks = [
            ("cap", self.knob.take().map(Json::from)),
            ("channels", self.meter_channels.take().map(Json::from)),
            ("ticks", self.ticks.take().map(Json::from)),
            ("effects", self.effects.take().map(Json::from)),
        ];
        // 以前三種樣式共用，所以每一種都要有，換樣式時才維持相同
        for (name, value) in looks {
            let Some(value) = value else { continue };
            for bar in BARS {
                let options = self.style_options.entry(bar.to_owned()).or_default();
                options.insert(name.to_owned(), value.clone());
            }
        }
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

/// 排法或樣式的選擇與選項。存檔裡不認得的內容不能擋住其他設定，所以只檢查有改變的。
fn check_choice(
    name: &str,
    before: (&String, &Options),
    after: (&String, &Options),
) -> Result<(), ApiError> {
    if before == after {
        return Ok(());
    }
    let (chosen, options) = after;
    let added = options.keys().filter(|id| !before.1.contains_key(*id));
    let chosen = (chosen != before.0).then_some(chosen);
    if !added.chain(chosen).all(|id| is_item_id(id)) {
        return Err(ApiError::invalid(format!("{name}要寫成 插件識別碼/代號")));
    }
    let mut values = options.values().flat_map(BTreeMap::values);
    if !values.all(|value| value.is_string() || value.is_boolean() || value.is_number()) {
        return Err(ApiError::invalid(format!(
            "{name}的選項只能是文字、數字或開關"
        )));
    }
    if json!(options).to_string().len() > MAX_OPTIONS {
        return Err(ApiError::invalid(format!("{name}的選項太多")));
    }
    Ok(())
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
