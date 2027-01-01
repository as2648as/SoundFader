//! 變更清單：送出前補上按鈕的位置，失敗時附上那個操作的寫法。

use std::collections::BTreeMap;

use serde_json::{Value as Json, json};

use crate::link::Problem;
use crate::summary::{Texts, say};

/// 可以放進 `ops` 的操作，都寫在 `docs/ai-operations.md`。
pub const METHODS: [&str; 18] = [
    "fader.set",
    "fader.mute",
    "fader.add",
    "fader.update",
    "fader.remove",
    "fader.order",
    "source.update",
    "group.update",
    "group.order",
    "group.arrange",
    "pad.add",
    "pad.update",
    "pad.place",
    "pad.remove",
    "function.run",
    "option.item.update",
    "shortcut.set",
    "settings.update",
];

pub const REFERENCE: &str = include_str!("../../../docs/ai-operations.md");
pub const EXAMPLES: &str = include_str!("../../../docs/ai-examples.md");

const COLUMNS: u64 = 8;
const ROWS: u64 = 4;

/// 參考文件裡某個操作的說明，包含下面縮排的補充。
fn help(method: &str) -> Option<String> {
    let start = format!("- `{method}`");
    let mut lines = REFERENCE
        .lines()
        .skip_while(|line| !line.starts_with(&start));
    let first = lines.next()?;
    let rest = lines.take_while(|line| line.starts_with("  "));
    Some(
        std::iter::once(first)
            .chain(rest)
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// 控制接口用 `target` 表示是第幾項；其他時候是識別碼。
pub fn locate(mut problem: Problem, error: &Json) -> Problem {
    problem.op = error["target"]
        .as_str()
        .and_then(|target| target.parse().ok());
    problem
}

pub fn explain(mut problem: Problem, ops: &[Json], state: &Json) -> Problem {
    let Some(op) = problem.op.and_then(|op| ops.get(op)) else {
        return problem;
    };
    let method = op["method"].as_str().unwrap_or_default();
    problem.help = help(method);
    let is_plain = |function: &Json| {
        function["type"] == "set" && matches!(function["until"].as_str(), None | Some("stay"))
    };
    if method == "pad.press" || method == "function.run" && !is_plain(&op["params"]["function"]) {
        problem.message = "按按鈕與執行指令不能復原，所以不能放進 ops，要用 press 工具一次做一件。\
                           get_state 標示 user_only 的不能由 AI 執行，請使用者自己在 SoundFader 視窗按。"
            .to_owned();
    }
    if problem.code != "notFound" {
        return problem;
    }
    let given = op["params"]["id"].as_str();
    let given = given.filter(|_| method.starts_with("fader."));
    let master = given.and_then(|id| {
        let mut faders = state["faders"].as_object()?.iter();
        faders.find(|(_, fader)| fader["master"] == true && fader["group"] == id)
    });
    match (given, master) {
        (Some(id), Some((master, _))) => Problem {
            message: format!("{id} 是輸出，不是推桿。它的總輸出是推桿 {master}。"),
            ..problem
        },
        _ => which_id(problem),
    }
}

/// 說明識別碼從哪裡來。
pub fn which_id(mut problem: Problem) -> Problem {
    if problem.code == "notFound" {
        problem.message += "。要寫 get_state 列出的 id，不是名稱：推桿像 f1、輸出像 g1、按鈕像 p1，\
                            來源、選項、開關與指令像 <插件>/<代號>。內容可能已經改變，請重新讀取。";
    }
    problem
}

/// 選了沒有的排法或樣式時先擋下。SoundFader 會照收，因為提供它的插件可能之後才啟用。
pub fn check_choices(state: &Json, ops: &[Json]) -> Result<(), Problem> {
    for (index, op) in ops.iter().enumerate() {
        if op["method"] != "settings.update" {
            continue;
        }
        for (field, ability) in [
            ("layout", "layouts"),
            ("flyout", "layouts"),
            ("style", "styles"),
            ("flyoutStyle", "styles"),
        ] {
            let Some(chosen) = op["params"][field].as_str() else {
                continue;
            };
            let plugins = state["plugins"].as_object().into_iter().flatten();
            let items = plugins.filter_map(|(_, it)| it[ability]["items"].as_array());
            let ids: Vec<_> = items.flatten().filter_map(|it| it["id"].as_str()).collect();
            // 視窗還沒載入時不知道有哪些
            if ids.is_empty() || ids.contains(&chosen) {
                continue;
            }
            let message = format!("沒有 {chosen}，{field} 可以用：{}", ids.join("、"));
            return Err(Problem {
                op: Some(index),
                ..Problem::new("invalidParams", message)
            });
        }
    }
    Ok(())
}

/// 插件沒有確認的部分；全部生效時是 `None`。
pub fn unapplied(result: &Json, texts: &Texts) -> Option<Problem> {
    let failed = result["failed"].as_array()?;
    let failed = failed.iter().map(|item| {
        let mut message = item["message"].as_str().unwrap_or_default().to_owned();
        if !item["reason"].is_null() {
            message = format!("{message}：{}", say(&item["reason"], texts));
        }
        let mut entry = json!({ "id": item["target"], "error": item["code"], "message": message });
        if !item["op"].is_null() {
            entry["op"] = item["op"].clone();
        }
        entry
    });
    let message = "failed 列出的沒有生效，其他的已經生效。先用 get_state 確認目前的值與軟體的狀態，\
                   再決定要不要重試。";
    Some(Problem {
        failed: failed.collect(),
        ..Problem::new("notApplied", message)
    })
}

#[derive(Clone, Copy)]
struct Place {
    x: u64,
    y: u64,
    w: u64,
    h: u64,
}

impl Place {
    fn read(pad: &Json, base: Self) -> Self {
        let field = |name: &str, base| pad[name].as_u64().unwrap_or(base);
        Self {
            x: field("x", base.x),
            y: field("y", base.y),
            w: field("w", base.w),
            h: field("h", base.h),
        }
    }

    fn overlaps(self, other: Self) -> bool {
        self.x < other.x.saturating_add(other.w)
            && other.x < self.x.saturating_add(self.w)
            && self.y < other.y.saturating_add(other.h)
            && other.y < self.y.saturating_add(self.h)
    }
}

/// 替沒寫位置的新按鈕找空位，由左到右、由上到下。
///
/// 位置算錯時 SoundFader 會因為重疊而拒絕，所以這裡不檢查其他欄位。
pub fn place_pads(state: &Json, ops: &mut [Json]) -> Result<(), Problem> {
    let nowhere = Place {
        x: 0,
        y: 0,
        w: 2,
        h: 1,
    };
    let mut taken: BTreeMap<String, Place> = state["pads"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(id, pad)| (id.clone(), Place::read(pad, nowhere)))
        .collect();
    for (index, op) in ops.iter_mut().enumerate() {
        let method = op["method"].as_str().unwrap_or_default().to_owned();
        let Some(params) = op.get_mut("params").filter(|params| params.is_object()) else {
            continue;
        };
        let id = params["id"].as_str().unwrap_or_default().to_owned();
        match method.as_str() {
            "pad.remove" => {
                taken.remove(&id);
            }
            "pad.update" => {
                if let Some(place) = taken.get_mut(&id) {
                    *place = Place::read(params, *place);
                }
            }
            "pad.place" => {
                for moved in params["pads"].as_array().into_iter().flatten() {
                    if let Some(place) = moved["id"].as_str().and_then(|id| taken.get_mut(id)) {
                        *place = Place::read(moved, *place);
                    }
                }
            }
            "pad.add" => {
                let mut place = Place::read(params, nowhere);
                if params.get("x").is_none() || params.get("y").is_none() {
                    let free = (0..ROWS)
                        .flat_map(|y| (0..COLUMNS).map(move |x| (x, y)))
                        .map(|(x, y)| Place { x, y, ..place })
                        .find(|free| {
                            free.x.saturating_add(free.w) <= COLUMNS
                                && free.y.saturating_add(free.h) <= ROWS
                                && !taken.values().any(|other| free.overlaps(*other))
                        });
                    place = free.ok_or_else(|| Problem {
                        op: Some(index),
                        ..Problem::new("conflict", "按鈕區沒有足夠的空間，請先移動或刪除按鈕。")
                    })?;
                }
                for (name, value) in [
                    ("x", place.x),
                    ("y", place.y),
                    ("w", place.w),
                    ("h", place.h),
                ] {
                    params[name] = json!(value);
                }
                taken.insert(format!("#{index}"), place);
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]

    use super::*;

    fn add(fields: Json) -> Json {
        json!({ "method": "pad.add", "params": fields })
    }

    #[test]
    fn 每個操作_參考文件都有說明() {
        for method in METHODS {
            assert!(help(method).is_some(), "{method}");
        }
        assert!(help("pad.add").unwrap().contains("自動找空位"));
    }

    #[test]
    fn 新按鈕沒寫位置_放到第一個空位且不壓到同一批的按鈕() {
        let state = json!({ "pads": {
            "p1": { "x": 0, "y": 0, "w": 3, "h": 1 },
            "p2": { "x": 6, "y": 0, "w": 2, "h": 2 },
        }});
        let mut ops = [
            json!({ "method": "pad.remove", "params": { "id": "p1" } }),
            add(json!({ "x": 0, "y": 0, "w": 1, "h": 1 })),
            add(json!({ "w": 4 })),
            add(json!({ "h": 2 })),
        ];
        place_pads(&state, &mut ops).unwrap();
        let places: Vec<_> = ops[1..]
            .iter()
            .map(|op| ["x", "y", "w", "h"].map(|name| op["params"][name].as_u64().unwrap()))
            .collect();
        assert_eq!(places, [[0, 0, 1, 1], [1, 0, 4, 1], [0, 1, 2, 2]]);
    }

    #[test]
    fn 按鈕區滿了_指出是第幾項() {
        let state = json!({ "pads": { "p1": { "x": 0, "y": 0, "w": 8, "h": 4 } } });
        let problem = place_pads(&state, &mut [add(json!({}))]).unwrap_err();
        assert_eq!((problem.code.as_str(), problem.op), ("conflict", Some(0)));
    }
}
