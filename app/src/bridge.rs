//! 視窗和控制接口之間的通道。
//!
//! 回覆、通知與即時音量都走同一條 [`Channel`]，介面收到的順序才會和核心送出的相同。
//! 文字內容是控制接口約定的 JSON，即時音量是約定的二進位格式。

use std::sync::{Mutex, PoisonError};

use serde_json::{Value as Json, json};
use sf_api::{ApiError, Client, ConnectionId, Request};
use soundfader_app::hub::{Hub, Port};
use tauri::State;
use tauri::ipc::{Channel, InvokeResponseBody};

pub struct Bridge {
    pub hub: Hub,
    connection: Mutex<Option<ConnectionId>>,
}

impl Bridge {
    pub fn new(hub: Hub) -> Self {
        Self {
            hub,
            connection: Mutex::new(None),
        }
    }

    /// 目前的畫面連線；還沒載入時沒有。
    pub fn connection(&self) -> Option<ConnectionId> {
        *self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// 畫面不會再送來操作：放開按住的按鈕與推桿，並停止查詢電平。
    pub fn disconnect(&self) {
        if let Some(old) = self.replace(None) {
            self.hub.disconnect(old);
        }
    }

    fn replace(&self, connection: Option<ConnectionId>) -> Option<ConnectionId> {
        let mut current = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut current, connection)
    }
}

struct WindowPort(Channel<InvokeResponseBody>);

impl WindowPort {
    fn send(&self, body: InvokeResponseBody) {
        // 只有視窗關閉時會失敗
        let _ = self.0.send(body);
    }

    fn json(&self, json: &Json) {
        self.send(InvokeResponseBody::Json(json.to_string()));
    }
}

impl Port for WindowPort {
    fn reply(&self, id: u64, result: Result<Json, ApiError>) {
        self.json(&match result {
            Ok(result) => json!({ "id": id, "result": result }),
            Err(error) => json!({ "id": id, "error": error }),
        });
    }

    fn notify(&self, method: &str, params: Json) {
        self.json(&json!({ "method": method, "params": params }));
    }

    fn meters(&self, frame: &[u8]) {
        self.send(InvokeResponseBody::Raw(frame.to_vec()));
    }
}

/// 建立連線。畫面重新載入時會取代原本的，按住的按鈕與拖曳中的推桿也會放開。
#[tauri::command]
pub async fn connect(
    bridge: State<'_, Bridge>,
    channel: Channel<InvokeResponseBody>,
) -> Result<(), ApiError> {
    bridge.disconnect();
    let port = Box::new(WindowPort(channel));
    let connection = bridge.hub.connect(Client::Window, port).await?;
    if let Some(old) = bridge.replace(Some(connection)) {
        bridge.hub.disconnect(old);
    }
    Ok(())
}

/// 依序送出一批操作；結果由通道送回。
#[tauri::command]
pub fn send(bridge: State<'_, Bridge>, requests: Vec<Request>) {
    if let Some(connection) = bridge.connection() {
        for request in requests {
            bridge.hub.request(connection, request);
        }
    }
}
