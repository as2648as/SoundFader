//! 系統匣選單裡的按鈕：和視窗一樣訂閱狀態，並按下選到的那一個。
//!
//! 能不能按由核心判斷，這裡只整理成選單要的樣子。

use std::sync::Mutex;

use serde_json::{Map, Value as Json, json};
use sf_api::{ApiError, Client, ConnectionId, Request};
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

pub struct TrayPads {
    hub: Hub,
    connection: ConnectionId,
    pads: watch::Receiver<Pads>,
}

impl TrayPads {
    pub async fn connect(hub: &Hub) -> Result<Self, ApiError> {
        let (sender, pads) = watch::channel(Pads::default());
        let port = TrayPort {
            pads: Mutex::default(),
            shown: sender,
        };
        let connection = hub.connect(Client::Tray, Box::new(port)).await?;
        let this = Self {
            hub: hub.clone(),
            connection,
            pads,
        };
        this.request("state.subscribe", json!({}));
        Ok(this)
    }

    /// 目前的按鈕，選單的內容改變時會收到通知。
    pub fn pads(&self) -> watch::Receiver<Pads> {
        self.pads.clone()
    }

    pub fn press(&self, pad: &str, at: &[u64]) {
        self.request("pad.press", json!({ "id": pad, "at": at }));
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

struct TrayPort {
    /// 合併變更後的全部按鈕
    pads: Mutex<Map<String, Json>>,
    shown: watch::Sender<Pads>,
}

impl TrayPort {
    /// `null` 是已經刪除。
    fn merge(&self, changes: &Json) {
        let Some(changes) = changes["pads"].as_object() else {
            return;
        };
        let mut pads = self.pads.lock().unwrap_or_else(|error| error.into_inner());
        for (id, pad) in changes {
            if pad.is_null() {
                pads.remove(id);
            } else {
                pads.insert(id.clone(), pad.clone());
            }
        }
        let next = arrange(&pads);
        self.shown
            .send_if_modified(|shown| std::mem::replace(shown, next.clone()) != next);
    }
}

impl Port for TrayPort {
    fn reply(&self, _id: u64, result: Result<Json, ApiError>) {
        // 訂閱的回覆是完整的狀態；按鈕的結果由之後的變更看出來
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
