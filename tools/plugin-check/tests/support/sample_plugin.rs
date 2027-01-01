//! 檢查工具的測試對象：`recorder` 正確並記下每次設定，`stubborn` 沒有照設定改變又不說原因，`faulty` 故意做錯每一項。

use std::fs::OpenOptions;
use std::io::Write;

use sf_protocol::plugin::{self, Notifier, Plugin};
use sf_protocol::{
    Availability, Catalog, Choice, ChoiceItem, ChoiceState, Configure, Connection, Db, Fader,
    Field, FieldGroup, FieldKind, Form, Group, Icon, ItemState, KnownRoute, Meter, MeterItem,
    Notice, NoticeAction, NoticeButton, Range, RpcError, RunEvent, Scope, Set, SetItem,
    SettingValues, Source, State, StateItem, Status, Text, Usability, Value, Watch,
};

fn main() -> std::io::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("recorder") => plugin::serve(|notifier| Recorder::start(notifier, false)),
        Some("stubborn") => plugin::serve(|notifier| Recorder::start(notifier, true)),
        Some("faulty") => plugin::serve(Faulty::start),
        mode => panic!("不認得的模式 {mode:?}"),
    }
}

fn connected(notifier: &Notifier) {
    notifier.send(&Status {
        connection: Connection::Connected,
        ..Status::default()
    });
}

fn send_state(notifier: &Notifier, id: &str, value: Value) {
    send_item(
        notifier,
        StateItem {
            id: id.into(),
            value: Some(value),
            ..StateItem::default()
        },
    );
}

fn send_item(notifier: &Notifier, item: StateItem) {
    notifier.send(&State {
        items: vec![item],
        ..State::default()
    });
}

fn group(id: &str) -> Group {
    Group {
        id: id.into(),
        name: "群組".into(),
        ..Group::default()
    }
}

/// 一支推桿，把收到的每次設定寫進插件資料夾的 `sets.txt`。
struct Recorder {
    notifier: Notifier,
    volume: Value,
    mute: Value,
    is_stubborn: bool,
}

impl Recorder {
    fn start(notifier: Notifier, is_stubborn: bool) -> Self {
        connected(&notifier);
        Self {
            is_stubborn,
            notifier,
            volume: Value::Level(Db(-10.0)),
            mute: Value::Switch(false),
        }
    }
}

impl Plugin for Recorder {
    fn list(&mut self, _: Vec<KnownRoute>) -> Catalog {
        Catalog {
            // 不在的裝置沒有值可以回報，不算沒有回報
            groups: vec![
                group("group"),
                Group {
                    availability: Availability::Absent,
                    ..group("gone")
                },
            ],
            sources: vec![Source {
                id: "source".into(),
                name: "來源".into(),
                ..Source::default()
            }],
            faders: vec![
                Fader {
                    id: "fader".into(),
                    group: "group".into(),
                    source: Some("source".into()),
                    volumes: vec!["volume".into()],
                    mutes: vec!["mute".into()],
                    ..Fader::default()
                },
                Fader {
                    id: "lost".into(),
                    group: "gone".into(),
                    source: Some("source".into()),
                    volumes: vec!["lost.volume".into()],
                    ..Fader::default()
                },
            ],
            ..Catalog::default()
        }
    }

    fn watch(&mut self, _: Watch) {
        send_state(&self.notifier, "volume", self.volume.clone());
        send_state(&self.notifier, "mute", self.mute.clone());
    }

    fn set(&mut self, Set { batch, items }: Set) {
        for SetItem { id, value, .. } in items {
            let current = match id.as_str() {
                "volume" => &mut self.volume,
                "mute" => &mut self.mute,
                _ => {
                    let answer = StateItem {
                        id,
                        reason: Some(Text::new("unknown")),
                        batch: Some(batch),
                        ..StateItem::default()
                    };
                    send_item(&self.notifier, answer);
                    continue;
                }
            };
            OpenOptions::new()
                .create(true)
                .append(true)
                .open("sets.txt")
                .and_then(|mut file| writeln!(file, "{id} {value:?}"))
                .expect("寫入 sets.txt");
            if !self.is_stubborn {
                *current = value;
            }
            let answer = StateItem {
                id,
                value: Some(current.clone()),
                batch: Some(batch),
                ..StateItem::default()
            };
            send_item(&self.notifier, answer);
        }
    }
}

struct Faulty {
    notifier: Notifier,
}

impl Faulty {
    fn start(notifier: Notifier) -> Self {
        println!("除錯文字");
        connected(&notifier);
        let button = NoticeButton {
            label: Text::new("missing.button"),
            action: NoticeAction::Command {
                id: "nothing".into(),
            },
            primary: true,
        };
        notifier.send(&Notice {
            id: "notice".into(),
            title: Text::new("known"),
            buttons: vec![button.clone(), button.clone(), button],
            scope: Scope::Fader {
                id: "nowhere".into(),
            },
            ..Notice::default()
        });
        let number = Field {
            id: "number".into(),
            name: Text::new("missing.field").into(),
            note: None,
            when: SettingValues::default(),
            kind: FieldKind::Number {
                default: 9.0.into(),
                min: 0.0,
                max: 1.0,
                step: 1.0,
                unit: None,
                auto: None,
            },
        };
        let split = Field {
            id: "split".into(),
            kind: FieldKind::Split {
                size: 2,
                auto: Some("2,1".into()),
            },
            ..number.clone()
        };
        notifier.send(&Form {
            groups: vec![FieldGroup {
                button: Some("設定".into()),
                fields: vec![number.clone(), number, split],
                ..FieldGroup::default()
            }],
            window: None,
        });
        std::thread::spawn({
            let notifier = notifier.clone();
            move || {
                loop {
                    notifier.send(&Meter {
                        items: vec![MeterItem {
                            id: "meter".into(),
                            value: Db::SILENCE,
                        }],
                    });
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        });
        Self { notifier }
    }
}

impl Plugin for Faulty {
    fn list(&mut self, _: Vec<KnownRoute>) -> Catalog {
        Catalog {
            groups: vec![
                Group {
                    icon: Some("broken".into()),
                    ..group("same")
                },
                group("same"),
            ],
            faders: vec![
                Fader {
                    id: "lost".into(),
                    group: "nowhere".into(),
                    source: Some("gone".into()),
                    range: Range {
                        min: Db(0.0),
                        max: Db(0.0),
                    },
                    volumes: vec!["unreported".into(), "wrong-type".into()],
                    ..Fader::default()
                },
                Fader {
                    id: "empty".into(),
                    group: "same".into(),
                    source: Some("source".into()),
                    meters: vec!["wrong-type".into()],
                    ..Fader::default()
                },
                Fader {
                    id: "total".into(),
                    group: "same".into(),
                    ..Fader::default()
                },
                Fader {
                    id: "total-again".into(),
                    group: "same".into(),
                    ..Fader::default()
                },
            ],
            sources: vec![
                Source {
                    id: "source".into(),
                    meters: vec!["source".into()],
                    ..Source::default()
                },
                Source {
                    id: "input".into(),
                    routable: true,
                    ..Source::default()
                },
            ],
            options: vec![
                Choice {
                    id: "option".into(),
                    scope: Scope::Group {
                        id: "nowhere".into(),
                    },
                    main: true,
                    ..Choice::default()
                },
                Choice {
                    id: "always".into(),
                    items: ["a", "b"]
                        .map(|id| ChoiceItem {
                            id: id.into(),
                            group: Some("same-group".into()),
                            hidden: true,
                            ..ChoiceItem::default()
                        })
                        .to_vec(),
                    ..Choice::default()
                },
            ],
            ..Catalog::default()
        }
    }

    fn watch(&mut self, _: Watch) {
        send_state(&self.notifier, "wrong-type", Value::Switch(true));
        for item in ["b", "lost"] {
            self.notifier.send(&State {
                choices: vec![ChoiceState {
                    within: "always".into(),
                    item: item.into(),
                    state: ItemState {
                        state: Usability::NeedsAction,
                        label: Some(Text::new("missing.mark").into()),
                        command: Some("gone".into()),
                        ..ItemState::default()
                    },
                }],
                ..State::default()
            });
        }
    }

    fn set(&mut self, _: Set) {}

    fn run(&mut self, _: &str, _: RunEvent) -> plugin::Result<()> {
        Ok(())
    }

    fn configure(&mut self, _: Configure) -> plugin::Result<()> {
        Err(RpcError::invalid_params("no"))
    }

    fn icon(&mut self, _: &str) -> plugin::Result<Icon> {
        Ok(Icon::png(b"not a png"))
    }

    fn shutdown(&mut self) {
        loop {
            std::thread::park();
        }
    }
}
