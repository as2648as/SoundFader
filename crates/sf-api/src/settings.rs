//! 外觀與操作設定。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json, json};
use sf_core::{Title, is_item_id};

use sf_protocol::Ability;

use crate::ApiError;
use crate::module::Declared;
use crate::update::UpdateMode;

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
    Background { Solid, Mica, Acrylic, Image }
    Fit { Fill, Contain }
    /// 外部連線能做什麼，由少到多。沒有「自動套用」：改版面一律由使用者同意
    AccessLevel { Off, View, Control, Ask }
}

const SINGLE_LAYOUT: &str = "soundfader.layouts/single";
const FILL_LAYOUT: &str = "soundfader.layouts/fill";
const PACK_LAYOUT: &str = "soundfader.layouts/pack";
const SIDE_LAYOUT: &str = "soundfader.layouts/side";
/// 合併到 [`SIDE_LAYOUT`] 的排法，只剩舊存檔裡有
const OLD_SIDE_LAYOUT: &str = "soundfader.layouts/rail";
/// 舊存檔的總覽可以選的排法，共用方向、對齊與推桿高度；最後一種不使用推桿高度
const OVERVIEW_LAYOUTS: [&str; 4] = [
    FILL_LAYOUT,
    PACK_LAYOUT,
    SIDE_LAYOUT,
    "soundfader.layouts/grid",
];
const MAX_PINNED: usize = 64;

/// 內建的三種直條樣式；舊存檔的樣式設定都是它們的
const DEFAULT_STYLE: &str = "soundfader.styles/inside";
const BARS: [&str; 3] = [
    "soundfader.styles/beside",
    DEFAULT_STYLE,
    "soundfader.styles/meter",
];

/// 插件回報的摘要也是小工具，代號固定是這個
const SUMMARY_WIDGET: &str = "summary";
const MAX_WIDGETS: usize = 256;

/// 排法、樣式或小工具的選項寫成 JSON 的長度，各自全部加起來
const MAX_OPTIONS: usize = 8192;

/// 排法、樣式或小工具的識別碼 → 選項 → 值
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
    /// 每次開啟都留在系統匣，不顯示視窗；開機啟動與自己開啟都一樣
    pub start_hidden: bool,
    pub close_to_tray: bool,
    /// 第一次關閉視窗時說明過會留在系統匣
    pub tray_notice_shown: bool,
    pub always_on_top: bool,
    pub popup: Popup,
    pub ai_mark: AiMark,
    /// 存檔裡以 [`crate::UpdateFile::mode`] 為準，0.1.0 才讀得到
    pub update_mode: UpdateMode,
    /// 也接收 GitHub 上標成 Pre-release 的版本
    pub beta_updates: bool,

    /// 主畫面的排法，以及使用者改過的選項。
    /// 有哪些排法與選項由畫面決定；不認得的可能來自別的版本，原樣保留
    #[serde(default)]
    pub layout: String,
    pub layout_options: Options,
    /// 釘選在工具列、一按就切換的排法。只有還沒轉換的舊存檔是空的
    #[serde(default)]
    pub pinned_layouts: Option<Vec<String>>,
    #[serde(flatten, skip_serializing)]
    old: OldView,
    pub pads_open: bool,
    /// 狀態列的小工具要不要顯示；沒有選過的都顯示
    pub widgets: BTreeMap<String, bool>,
    pub widget_options: Options,
    /// 舊存檔的摘要位置，每個插件各一個。開啟時轉成小工具後就移除
    #[serde(skip_serializing)]
    summaries: Json,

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

/// 舊存檔的主畫面設定：分成單一與總覽兩種檢視。開啟時轉成排法與它的選項後就移除。
/// 內容壞掉的只放棄那一項，所以不檢查格式。
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct OldView {
    view: Json,
    directions: Json,
    heights: Json,
    align: Json,
    output_position: Json,
    output_list_width: Json,
    /// 每列幾組；空的是自動
    columns: Json,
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
            start_hidden: false,
            close_to_tray: true,
            tray_notice_shown: false,
            always_on_top: false,
            popup: Popup::Needed,
            ai_mark: AiMark::Flash,
            update_mode: UpdateMode::Ask,
            beta_updates: false,
            layout: SINGLE_LAYOUT.to_owned(),
            layout_options: BTreeMap::new(),
            pinned_layouts: Some(vec![SINGLE_LAYOUT.to_owned(), FILL_LAYOUT.to_owned()]),
            old: OldView::default(),
            pads_open: true,
            widgets: BTreeMap::new(),
            widget_options: BTreeMap::new(),
            summaries: Json::Null,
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
    pub(crate) fn patched(&self, patch: &Json, declared: &Declared) -> Result<Self, ApiError> {
        let mut json = serde_json::to_value(self).map_err(ApiError::invalid)?;
        // 還沒選過的小工具沒有欄位可以合併，先補上
        if let (Some(shown), Some(changed)) = (
            json["widgets"].as_object_mut(),
            patch["widgets"].as_object(),
        ) {
            for id in changed.keys() {
                shown.entry(id.clone()).or_insert(Json::Null);
            }
        }
        for name in ["layoutOptions", "styleOptions", "widgetOptions"] {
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
        check_id("排法", &self.layout, &settings.layout)?;
        check_id("樣式", &self.style, &settings.style)?;
        for (name, ability, before, after) in [
            (
                "排法",
                Ability::Layouts,
                &self.layout_options,
                &settings.layout_options,
            ),
            (
                "樣式",
                Ability::Styles,
                &self.style_options,
                &settings.style_options,
            ),
            (
                "小工具",
                Ability::Widgets,
                &self.widget_options,
                &settings.widget_options,
            ),
        ] {
            check_options(name, before, after)?;
            // 只檢查這次改的；存檔裡不認得的內容照舊保留
            for (item, options) in after {
                let saved = before.get(item);
                for (option, value) in options {
                    if saved.and_then(|saved| saved.get(option)) != Some(value) {
                        declared.check(ability, item, option, value)?;
                    }
                }
            }
        }
        check_added("小工具", &self.widgets, &settings.widgets)?;
        if settings.widgets.len() > MAX_WIDGETS {
            return Err(ApiError::invalid("小工具太多"));
        }
        check_pinned(
            self.pinned_layouts.as_deref(),
            settings.pinned_layouts.as_deref(),
        )?;
        Ok(settings)
    }

    /// 把舊存檔的設定轉成目前的格式。已經轉換過的不變。
    pub(crate) fn convert(&mut self) {
        self.first_run = self.is_first_run();
        self.convert_side();
        self.convert_view();
        self.convert_style();
        self.convert_summaries();
    }

    /// 兩種側欄的排法合併成一種。正在用舊的那一種時採用它的選項，否則只在另一種沒有選項時沿用。
    fn convert_side(&mut self) {
        if self.layout == OLD_SIDE_LAYOUT {
            SIDE_LAYOUT.clone_into(&mut self.layout);
            self.layout_options.remove(SIDE_LAYOUT);
        }
        if let Some(old) = self.layout_options.remove(OLD_SIDE_LAYOUT) {
            let options = self.layout_options.entry(SIDE_LAYOUT.to_owned());
            let options = options.or_default();
            if options.is_empty() {
                *options = old;
            }
        }
        if let Some(pinned) = &mut self.pinned_layouts
            && let Some(old) = pinned.iter().position(|id| id == OLD_SIDE_LAYOUT)
        {
            // 兩種都釘選時留前面的那一個
            SIDE_LAYOUT.clone_into(&mut pinned[old]);
            let mut seen = BTreeSet::new();
            pinned.retain(|id| id != SIDE_LAYOUT || seen.insert(id.clone()));
        }
    }

    /// 單一與總覽兩種檢視改成排法，各自的方向等設定改成那些排法的選項。
    fn convert_view(&mut self) {
        let old = std::mem::take(&mut self.old);
        if self.pinned_layouts.is_none() {
            if let Some(columns) = old.columns.as_u64() {
                PACK_LAYOUT.clone_into(&mut self.layout);
                let columns = columns.clamp(1, 4).to_string();
                self.set_option(PACK_LAYOUT, "columns", &columns.into());
            }
            let overview = match self.layout.as_str() {
                "" => FILL_LAYOUT.to_owned(),
                chosen => chosen.to_owned(),
            };
            self.set_option(SINGLE_LAYOUT, "direction", &old.directions["single"]);
            self.set_option(SINGLE_LAYOUT, "faderAlign", &old.align);
            self.set_option(SINGLE_LAYOUT, "outputs", &old.output_position);
            self.set_option(SINGLE_LAYOUT, "listWidth", &old.output_list_width);
            for layout in OVERVIEW_LAYOUTS {
                self.set_option(layout, "direction", &old.directions["overview"]);
                self.set_option(layout, "faderAlign", &old.align);
            }
            for layout in &OVERVIEW_LAYOUTS[..3] {
                self.set_option(layout, "verticalHeight", &old.heights["vertical"]);
                self.set_option(layout, "horizontalHeight", &old.heights["horizontal"]);
            }
            self.layout = if old.view == "overview" {
                overview.clone()
            } else {
                SINGLE_LAYOUT.to_owned()
            };
            self.pinned_layouts = Some(vec![SINGLE_LAYOUT.to_owned(), overview]);
        }
        if self.layout.is_empty() {
            SINGLE_LAYOUT.clone_into(&mut self.layout);
        }
    }

    /// 舊存檔沒有寫，或不能當成選項的內容，就用排法的預設值。
    fn set_option(&mut self, layout: &str, option: &str, value: &Json) {
        if value.is_string() || value.is_number() {
            let options = self.layout_options.entry(layout.to_owned()).or_default();
            options.insert(option.to_owned(), value.clone());
        }
    }

    /// 樣式的設定改成內建樣式的選項。
    fn convert_style(&mut self) {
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

    /// 摘要以前分成不顯示、指示燈旁與輸出標題，現在是小工具，只分顯示與不顯示。
    fn convert_summaries(&mut self) {
        let summaries = std::mem::take(&mut self.summaries);
        for (plugin, place) in summaries.as_object().into_iter().flatten() {
            let id = format!("{plugin}/{SUMMARY_WIDGET}");
            if is_item_id(&id) {
                self.widgets.entry(id).or_insert(place != "off");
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

/// 選的排法或樣式。存檔裡不認得的內容不能擋住其他設定，所以只檢查有改變的。
fn check_id(name: &str, before: &str, after: &str) -> Result<(), ApiError> {
    if before == after || is_item_id(after) {
        Ok(())
    } else {
        Err(ApiError::invalid(format!("{name}要寫成 插件識別碼/代號")))
    }
}

/// 以識別碼為鍵的設定，只檢查新加入的。
fn check_added<T>(
    name: &str,
    before: &BTreeMap<String, T>,
    after: &BTreeMap<String, T>,
) -> Result<(), ApiError> {
    after
        .keys()
        .filter(|id| !before.contains_key(*id))
        .try_for_each(|id| check_id(name, "", id))
}

fn check_options(name: &str, before: &Options, after: &Options) -> Result<(), ApiError> {
    if before == after {
        return Ok(());
    }
    check_added(name, before, after)?;
    let mut values = after.values().flat_map(BTreeMap::values);
    if !values.all(|value| value.is_string() || value.is_boolean() || value.is_number()) {
        return Err(ApiError::invalid(format!(
            "{name}的選項只能是文字、數字或開關"
        )));
    }
    if json!(after).to_string().len() > MAX_OPTIONS {
        return Err(ApiError::invalid(format!("{name}的選項太多")));
    }
    Ok(())
}

/// 釘選的排法可能停用或來自別的版本，所以只檢查新加入的寫法。
fn check_pinned(before: Option<&[String]>, after: Option<&[String]>) -> Result<(), ApiError> {
    if before == after {
        return Ok(());
    }
    let pinned = after.ok_or_else(|| ApiError::invalid("pinnedLayouts 要是陣列"))?;
    let distinct: BTreeSet<&String> = pinned.iter().collect();
    if distinct.len() != pinned.len() || pinned.len() > MAX_PINNED {
        return Err(ApiError::invalid("釘選的排法重複或太多"));
    }
    let is_known = |id: &String| before.is_some_and(|before| before.contains(id));
    if !pinned.iter().all(|id| is_known(id) || is_item_id(id)) {
        return Err(ApiError::invalid("排法要寫成 插件識別碼/代號"));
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
