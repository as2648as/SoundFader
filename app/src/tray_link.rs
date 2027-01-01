//! 系統匣的連線：和視窗一樣訂閱狀態，按下選單裡的按鈕，並調整主要輸出的音量。
//!
//! 能不能按、主要輸出是哪一個都由核心判斷，這裡只整理成系統匣要的樣子。

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::{Map, Value as Json, json};
use sf_api::{ApiError, Client, ConnectionId, Request, Say};
use sf_core::FLOOR_DB;
use sf_protocol::Db;
use tokio::sync::watch;

use crate::hub::{Hub, Port};

/// 選單的一項；`picks` 有內容時是子選單。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PadItem {
    pub pad: String,
    /// 是這顆按鈕選單裡的哪一項；空的是按鈕本身
    pub at: Vec<u64>,
    /// 沒有名稱時是空的
    pub text: String,
    pub is_on: bool,
    pub block: Option<Block>,
    pub picks: Vec<PadItem>,
}

/// 不能從系統匣按的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    /// 要按住才有作用
    Hold,
    /// 要看得到畫面的人確認
    Window,
    /// 軟體離線，或內容不能執行
    Unavailable,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pads {
    pub items: Vec<PadItem>,
    /// 有按鈕正在靜音
    pub is_muting: bool,
}

/// 主要輸出目前的名稱與音量。
#[derive(Clone, Debug, PartialEq)]
pub struct MainOutput {
    pub name: Option<Say>,
    /// 沒有音量或不能操作時是 `None`
    pub db: Option<Db>,
    pub is_muted: bool,
}

/// 系統匣顯示的內容。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrayView {
    pub pads: Pads,
    pub main: Option<MainOutput>,
}

pub struct TrayLink {
    hub: Hub,
    connection: ConnectionId,
    state: Arc<Mutex<State>>,
    view: watch::Receiver<TrayView>,
}

impl TrayLink {
    pub async fn connect(hub: &Hub) -> Result<Self, ApiError> {
        let (sender, view) = watch::channel(TrayView::default());
        let state = Arc::<Mutex<State>>::default();
        let port = TrayPort {
            state: state.clone(),
            shown: sender,
        };
        let connection = hub.connect(Client::Tray, Box::new(port)).await?;
        let this = Self {
            hub: hub.clone(),
            connection,
            state,
            view,
        };
        this.request("state.subscribe", json!({}));
        Ok(this)
    }

    /// 目前的內容，改變時會收到通知。
    pub fn view(&self) -> watch::Receiver<TrayView> {
        self.view.clone()
    }

    pub fn press(&self, pad: &str, at: &[u64]) {
        self.request("pad.press", json!({ "id": pad, "at": at }));
    }

    /// 滾輪在圖示上滾了幾格，往上是正的；每格是設定的推桿間隔。
    pub fn turn(&self, notches: i32) {
        let mut state = lock(&self.state);
        let Some((id, db)) = state.turned(notches) else {
            return;
        };
        // 下一格可能比新的狀態早到，要從這次的結果繼續算
        state.faders[&id]["db"] = json!(db);
        self.request("fader.set", json!({ "id": id, "db": db }));
    }

    fn request(&self, method: &str, params: Json) {
        let request = Request {
            // 不需要分辨是哪一個要求的回覆
            id: 0,
            method: method.to_owned(),
            params: Some(params),
        };
        self.hub.request(self.connection, request);
    }
}

/// 合併變更後，系統匣用得到的狀態。
#[derive(Default)]
struct State {
    pads: Map<String, Json>,
    groups: Map<String, Json>,
    faders: Map<String, Json>,
    /// 主要輸出；沒有時是 `null`。用小面板的，主畫面隱藏它時才不會改調別的輸出
    main: Json,
    /// 滾輪一格是幾 dB；還沒收到設定時是 0
    step: f64,
}

/// 圖示上看不到推桿，所以滾輪最高只到原樣通過。
const TOP: f64 = 0.0;

impl State {
    fn merge(&mut self, changes: &Json) {
        for (name, known) in [
            ("pads", &mut self.pads),
            ("groups", &mut self.groups),
            ("faders", &mut self.faders),
        ] {
            for (id, entry) in changes[name].as_object().into_iter().flatten() {
                // `null` 是已經刪除
                if entry.is_null() {
                    known.remove(id);
                } else {
                    known.insert(id.clone(), entry.clone());
                }
            }
        }
        if let Some(flyout) = changes.get("flyout") {
            self.main = flyout["main"].clone();
        }
        if let Some(step) = changes["settings"]["step"].as_f64() {
            self.step = step;
        }
    }

    /// 主要輸出的總音量。
    fn master(&self) -> Option<(&String, &Json)> {
        let group = self.main["group"].as_str()?;
        let mut faders = self.faders.iter();
        faders.find(|(_, fader)| fader["group"] == group && fader["master"] == true)
    }

    fn view(&self) -> TrayView {
        TrayView {
            pads: arrange(&self.pads),
            main: self.master().map(|(_, master)| {
                let group = &self.groups[self.main["group"].as_str().unwrap_or_default()];
                let name = [&group["name"], &group["defaultName"]];
                let name = name.into_iter().find(|name| !name.is_null());
                MainOutput {
                    name: name.and_then(|name| serde_json::from_value(name.clone()).ok()),
                    db: level(master),
                    is_muted: master["mute"] == true,
                }
            }),
        }
    }

    /// 滾動後要調的推桿與音量；不能調或已經到頂時是 `None`。
    fn turned(&self, notches: i32) -> Option<(String, Db)> {
        let (id, master) = self.master()?;
        let Db(now) = level(master)?;
        // 取到 0.1 dB、到底時沒有聲音，以及較低的最大音量都由核心處理。原本就超過的不再往上加，往下照常
        let next = now.max(FLOOR_DB) + f64::from(notches) * self.step;
        let next = next.min(now.max(TOP));
        (next != now).then(|| (id.clone(), Db(next)))
    }
}

/// 現在可以調整的音量。
fn level(fader: &Json) -> Option<Db> {
    let db = serde_json::from_value(fader["db"].clone()).ok()?;
    (fader["enabled"] == true).then_some(db)
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

struct TrayPort {
    state: Arc<Mutex<State>>,
    shown: watch::Sender<TrayView>,
}

impl TrayPort {
    fn merge(&self, changes: &Json) {
        let next = {
            let mut state = lock(&self.state);
            state.merge(changes);
            state.view()
        };
        self.shown.send_if_modified(|shown| {
            let is_changed = *shown != next;
            *shown = next;
            is_changed
        });
    }
}

impl Port for TrayPort {
    fn reply(&self, _id: u64, result: Result<Json, ApiError>) {
        // 訂閱的回覆是完整的狀態；操作的結果由之後的變更看出來
        if let Ok(state) = result {
            self.merge(&state);
        }
    }

    fn notify(&self, method: &str, params: Json) {
        if method == "state.changed" {
            self.merge(&params["state"]);
        }
    }

    fn meters(&self, _frame: &[u8]) {}
}

/// 依畫面上的位置，由左到右、由上到下。
fn arrange(pads: &Map<String, Json>) -> Pads {
    let mut pads: Vec<_> = pads.iter().collect();
    pads.sort_by_key(|(_, pad)| (pad["y"].as_u64(), pad["x"].as_u64()));
    Pads {
        is_muting: pads.iter().any(|(_, pad)| pad["mutes"] == true),
        items: pads.into_iter().map(|(id, pad)| item(id, pad)).collect(),
    }
}

fn item(id: &str, pad: &Json) -> PadItem {
    let text = |text: &Json| text.as_str().unwrap_or_default().trim().to_owned();
    let picks = pad["picks"].as_array().into_iter().flatten();
    let picks = picks.map(|pick| {
        let at: Vec<u64> = pick["at"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_u64)
            .collect();
        PadItem {
            pad: id.to_owned(),
            text: text(&choice(&pad["function"], &at)["name"]),
            // 只有最外層的多選一知道目前是哪一個
            is_on: matches!(at[..], [index] if pad["current"] == index),
            block: block(pick),
            picks: Vec::new(),
            at,
        }
    });
    let picks: Vec<_> = picks.collect();
    PadItem {
        pad: id.to_owned(),
        at: Vec::new(),
        text: text(&pad["text"]),
        is_on: matches!(pad["lamp"].as_str(), Some("half" | "on")),
        block: block(pad),
        picks,
    }
}

/// 從按鈕的功能往裡走到選單的那一項。
fn choice<'a>(function: &'a Json, at: &[u64]) -> &'a Json {
    let mut found = function;
    for index in at {
        // 選項另外包了一層名稱
        let inside = if found["function"].is_object() {
            &found["function"]
        } else {
            found
        };
        let list = if inside["type"] == "choose" {
            "choices"
        } else {
            "steps"
        };
        found = &inside[list][usize::try_from(*index).unwrap_or(usize::MAX)];
    }
    found
}

fn block(entry: &Json) -> Option<Block> {
    let needs = &entry["needs"];
    if needs["hold"] == true {
        Some(Block::Hold)
    } else if needs["person"] == true {
        Some(Block::Window)
    } else {
        (entry["enabled"] != true).then_some(Block::Unavailable)
    }
}
