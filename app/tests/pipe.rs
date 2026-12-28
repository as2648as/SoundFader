//! 其他程式透過具名管道連線。這裡直接收送控制接口的內容，不經過 MCP 程式，
//! 所以權限若只由 MCP 程式把關，這裡就會失敗。
#![allow(non_snake_case)]

mod support;

use serde_json::{Value as Json, json};
use sf_pipe::{ConnectError, connect, read_line, write_line};
use support::*;
use tokio::io::BufReader;
use tokio::net::windows::named_pipe::NamedPipeClient;
use tokio::runtime::Runtime;

const ROUTES: usize = 2;
const DAC: &str = "Studio DAC ASIO";
const MAX_LINE: usize = 16 * 1024 * 1024;

struct Outside {
    runtime: Runtime,
    pipe: BufReader<NamedPipeClient>,
    last_id: u64,
    notes: Vec<Json>,
}

impl Outside {
    fn connect(world: &World) -> Result<Self, ConnectError> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let pipe = runtime.block_on(connect(&world.dir.join("data"), "ai"))?;
        Ok(Self {
            runtime,
            pipe,
            last_id: 0,
            notes: Vec::new(),
        })
    }

    fn send(&mut self, message: &Json) {
        self.runtime
            .block_on(write_line(&mut self.pipe, message))
            .unwrap();
    }

    fn receive(&mut self) -> Option<Json> {
        let line = self.runtime.block_on(read_line(&mut self.pipe, MAX_LINE));
        line.unwrap()
            .map(|line| serde_json::from_slice(&line).unwrap())
    }

    /// 成功時是結果，失敗時是錯誤代號。
    fn call(&mut self, method: &str, params: Json) -> Result<Json, String> {
        self.last_id += 1;
        let id = self.last_id;
        self.send(&json!({ "id": id, "method": method, "params": params }));
        loop {
            let message = self.receive().expect("連線提早結束");
            if message["id"] == id {
                return match message.get("error") {
                    Some(error) => Err(error["code"].as_str().unwrap().to_owned()),
                    None => Ok(message["result"].clone()),
                };
            }
            self.notes.push(message);
        }
    }
}

fn allow(app: &mut App, level: &str) {
    app.run("access.set", json!({ "client": "ai", "level": level }));
}

fn hold_pad(fader: &str) -> Json {
    json!({
        "x": 0, "y": 0, "w": 1, "h": 1, "mode": "hold",
        "actions": [{ "type": "mute", "target": { "type": "faders", "ids": [fader] }, "value": "on" }],
    })
}

#[test]
fn 沒有開放權限_拒絕連線並說明原因() {
    let world = World::new("pipe-off");
    let app = world.open();
    match Outside::connect(&world).map(|_| ()) {
        Err(ConnectError::Refused(refusal)) => assert_eq!(refusal.code, "denied"),
        other => panic!("{other:?}"),
    }
    app.close();
}

#[test]
fn 各權限等級_由核心決定能做什麼() {
    let world = World::new("pipe-levels");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("VAIO1.IN", DAC);
    let denied = || Err("denied".to_owned());
    for level in ["view", "control", "ask"] {
        allow(&mut app, level);
        let mut ai = Outside::connect(&world).unwrap();
        assert!(ai.call("state.get", json!({})).is_ok(), "{level}");

        let set = ai.call("fader.set", json!({ "id": system, "db": -7 }));
        let expected = if level == "view" {
            denied()
        } else {
            Ok(json!({ "db": -7.0 }))
        };
        assert_eq!(set, expected, "{level}");

        let add = ai.call("pad.add", hold_pad(&system));
        if level == "ask" {
            let message = add.unwrap()["message"].clone();
            let accept = ai.call("message.act", json!({ "id": message, "button": "accept" }));
            assert_eq!(accept, Err("localOnly".to_owned()));
        } else {
            assert_eq!(add, denied(), "{level}");
        }
        for (method, params) in [
            ("access.set", json!({ "client": "ai", "level": "ask" })),
            ("plugin.add", json!({})),
            ("plugin.restart", json!({ "id": MATRIX })),
        ] {
            assert_eq!(
                ai.call(method, params),
                Err("localOnly".to_owned()),
                "{level} {method}"
            );
        }
    }
    let state = app.run("state.get", json!({}));
    assert_eq!(state["pads"], json!({}));
    app.close();
}

#[test]
fn 使用者關閉權限_馬上中斷連線() {
    let world = World::new("pipe-revoke");
    let mut app = world.open();
    allow(&mut app, "control");
    let mut ai = Outside::connect(&world).unwrap();
    ai.call("state.get", json!({})).unwrap();
    allow(&mut app, "off");
    assert_eq!(ai.receive(), None);
    assert!(Outside::connect(&world).is_err());
    app.close();
}

#[test]
fn 按住按鈕的程式突然結束_按鈕自動放開() {
    let world = World::new("pipe-hold");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("VAIO1.IN", DAC);
    let pad = app.run("pad.add", hold_pad(&system))["id"].clone();
    allow(&mut app, "control");
    let mut ai = Outside::connect(&world).unwrap();
    ai.call("pad.press", json!({ "id": pad })).unwrap();
    app.until(|state| state["faders"][&system]["mute"] == true);
    drop(ai);
    app.until(|state| state["faders"][&system]["mute"] == false);
    app.close();
}

#[test]
fn 多個程式同時連線_各自收到自己的回覆() {
    let world = World::new("pipe-many");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("VAIO1.IN", DAC);
    allow(&mut app, "control");
    let mut first = Outside::connect(&world).unwrap();
    let mut second = Outside::connect(&world).unwrap();
    first.call("state.subscribe", json!({})).unwrap();
    // 編號相同也不會收到對方的
    second.last_id = first.last_id;
    let set = json!({ "id": system, "db": -9 });
    assert_eq!(second.call("fader.set", set).unwrap()["db"], -9.0);
    assert!(first.call("state.get", json!({})).unwrap()["faders"].is_object());
    assert!(
        first
            .notes
            .iter()
            .any(|note| note["method"] == "state.changed")
    );
    assert!(second.notes.is_empty());
    app.close();
}

#[test]
fn 程式一直不讀取_中斷它而視窗照常使用() {
    let world = World::new("pipe-stuck");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("VAIO1.IN", DAC);
    allow(&mut app, "view");
    let mut ai = Outside::connect(&world).unwrap();
    let request = json!({ "id": 1, "method": "state.get" });
    // 中斷後就寫不進去
    let ended = (0..100_000).any(|_| {
        let written = write_line(&mut ai.pipe, &request);
        ai.runtime.block_on(written).is_err()
    });
    assert!(ended);
    app.run("fader.set", json!({ "id": system, "db": -9 }));
    app.close();
}

#[test]
fn 內容看不懂或格式不支援_回報錯誤並繼續() {
    let world = World::new("pipe-invalid");
    let mut app = world.open();
    allow(&mut app, "view");
    let mut ai = Outside::connect(&world).unwrap();
    ai.send(&json!("不是操作"));
    assert_eq!(ai.receive().unwrap()["error"]["code"], "invalidParams");
    let binary = ai.call(
        "meters.subscribe",
        json!({ "faders": [], "format": "binary" }),
    );
    assert_eq!(binary, Err("unsupported".to_owned()));
    assert!(ai.call("state.get", json!({})).is_ok());
    app.close();
}
