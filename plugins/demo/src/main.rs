//! SoundFader 範例插件：示範群組、推桿、開關、選項、指令、電平、路由與提醒。
//!
//! 只使用 `sf-protocol`。`software` 是假的音訊軟體，寫自己的插件時換成真的軟體。

mod software;
mod window;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use sf_protocol::plugin::{self, Notifier, Plugin, Ticker};
use sf_protocol::{
    Catalog, Changed, CommandState, Configure, Connection, Icon, KnownRoute, Level, Meter,
    MeterItem, Notice, NoticeAction, NoticeButton, NoticeItem, RpcError, RunEvent, Scope, Set,
    State, StateItem, Status, Text, Watch, Withdraw,
};

use software::{MUSIC_ICON, MUSIC_OUTPUT, SAMPLE_RATE, Software, TALKBACK, WINDOW};

const METER_INTERVAL: Duration = Duration::from_millis(33);
const RESTART_TIME: Duration = Duration::from_millis(500);
const LIMITED: &str = "limited";

fn main() -> std::io::Result<()> {
    plugin::serve(Demo::start)
}

struct Demo {
    shared: Arc<Shared>,
    notifier: Notifier,
    meters: Ticker,
}

/// 回應要求與送出電平的兩個執行緒共用。
struct Shared(Mutex<DemoState>);

struct DemoState {
    software: Software,
    watch: Watch,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, DemoState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Demo {
    fn start(notifier: Notifier) -> Self {
        let software = Software::new();
        notifier.send(&status(Connection::Connected));
        notifier.send(&software.info());
        notifier.send(&Software::form());
        let shared = Arc::new(Shared(Mutex::new(DemoState {
            software,
            watch: Watch::default(),
        })));
        let meters = Ticker::new(METER_INTERVAL, {
            let (shared, notifier) = (shared.clone(), notifier.clone());
            let started = Instant::now();
            move |_beat| send_meters(&shared, &notifier, started.elapsed())
        });
        Self {
            shared,
            notifier,
            meters,
        }
    }

    fn send_state<'a>(&self, software: &Software, ids: impl IntoIterator<Item = &'a String>) {
        let items: Vec<_> = ids
            .into_iter()
            .filter_map(|id| {
                Some(StateItem {
                    id: id.clone(),
                    value: Some(software.value(id)?.clone()),
                    ..StateItem::default()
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
        let item = |source: &str| NoticeItem {
            title: Text::new(format!("source.{source}")),
            body: Some(Text::new("notice.limited.item").arg("max", max)),
            target: Some(Scope::Source { id: source.into() }),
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

    /// 對講：先回報狀態再回覆，按鈕才會馬上亮起。
    fn talk(&self, is_talking: bool) {
        let command = CommandState {
            id: TALKBACK.into(),
            lit: is_talking,
            text: is_talking.then(|| Text::new("command.talkback.on").into()),
            ..CommandState::default()
        };
        self.notifier.send(&State {
            commands: vec![command],
            ..State::default()
        });
    }

    fn restart(&self) {
        self.notifier.send(&status(Connection::Restarting));
        // 不能在這裡等：返回前插件無法處理其他要求
        let notifier = self.notifier.clone();
        thread::spawn(move || {
            thread::sleep(RESTART_TIME);
            notifier.send(&status(Connection::Connected));
        });
    }
}

impl Plugin for Demo {
    fn list(&mut self, known: Vec<KnownRoute>) -> Catalog {
        self.shared.lock().software.catalog(&known)
    }

    fn watch(&mut self, watch: Watch) {
        let mut state = self.shared.lock();
        state.watch = watch;
        self.send_state(&state.software, &state.watch.items);
        self.meters.set_running(!state.watch.meters.is_empty());
    }

    fn set(&mut self, Set { batch, items }: Set) {
        let mut state = self.shared.lock();
        // 每個項目都要回答一次，做不到時附上原因
        let answers: Vec<StateItem> = items
            .into_iter()
            .map(|item| {
                let id = item.id.clone();
                let reason = state.software.set(item).err();
                StateItem {
                    value: state.software.value(&id).cloned(),
                    reason,
                    batch: Some(batch),
                    id,
                    ..StateItem::default()
                }
            })
            .collect();
        let is_set = |id: &str| {
            let mut answers = answers.iter();
            answers.any(|item| item.id == id && item.reason.is_none())
        };
        let (is_moved, is_new_rate) = (is_set(MUSIC_OUTPUT), is_set(SAMPLE_RATE));
        self.notifier.send(&State {
            items: answers,
            ..State::default()
        });
        // 推桿換了群組，SoundFader 要重新取得清單
        if is_moved {
            self.notifier.send(&Changed {});
        }
        if is_new_rate {
            self.notifier.send(&state.software.info());
        }
    }

    fn run(&mut self, command: &str, event: RunEvent) -> plugin::Result<()> {
        match command {
            "limit" => self.limit(true),
            "unlimit" => self.limit(false),
            "restart" => self.restart(),
            TALKBACK => self.talk(event == RunEvent::Start),
            WINDOW => window::open(),
            _ => {
                return Err(RpcError::invalid_params(format!(
                    "unknown command {command}"
                )));
            }
        }
        Ok(())
    }

    fn configure(&mut self, Configure { values, .. }: Configure) -> plugin::Result<()> {
        let mut state = self.shared.lock();
        state
            .software
            .configure(&values)
            .map_err(|reason| RpcError::failed("invalid settings", reason))?;
        self.notifier.send(&state.software.info());
        Ok(())
    }

    fn icon(&mut self, id: &str) -> plugin::Result<Icon> {
        match id {
            MUSIC_ICON => Ok(Icon::svg(include_str!("../icons/music.svg"))),
            _ => Err(RpcError::invalid_params(format!("unknown icon {id}"))),
        }
    }
}

fn status(connection: Connection) -> Status {
    Status {
        connection,
        reason: None,
    }
}

/// 送出一次電平；剛好已經取消時不送。
fn send_meters(shared: &Shared, notifier: &Notifier, elapsed: Duration) {
    let state = shared.lock();
    if state.watch.meters.is_empty() {
        return;
    }
    let items = state
        .watch
        .meters
        .iter()
        .filter_map(|id| {
            Some(MeterItem {
                id: id.clone(),
                value: state.software.level(id, elapsed.as_secs_f64())?,
            })
        })
        .collect();
    // 持有鎖時送出，SoundFader 取消後才不會又多收到一次
    notifier.send(&Meter { items });
}
