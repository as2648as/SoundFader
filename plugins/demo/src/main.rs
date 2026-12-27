//! SoundFader 範例插件：示範群組、推桿、開關、選項、指令、電平、路由與提醒。
//!
//! 只使用 `sf-protocol`。`software` 是假的音訊軟體，寫自己的插件時換成真的軟體。

mod software;

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use sf_protocol::plugin::{self, Notifier, Plugin};
use sf_protocol::{
    Catalog, Changed, Connection, Icon, Level, Meter, MeterItem, Notice, NoticeAction,
    NoticeButton, NoticeItem, Resolve, Resolved, RpcError, Scope, SetFailure, SetItem, State,
    StateItem, Status, Text, Watch, Withdraw,
};

use software::{MUSIC_ICON, MUSIC_OUTPUT, SAMPLE_RATE, Software};

const METER_INTERVAL: Duration = Duration::from_millis(33);
const RESTART_TIME: Duration = Duration::from_millis(500);
const LIMITED: &str = "limited";

fn main() -> std::io::Result<()> {
    plugin::serve(Demo::start)
}

struct Demo {
    shared: Arc<Shared>,
    notifier: Notifier,
}

/// 回應要求與送出電平的兩個執行緒共用。
struct Shared {
    state: Mutex<DemoState>,
    watch_changed: Condvar,
}

struct DemoState {
    software: Software,
    watch: Watch,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, DemoState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Demo {
    fn start(notifier: Notifier) -> Self {
        let software = Software::new();
        notifier.send(&status(Connection::Connected, &software));
        let shared = Arc::new(Shared {
            state: Mutex::new(DemoState {
                software,
                watch: Watch::default(),
            }),
            watch_changed: Condvar::new(),
        });
        thread::spawn({
            let (shared, notifier) = (shared.clone(), notifier.clone());
            move || send_meters(&shared, &notifier)
        });
        Self { shared, notifier }
    }

    fn send_state<'a>(&self, software: &Software, ids: impl IntoIterator<Item = &'a String>) {
        let items: Vec<_> = ids
            .into_iter()
            .filter_map(|id| {
                Some(StateItem {
                    id: id.clone(),
                    value: software.value(id)?.clone(),
                    reason: None,
                })
            })
            .collect();
        if !items.is_empty() {
            self.notifier.send(&State {
                items,
                ..State::default()
            });
        }
    }

    fn limit(&self, limited: bool) {
        let mut state = self.shared.lock();
        let lowered = state.software.limit(limited);
        // 推桿的上限寫在清單裡
        self.notifier.send(&Changed {});
        let watched = lowered.iter().filter(|id| state.watch.items.contains(id));
        self.send_state(&state.software, watched);
        if !limited {
            self.notifier.send(&Withdraw { id: LIMITED.into() });
            return;
        }

        let max = state.software.max_volume().0;
        let item = |fader: &str| NoticeItem {
            title: Text::new(format!("fader.{fader}")),
            body: Some(Text::new("notice.limited.item").arg("max", max)),
            target: Some(Scope::Fader { id: fader.into() }),
        };
        self.notifier.send(&Notice {
            id: LIMITED.into(),
            level: Level::Warning,
            title: Text::new("notice.limited.title"),
            items: vec![item("music"), item("microphone")],
            buttons: vec![NoticeButton {
                label: Text::new("command.unlimit"),
                action: NoticeAction::Command {
                    id: "unlimit".into(),
                },
                primary: true,
            }],
            ..Notice::default()
        });
    }

    fn restart(&self) {
        let restarting = status(Connection::Restarting, &self.shared.lock().software);
        self.notifier.send(&restarting);
        // 不能在這裡等：返回前插件無法處理其他要求
        let (shared, notifier) = (self.shared.clone(), self.notifier.clone());
        thread::spawn(move || {
            thread::sleep(RESTART_TIME);
            notifier.send(&status(Connection::Connected, &shared.lock().software));
        });
    }
}

impl Plugin for Demo {
    fn list(&mut self) -> Catalog {
        self.shared.lock().software.catalog()
    }

    fn watch(&mut self, watch: Watch) {
        let mut state = self.shared.lock();
        state.watch = watch;
        self.send_state(&state.software, &state.watch.items);
        self.shared.watch_changed.notify_one();
    }

    fn set(&mut self, items: Vec<SetItem>) -> Vec<SetFailure> {
        let mut state = self.shared.lock();
        let mut done = Vec::new();
        let mut failed = Vec::new();
        for item in items {
            let id = item.id.clone();
            match state.software.set(item) {
                Ok(()) => done.push(id),
                Err(reason) => failed.push(SetFailure {
                    id,
                    reason: Some(reason),
                }),
            }
        }
        self.send_state(&state.software, &done);
        // 推桿換了群組，SoundFader 要重新取得清單
        if done.iter().any(|id| id == MUSIC_OUTPUT) {
            self.notifier.send(&Changed {});
        }
        if done.iter().any(|id| id == SAMPLE_RATE) {
            self.notifier
                .send(&status(Connection::Connected, &state.software));
        }
        failed
    }

    fn run(&mut self, command: &str) -> plugin::Result<()> {
        match command {
            "limit" => self.limit(true),
            "unlimit" => self.limit(false),
            "restart" => self.restart(),
            _ => {
                return Err(RpcError::invalid_params(format!(
                    "unknown command {command}"
                )));
            }
        }
        Ok(())
    }

    fn resolve(&mut self, route: Resolve) -> plugin::Result<Resolved> {
        if (route.source.as_str(), route.group.as_str()) != ("guitar", "stream") {
            return Err(RpcError::invalid_params("unknown source or group"));
        }
        let (fader, missing) = self.shared.lock().software.guitar_route();
        Ok(Resolved { fader, missing })
    }

    fn icon(&mut self, id: &str) -> plugin::Result<Icon> {
        match id {
            MUSIC_ICON => Ok(Icon::svg(include_str!("../icons/music.svg"))),
            _ => Err(RpcError::invalid_params(format!("unknown icon {id}"))),
        }
    }
}

fn status(connection: Connection, software: &Software) -> Status {
    Status {
        connection,
        reason: None,
        sample_rate: software.sample_rate(),
        buffer_size: Some(64),
    }
}

/// 持續送出電平；沒有要顯示的電平時完全停下來。
fn send_meters(shared: &Shared, notifier: &Notifier) {
    let started = Instant::now();
    loop {
        let state = shared
            .watch_changed
            .wait_while(shared.lock(), |state| state.watch.meters.is_empty())
            .unwrap_or_else(PoisonError::into_inner);
        let seconds = started.elapsed().as_secs_f64();
        let items = state
            .watch
            .meters
            .iter()
            .filter_map(|id| {
                Some(MeterItem {
                    id: id.clone(),
                    value: state.software.level(id, seconds)?,
                })
            })
            .collect();
        // 持有鎖時送出，SoundFader 取消後才不會又多收到一次
        notifier.send(&Meter { items });
        drop(state);
        thread::sleep(METER_INTERVAL);
    }
}
