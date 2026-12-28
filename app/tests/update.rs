//! 更新時主程式的流程。網路與安裝檔都是假的，不會真的安裝。
#![allow(non_snake_case)]

mod support;

use std::fs;
use std::sync::{Arc, Mutex};

use serde_json::{Value as Json, json};
use sf_api::{Release, UpdateProblem, UpdateSetup};
use soundfader_app::update::{Updater, Work};
use support::*;

const ROUTES: usize = 2;
const DAC: &str = "Studio DAC ASIO";

/// 發布了 1.1.0。
struct FakeUpdater {
    current: &'static str,
    /// `None` 是一直下載不完
    download: Option<Result<(), UpdateProblem>>,
    /// 要求重新啟動的次數
    restarts: Mutex<usize>,
}

impl FakeUpdater {
    fn new(current: &'static str, download: Option<Result<(), UpdateProblem>>) -> Arc<Self> {
        Arc::new(Self {
            current,
            download,
            restarts: Mutex::default(),
        })
    }
}

impl Updater for FakeUpdater {
    fn setup(&self) -> UpdateSetup {
        UpdateSetup {
            version: self.current.to_owned(),
            can_install: true,
            automatic: false,
        }
    }

    fn check(&self) -> Work<Option<Release>> {
        Box::pin(async {
            Ok(Some(Release {
                version: "1.1.0".to_owned(),
                notes: String::new(),
            }))
        })
    }

    fn download(&self, progress: Box<dyn Fn(u8) + Send + Sync>) -> Work<()> {
        let download = self.download;
        Box::pin(async move {
            progress(50);
            match download {
                Some(result) => result,
                None => std::future::pending().await,
            }
        })
    }

    fn restart(&self, _quiet: bool) {
        *self.restarts.lock().unwrap() += 1;
    }

    fn open_page(&self) {}
}

fn is_muted(world: &World, input: &str) -> bool {
    let matrix = world.server.matrix();
    matrix.point(&format!("{input}.IN[1]"), "ASIO32.OUT[1]").1
}

fn message(app: &App, kind: &str) -> Option<Json> {
    let messages = entries(&app.state, "messages");
    let found = messages.into_iter().find(|message| message["kind"] == kind);
    found.cloned()
}

#[test]
fn 更新_還原獨奏並存檔後才安裝_重開後版面與音量不變() {
    let mut world = World::new("update");
    let updater = FakeUpdater::new("1.0.0", Some(Ok(())));
    world.updater = Some(updater.clone());
    let mut app = world.open();
    app.until_ready(ROUTES);
    let system = app.fader("VAIO1.IN", DAC);
    app.run("fader.set", json!({ "id": system, "db": -9 }));
    app.run("fader.solo", json!({ "id": system, "solo": true }));
    app.until(|_| is_muted(&world, "VAIO2"));

    app.run("update.check", json!({}));
    app.until(|state| state["update"]["state"] == "available");
    app.run("update.install", json!({}));
    app.until(|state| state["update"]["state"] == "installing");
    assert_eq!(*updater.restarts.lock().unwrap(), 1);
    assert!(is_muted(&world, "VAIO2"), "結束之前都照常運作");

    // 主程式收到要求後，走和平常相同的結束流程
    assert!(app.close());
    assert!(!is_muted(&world, "VAIO2"));
    let settings = fs::read(world.dir.join("data/settings.json")).unwrap();
    let settings: Json = serde_json::from_slice(&settings).unwrap();
    assert_eq!(settings["updates"]["installing"], "1.1.0");
    world.matrix_writes();

    world.updater = Some(FakeUpdater::new("1.1.0", None));
    let mut app = world.open();
    app.until_ready(ROUTES);
    app.watch_meters();
    app.frames(30);
    assert!(message(&app, "update.done").is_some());
    assert_eq!(app.state["faders"][&system]["db"], -9.0);
    assert!(!app.close());
    assert_eq!(world.matrix_writes(), [""; 0]);
}

#[test]
fn 簽章不符_不安裝並繼續使用目前的版本() {
    let mut world = World::new("update-invalid");
    let updater = FakeUpdater::new("1.0.0", Some(Err(UpdateProblem::Invalid)));
    world.updater = Some(updater.clone());
    let mut app = world.open();
    app.until_ready(ROUTES);
    app.run("update.check", json!({}));
    app.until(|state| state["update"]["state"] == "available");
    app.run("update.install", json!({}));
    app.until(|state| {
        let mut messages = entries(state, "messages").into_iter();
        messages.any(|message| message["kind"] == "update.failed")
    });
    let failed = message(&app, "update.failed").unwrap();
    assert_eq!(failed["body"]["key"], "update.invalid");

    let system = app.fader("VAIO1.IN", DAC);
    app.run("fader.set", json!({ "id": system, "db": -9 }));
    app.until(|state| state["faders"][&system]["db"] == -9.0);
    assert_eq!(*updater.restarts.lock().unwrap(), 0);
    assert!(!app.close());
}

#[test]
fn 下載到一半時結束_直接結束不安裝() {
    let mut world = World::new("update-quit");
    world.updater = Some(FakeUpdater::new("1.0.0", None));
    let mut app = world.open();
    app.run("update.mode", json!({ "mode": "onQuit" }));
    app.run("update.check", json!({}));
    app.until(|state| state["update"]["state"] == "available");
    app.run("update.install", json!({}));
    app.until(|state| state["update"]["percent"] == 50);
    assert!(!app.close());
}
