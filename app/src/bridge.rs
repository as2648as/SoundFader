//! 視窗和控制接口之間的通道，每個視窗各一條連線。
//!
//! 回覆、通知與即時電平都走同一條 [`Channel`]，介面收到的順序才會和核心送出的相同。
//! 文字內容是控制接口約定的 JSON，即時電平是約定的二進位格式。

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Value as Json, json};
use sf_api::{ApiError, Client, ConnectionId, Request};
use soundfader_app::hub::{Hub, Port};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{State, WebviewWindow};

pub struct Bridge {
    pub hub: Hub,
    connections: Mutex<HashMap<String, ConnectionId>>,
}

impl Bridge {
    pub fn new(hub: Hub) -> Self {
        Self {
            hub,
            connections: Mutex::default(),
        }
    }

    /// 這個視窗的畫面連線；還沒載入時沒有。
    pub fn connection(&self, window: &str) -> Option<ConnectionId> {
        self.connections().get(window).copied()
    }

    /// 畫面都不會再送來操作：放開按住的按鈕與推桿，並停止查詢電平。
    pub fn disconnect_all(&self) {
        let connections = std::mem::take(&mut *self.connections());
        for connection in connections.into_values() {
            self.hub.disconnect(connection);
        }
    }

    fn connections(&self) -> MutexGuard<'_, HashMap<String, ConnectionId>> {
        self.connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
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
    window: WebviewWindow,
    bridge: State<'_, Bridge>,
    channel: Channel<InvokeResponseBody>,
) -> Result<(), ApiError> {
    let old = bridge.connections().remove(window.label());
    if let Some(old) = old {
        bridge.hub.disconnect(old);
    }
    let port = Box::new(WindowPort(channel));
    let connection = bridge.hub.connect(Client::Window, port).await?;
    let old = bridge
        .connections()
        .insert(window.label().to_owned(), connection);
    if let Some(old) = old {
        bridge.hub.disconnect(old);
    }
    Ok(())
}

/// 依序送出一批操作；結果由通道送回。
#[tauri::command]
pub fn send(window: WebviewWindow, bridge: State<'_, Bridge>, requests: Vec<Request>) {
    if let Some(connection) = bridge.connection(window.label()) {
        for request in requests {
            bridge.hub.request(connection, request);
        }
    }
}
