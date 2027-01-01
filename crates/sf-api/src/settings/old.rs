//! 把舊版的 `settings.json` 轉成目前的格式。只在讀取時轉換一次，其他程式只認得目前的格式。
//!
//! 內容不正確的欄位照原樣留著，由讀取的人判斷整份能不能用。

use std::collections::BTreeSet;

use serde_json::{Map, Value as Json, json};
use sf_core::{Layout, is_item_id};

use super::{INSIDE_STYLE, LIST_LAYOUT, SUMMARY_WIDGET};

type Fields = Map<String, Json>;

const SINGLE_LAYOUT: &str = "soundfader.layouts/single";
const FILL_LAYOUT: &str = "soundfader.layouts/fill";
const PACK_LAYOUT: &str = "soundfader.layouts/pack";
const SIDE_LAYOUT: &str = "soundfader.layouts/side";
/// 合併到 [`SIDE_LAYOUT`] 的排法
const OLD_SIDE_LAYOUT: &str = "soundfader.layouts/rail";
/// 換成清單、分頁與依序排列的排法，依以前畫面上的順序。自由網格只改名稱，代號與內容不變
const REPLACED_LAYOUTS: [&str; 4] = [SINGLE_LAYOUT, PACK_LAYOUT, FILL_LAYOUT, SIDE_LAYOUT];
const TABS_LAYOUT: &str = "soundfader.layouts/tabs";
const FLOW_LAYOUT: &str = "soundfader.layouts/flow";
/// 收合側欄的寬度；清單預設較窄
const SIDE_WIDTH: u32 = 250;
/// 舊存檔的總覽可以選的排法，共用方向、對齊與推桿高度；最後一種不使用推桿高度
const OVERVIEW_LAYOUTS: [&str; 4] = [
    FILL_LAYOUT,
    PACK_LAYOUT,
    SIDE_LAYOUT,
    "soundfader.layouts/grid",
];

/// 內建的三種直條樣式；舊存檔的樣式設定都是它們的
const BARS: [&str; 3] = [
    "soundfader.styles/beside",
    INSIDE_STYLE,
    "soundfader.styles/meter",
];

const KNOB_STYLE: &str = "soundfader.styles/knob";

/// 整份檔案由 `version` 轉成目前的版本。傳回以前是不是用收合側欄，這時清單要顯示原本展開的輸出，見 [`show_opened`]。
pub(crate) fn upgrade(file: &mut Json, version: u64) -> bool {
    let was_side = version < 2 && replace_layouts(file);
    convert_depth(file);
    was_side
}

/// 第 2 版：排法與樣式改由插件提供。
fn replace_layouts(file: &mut Json) -> bool {
    convert_remembered(file);
    convert_updates(file);
    if let Some(settings) = file.get_mut("settings").and_then(Json::as_object_mut) {
        convert_background(settings);
        convert_side(settings);
        convert_view(settings);
        convert_style(settings);
        convert_summaries(settings);
        let was_side = settings.get("layout").is_some_and(|id| id == SIDE_LAYOUT);
        convert_layouts(settings);
        return was_side;
    }
    false
}

/// 第 3 版：區塊深淺由兩種選項改成每一層各自的數值，畫面不變。
fn convert_depth(file: &mut Json) {
    let background = file.pointer_mut("/settings/background");
    let Some(background) = background.and_then(Json::as_object_mut) else {
        return;
    };
    let layers = match background.remove("depth") {
        Some(depth) if depth == "even" => json!({ "content": 0, "card": 8, "button": 12 }),
        Some(depth) if depth == "layered" => json!({ "content": -25, "card": -25, "button": -35 }),
        // 更早的版本沒有這個選項，用預設值
        _ => return,
    };
    background.insert("layers".to_owned(), layers);
}

/// 更新方式以前存在更新紀錄裡；紀錄則是每種結果各記一個版本，最近找到的是提示過的那一版。
fn convert_updates(file: &mut Json) {
    let updates = file.get_mut("updates").map(Json::take).unwrap_or_default();
    if updates["mode"].is_string()
        && let Some(file) = file.as_object_mut()
        && let Some(settings) = object(file, "settings")
    {
        settings.insert("updateMode".to_owned(), updates["mode"].clone());
    }
    // 正要安裝的還沒說明結果，所以最優先；其他的只看最近找到的那一版
    let versions = [&updates["installing"], &updates["announced"]];
    if let Some(version) = versions.into_iter().find(|version| version.is_string()) {
        let mut steps = ["installing", "skipped", "failed", "announced"].into_iter();
        let step = steps.find(|step| updates[step] == *version);
        file["updates"] = json!({ "version": version, "step": step });
    }
}

/// 看過的說明、收合與圖片的檔名以前是設定的一部分。
fn convert_remembered(file: &mut Json) {
    let Some(settings) = file.get_mut("settings").and_then(Json::as_object_mut) else {
        return;
    };
    let mut take = |name: &str| settings.remove(name).unwrap_or_default();
    // 沒有 `tourSeen` 的存檔更舊，已經用過的人不需要看教學
    let seen = [
        ("tour", take("tourSeen") != false),
        ("tray", take("trayNoticeShown") == true),
    ];
    // 第一次開啟的畫面已經拿掉
    take("firstRun");
    let folded = [
        ("pads", take("padsOpen") == false),
        ("preview", take("previewOpen") == false),
    ];
    let image = settings.get_mut("image").and_then(Json::as_object_mut);
    let name = image.and_then(|image| image.remove("name"));
    let image = name.filter(Json::is_string);
    let chosen = |all: &[(&str, bool)]| -> Json {
        let chosen = all.iter().filter(|(_, is_chosen)| *is_chosen);
        chosen.map(|(name, _)| *name).collect()
    };
    file["remembered"] = json!({
        "seen": chosen(&seen),
        "folded": chosen(&folded),
        "image": image.map(|name| json!({ "name": name })),
    });
}

/// 三種背景各有一套說法，改成相同的欄位。只搬有寫的欄位。
fn convert_background(settings: &mut Fields) {
    let source = settings.remove("background");
    if source.as_ref().is_some_and(Json::is_object) {
        // 已經是目前的格式
        settings.insert("background".to_owned(), source.unwrap_or_default());
        return;
    }
    let mut background = Fields::new();
    if let Some(source) = source {
        background.insert("source".to_owned(), source);
    }
    // 以前固定壓暗 80%，模糊度的單位相同
    if let Some(blur) = settings.remove("micaBlur") {
        let look = json!({ "blur": blur.as_f64(), "dim": 80, "saturation": 100 });
        background.insert("mica".to_owned(), look);
    }
    // 以前寫的是透出多少
    if let Some(shown) = settings.remove("acrylicTransparency") {
        let dim = shown.as_u64().map(|shown| 100 - shown.min(100));
        let look = json!({ "blur": 0.0, "dim": dim, "saturation": 100 });
        background.insert("acrylic".to_owned(), look);
    }
    if let Some(Json::Object(mut image)) = settings.remove("image") {
        // 以前 100 是 60px；先乘再除，結果才是剛好的一位小數
        if let Some(blur) = image.get_mut("blur")
            && let Some(old) = blur.as_f64()
        {
            *blur = (old * 6.0 / 10.0).into();
        }
        let mut place = Fields::new();
        for name in ["fit", "zoom", "x", "y"] {
            place.extend(image.remove_entry(name));
        }
        background.insert("image".to_owned(), image.into());
        background.insert("place".to_owned(), place.into());
    }
    if !background.is_empty() {
        settings.insert("background".to_owned(), background.into());
    }
}

/// 兩種側欄的排法合併成一種。正在用舊的那一種時採用它的選項，否則只在另一種沒有選項時沿用。
fn convert_side(settings: &mut Fields) {
    let was_chosen = settings
        .get("layout")
        .is_some_and(|id| id == OLD_SIDE_LAYOUT);
    if was_chosen {
        settings.insert("layout".to_owned(), SIDE_LAYOUT.into());
    }
    if let Some(all) = object(settings, "layoutOptions") {
        if was_chosen {
            all.remove(SIDE_LAYOUT);
        }
        let is_unset = |options: &Json| options.as_object().is_some_and(Map::is_empty);
        if let Some(old) = all.remove(OLD_SIDE_LAYOUT)
            && all.get(SIDE_LAYOUT).is_none_or(is_unset)
        {
            all.insert(SIDE_LAYOUT.to_owned(), old);
        }
    }
    if let Some(pinned) = settings
        .get_mut("pinnedLayouts")
        .and_then(Json::as_array_mut)
        && let Some(old) = pinned.iter().position(|id| id == OLD_SIDE_LAYOUT)
    {
        // 兩種都釘選時留前面的那一個
        pinned[old] = SIDE_LAYOUT.into();
        let mut seen = BTreeSet::new();
        pinned.retain(|id| id != SIDE_LAYOUT || seen.insert(id.to_string()));
    }
}

/// 單一與總覽兩種檢視改成排法，各自的方向等設定改成那些排法的選項。
fn convert_view(settings: &mut Fields) {
    let mut take = |name: &str| settings.remove(name).unwrap_or_default();
    let (view, columns, align) = (take("view"), take("columns"), take("align"));
    let (directions, heights) = (take("directions"), take("heights"));
    let (outputs, list_width) = (take("outputPosition"), take("outputListWidth"));
    let chosen = settings.get("layout").and_then(Json::as_str);
    let mut chosen = chosen.unwrap_or_default().to_owned();
    if settings.get("pinnedLayouts").is_none_or(Json::is_null) {
        if let Some(columns) = columns.as_u64() {
            PACK_LAYOUT.clone_into(&mut chosen);
            let columns = columns.clamp(1, 4).to_string();
            set_option(settings, PACK_LAYOUT, "columns", &columns.into());
        }
        if chosen.is_empty() {
            FILL_LAYOUT.clone_into(&mut chosen);
        }
        for (option, value) in [
            ("direction", &directions["single"]),
            ("faderAlign", &align),
            ("outputs", &outputs),
            ("listWidth", &list_width),
        ] {
            set_option(settings, SINGLE_LAYOUT, option, value);
        }
        for layout in OVERVIEW_LAYOUTS {
            set_option(settings, layout, "direction", &directions["overview"]);
            set_option(settings, layout, "faderAlign", &align);
        }
        for layout in &OVERVIEW_LAYOUTS[..3] {
            set_option(settings, layout, "verticalHeight", &heights["vertical"]);
            set_option(settings, layout, "horizontalHeight", &heights["horizontal"]);
        }
        let pinned = json!([SINGLE_LAYOUT, chosen]);
        settings.insert("pinnedLayouts".to_owned(), pinned);
        if view != "overview" {
            SINGLE_LAYOUT.clone_into(&mut chosen);
        }
    }
    if chosen.is_empty() {
        SINGLE_LAYOUT.clone_into(&mut chosen);
    }
    settings.insert("layout".to_owned(), chosen.into());
}

/// 四種舊的排法換成清單、分頁與依序排列。
///
/// 兩種變成同一種時只留一份選項：用目前正在用的，其次是釘選的，再來依以前畫面上的順序。
/// 沒有存過選項的不算用過。
fn convert_layouts(settings: &mut Fields) {
    let chosen = settings.get("layout").and_then(Json::as_str);
    let chosen = chosen.unwrap_or_default().to_owned();
    let pinned = settings.remove("pinnedLayouts").unwrap_or_default();
    let is_pinned = |id: &str| {
        let mut pinned = pinned.as_array().into_iter().flatten();
        pinned.any(|other| other == id)
    };
    let mut old = REPLACED_LAYOUTS;
    // 排序是穩定的，同樣優先的維持原本的順序
    old.sort_by_key(|id| (*id != chosen, !is_pinned(id)));
    for id in old {
        let is_chosen = id == chosen;
        let saved = settings
            .get_mut("layoutOptions")
            .and_then(Json::as_object_mut)
            .and_then(|all| all.remove(id));
        if saved.is_none() && !is_chosen {
            continue;
        }
        let saved = saved.unwrap_or_else(|| json!({}));
        let Json::Object(options) = &saved else {
            continue;
        };
        let (new, options) = replaced(id, options);
        if is_chosen {
            settings.insert("layout".to_owned(), new.into());
        }
        if let Some(all) = object(settings, "layoutOptions") {
            all.entry(new).or_insert(options.into());
        }
    }
}

/// 一種舊的排法換成哪一種，以及它的選項。
fn replaced(old: &str, saved: &Fields) -> (&'static str, Fields) {
    let position = saved.get("outputs").and_then(Json::as_str);
    // 沒有寫的用舊排法的預設值；和新排法相同的不必寫
    let (new, usual) = match old {
        SINGLE_LAYOUT if position == Some("top") => (TABS_LAYOUT, json!({})),
        SINGLE_LAYOUT if position == Some("right") => (LIST_LAYOUT, json!({ "side": "right" })),
        SINGLE_LAYOUT => (LIST_LAYOUT, json!({})),
        SIDE_LAYOUT => (
            LIST_LAYOUT,
            json!({ "direction": "horizontal", "listWidth": SIDE_WIDTH }),
        ),
        // 以前的「自動」固定排成一欄
        PACK_LAYOUT => (FLOW_LAYOUT, json!({ "columns": "1" })),
        _ => (FLOW_LAYOUT, json!({})),
    };
    let kept: &[&str] = match (old, new) {
        (SINGLE_LAYOUT, LIST_LAYOUT) => &["direction", "faderAlign", "listWidth"],
        (SINGLE_LAYOUT, _) => &["direction", "faderAlign"],
        (SIDE_LAYOUT, _) => &[
            "direction",
            "faderAlign",
            "verticalHeight",
            "horizontalHeight",
            "side",
        ],
        (PACK_LAYOUT, _) => &[
            "direction",
            "faderAlign",
            "verticalHeight",
            "horizontalHeight",
            "columns",
        ],
        _ => &[
            "direction",
            "faderAlign",
            "verticalHeight",
            "horizontalHeight",
        ],
    };
    let mut options = match usual {
        Json::Object(usual) => usual,
        _ => Fields::new(),
    };
    for name in kept {
        if let Some(value) = saved.get(*name)
            && !(old == PACK_LAYOUT && *name == "columns" && value == "auto")
        {
            options.insert((*name).to_owned(), value.clone());
        }
    }
    (new, options)
}

/// 以前用收合側欄時，讓清單同時顯示原本展開的輸出；全部收合時不寫，顯示目前選到的。
///
/// 剛開啟，插件還沒列出任何東西，所以不看現在有沒有列出。
/// 只在 [`SettingsFile::was_side`] 是 true 時執行一次，結果要和轉換後的設定一起存檔。
///
/// [`SettingsFile::was_side`]: crate::SettingsFile::was_side
pub fn show_opened(layout: &mut Layout) {
    let is_opened = |id: &&String| {
        let group = layout.groups.get(*id);
        let has_sources = || {
            let mut faders = layout.faders.values();
            faders.any(|it| it.group == **id && !it.is_master())
        };
        group.is_some_and(|it| !it.seen.main.folded && it.seen.main.shown != Some(false))
            && has_sources()
    };
    let open: Vec<_> = layout
        .group_order
        .iter()
        .filter(is_opened)
        .cloned()
        .collect();
    if !open.is_empty() {
        let shown = json!({ "version": 1, "open": open, "folded": [] });
        for saved in [&mut layout.saved.main, &mut layout.saved.flyout] {
            saved
                .layout_shared
                .insert(LIST_LAYOUT.to_owned(), shown.clone());
        }
    }
}

/// 舊存檔沒有寫，或不能當成選項的內容，就用排法的預設值。
fn set_option(settings: &mut Fields, layout: &str, option: &str, value: &Json) {
    if (value.is_string() || value.is_number())
        && let Some(all) = object(settings, "layoutOptions")
        && let Some(options) = object(all, layout)
    {
        options.insert(option.to_owned(), value.clone());
    }
}

/// 樣式的設定改成內建樣式的選項。
fn convert_style(settings: &mut Fields) {
    if let Some(style) = settings.remove("faderStyle") {
        let style = match style.as_str() {
            Some("split") => "beside",
            Some("meterFirst") => "meter",
            _ => "inside",
        };
        let style = format!("soundfader.styles/{style}");
        settings.insert("style".to_owned(), style.into());
    }
    convert_title(settings);
    // 以前三種樣式共用，所以每一種都要有，換樣式時才維持相同
    for (old, option) in [
        ("knob", "cap"),
        ("meterChannels", "channels"),
        ("ticks", "ticks"),
        ("effects", "effects"),
    ] {
        let Some(value) = settings.remove(old).filter(|value| !value.is_null()) else {
            continue;
        };
        for bar in BARS {
            if let Some(all) = object(settings, "styleOptions")
                && let Some(options) = object(all, bar)
            {
                options.insert(option.to_owned(), value.clone());
            }
        }
    }
}

/// 推桿標題以前由全部樣式共用。推桿可以單獨指定樣式，所以內建的每一種都要有，畫面才會相同；
/// 其他樣式第一次使用時會沿用。
fn convert_title(settings: &mut Fields) {
    let Some(title) = settings.remove("title").filter(Json::is_string) else {
        return;
    };
    let chosen = settings.get("style").and_then(Json::as_str);
    let mut styles = BTreeSet::from([KNOB_STYLE].map(str::to_owned));
    styles.extend(BARS.map(str::to_owned));
    styles.extend(chosen.filter(|id| is_item_id(id)).map(str::to_owned));
    if let Some(all) = object(settings, "styleOptions") {
        for style in styles {
            if let Some(options) = object(all, &style) {
                options.entry("title").or_insert_with(|| title.clone());
            }
        }
    }
}

/// 摘要以前分成不顯示、指示燈旁與輸出標題，現在是小工具，只分顯示與不顯示。
fn convert_summaries(settings: &mut Fields) {
    let summaries = settings.remove("summaries").unwrap_or_default();
    for (plugin, place) in summaries.as_object().into_iter().flatten() {
        let id = format!("{plugin}/{SUMMARY_WIDGET}");
        if is_item_id(&id)
            && let Some(widgets) = object(settings, "widgets")
        {
            widgets.entry(id).or_insert((place != "off").into());
        }
    }
}

/// 沒有這個欄位時先補上空的；不是物件時是 `None`。
fn object<'a>(fields: &'a mut Fields, name: &str) -> Option<&'a mut Fields> {
    fields
        .entry(name)
        .or_insert_with(|| json!({}))
        .as_object_mut()
}
