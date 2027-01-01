//! 把狀態快照整理成 AI 需要的內容，並換成使用者看得到的名稱。

use std::collections::{BTreeMap, HashMap};

use serde_json::{Map, Value as Json, json};

use crate::language;

/// 名稱太長時截斷；正常的名稱不會這麼長。
const MAX_NAME: usize = 100;

/// 換成看得懂的文字需要的內容。
#[derive(Clone, Debug, Default)]
pub struct Texts {
    pub language: String,
    /// 插件識別碼對應到它的文字
    pub plugins: HashMap<String, Json>,
}

/// 名稱來自裝置與程式，去掉會破壞格式或改變顯示方向的字元。
fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(MAX_NAME)
        .collect()
}

/// 換成看得懂的文字；SoundFader 自己的句子用視窗的文字，沒有的只列出代號與內容。
pub fn say(text: &Json, texts: &Texts) -> String {
    let Some(key) = text["key"].as_str() else {
        // 插件也可以直接寫各種語言，沒有這種語言時用英文
        let own = text[&texts.language].as_str().or(text["en"].as_str());
        return text.as_str().or(own).map(clean).unwrap_or_default();
    };
    let arguments: BTreeMap<&str, String> = text["args"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, value)| {
            // -20.0 寫成 -20，和視窗相同
            let number = value.as_f64().map(|number| number.to_string());
            (name.as_str(), number.unwrap_or_else(|| say(value, texts)))
        })
        .collect();
    let fill = |sentence: &str| {
        let mut sentence = sentence.to_owned();
        for (name, value) in &arguments {
            sentence = sentence.replace(&format!("{{{name}}}"), value);
        }
        sentence
    };
    if let Some(plugin) = text["plugin"].as_str() {
        let sentence = texts
            .plugins
            .get(plugin)
            .and_then(|texts| texts[key].as_str());
        return clean(&fill(sentence.unwrap_or(key)));
    }
    // 按鍵的名稱依鍵盤配置而不同，這裡用存檔的寫法
    if key == "keys" {
        return fill("{keys}");
    }
    if let Some(sentence) = language::sentence(&texts.language, key) {
        return fill(sentence);
    }
    if arguments.is_empty() {
        return key.to_owned();
    }
    let values: Vec<_> = arguments.values().map(String::as_str).collect();
    format!("{key}: {}", values.join(", "))
}

/// 變更清單的每一項。
pub fn changes(items: &Json, texts: &Texts) -> Json {
    let items = items.as_array().into_iter().flatten();
    items.map(|item| change(item, texts)).collect()
}

fn change(item: &Json, texts: &Texts) -> Json {
    let lines = item["body"].as_array().into_iter().flatten();
    json!({
        "change": say(&item["title"], texts),
        "details": lines.map(|line| say(line, texts)).collect::<Vec<_>>(),
    })
}

/// 已經執行的每一項，加上識別碼；推桿另外列出目前的值，軟體的刻度可能和要求的不同。
pub fn done(items: &Json, state: &Json, texts: &Texts) -> Json {
    let items = items.as_array().into_iter().flatten();
    items
        .map(|item| {
            let mut entry = change(item, texts);
            let target = &item["target"];
            // 修改來源時，對象只是其中一支推桿，來源的識別碼寫在標題
            let source = &item["title"]["args"]["id"];
            if source.is_string() {
                entry["id"] = source.clone();
                return entry;
            }
            if !matches!(target["type"].as_str(), Some("fader" | "pad" | "group")) {
                return entry;
            }
            entry["id"] = target["id"].clone();
            let id = target["id"].as_str().unwrap_or_default();
            let fader = &state["faders"][id];
            if fader.is_object() {
                level(&mut entry, fader);
            }
            entry
        })
        .collect()
}

/// 只留下和平常不同的欄位，AI 才不必讀一長串一樣的內容。
fn set(target: &mut Json, name: &str, value: &Json, usual: &Json) {
    if value != usual && !value.is_null() {
        target[name] = value.clone();
    }
}

fn fader_name(fader: &Json, texts: &Texts) -> String {
    if let Some(name) = fader["name"].as_str() {
        return clean(name);
    }
    let names = fader["defaultNames"].as_array().into_iter().flatten();
    names
        .map(|name| say(name, texts))
        .collect::<Vec<_>>()
        .join(" + ")
}

fn group_name(group: &Json, texts: &Texts) -> String {
    match group["name"].as_str() {
        Some(name) => clean(name),
        None => say(&group["defaultName"], texts),
    }
}

fn level(target: &mut Json, fader: &Json) {
    for name in ["db", "mute"] {
        set(target, name, &fader[name], &Json::Null);
    }
    set(target, "max_db", &fader["range"]["max"], &json!(12.0));
    set(target, "solo", &fader["solo"], &json!(false));
    set(target, "can_operate", &fader["enabled"], &json!(true));
}

/// `press` 可以執行的項目：現在能不能用，以及為什麼只能由使用者執行。判斷在核心，這裡只看結果。
fn operable(target: &mut Json, entry: &Json) {
    set(target, "can_operate", &entry["enabled"], &json!(true));
    let needs = &entry["needs"];
    let reason = if needs["hold"] == true || entry["hold"] == true {
        "hold"
    } else if needs["confirm"] == true || entry["risky"] == true {
        "confirm"
    } else if needs["person"] == true {
        "unmute"
    } else {
        return;
    };
    target["user_only"] = true.into();
    target["user_only_reason"] = reason.into();
}

fn entries<'a>(state: &'a Json, name: &str) -> impl Iterator<Item = &'a Json> {
    state[name].as_object().into_iter().flat_map(Map::values)
}

pub fn state(state: &Json, texts: &Texts, with_settings: bool) -> Json {
    let named = |entry: &Json| json!({ "id": entry["id"], "name": say(&entry["name"], texts) });
    let list = |json: &Json| json.as_array().cloned().unwrap_or_default();

    let outputs = list(&state["groupOrder"]).into_iter().filter_map(|id| {
        let group = &state["groups"][id.as_str()?];
        let mut output = json!({ "id": id, "name": group_name(group, texts) });
        set(&mut output, "hidden", &group["hidden"], &json!(false));
        set(&mut output, "folded", &group["folded"], &json!(false));
        for (name, field) in [("flyout_hidden", "hidden"), ("flyout_folded", "folded")] {
            set(&mut output, name, &group["flyout"][field], &json!(false));
        }
        set(&mut output, "layout_data", &group["layoutData"], &json!({}));
        set(
            &mut output,
            "device",
            &group["availability"],
            &json!("active"),
        );
        output["can_add_faders"] = group["routable"].clone();
        let mut faders = Vec::new();
        for id in list(&group["faders"]) {
            let fader = &state["faders"][id.as_str()?];
            if fader["master"] == true {
                output["master"] = id;
                level(&mut output, fader);
                set(
                    &mut output,
                    "master_hidden",
                    &fader["hidden"],
                    &json!(false),
                );
                set(
                    &mut output,
                    "master_flyout_hidden",
                    &fader["flyout"]["hidden"],
                    &json!(false),
                );
                set(&mut output, "master_style", &fader["style"], &Json::Null);
                continue;
            }
            let mut entry = json!({ "id": id, "name": fader_name(fader, texts) });
            level(&mut entry, fader);
            set(&mut entry, "style", &fader["style"], &Json::Null);
            set(&mut entry, "hidden", &fader["hidden"], &json!(false));
            set(
                &mut entry,
                "flyout_hidden",
                &fader["flyout"]["hidden"],
                &json!(false),
            );
            set(&mut entry, "removable", &fader["removable"], &json!(false));
            // 只有使用者能解除靜音
            set(
                &mut entry,
                "unmute_by_user_only",
                &fader["guarded"],
                &json!(false),
            );
            entry["source"] = fader["source"].clone();
            faders.push(entry);
        }
        output["faders"] = faders.into();
        Some(output)
    });
    let outputs: Vec<Json> = outputs.collect();

    let pads = entries(state, "pads").map(|pad| {
        let mut entry = json!({});
        for name in ["id", "text", "x", "y", "w", "h", "lamp", "function"] {
            entry[name] = pad[name].clone();
        }
        entry["text"] = clean(pad["text"].as_str().unwrap_or_default()).into();
        // 找不到對象，或放在等待之後而不能執行的地方
        set(&mut entry, "problems", &pad["problems"], &json!([]));
        set(&mut entry, "current", &pad["current"], &Json::Null);
        set(&mut entry, "needs_at", &pad["needs"]["menu"], &json!(false));
        operable(&mut entry, pad);
        if pad["shortcut"].is_object() {
            entry["shortcut"] = shortcut(&pad["shortcut"]);
        }
        entry
    });
    let options = entries(state, "options").map(|option| {
        let mut entry = named(option);
        entry["value"] = option["value"].clone();
        let items = list(&option["items"]);
        let items = items.iter().map(|item| {
            let mut entry = named(item);
            // 不列在使用者的選單，仍然可以選擇
            set(&mut entry, "hidden", &item["hidden"], &json!(false));
            set(&mut entry, "state", &item["state"], &json!("usable"));
            for (name, from) in [("status", "label"), ("status_detail", "note")] {
                let text = &item["mark"][from];
                if !text.is_null() {
                    entry[name] = say(text, texts).into();
                }
            }
            entry
        });
        entry["items"] = items.collect();
        set(&mut entry, "targets", &option["targets"], &json!([]));
        set(&mut entry, "user_only", &option["risky"], &json!(false));
        entry
    });
    let switches = entries(state, "switches").map(|switch| {
        let mut entry = named(switch);
        entry["on"] = switch["on"].clone();
        set(&mut entry, "can_operate", &switch["enabled"], &json!(true));
        entry
    });
    // 不能放到按鈕的只給提醒與插件頁使用
    let commands = entries(state, "commands").filter(|command| command["assignable"] != false);
    let commands = commands.map(|command| {
        let mut entry = named(command);
        operable(&mut entry, command);
        entry
    });
    // 只有排法的插件沒有控制任何軟體
    let plugins = entries(state, "plugins")
        .filter(|plugin| plugin["enabled"] == true && plugin["state"] != "active");
    let plugins = plugins.map(|plugin| {
        let mut entry = named(plugin);
        entry["state"] = plugin["state"].clone();
        entry
    });

    let mut summary = json!({
        "access": state["access"]["ai"],
        "software": plugins.collect::<Vec<_>>(),
        "outputs": outputs,
        "sources": list(&state["sources"]).iter().map(named).collect::<Vec<_>>(),
        "pads": pads.collect::<Vec<_>>(),
        "options": options.collect::<Vec<_>>(),
        "switches": switches.collect::<Vec<_>>(),
        "commands": commands.collect::<Vec<_>>(),
    });
    set(
        &mut summary,
        "main_output",
        &state["main"]["group"],
        &Json::Null,
    );
    set(
        &mut summary,
        "layout_shared",
        &state["layoutShared"],
        &json!({}),
    );
    set(
        &mut summary,
        "flyout_layout_shared",
        &state["flyout"]["layoutShared"],
        &json!({}),
    );
    if with_settings {
        summary["settings"] = state["settings"].clone();
        summary["layouts"] = choices(state, "layouts", texts);
        summary["styles"] = choices(state, "styles", texts);
        summary["widgets"] = choices(state, "widgets", texts);
        summary["shortcuts"] = list(&state["features"])
            .iter()
            .map(|feature| {
                let mut entry = shortcut(feature);
                entry["id"] = feature["id"].clone();
                set(&mut entry, "default", &feature["default"], &Json::Null);
                set(&mut entry, "fixed", &feature["fixed"], &json!(false));
                entry
            })
            .collect();
        summary["update"] = update(&state["update"]);
    }
    summary
}

/// 功能或按鈕的快捷鍵；沒有打開或沒有問題的不寫。
fn shortcut(from: &Json) -> Json {
    let mut entry = json!({ "keys": from["keys"] });
    set(&mut entry, "global", &from["global"], &json!(false));
    for name in ["blocked", "problem"] {
        set(&mut entry, name, &from[name], &Json::Null);
    }
    entry
}

/// 執行中的版本，以及上次檢查更新的結果。
fn update(update: &Json) -> Json {
    let mut entry = json!({ "current": update["current"], "state": update["state"] });
    set(
        &mut entry,
        "can_install",
        &update["canInstall"],
        &json!(true),
    );
    if !update["version"].is_null() {
        entry["version"] = update["version"].clone();
        entry["beta"] = update["beta"].clone();
    }
    // 說明文件列出的是代號
    set(
        &mut entry,
        "problem",
        &update["problem"]["key"],
        &Json::Null,
    );
    entry
}

/// 插件提供、可以在設定選用的排法、推桿樣式或小工具，以及各自的選項。
fn choices(state: &Json, ability: &str, texts: &Texts) -> Json {
    let list = |json: &Json| json.as_array().cloned().unwrap_or_default();
    let option = |option: Json| {
        let mut entry = json!({ "id": option["id"], "name": say(&option["name"], texts) });
        for name in ["type", "min", "max", "step", "maxLength", "default", "when"] {
            set(&mut entry, name, &option[name], &Json::Null);
        }
        // `auto` 是可以填 "auto"，內容是它的說明
        for name in ["note", "auto"] {
            if !option[name].is_null() {
                entry[name] = say(&option[name], texts).into();
            }
        }
        let items = list(&option["items"]).into_iter();
        let items =
            items.map(|item| json!({ "id": item["id"], "name": say(&item["name"], texts) }));
        set(&mut entry, "items", &items.collect(), &json!([]));
        entry
    };
    let items = entries(state, "plugins").flat_map(|plugin| list(&plugin[ability]["items"]));
    items
        .map(|item| {
            let options: Vec<_> = list(&item["options"]).into_iter().map(option).collect();
            json!({ "id": item["id"], "name": say(&item["name"], texts), "options": options })
        })
        .collect()
}

/// 量測後有聲音的來源與推桿，峰值由高到低。
pub fn active(state: &Json, texts: &Texts, heard: &BTreeMap<String, Heard>) -> Json {
    let mut heard: Vec<_> = heard.iter().collect();
    heard.sort_by(|(_, a), (_, b)| b.peak.total_cmp(&a.peak));
    let sources = state["sources"].as_array();
    let (mut faders, mut others) = (Vec::new(), Vec::new());
    for (id, heard) in heard {
        let mut entry =
            json!({ "id": id, "peak_db": heard.peak, "heard_percent": heard.percent() });
        let fader = &state["faders"][id];
        if fader.is_object() {
            entry["name"] = fader_name(fader, texts).into();
            if let Some(group) = fader["group"].as_str() {
                entry["output"] = group_name(&state["groups"][group], texts).into();
                entry["output_id"] = group.into();
            }
            faders.push(entry);
        } else if let Some(source) = sources
            .into_iter()
            .flatten()
            .find(|source| source["id"] == **id)
        {
            entry["name"] = say(&source["name"], texts).into();
            others.push(entry);
        }
    }
    json!({ "sources": others, "faders": faders })
}

/// 一個項目在量測期間的結果。
#[derive(Clone, Copy, Debug)]
pub struct Heard {
    /// 單位 dBFS
    pub peak: f64,
    pub loud: usize,
    pub total: usize,
}

impl Heard {
    /// 有聲音的時間比例；一直很高的是持續播放，忽高忽低的可能是說話。
    fn percent(self) -> usize {
        self.loud * 100 / self.total.max(1)
    }
}

#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]

    use super::*;

    fn texts(plugin: Json) -> Texts {
        Texts {
            language: "zh-TW".into(),
            plugins: HashMap::from([("p".to_owned(), plugin)]),
        }
    }

    #[test]
    fn 小面板隱藏與收合的_另外標出_和主畫面相同名稱的欄位不混在一起() {
        let on = |hidden: bool| json!({ "hidden": hidden, "folded": hidden });
        let mut group = on(false);
        group["name"] = "喇叭".into();
        group["faders"] = json!(["m1", "f1"]);
        group["flyout"] = on(true);
        let mut from = json!({
            "groupOrder": ["g1"],
            "groups": { "g1": group },
            "faders": {
                "m1": { "id": "m1", "master": true, "hidden": false, "flyout": { "hidden": true } },
                "f1": { "id": "f1", "name": "音樂", "hidden": true, "flyout": { "hidden": false } },
            },
            "flyout": { "layoutShared": { "a/b": 1 } },
        });
        let shown = state(&from, &texts(json!({})), false);
        let output = &shown["outputs"][0];
        let marks = [
            "hidden",
            "folded",
            "flyout_hidden",
            "flyout_folded",
            "master_flyout_hidden",
        ];
        let marks = marks.map(|name| output[name] == true);
        assert_eq!(marks, [false, false, true, true, true]);
        let fader = &output["faders"][0];
        assert_eq!(
            (&fader["hidden"], &fader["flyout_hidden"]),
            (&json!(true), &Json::Null)
        );
        assert_eq!(shown["flyout_layout_shared"], json!({ "a/b": 1 }));
        from["flyout"]["layoutShared"] = json!({});
        let shown = state(&from, &texts(json!({})), false);
        assert_eq!(shown["flyout_layout_shared"], Json::Null);
    }

    #[test]
    fn 插件的文字_使用語言檔並代入內容() {
        let texts = texts(json!({ "hi": "你好 {name}" }));
        let text = json!({ "key": "hi", "args": { "name": "世界" }, "plugin": "p" });
        assert_eq!(say(&text, &texts), "你好 世界");
    }

    #[test]
    fn 選項的項目有狀態標示_列出標示與說明_其他項目只有名稱() {
        let texts = texts(json!({ "license": "需要授權", "body": "再次選擇即可使用。" }));
        let text = |key: &str| json!({ "key": key, "plugin": "p" });
        let mark = json!({ "label": text("license"), "note": text("body"), "command": null });
        let shown = state(
            &json!({ "options": { "p/effect": {
                "id": "p/effect", "name": "Effect", "value": "off",
                "items": [
                    { "id": "off", "name": "Off", "hidden": false, "state": "usable", "mark": null },
                    { "id": "hall", "name": "Hall", "hidden": true, "state": "needsAction", "mark": mark },
                ],
            } } }),
            &texts,
            false,
        );
        assert_eq!(
            shown["options"][0]["items"],
            json!([
                { "id": "off", "name": "Off" },
                {
                    "id": "hall", "name": "Hall", "hidden": true, "state": "needsAction",
                    "status": "需要授權", "status_detail": "再次選擇即可使用。",
                },
            ])
        );
    }

    #[test]
    fn 快捷鍵_按鈕的一律列出_功能的在讀取設定時才列出() {
        let snapshot = json!({
            "pads": {
                "p1": { "id": "p1", "text": "A", "shortcut": { "keys": "Ctrl+KeyM" } },
                "p2": { "id": "p2", "text": "B", "shortcut": null },
            },
            "features": [
                {
                    "id": "edit", "name": "", "keys": null, "default": null, "fixed": false,
                    "global": false, "blocked": null, "problem": null,
                },
                {
                    "id": "reload", "name": "", "keys": "Ctrl+KeyR", "default": "Ctrl+KeyR",
                    "fixed": true, "global": true, "blocked": null, "problem": "taken",
                },
            ],
        });
        let brief = state(&snapshot, &Texts::default(), false);
        assert_eq!(brief["pads"][0]["shortcut"], json!({ "keys": "Ctrl+KeyM" }));
        assert_eq!(brief["pads"][1].get("shortcut"), None);
        assert_eq!(brief.get("shortcuts"), None);
        assert_eq!(
            state(&snapshot, &Texts::default(), true)["shortcuts"],
            json!([
                { "id": "edit", "keys": null },
                {
                    "id": "reload", "keys": "Ctrl+KeyR", "default": "Ctrl+KeyR", "fixed": true,
                    "global": true, "problem": "taken",
                },
            ])
        );
    }

    #[test]
    fn 更新檢查的結果_有新版時標示是不是測試版_沒有結果時列出原因() {
        let shown = |update: Json| {
            let state = state(&json!({ "update": update }), &Texts::default(), true);
            state["update"].clone()
        };
        let found = json!({
            "current": "0.1.0", "canInstall": true, "state": "available",
            "version": "0.2.0", "beta": true, "notes": "- 新功能", "problem": null,
        });
        let expected = json!({
            "current": "0.1.0", "state": "available", "version": "0.2.0", "beta": true,
        });
        assert_eq!(shown(found), expected);
        let failed = json!({
            "current": "0.1.0", "canInstall": false, "state": "idle",
            "version": null, "beta": false, "problem": { "key": "update.unreachable" },
        });
        let expected = json!({
            "current": "0.1.0", "state": "idle", "can_install": false,
            "problem": "update.unreachable",
        });
        assert_eq!(shown(failed), expected);
    }

    #[test]
    fn 名稱含有換行與改變方向的字元_去掉並限制長度() {
        let name = format!("Mic\n\u{202e}{}", "x".repeat(200));
        let shown = say(&json!(name), &Texts::default());
        assert!(shown.starts_with("Micxxx"));
        assert_eq!(shown.chars().count(), MAX_NAME);
    }
}
