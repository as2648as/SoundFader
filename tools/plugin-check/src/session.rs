//! 執行中的插件，以及到目前為止收到的內容。

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use sf_host::{End, Plugin, PluginEvent, PluginEvents, PluginMessage};
use sf_protocol::{Db, Form, Info, Label, Notice, Set, SetItem, Status, Text, Value};
use tokio::sync::watch;
use tokio::time::timeout;

#[derive(Default)]
pub struct Observed {
    pub running: bool,
    pub end: Option<End>,
    pub status: Option<Status>,
    pub info: Info,
    pub form: Form,
    /// 每個項目最後的值，以及回報過幾次
    pub values: HashMap<String, (Value, usize)>,
    pub meters: HashMap<String, Db>,
    pub meter_messages: usize,
    /// 出現過的提醒，收回的也保留下來檢查
    pub notices: BTreeMap<String, Notice>,
    /// 隨著狀態送來、要顯示給使用者的文字
    pub texts: Vec<Text>,
    pub skipped: Vec<String>,
}

impl Observed {
    fn apply(&mut self, event: PluginEvent) {
        match event {
            PluginEvent::Running { .. } => self.running = true,
            PluginEvent::Skipped { reason } => self.skipped.push(reason),
            PluginEvent::Ended(end) => self.end = Some(end),
            PluginEvent::Message(message) => match message {
                PluginMessage::State(state) => {
                    for item in state.items {
                        self.texts.extend(item.reason);
                        if let Some(Label::Text(text)) = item.display {
                            self.texts.push(text);
                        }
                        let count = self.count(&item.id) + 1;
                        self.values.insert(item.id, (item.value, count));
                    }
                }
                PluginMessage::Meter(meter) => {
                    self.meter_messages += 1;
                    self.meters
                        .extend(meter.items.into_iter().map(|item| (item.id, item.value)));
                }
                PluginMessage::Status(status) => {
                    self.texts.extend(status.reason.clone());
                    self.status = Some(status);
                }
                PluginMessage::Info(info) => self.info = info,
                PluginMessage::Form(form) => self.form = form,
                PluginMessage::Notice(notice) => {
                    self.notices.insert(notice.id.clone(), notice);
                }
                PluginMessage::Changed | PluginMessage::Withdraw(_) => {}
            },
            PluginEvent::Starting | PluginEvent::Restarting { .. } => {}
        }
    }

    pub fn value(&self, id: &str) -> Option<&Value> {
        self.values.get(id).map(|(value, _)| value)
    }

    pub fn count(&self, id: &str) -> usize {
        self.values.get(id).map_or(0, |(_, count)| *count)
    }
}

pub struct Session {
    pub plugin: Plugin,
    pub observed: watch::Receiver<Observed>,
    pub wait: Duration,
}

impl Session {
    pub fn new(plugin: Plugin, mut events: PluginEvents, wait: Duration) -> Self {
        let (sender, observed) = watch::channel(Observed::default());
        tokio::spawn(async move {
            while let Some(event) = events.recv().await {
                sender.send_modify(|observed| observed.apply(event));
            }
        });
        Self {
            plugin,
            observed,
            wait,
        }
    }

    /// 等到條件成立；時限內沒有成立，或插件已經結束時回傳 `false`。
    pub async fn wait_until(&mut self, condition: impl FnMut(&Observed) -> bool) -> bool {
        matches!(
            timeout(self.wait, self.observed.wait_for(condition)).await,
            Ok(Ok(_))
        )
    }

    /// 設定一個項目，並等插件回報符合的值。
    pub async fn set(&mut self, id: &str, value: &Value) -> Result<(), String> {
        let before = self.observed.borrow().count(id);
        let request = Set {
            items: vec![SetItem {
                id: id.to_owned(),
                value: value.clone(),
                create: false,
            }],
        };
        let result = self
            .plugin
            .request(&request)
            .await
            .map_err(|error| format!("設定「{id}」：{error}"))?;
        if result.sent != 1 || !result.failed.is_empty() {
            return Err(format!("設定「{id}」為 {value:?} 沒有成功"));
        }
        let reported = self
            .wait_until(|observed| {
                observed.count(id) > before
                    && observed.value(id).is_some_and(|now| is_close(now, value))
            })
            .await;
        if reported {
            Ok(())
        } else if self.observed.borrow().count(id) == before {
            Err(format!("設定「{id}」後沒有用 state 回報"))
        } else {
            let observed = self.observed.borrow();
            Err(format!(
                "設定「{id}」為 {value:?}，但回報 {:?}",
                observed.value(id)
            ))
        }
    }
}

/// 有些軟體的音量不是連續的，容許少量誤差。
fn is_close(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Level(a), Value::Level(b)) => a == b || (a.0 - b.0).abs() <= 0.5,
        _ => a == b,
    }
}
