//! 用真的 MCP 程式完成 AI 的流程：讀取狀態、找出來源、預覽、使用者同意、套用與復原。
#![allow(non_snake_case)]

mod support;

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use serde_json::{Value as Json, json};
use sf_matrix_sim::Matrix;
use support::updater::FakeUpdater;
use support::*;

const ROUTES: usize = 2;
const DAC: &str = "Studio DAC ASIO";
const LIMIT: Duration = Duration::from_secs(20);
const EXAMPLES: &str = include_str!("../../docs/ai-examples.md");

/// 測試用的 AI 工具：啟動 MCP 程式，用標準輸入輸出和它溝通。
struct Ai {
    program: Child,
    input: Option<ChildStdin>,
    output: Receiver<Json>,
    last_id: u64,
    /// 連線時送給 AI 的說明
    instructions: String,
}

impl Ai {
    /// `wait` 是每次最多等使用者幾秒。
    fn start(world: &World, wait: u32) -> Self {
        let mut command = Command::new(example("test-mcp"));
        command.arg("--data").arg(world.dir.join("data"));
        command.args(["--approval-wait", &wait.to_string()]);
        Self::launch(command)
    }

    fn launch(mut command: Command) -> Self {
        let mut program = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("要用 cargo test 一起建置測試用的 MCP 程式");
        let stdout = program.stdout.take().unwrap();
        let (sender, output) = channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let message = serde_json::from_str(&line.unwrap()).unwrap();
                if sender.send(message).is_err() {
                    return;
                }
            }
        });
        let input = program.stdin.take();
        let mut ai = Self {
            program,
            input,
            output,
            last_id: 0,
            instructions: String::new(),
        };
        let hello = ai.request(
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1" },
            }),
        );
        ai.instructions = hello["instructions"].as_str().unwrap().to_owned();
        ai.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        ai
    }

    fn send(&mut self, message: &Json) {
        writeln!(self.input.as_mut().unwrap(), "{message}").unwrap();
    }

    fn begin(&mut self, method: &str, params: Json) -> u64 {
        self.last_id += 1;
        let id = self.last_id;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        id
    }

    fn end(&mut self, id: u64) -> Json {
        loop {
            let message = self.output.recv_timeout(LIMIT).expect("MCP 程式沒有回覆");
            if message["id"] == id {
                assert_eq!(message["error"], Json::Null, "{message}");
                return message["result"].clone();
            }
        }
    }

    fn request(&mut self, method: &str, params: Json) -> Json {
        let id = self.begin(method, params);
        self.end(id)
    }

    fn begin_tool(&mut self, name: &str, arguments: Json) -> u64 {
        self.begin(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        )
    }

    /// 工具的結果；失敗時 `error` 是代號。
    fn end_tool(&mut self, id: u64) -> Json {
        let result = self.end(id);
        let content = result["content"][0]["text"].as_str().unwrap();
        let content: Json = serde_json::from_str(content).unwrap();
        assert_eq!(result["isError"] == true, content["error"].is_string());
        content
    }

    fn tool(&mut self, name: &str, arguments: Json) -> Json {
        let id = self.begin_tool(name, arguments);
        self.end_tool(id)
    }
}

impl Drop for Ai {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

fn allow(app: &mut App, level: &str) {
    app.run("access.set", json!({ "client": "ai", "level": level }));
}

fn proposals(state: &Json) -> Vec<Json> {
    let mut messages = entries(state, "messages");
    messages.retain(|message| message["kind"] == "change.proposal");
    messages.into_iter().cloned().collect()
}

/// 像使用者一樣，看到提案後按按鈕。
fn answer(app: &mut App, button: &str) {
    app.until(|state| proposals(state).len() == 1);
    let id = proposals(&app.state)[0]["id"].clone();
    app.run("message.act", json!({ "id": id, "button": button }));
}

/// `docs/ai-examples.md` 的一份範例，把 `<…>` 換成實際的識別碼。
fn example_ops(title: &str, ids: &[(&str, &str)]) -> Json {
    // Git 簽出時可能把換行改成 CRLF
    let examples = EXAMPLES.replace("\r\n", "\n");
    let section = examples.split("\n## ").find(|part| part.starts_with(title));
    let block = section.unwrap().split("```json\n").nth(1).unwrap();
    let mut text = block.split("```").next().unwrap().to_owned();
    for (name, id) in ids {
        assert!(text.contains(&format!("\"<{name}>\"")), "範例沒有 <{name}>");
        text = text.replace(&format!("\"<{name}>\""), &format!("\"{id}\""));
    }
    assert!(!text.contains("\"<"), "還有沒換掉的識別碼：{text}");
    json!({ "ops": serde_json::from_str::<Json>(&text).unwrap() })
}

fn named(list: &Json, name: &str) -> Json {
    let found = list
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["name"] == name);
    found
        .unwrap_or_else(|| panic!("沒有 {name}：{list}"))
        .clone()
}

fn id(entry: &Json) -> &str {
    entry["id"].as_str().unwrap()
}

fn point(world: &World, input: &str, output: &str) -> (f64, bool) {
    world.server.matrix().point(input, output)
}

fn rename(id: &str, name: &str) -> Json {
    json!({ "ops": [{ "method": "fader.update", "params": { "id": id, "name": name } }] })
}

#[test]
fn 開會模式_從找出來源到同意套用與復原() {
    let mut matrix = Matrix::default();
    // 只有遊戲在播放，麥克風只有底噪
    matrix.levels.insert("VAIO2.IN[1]".to_owned(), -18.0);
    matrix.levels.insert("ASIO64A.IN[1]".to_owned(), -72.0);
    // 接過的 ASIO 接孔才知道怎麼切，才會列為來源
    matrix.set_point("ASIO64A.IN[1]", "WIN1.OUT[1]", 0.0, false);
    let world = World::with("ai-meeting", matrix);
    let mut app = world.open();
    app.until_ready(ROUTES + 1);
    app.until_searched();
    allow(&mut app, "ask");
    let mut ai = Ai::start(&world, 20);

    let state = ai.tool("get_state", json!({}));
    let dac = named(&state["outputs"], DAC);
    let browser = named(&dac["faders"], "Matrix In 1");
    let virtual_mic = named(&state["outputs"], "Matrix Out 3");
    let mic = named(&state["sources"], "Desk Microphone ASIO");

    let active = ai.tool("find_active_sources", json!({ "seconds": 1 }));
    let sources = active["sources"].as_array().unwrap();
    assert_eq!(sources.len(), 1, "{active}");
    assert_eq!(sources[0]["name"], "Matrix In 2");
    let mut heard = active["faders"].as_array().unwrap().clone();
    // 假的 Windows 音效另外有兩個程式在播放
    heard.retain(|fader| fader["output"] == DAC);
    assert_eq!(heard.len(), 1, "{active}");
    let game = heard[0].clone();
    // 不能新增到輸出的程式也有聲音，但不在 sources；說明要寫清楚
    let mut playing = active["faders"].as_array().unwrap().iter();
    assert!(
        playing.any(|fader| fader["output"] == "Speakers"),
        "{active}"
    );
    let tools = ai.request("tools/list", json!({}))["tools"].clone();
    let listen = named(&tools, "find_active_sources")["description"].to_string();
    assert!(listen.contains("sources 是空的不代表沒有聲音"), "{listen}");

    let ops = example_ops(
        "開會模式",
        &[
            ("虛擬麥克風", id(&virtual_mic)),
            ("麥克風的來源", id(&mic)),
            ("瀏覽器的推桿", id(&browser)),
            ("遊戲的推桿", id(&game)),
        ],
    );
    let preview = ai.tool("preview_changes", ops.clone());
    assert_eq!(preview["needs_user_approval"], true);
    assert_eq!(preview["changes"].as_array().unwrap().len(), 2, "{preview}");

    let apply = ai.begin_tool("apply_changes", ops);
    app.until(|state| proposals(state).len() == 1);
    assert_eq!(world.matrix_writes(), [""; 0]);
    answer(&mut app, "accept");
    assert_eq!(ai.end_tool(apply)["status"], "applied");

    // 新的路由先保持靜音，AI 不能自己解除
    let (input, output) = ("ASIO64A.IN[1]", "VAIO3.OUT[1]");
    app.until(|_| point(&world, input, output).1);
    let state = ai.tool("get_state", json!({}));
    let added = named(
        &named(&state["outputs"], "Matrix Out 3")["faders"],
        "Desk Microphone ASIO",
    );
    assert_eq!(added["unmute_by_user_only"], true);
    let unmute = json!({ "method": "fader.mute", "params": { "id": added["id"], "mute": false } });
    let refused = ai.tool("apply_changes", json!({ "ops": [unmute] }));
    assert_eq!(refused["error"], "localOnly");

    let pad = state["pads"][0]["id"].clone();
    // 按鈕也不能替 AI 解除靜音
    let refused = ai.tool("press", json!({ "pad": pad }));
    assert_eq!(refused["error"], "localOnly", "{refused}");
    app.run("pad.press", json!({ "id": pad }));
    app.until(|_| {
        point(&world, input, output) == (0.0, false)
            && point(&world, "VAIO1.IN[1]", "ASIO32.OUT[1]").1
            && point(&world, "VAIO2.IN[1]", "ASIO32.OUT[1]").1
    });
    app.run("pad.press", json!({ "id": pad }));
    app.until(|_| {
        point(&world, input, output).1
            && !point(&world, "VAIO1.IN[1]", "ASIO32.OUT[1]").1
            && !point(&world, "VAIO2.IN[1]", "ASIO32.OUT[1]").1
    });

    let undo = ai.begin_tool("undo", json!({}));
    answer(&mut app, "accept");
    assert_eq!(ai.end_tool(undo)["status"], "undone");
    let state = ai.tool("get_state", json!({}));
    assert_eq!(state["pads"], json!([]));
    // 路由還在 Matrix 裡，所以是隱藏，不是刪除
    let faders = named(&state["outputs"], "Matrix Out 3")["faders"].clone();
    assert_eq!(faders.as_array().unwrap().len(), 1);
    assert_eq!(faders[0]["hidden"], true);
    app.close();
}

#[test]
fn AI列出排法並選擇_使用者同意後才改變() {
    let world = World::new("ai-layouts");
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "ask");
    app.run("settings.update", json!({ "language": "zh-TW" }));
    let grid = json!({
        "id": "soundfader.layouts/grid",
        "name": { "en": "Grid", "zh-TW": "格子" },
        "options": [{
            "id": "size", "name": { "en": "Size" }, "type": "choice", "default": "s", "bar": true,
            "items": [{ "id": "s", "name": { "en": "Small" }, "icon": "M0 0" }],
        }, {
            "id": "height", "name": { "en": "Height" }, "type": "number", "min": 80, "max": 600, "step": 1,
            "default": "auto", "auto": { "en": "Fill the window" }, "when": { "size": "s" },
        }],
    });
    let load = app.state["plugins"][LAYOUTS]["layouts"]["load"].clone();
    let report =
        json!({ "plugin": LAYOUTS, "ability": "layouts", "load": load, "items": [grid.clone()] });
    app.run("page.module", report);

    let mut ai = Ai::start(&world, 20);
    let state = ai.tool("get_state", json!({ "settings": true }));
    assert_eq!(
        state["layouts"],
        json!([{ "id": grid["id"], "name": "格子", "options": [{
            "id": "size", "name": "Size", "type": "choice", "default": "s",
            "items": [{ "id": "s", "name": "Small" }],
        }, {
            "id": "height", "name": "Height", "type": "number", "min": 80, "max": 600, "step": 1,
            "default": "auto", "auto": "Fill the window", "when": { "size": "s" },
        }] }])
    );
    let wrong = json!({ "method": "settings.update", "params": { "layout": "grid" } });
    let refused = ai.tool("apply_changes", json!({ "ops": [wrong] }));
    let message = refused["message"].as_str().unwrap_or_default();
    assert!(message.contains("soundfader.layouts/grid"), "{refused}");
    let params = json!({ "layout": grid["id"], "layoutOptions": { "soundfader.layouts/grid": { "size": "s" } } });
    let ops = json!({ "ops": [{ "method": "settings.update", "params": params }] });
    let apply = ai.begin_tool("apply_changes", ops);
    app.until(|state| proposals(state).len() == 1);
    assert_eq!(app.state["settings"]["layout"], "soundfader.layouts/list");
    answer(&mut app, "accept");
    assert_eq!(ai.end_tool(apply)["status"], "applied");
    app.until(|state| state["settings"]["layout"] == grid["id"]);
    app.close();
}

#[test]
fn AI打開接收測試版_使用者同意後才改變_並讀到檢查的結果() {
    let mut world = World::new("ai-updates");
    world.updater = Some(FakeUpdater::new("1.0.0", Some(Ok(()))));
    let mut app = world.open();
    allow(&mut app, "ask");
    let mut ai = Ai::start(&world, 20);
    let state = ai.tool("get_state", json!({ "settings": true }));
    assert_eq!(state["settings"]["updateMode"], "ask");
    assert_eq!(state["settings"]["betaUpdates"], false);
    assert_eq!(
        state["update"],
        json!({ "current": "1.0.0", "state": "idle" })
    );

    let params = json!({ "updateMode": "onQuit", "betaUpdates": true });
    let ops = json!({ "ops": [{ "method": "settings.update", "params": params }] });
    let apply = ai.begin_tool("apply_changes", ops);
    app.until(|state| proposals(state).len() == 1);
    assert_eq!(app.state["settings"]["betaUpdates"], false);
    answer(&mut app, "accept");
    assert_eq!(ai.end_tool(apply)["status"], "applied");

    app.run("update.check", json!({}));
    app.until(|state| state["update"]["state"] == "available");
    let state = ai.tool("get_state", json!({ "settings": true }));
    assert_eq!(state["settings"]["updateMode"], "onQuit");
    assert_eq!(state["settings"]["betaUpdates"], true);
    assert_eq!(
        state["update"],
        json!({ "current": "1.0.0", "state": "available", "version": "1.2.0", "beta": true })
    );
    app.close();
}

#[test]
fn 按住說話與壓低音樂的範例_套用後按住才生效() {
    // 加入新範例時，這裡也要實際套用
    let titles: Vec<_> = EXAMPLES
        .lines()
        .filter_map(|line| line.strip_prefix("## "))
        .collect();
    assert_eq!(titles, ["開會模式", "按住說話", "壓低音樂"]);

    let world = World::new("ai-examples");
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "ask");
    let mut ai = Ai::start(&world, 20);
    let mic = app.fader("Matrix In 1", DAC);
    let music = app.fader("Matrix In 2", DAC);
    for (title, name, fader) in [
        ("按住說話", "麥克風的推桿", &mic),
        ("壓低音樂", "音樂的推桿", &music),
    ] {
        let apply = ai.begin_tool("apply_changes", example_ops(title, &[(name, fader)]));
        answer(&mut app, "accept");
        assert_eq!(ai.end_tool(apply)["status"], "applied", "{title}");
    }
    app.until(|_| point(&world, "VAIO1.IN[1]", "ASIO32.OUT[1]").1);
    let pads = ai.tool("get_state", json!({}))["pads"].clone();
    for pad in pads.as_array().unwrap() {
        app.run("pad.press", json!({ "id": pad["id"] }));
    }
    app.until(|_| {
        !point(&world, "VAIO1.IN[1]", "ASIO32.OUT[1]").1
            && point(&world, "VAIO2.IN[1]", "ASIO32.OUT[1]").0 == -18.0
    });
    for pad in pads.as_array().unwrap() {
        app.run("pad.release", json!({ "id": pad["id"] }));
    }
    app.until(|_| {
        point(&world, "VAIO1.IN[1]", "ASIO32.OUT[1]").1
            && point(&world, "VAIO2.IN[1]", "ASIO32.OUT[1]").0 == -6.0
    });
    app.close();
}

#[test]
fn 沒有開啟或沒有權限_說明原因與怎麼處理() {
    let world = World::new("ai-access");
    let mut ai = Ai::start(&world, 20);
    let closed = ai.tool("get_state", json!({}));
    assert_eq!(closed["error"], "notRunning");

    let mut app = world.open();
    app.until_ready(ROUTES);
    let off = ai.tool("get_state", json!({}));
    assert_eq!(off["error"], "denied");
    assert!(off["message"].as_str().unwrap().contains("設定 → AI 工具"));

    let system = app.fader("Matrix In 1", DAC);
    let level = json!({ "ops": [{ "method": "fader.set", "params": { "id": system, "db": -9 } }] });
    let edit = rename(&system, "電腦");
    for (access, set, edited) in [
        ("view", "denied", "denied"),
        ("control", "applied", "denied"),
        ("ask", "applied", "applied"),
    ] {
        allow(&mut app, access);
        assert_eq!(ai.tool("get_state", json!({}))["access"], access);
        let preview = ai.tool("preview_changes", edit.clone());
        assert_eq!(preview["needs_user_approval"], true, "{access}");
        let result = |json: &Json| json.get("status").or(json.get("error")).cloned();
        let answered = ai.tool("apply_changes", level.clone());
        assert_eq!(result(&answered), Some(json!(set)), "{access}");
        let apply = ai.begin_tool("apply_changes", edit.clone());
        if edited == "applied" {
            answer(&mut app, "accept");
        }
        assert_eq!(result(&ai.end_tool(apply)), Some(json!(edited)), "{access}");
    }
    app.close();
}

#[test]
fn 使用者拒絕_沒有任何改變() {
    let world = World::new("ai-reject");
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "ask");
    let mut ai = Ai::start(&world, 20);
    let system = app.fader("Matrix In 1", DAC);
    let apply = ai.begin_tool("apply_changes", rename(&system, "電腦"));
    answer(&mut app, "reject");
    assert_eq!(ai.end_tool(apply)["status"], "rejected");
    assert_eq!(app.state["faders"][&system]["name"], Json::Null);
    assert_eq!(ai.tool("undo", json!({}))["error"], "notFound");
    app.close();
}

#[test]
fn 使用者還沒決定_先回覆等待並可用相同內容繼續等() {
    let world = World::new("ai-wait");
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "ask");
    let mut ai = Ai::start(&world, 0);
    let system = app.fader("Matrix In 1", DAC);
    for _ in 0..2 {
        let waiting = ai.tool("apply_changes", rename(&system, "電腦"));
        assert_eq!(waiting["status"], "waiting");
    }
    app.until(|state| proposals(state).len() == 1);
    // 改成別的內容時撤回舊的，畫面上只有最新的一份
    let old = proposals(&app.state)[0]["id"].clone();
    ai.tool("apply_changes", rename(&system, "音樂"));
    app.until(|state| proposals(state).len() == 1 && proposals(state)[0]["id"] != old);

    answer(&mut app, "accept");
    app.until(|state| state["faders"][&system]["name"] == "音樂");
    // 這時再呼叫一次才知道結果，不會重複提出
    assert_eq!(
        ai.tool("apply_changes", rename(&system, "音樂"))["status"],
        "applied"
    );
    assert!(proposals(&app.state).is_empty());
    app.close();
}

#[test]
fn AI取消等待_撤回提案() {
    let world = World::new("ai-cancel");
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "ask");
    let mut ai = Ai::start(&world, 20);
    let system = app.fader("Matrix In 1", DAC);
    let apply = ai.begin_tool("apply_changes", rename(&system, "電腦"));
    app.until(|state| proposals(state).len() == 1);
    ai.send(&json!({
        "jsonrpc": "2.0",
        "method": "notifications/cancelled",
        "params": { "requestId": apply },
    }));
    app.until(|state| proposals(state).is_empty());
    assert_eq!(app.state["faders"][&system]["name"], Json::Null);
    app.close();
}

#[test]
fn 其中一項不合法_全部不做並說明那一項的寫法() {
    let world = World::new("ai-invalid");
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "ask");
    let mut ai = Ai::start(&world, 20);
    let system = app.fader("Matrix In 1", DAC);
    let mut changes = rename(&system, "電腦");
    let wrong = json!({ "method": "fader.set", "params": { "id": system, "volume": -9 } });
    changes["ops"].as_array_mut().unwrap().push(wrong);
    for tool in ["preview_changes", "apply_changes"] {
        let problem = ai.tool(tool, changes.clone());
        assert_eq!(
            (&problem["error"], &problem["op"]),
            (&json!("invalidParams"), &json!(1))
        );
        assert!(
            problem["help"].as_str().unwrap().contains("\"db\""),
            "{problem}"
        );
    }
    let state = app.run("state.get", json!({}));
    assert!(proposals(&state).is_empty());
    assert_eq!(state["faders"][&system]["name"], Json::Null);
    app.close();
}

#[test]
fn 等待同意時推桿不見了_不套用並請AI重新讀取() {
    let world = World::new("ai-outdated");
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "ask");
    let mut ai = Ai::start(&world, 20);
    let system = app.fader("Matrix In 1", DAC);
    let apply = ai.begin_tool("apply_changes", rename(&system, "電腦"));
    app.until(|state| proposals(state).len() == 1);
    // 在 Matrix 中斷以後才能刪除
    for side in 1..=2 {
        world.server.matrix().set_point(
            &format!("VAIO1.IN[{side}]"),
            &format!("ASIO32.OUT[{side}]"),
            f64::NEG_INFINITY,
            false,
        );
    }
    app.until(|state| state["faders"][&system]["removable"] == true);
    app.run("fader.remove", json!({ "id": system }));
    let proposal = proposals(&app.state)[0]["id"].clone();
    let accept = json!({ "id": proposal, "button": "accept" });
    assert!(app.call("message.act", accept).is_err());
    assert_eq!(ai.end_tool(apply)["status"], "outdated");
    app.close();
}

#[test]
fn 兩個AI工具同時連線_各自得到自己的結果且只復原自己的() {
    let world = World::new("ai-two");
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "ask");
    let mut first = Ai::start(&world, 20);
    let mut second = Ai::start(&world, 20);
    let system = app.fader("Matrix In 1", DAC);
    let game = app.fader("Matrix In 2", DAC);
    let one = first.begin_tool("apply_changes", rename(&system, "電腦"));
    app.until(|state| proposals(state).len() == 1);
    let mine = proposals(&app.state)[0]["id"].clone();
    let two = second.begin_tool("apply_changes", rename(&game, "遊戲"));
    app.until(|state| proposals(state).len() == 2);
    app.run("message.act", json!({ "id": mine, "button": "accept" }));
    assert_eq!(first.end_tool(one)["status"], "applied");
    answer(&mut app, "accept");
    assert_eq!(second.end_tool(two)["status"], "applied");

    let undo = first.begin_tool("undo", json!({}));
    answer(&mut app, "accept");
    assert_eq!(first.end_tool(undo)["status"], "undone");
    app.until(|state| state["faders"][&system]["name"] == Json::Null);
    assert_eq!(app.state["faders"][&game]["name"], "遊戲");
    app.close();
}

#[test]
fn 套用後重新開啟SoundFader_仍可復原且AI自動重新連線() {
    let world = World::new("ai-reopen");
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "ask");
    let mut ai = Ai::start(&world, 20);
    let system = app.fader("Matrix In 1", DAC);
    let apply = ai.begin_tool("apply_changes", rename(&system, "電腦"));
    answer(&mut app, "accept");
    ai.end_tool(apply);
    app.close();
    assert_eq!(ai.tool("get_state", json!({}))["error"], "notRunning");

    let mut app = world.open();
    app.until_ready(ROUTES);
    assert_eq!(ai.tool("get_state", json!({}))["access"], "ask");
    assert_eq!(app.state["faders"][&system]["name"], "電腦");
    let applied = entries(&app.state, "messages");
    let applied = applied
        .iter()
        .find(|message| message["kind"] == "change.applied");
    let act = json!({ "id": applied.unwrap()["id"], "button": "undo" });
    app.run("message.act", act);
    app.until(|state| state["faders"][&system]["name"] == Json::Null);
    app.close();
}

#[test]
fn 照SoundFader提供的連線設定啟動_連到同一個SoundFader() {
    let world = World::new("ai-setup");
    let mut app = world.open();
    allow(&mut app, "view");
    let program = std::env::current_exe().unwrap();
    std::fs::copy(
        example("test-mcp"),
        program.with_file_name("soundfader-mcp.exe"),
    )
    .unwrap();
    let setup = app.run("access.setup", json!({}));
    let mut command = Command::new(setup["command"].as_str().unwrap());
    let args = setup["args"].as_array().unwrap();
    command.args(args.iter().map(|arg| arg.as_str().unwrap()));
    let mut ai = Ai::launch(command);
    assert_eq!(ai.tool("get_state", json!({}))["access"], "view");
    app.close();
}

#[test]
fn 工具與說明_不必開啟SoundFader就能取得() {
    let world = World::new("ai-documents");
    let mut ai = Ai::start(&world, 20);
    let tools = ai.request("tools/list", json!({}))["tools"].clone();
    let names: Vec<_> = tools
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| &tool["name"])
        .collect();
    assert_eq!(
        names,
        [
            "get_state",
            "find_active_sources",
            "preview_changes",
            "apply_changes",
            "undo",
            "press",
            "check_plugin"
        ]
    );
    let resources = ai.request("resources/list", json!({}))["resources"].clone();
    for resource in resources.as_array().unwrap() {
        let document = ai.request("resources/read", json!({ "uri": resource["uri"] }));
        let text = document["contents"][0]["text"].as_str().unwrap();
        assert!(text.starts_with("# "), "{resource}");
    }
    let reference = ai.tool("preview_changes", json!({}));
    assert!(reference["examples"].as_str().unwrap().contains("開會模式"));

    // 只檢查檔案，不執行，也不讀取其他電腦的位置
    let folder = world.plugin("matrix");
    let passed = ai.tool("check_plugin", json!({ "path": folder }));
    assert_eq!(passed["passed"], true, "{passed}");
    std::fs::remove_file(folder.join("soundfader-matrix.exe")).unwrap();
    let missing = ai.tool("check_plugin", json!({ "path": folder }));
    assert_eq!(missing["passed"], false);
    for path in [r"\\server\share\plugin", "plugins/matrix"] {
        let refused = ai.tool("check_plugin", json!({ "path": path }));
        assert_eq!(refused["error"], "invalidParams", "{path}");
    }
    // 不是每個 AI 工具都能讀資源，所以寫插件的文件也從這裡取得
    for (arguments, title) in [
        (json!({}), "# 開發 SoundFader 插件"),
        (json!({ "doc": "plugin-page" }), "# "),
    ] {
        let guide = ai.tool("check_plugin", arguments);
        assert!(guide["document"].as_str().unwrap().starts_with(title));
    }
    // 文件裡連到的其他插件文件也要拿得到
    let mut found = vec!["plugin-development".to_owned()];
    for index in 0.. {
        let Some(name) = found.get(index).cloned() else {
            break;
        };
        let guide = ai.tool("check_plugin", json!({ "doc": name }));
        let text = guide["document"]
            .as_str()
            .unwrap_or_else(|| panic!("{name}：{guide}"));
        let linked = text.split("](").skip(1).filter_map(|rest| {
            let (link, _) = rest.split_once(".md")?;
            (link.contains("plugin") && !link.contains([')', '/'])).then(|| link.to_owned())
        });
        for name in linked {
            if !found.contains(&name) {
                found.push(name);
            }
        }
    }
    assert_eq!(found.len(), 9, "{found:?}");
    for name in &found {
        let uri = format!("soundfader://{name}");
        let mut listed = resources.as_array().unwrap().iter();
        assert!(listed.any(|resource| resource["uri"] == uri), "{uri}");
    }
    let refused = ai.tool("check_plugin", json!({ "doc": "guide" }));
    assert_eq!(refused["error"], "invalidParams");

    // AI 工具結束時，程式也要跟著結束
    ai.input = None;
    assert!(ai.program.wait().unwrap().success());
}

/// 使用者做好的一顆按鈕，由左到右放在第一列。
fn add_pad(app: &mut App, x: u8, text: &str, function: Json) -> String {
    let pad = json!({ "text": text, "function": function, "x": x, "y": 0, "w": 1, "h": 1 });
    id(&app.run("pad.add", pad)).to_owned()
}

fn level(fader: &str, db: i32) -> Json {
    json!({ "type": "set", "items": [{ "faders": [fader], "db": db }] })
}

fn mute(fader: &str, until: &str) -> Json {
    json!({ "type": "set", "until": until, "items": [{ "faders": [fader], "mute": true }] })
}

/// `get_state` 列出的一顆按鈕或指令。
fn shown(ai: &mut Ai, list: &str, id: &str) -> Json {
    let state = ai.tool("get_state", json!({}));
    let mut entries = state[list].as_array().unwrap().iter();
    let entry = entries.find(|entry| entry["id"] == id);
    entry.unwrap_or_else(|| panic!("沒有 {id}")).clone()
}

#[test]
fn AI按下名稱相同的兩顆按鈕_只執行指定的那顆_亮著的再按一次恢復() {
    let world = World::new("ai-press");
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "control");
    let mut ai = Ai::start(&world, 20);
    let (system, music) = (app.fader("Matrix In 1", DAC), app.fader("Matrix In 2", DAC));
    let quiet = add_pad(&mut app, 0, "安靜", level(&system, -20));
    let silent = add_pad(&mut app, 1, "安靜", mute(&music, "press"));
    for (pad, x) in [(&quiet, 0), (&silent, 1)] {
        let entry = shown(&mut ai, "pads", pad);
        assert_eq!((&entry["text"], &entry["x"]), (&json!("安靜"), &json!(x)));
        assert_eq!(entry["user_only"], Json::Null);
    }

    assert_eq!(ai.tool("press", json!({ "pad": quiet }))["status"], "sent");
    app.until(|_| point(&world, "VAIO1.IN[1]", "ASIO32.OUT[1]").0 == -20.0);
    assert!(!point(&world, "VAIO2.IN[1]", "ASIO32.OUT[1]").1);

    for (lamp, muted) in [("on", true), ("off", false)] {
        assert_eq!(ai.tool("press", json!({ "pad": silent }))["status"], "sent");
        app.until(|_| point(&world, "VAIO2.IN[1]", "ASIO32.OUT[1]").1 == muted);
        assert_eq!(shown(&mut ai, "pads", &silent)["lamp"], lamp);
    }
    app.close();
}

#[test]
fn AI按多選一的按鈕_要指定選哪一項() {
    let world = World::new("ai-press-choose");
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "control");
    let mut ai = Ai::start(&world, 20);
    let system = app.fader("Matrix In 1", DAC);
    let choices = [("放鬆", -10), ("夜間", -30)]
        .map(|(name, db)| json!({ "name": name, "function": level(&system, db) }));
    let function = json!({ "type": "choose", "choices": choices });
    let pad = add_pad(&mut app, 0, "音量", function);
    assert_eq!(shown(&mut ai, "pads", &pad)["needs_at"], true);
    world.matrix_writes();

    for wrong in [json!({ "pad": pad }), json!({ "pad": pad, "at": [2] })] {
        let refused = ai.tool("press", wrong);
        assert!(refused["error"].is_string(), "{refused}");
    }
    assert_eq!(world.matrix_writes(), [""; 0]);

    let sent = ai.tool("press", json!({ "pad": pad, "at": [1] }));
    assert_eq!(sent["status"], "sent", "{sent}");
    app.until(|_| point(&world, "VAIO1.IN[1]", "ASIO32.OUT[1]").0 == -30.0);
    assert_eq!(shown(&mut ai, "pads", &pad)["current"], 1);
    app.close();
}

#[test]
fn 來源改名後_AI看到的來源清單和推桿都是新名稱() {
    let mut matrix = Matrix::default();
    matrix.levels.insert("VAIO3.IN[1]".to_owned(), -18.0);
    let world = World::with("ai-source-name", matrix);
    let mut app = world.open();
    app.until_ready(ROUTES);
    app.until_searched();
    allow(&mut app, "control");
    let mut ai = Ai::start(&world, 20);
    let state = ai.tool("get_state", json!({}));
    // 一個有推桿，一個沒有
    for (old, new) in [("Matrix In 1", "遊戲"), ("Matrix In 3", "通話")] {
        let source = named(&state["sources"], old);
        app.run("source.update", json!({ "id": id(&source), "name": new }));
    }

    let state = ai.tool("get_state", json!({}));
    let dac = named(&state["outputs"], DAC);
    let fader = named(&dac["faders"], "遊戲");
    assert_eq!(named(&state["sources"], "遊戲")["id"], fader["source"]);
    let active = ai.tool("find_active_sources", json!({ "seconds": 1 }));
    named(&active["sources"], "通話");
    app.close();
}

#[test]
fn 按住與要確認的按鈕和指令_AI連按兩次也不執行_並請使用者在視窗按() {
    let world = World::new("ai-press-refused");
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "ask");
    let mut ai = Ai::start(&world, 20);
    let is_clear = ai
        .instructions
        .contains("不論 user_only_reason 是什麼，都只能由使用者");
    assert!(is_clear, "{}", ai.instructions);
    let system = app.fader("Matrix In 1", DAC);
    let restart = format!("{MATRIX}/restart");
    let mut confirm = mute(&system, "press");
    confirm["confirm"] = true.into();
    let risky = json!({ "type": "command", "command": restart });
    let choices = json!([{ "name": "重啟", "function": risky }]);
    let choose = json!({ "type": "choose", "choices": choices });
    let run = json!({ "method": "function.run", "params": { "function": risky } });
    let hold = add_pad(&mut app, 0, "按住", mute(&system, "release"));
    let confirm = add_pad(&mut app, 1, "確認", confirm);
    let risky = add_pad(&mut app, 2, "重啟", risky);
    let choose = add_pad(&mut app, 3, "選單", choose);
    world.matrix_writes();

    for (list, id, reason) in [
        ("pads", &hold, "hold"),
        ("pads", &confirm, "confirm"),
        ("pads", &risky, "confirm"),
        ("commands", &restart, "confirm"),
    ] {
        let entry = shown(&mut ai, list, id);
        assert_eq!(entry["user_only"], true, "{id}");
        assert_eq!(entry["user_only_reason"], reason, "{id}");
    }
    let press = json!({ "method": "pad.press", "params": { "id": risky } });
    for (tool, arguments) in [
        ("press", json!({ "pad": hold })),
        ("press", json!({ "pad": confirm })),
        ("press", json!({ "pad": risky })),
        ("press", json!({ "pad": choose, "at": [0] })),
        ("press", json!({ "command": restart })),
        ("apply_changes", json!({ "ops": [run] })),
        ("apply_changes", json!({ "ops": [press] })),
    ] {
        for _ in 0..2 {
            let refused = ai.tool(tool, arguments.clone());
            let message = refused["message"].as_str().unwrap_or_default();
            assert!(refused["error"].is_string(), "{arguments} {refused}");
            assert!(message.contains("SoundFader 視窗"), "{arguments} {refused}");
        }
    }
    assert_eq!(world.matrix_writes(), [""; 0]);
    app.close();
}

#[test]
fn AI按按鈕_可控制以上才能按_不必等使用者同意() {
    let world = World::new("ai-press-access");
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("Matrix In 1", DAC);
    let pad = add_pad(&mut app, 0, "安靜", mute(&system, "press"));
    let is_muted = || point(&world, "VAIO1.IN[1]", "ASIO32.OUT[1]").1;

    allow(&mut app, "view");
    let mut ai = Ai::start(&world, 20);
    let refused = ai.tool("press", json!({ "pad": pad }));
    assert_eq!(refused["error"], "denied");
    let message = refused["message"].as_str().unwrap();
    assert!(message.contains("設定 → AI 工具"), "{message}");
    assert!(!is_muted());

    for (access, muted) in [("control", true), ("ask", false)] {
        allow(&mut app, access);
        let sent = ai.tool("press", json!({ "pad": pad }));
        assert_eq!(sent["status"], "sent", "{access}");
        app.until(|_| is_muted() == muted);
        assert!(proposals(&app.state).is_empty(), "{access}");
    }
    app.close();
}

#[test]
fn AI按不存在或軟體離線的按鈕_回報原因且恢復連線後不補做() {
    let world = World::new("ai-press-offline");
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "control");
    let mut ai = Ai::start(&world, 20);
    let system = app.fader("Matrix In 1", DAC);
    let pad = add_pad(&mut app, 0, "安靜", mute(&system, "stay"));
    let missing = ai.tool("press", json!({ "pad": "安靜" }));
    assert_eq!(missing["error"], "notFound");

    world.server.matrix().offline = true;
    app.until(|state| state["plugins"][MATRIX]["state"] == "offline");
    assert_eq!(shown(&mut ai, "pads", &pad)["can_operate"], false);
    assert_eq!(ai.tool("press", json!({ "pad": pad }))["error"], "offline");
    world.server.matrix().offline = false;
    app.until_ready(ROUTES);
    assert_eq!(shown(&mut ai, "pads", &pad)["can_operate"], Json::Null);
    assert!(!point(&world, "VAIO1.IN[1]", "ASIO32.OUT[1]").1);
    app.close();
}

#[test]
fn AI執行沒有風險的指令_一次一件且軟體跟著改變() {
    const DEMO: &str = "soundfader.demo";
    let world = World::new("ai-press-command");
    world.install("demo", "sf-test-ai-press.exe", &[]);
    *world.chosen.0.lock().unwrap() = Some(world.plugin("demo"));
    let mut app = world.open();
    app.until_ready(ROUTES);
    app.run("plugin.add", json!({}));
    app.run("plugin.enable", json!({ "id": DEMO }));
    let limit = format!("{DEMO}/limit");
    app.until(|state| state["commands"][&limit]["enabled"] == true);
    allow(&mut app, "control");
    let mut ai = Ai::start(&world, 20);
    // 有幾支推桿的上限固定是 0 dB
    let limited = |state: &Json| {
        let faders = entries(state, "faders").into_iter();
        let is_limited = |fader: &&Json| fader["plugin"] == DEMO && fader["range"]["max"] == 0.0;
        faders.filter(is_limited).count()
    };
    let before = limited(&app.state);

    for wrong in [json!({ "pad": "p1", "command": limit }), json!({})] {
        assert_eq!(ai.tool("press", wrong)["error"], "invalidParams");
    }
    let sent = ai.tool("press", json!({ "command": limit }));
    assert_eq!(sent["status"], "sent", "{sent}");
    app.until(|state| limited(state) > before);
    app.close();
}

#[test]
fn AI改動後_回覆改了什麼_識別碼與目前的值_復原時也是() {
    let world = World::new("ai-changes");
    let mut app = world.open();
    app.until_ready(ROUTES);
    app.run("settings.update", json!({ "language": "zh-TW" }));
    allow(&mut app, "ask");
    let mut ai = Ai::start(&world, 20);
    let system = app.fader("Matrix In 1", DAC);
    let level = json!({ "method": "fader.set", "params": { "id": system, "db": -20 } });
    let changed = |detail: &str| json!({ "change": "調整推桿「Matrix In 1 → Studio DAC ASIO」", "details": [detail] });
    let preview = ai.tool("preview_changes", json!({ "ops": [level] }));
    assert_eq!(preview["changes"], json!([changed("設為 -20 dB")]));

    let done = |detail: &str, db: f64| {
        let mut entry = changed(detail);
        entry["id"] = json!(system);
        entry["db"] = json!(db);
        entry["mute"] = json!(false);
        json!([entry])
    };
    let applied = ai.tool("apply_changes", json!({ "ops": [level] }));
    assert_eq!(applied["changes"], done("設為 -20 dB", -20.0));
    let undone = ai.tool("undo", json!({}));
    assert_eq!(undone["changes"], done("設為 0 dB", 0.0));

    let params = json!({ "text": "安靜", "function": mute(&system, "press") });
    let ops = json!({ "ops": [{ "method": "pad.add", "params": params }] });
    let apply = ai.begin_tool("apply_changes", ops);
    answer(&mut app, "accept");
    let added = ai.end_tool(apply)["changes"][0].clone();
    assert_eq!(added["change"], "新增按鈕「安靜」");
    assert_eq!(shown(&mut ai, "pads", id(&added))["text"], "安靜");
    app.close();
}

#[test]
fn AI要求的音量超過最大音量_回覆實際使用的值_調高上限要使用者同意() {
    let world = World::new("ai-max-volume");
    let mut app = world.open();
    app.until_ready(ROUTES);
    app.run("settings.update", json!({ "language": "zh-TW" }));
    allow(&mut app, "ask");
    let mut ai = Ai::start(&world, 20);
    let system = app.fader("Matrix In 1", DAC);
    let set = json!({ "ops": [{ "method": "fader.set", "params": { "id": system, "db": 40 } }] });
    let applied = ai.tool("apply_changes", set.clone());
    let change = &applied["changes"][0];
    assert_eq!(change["db"], 12.0);
    assert_eq!(change["details"], json!(["設為 12 dB"]));

    let raise = json!({ "method": "fader.update", "params": { "id": system, "maxDb": 30 } });
    let apply = ai.begin_tool("apply_changes", json!({ "ops": [raise] }));
    app.until(|state| proposals(state).len() == 1);
    assert_eq!(app.state["faders"][&system]["maxDb"], Json::Null);
    answer(&mut app, "accept");
    let applied = ai.end_tool(apply);
    assert_eq!(
        applied["changes"][0]["details"],
        json!(["最大音量改為 30 dB"])
    );
    // Matrix 最高 24
    let state = ai.tool("get_state", json!({}));
    let dac = named(&state["outputs"], DAC);
    let fader = named(&dac["faders"], "Matrix In 1");
    assert_eq!(fader["max_db"], 24.0, "{fader}");
    let applied = ai.tool("apply_changes", set);
    assert_eq!(applied["changes"][0]["db"], 24.0);
    app.close();
}

#[test]
fn AI修改來源的名稱_回覆原本的名稱與識別碼_復原時寫出恢復後的名稱() {
    let world = World::new("ai-rename-changes");
    let mut app = world.open();
    app.until_ready(ROUTES);
    app.run("settings.update", json!({ "language": "zh-TW" }));
    allow(&mut app, "ask");
    let mut ai = Ai::start(&world, 20);
    let source = named(&ai.tool("get_state", json!({}))["sources"], "Matrix In 1");
    let params = json!({ "id": source["id"], "name": "遊戲" });
    let ops = json!({ "ops": [{ "method": "source.update", "params": params }] });
    let changed = |from: &str, to: &str| json!([{ "change": format!("修改來源「{from}」"), "details": [format!("名稱：{to}")], "id": source["id"] }]);

    let apply = ai.begin_tool("apply_changes", ops);
    answer(&mut app, "accept");
    let applied = ai.end_tool(apply);
    assert_eq!(applied["changes"], changed("Matrix In 1", "遊戲"));
    let undo = ai.begin_tool("undo", json!({}));
    answer(&mut app, "accept");
    let undone = ai.end_tool(undo);
    assert_eq!(undone["changes"], changed("遊戲", "Matrix In 1"));
    app.close();
}

#[test]
fn AI修改每一項設定_四種語言都用設定頁上的名稱() {
    let world = World::new("ai-settings-names");
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "ask");
    let name = |en: &str, tw: &str| json!({ "en": en, "zh-TW": tw, "zh-CN": tw, "ja": tw });
    let direction = json!({
        "id": "direction", "name": name("Direction", "方向"), "type": "choice", "default": "vertical",
        "items": [
            { "id": "vertical", "name": name("Vertical", "直向") },
            { "id": "horizontal", "name": name("Horizontal", "橫向") },
        ],
    });
    let height = json!({
        "id": "height", "name": name("Height", "高度"), "type": "number", "min": 80, "max": 600,
        "default": 100, "auto": name("Fill the window", "填滿視窗高度"),
    });
    for (plugin, ability, item, title) in [
        (
            LAYOUTS,
            "layouts",
            "soundfader.layouts/tabs",
            name("Tabs", "分頁"),
        ),
        (
            "soundfader.styles",
            "styles",
            "soundfader.styles/knob",
            name("Knob", "旋鈕"),
        ),
    ] {
        let load = app.state["plugins"][plugin][ability]["load"].clone();
        let item = json!({ "id": item, "name": title, "options": [direction, height] });
        let report = json!({ "plugin": plugin, "ability": ability, "load": load, "items": [item] });
        app.run("page.module", report);
    }
    let look = json!({ "blur": 7, "dim": 33, "saturation": 44 });
    let change = json!({
        "language": "en", "startWithWindows": true, "startHidden": true, "closeToTray": false,
        "alwaysOnTop": true, "popup": "all", "aiMark": "tag", "updateMode": "onQuit",
        "betaUpdates": true, "logUsage": true,
        "layout": "soundfader.layouts/tabs", "flyout": "soundfader.layouts/tabs",
        "layoutOptions": { "soundfader.layouts/tabs": { "direction": "horizontal", "height": "auto" } },
        "widgets": { "soundfader.matrix/summary": false }, "widgetOptions": {},
        "background": {
            "source": "image", "layers": { "content": -50, "card": 5, "button": 10 }, "mica": look, "acrylic": look, "image": look,
            "place": { "fit": "contain", "zoom": 150, "x": 10, "y": 20 },
        },
        "sizes": { "sidebar": 320, "padRow": 60 },
        "accent": "#112233",
        "style": "soundfader.styles/knob",
        "styleOptions": { "soundfader.styles/knob": { "direction": "horizontal" } },
        "flyoutOptions": { "soundfader.layouts/tabs": { "height": "auto" } },
        "flyoutStyle": "soundfader.styles/knob",
        "flyoutStyleOptions": { "soundfader.styles/knob": { "direction": "horizontal" } },
        "soloButton": false, "step": 2, "fineStep": 0.2,
    });
    // 以後新增的設定也要有名稱
    every_field(&app.state["settings"], &change);
    let ops = json!({ "ops": [{ "method": "settings.update", "params": change }] });
    let mut ai = Ai::start(&world, 20);
    for language in ["zh-CN", "ja", "en", "zh-TW"] {
        app.run("settings.update", json!({ "language": language }));
        let preview = ai.tool("preview_changes", ops.clone());
        let change = &preview["changes"][0];
        for line in change["details"].as_array().unwrap() {
            let line = line.as_str().unwrap();
            let is_code = |pair: &[u8]| {
                pair[0].is_ascii_lowercase() && pair[1].is_ascii_uppercase()
                    || pair[0] == b'.' && pair[1].is_ascii_alphabetic()
            };
            assert!(
                !line.as_bytes().windows(2).any(is_code),
                "{language} {line}"
            );
        }
    }
    let preview = ai.tool("preview_changes", ops);
    assert_eq!(
        preview["changes"][0]["details"],
        json!([
            "輔助色：#112233",
            "AI 改動標示：只有標籤",
            "視窗保持在最上層：開",
            "壓克力 › 模糊度：7",
            "壓克力 › 壓暗：33",
            "壓克力 › 飽和度：44",
            "圖片 › 模糊度：7",
            "圖片 › 壓暗：33",
            "圖片 › 飽和度：44",
            "區塊深淺 › 按鈕：10",
            "區塊深淺 › 卡片：5",
            "區塊深淺 › 內容區：-50",
            "Mica › 模糊度：7",
            "Mica › 壓暗：33",
            "Mica › 飽和度：44",
            "顯示方式：完整顯示",
            "背景圖片位置 › X：10",
            "背景圖片位置 › Y：20",
            "縮放：150",
            "視窗背景：圖片",
            "接收測試版：開",
            "關閉時縮到系統匣：關",
            "按住 Shift 時每次調整：0.2",
            "系統匣小面板 › 排法：分頁",
            "系統匣小面板 › 分頁 › 高度：填滿視窗高度",
            "系統匣小面板 › 推桿樣式：旋鈕",
            "系統匣小面板 › 旋鈕 › 方向：橫向",
            "語言：English",
            "排法：分頁",
            "分頁 › 方向：橫向",
            "分頁 › 高度：填滿視窗高度",
            "記錄記憶體與 CPU 用量：開",
            "主動跳出：全部",
            "按鈕高度：60",
            "側欄寬度：320",
            "顯示獨奏按鈕 (S)：關",
            "開啟時隱藏到系統匣：開",
            "開機時自動啟動：開",
            "滾輪與方向鍵每次調整：2",
            "推桿樣式：旋鈕",
            "旋鈕 › 方向：橫向",
            "更新方式：結束時更新",
            "狀態列的小工具 › 取樣率與延遲：關",
        ])
    );
    app.close();
}

fn every_field(settings: &Json, change: &Json) {
    for (name, value) in settings.as_object().into_iter().flatten() {
        assert!(change.get(name).is_some(), "{name}");
        every_field(value, &change[name]);
    }
}

#[test]
fn 工具說明裡的按鈕範例_可以直接使用() {
    let world = World::new("ai-example-pad");
    let mut app = world.open();
    app.until_ready(ROUTES);
    app.run("settings.update", json!({ "language": "zh-TW" }));
    allow(&mut app, "ask");
    let mut ai = Ai::start(&world, 20);
    let tools = ai.request("tools/list", json!({}))["tools"].clone();
    let text = named(&tools, "apply_changes")["description"]
        .as_str()
        .unwrap()
        .to_owned();
    let (system, music) = (app.fader("Matrix In 1", DAC), app.fader("Matrix In 2", DAC));
    let example = text.split_once("pad.add ").unwrap().1;
    let example = example.replace("\"f1\"", &json!(system).to_string());
    let example = example.replace("\"f2\"", &json!(music).to_string());
    let mut read = serde_json::Deserializer::from_str(&example).into_iter::<Json>();
    let params = read.next().unwrap().unwrap();
    let preview = ai.tool(
        "preview_changes",
        json!({ "ops": [{ "method": "pad.add", "params": params }] }),
    );
    assert_eq!(
        preview["changes"][0]["details"],
        json!([
            "Matrix In 1 → Studio DAC ASIO 靜音",
            "Matrix In 2 → Studio DAC ASIO 設為 -30 dB",
            "再按一次恢復原狀",
        ]),
        "{preview}"
    );
    app.close();
}

#[test]
fn AI寫錯識別碼_說明該用哪一種() {
    let world = World::new("ai-wrong-id");
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "control");
    let mut ai = Ai::start(&world, 20);
    let dac = named(&ai.tool("get_state", json!({}))["outputs"], DAC);
    for (wrong, hint) in [
        (id(&dac), dac["master"].as_str().unwrap()),
        ("Matrix In 1", "get_state"),
    ] {
        let op = json!({ "method": "fader.set", "params": { "id": wrong, "db": -20 } });
        let refused = ai.tool("apply_changes", json!({ "ops": [op] }));
        assert_eq!(refused["error"], "notFound");
        let message = refused["message"].as_str().unwrap();
        assert!(message.contains(hint), "{message}");
    }
    app.close();
}

/// 要求的結果由插件決定，不能送出就說已經套用。
#[test]
fn 插件沒有回應時AI調整音量_回報沒有生效_重新啟動後仍是軟體的音量() {
    let world = World::new("ai-frozen");
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "control");
    let mut ai = Ai::start(&world, 20);
    let browser = app.fader("browser", "Speakers");
    let level =
        json!({ "ops": [{ "method": "fader.set", "params": { "id": browser, "db": -30 } }] });
    world.windows_event(&["freeze", "8000"]);
    thread::sleep(Duration::from_millis(200));
    let result = ai.tool("apply_changes", level.clone());
    assert_eq!(result["error"], "notApplied", "{result}");
    let failed = &result["failed"][0];
    assert_eq!(
        (&failed["op"], &failed["id"], &failed["error"]),
        (&json!(0), &json!(browser), &json!("offline"))
    );
    app.until(|state| state["plugins"][WINDOWS]["state"] == "restarting");
    app.until_ready(ROUTES);
    assert_eq!(app.state["faders"][&browser]["db"], 0.0);
    assert_eq!(world.windows_writes(), [""; 0]);

    assert_eq!(ai.tool("apply_changes", level)["status"], "applied");
    assert_eq!(world.windows_writes().len(), 1);
    app.close();
}

#[test]
fn AI一次調整兩支推桿而軟體限制其中一支_列出那一項與原因且其他的可以復原() {
    let matrix = Matrix {
        limited: true,
        ..Matrix::default()
    };
    let world = World::with("ai-limited", matrix);
    let mut app = world.open();
    app.until_ready(ROUTES);
    allow(&mut app, "control");
    app.run("settings.update", json!({ "language": "zh-TW" }));
    let mut ai = Ai::start(&world, 20);
    let (system, music) = (app.fader("Matrix In 1", DAC), app.fader("Matrix In 2", DAC));
    let set =
        |id: &str, db: i32| json!({ "method": "fader.set", "params": { "id": id, "db": db } });
    let ops = json!({ "ops": [set(&music, -20), set(&system, 6)] });
    let before = point(&world, "VAIO2.IN[1]", "ASIO32.OUT[1]").0;
    let result = ai.tool("apply_changes", ops);
    assert_eq!(result["error"], "notApplied", "{result}");
    let failed = result["failed"].as_array().unwrap();
    assert_eq!(failed.len(), 1, "{result}");
    assert_eq!(
        (&failed[0]["op"], &failed[0]["id"]),
        (&json!(1), &json!(system))
    );
    let message = failed[0]["message"].as_str().unwrap();
    assert!(message.contains("Matrix"), "{message}");
    assert_eq!(point(&world, "VAIO2.IN[1]", "ASIO32.OUT[1]").0, -20.0);

    assert_eq!(ai.tool("undo", json!({}))["status"], "undone");
    assert_eq!(point(&world, "VAIO2.IN[1]", "ASIO32.OUT[1]").0, before);
    app.close();
}
