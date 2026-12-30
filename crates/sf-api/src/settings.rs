//! 外觀與操作設定。

mod old;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json, json};
use sf_core::is_item_id;

use sf_protocol::Ability;

use crate::ApiError;
use crate::module::Declared;
use crate::update::UpdateMode;

pub(crate) use old::{convert_background, upgrade};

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
    /// 疊在底色上的圖從哪裡來：沒有、桌布、視窗後面，或自己的圖片
    BackgroundSource { Solid, Mica, Acrylic, Image }
    Fit { Fill, Contain }
    /// 外部連線能做什麼，由少到多。沒有「自動套用」：改版面一律由使用者同意
    AccessLevel { Off, View, Control, Ask }
}

const SINGLE_LAYOUT: &str = "soundfader.layouts/single";
const FILL_LAYOUT: &str = "soundfader.layouts/fill";
const MAX_PINNED: usize = 64;

const INSIDE_STYLE: &str = "soundfader.styles/inside";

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
    pub language: Language,
    pub start_with_windows: bool,
    /// 每次開啟都留在系統匣，不顯示視窗；開機啟動與自己開啟都一樣
    pub start_hidden: bool,
    pub close_to_tray: bool,
    pub always_on_top: bool,
    pub popup: Popup,
    pub ai_mark: AiMark,
    pub update_mode: UpdateMode,
    /// 也接收 GitHub 上標成 Pre-release 的版本
    pub beta_updates: bool,

    /// 主畫面的排法，以及使用者改過的選項。
    /// 有哪些排法與選項由畫面決定；不認得的可能來自別的版本，原樣保留
    pub layout: String,
    pub layout_options: Options,
    /// 釘選在工具列、一按就切換的排法
    pub pinned_layouts: Vec<String>,
    /// 狀態列的小工具要不要顯示；沒有選過的都顯示
    pub widgets: BTreeMap<String, bool>,
    pub widget_options: Options,

    pub background: Background,
    pub accent: String,
    /// 推桿的樣式，以及使用者改過的選項；和排法一樣，不認得的原樣保留
    pub style: String,
    pub style_options: Options,
    pub solo_button: bool,

    pub step: f64,
    pub fine_step: f64,
}

/// 背景是底色，上面可以疊一張圖。每種來源各記一份調整，切換後才不會弄亂。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Background {
    pub source: BackgroundSource,
    pub mica: Look,
    /// Windows 負責模糊與上色，所以只有壓暗有作用
    pub acrylic: Look,
    pub image: Look,
    /// 自己的圖片放在哪裡，換圖片時重設
    pub place: Place,
}

/// 疊上去的圖怎麼調整。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// 以寬 1180 的視窗來看是幾個 px
    pub blur: f64,
    /// 混入多少底色，百分比
    pub dim: u8,
    /// 100 是原本的顏色
    pub saturation: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    pub fit: Fit,
    pub zoom: u16,
    pub x: f64,
    pub y: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::System,
            start_with_windows: false,
            start_hidden: false,
            close_to_tray: true,
            always_on_top: false,
            popup: Popup::Needed,
            ai_mark: AiMark::Flash,
            update_mode: UpdateMode::Ask,
            beta_updates: false,
            layout: SINGLE_LAYOUT.to_owned(),
            layout_options: BTreeMap::new(),
            pinned_layouts: vec![SINGLE_LAYOUT.to_owned(), FILL_LAYOUT.to_owned()],
            widgets: BTreeMap::new(),
            widget_options: BTreeMap::new(),
            background: Background::default(),
            accent: "#35e0c2".to_owned(),
            style: INSIDE_STYLE.to_owned(),
            style_options: BTreeMap::new(),
            solo_button: true,
            step: 1.0,
            fine_step: 0.5,
        }
    }
}

impl Default for Background {
    fn default() -> Self {
        let look = |blur, dim| Look {
            blur,
            dim,
            ..Look::default()
        };
        Self {
            source: BackgroundSource::Mica,
            mica: look(60.0, 80),
            acrylic: look(0.0, 65),
            image: Look::default(),
            place: Place::default(),
        }
    }
}

impl Default for Look {
    fn default() -> Self {
        Self {
            blur: 0.0,
            dim: 60,
            saturation: 100,
        }
    }
}

impl Default for Place {
    fn default() -> Self {
        Self {
            fit: Fit::Fill,
            zoom: 100,
            x: 50.0,
            y: 50.0,
        }
    }
}

/// 由 `from` 換到 `to`：用過的恢復上次的選項，第一次用的沿用 `from` 相同的選項。
///
/// 有沒有用過就是有沒有紀錄，所以離開的那一種也要留下紀錄，就算是空的。
fn switch(options: &mut Options, ability: Ability, from: &str, to: &str, declared: &Declared) {
    // 不認得的寫法不能新增紀錄，否則整份設定都存不進去
    if from == to || !is_item_id(from) {
        return;
    }
    let before = options.entry(from.to_owned()).or_default();
    let taken = declared.inherit(ability, from, before, to);
    if let Some(taken) = taken {
        options.entry(to.to_owned()).or_insert(taken);
    }
}

impl Settings {
    /// 一支推桿另外指定樣式：和全部推桿換樣式是同一條規則，`from` 是它原本用的。
    pub(crate) fn use_style(&mut self, from: &str, to: &str, declared: &Declared) {
        if is_item_id(&self.style) {
            // 全部推桿正在用的一定算用過
            self.style_options.entry(self.style.clone()).or_default();
        }
        switch(&mut self.style_options, Ability::Styles, from, to, declared);
    }

    /// 只改有寫的欄位，並檢查範圍；不正確時原本的設定不變。
    /// 排法、樣式或小工具的選項寫 `null` 時還原預設值。
    pub(crate) fn patched(&self, patch: &Json, declared: &Declared) -> Result<Self, ApiError> {
        let mut base = self.clone();
        if let Some(layout) = patch["layout"].as_str() {
            let options = &mut base.layout_options;
            switch(options, Ability::Layouts, &self.layout, layout, declared);
        }
        if let Some(style) = patch["style"].as_str() {
            let options = &mut base.style_options;
            switch(options, Ability::Styles, &self.style, style, declared);
        }
        let mut json = serde_json::to_value(base).map_err(ApiError::invalid)?;
        let mut patch = patch.clone();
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
            let (Some(saved), Some(changed)) = (
                json[name].as_object_mut(),
                patch.get_mut(name).and_then(Json::as_object_mut),
            ) else {
                continue;
            };
            for (item, options) in changed {
                if options.is_null() {
                    // 留下空的紀錄：仍算用過，下次換回來才不會又沿用別種的
                    *options = json!({});
                    saved.insert(item.clone(), json!({}));
                    continue;
                }
                let current = saved.entry(item.clone()).or_insert_with(|| json!({}));
                for option in options.as_object().into_iter().flat_map(Map::keys) {
                    if current.get(option).is_none() {
                        current[option] = Json::Null;
                    }
                }
            }
        }
        merge(&mut json, &patch)?;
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
        check_pinned(&self.pinned_layouts, &settings.pinned_layouts)?;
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
        let Background {
            mica,
            acrylic,
            image,
            place,
            ..
        } = &self.background;
        for (name, look) in [("mica", mica), ("acrylic", acrylic), ("image", image)] {
            let name = |field: &str| format!("background.{name}.{field}");
            within(&name("blur"), look.blur, 0.0, 100.0)?;
            within(&name("dim"), look.dim, 20, 100)?;
            within(&name("saturation"), look.saturation, 0, 200)?;
        }
        within("background.place.zoom", place.zoom, 100, 300)?;
        within("background.place.x", place.x, 0.0, 100.0)?;
        within("background.place.y", place.y, 0.0, 100.0)?;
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
fn check_pinned(before: &[String], pinned: &[String]) -> Result<(), ApiError> {
    if before == pinned {
        return Ok(());
    }
    let distinct: BTreeSet<&String> = pinned.iter().collect();
    if distinct.len() != pinned.len() || pinned.len() > MAX_PINNED {
        return Err(ApiError::invalid("釘選的排法重複或太多"));
    }
    if !pinned
        .iter()
        .all(|id| before.contains(id) || is_item_id(id))
    {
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
