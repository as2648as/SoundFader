//! 執行中的插件，以及到目前為止收到的內容。

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use sf_host::{End, Plugin, PluginEvent, PluginEvents, PluginMessage};
use sf_protocol::{
    ChoiceState, Db, Form, Info, Label, Notice, Set, SetItem, StateItem, Status, Text, Value,
};
use tokio::sync::watch;
use tokio::time::timeout;

#[derive(Default)]
pub struct Observed {
    pub running: bool,
    pub end: Option<End>,
    pub status: Option<Status>,
    pub info: Info,
    pub form: Form,
    /// 每個項目最後的值
    pub values: HashMap<String, Value>,
    /// 每個項目最後一次對設定的回答
    pub answers: HashMap<String, StateItem>,
    /// 說過的項目狀態，恢復可以用的也保留下來檢查
    pub choices: Vec<ChoiceState>,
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
                    self.choices.extend(state.choices);
                    for item in state.items {
                        self.texts.extend(item.reason.clone());
                        if let Some(Label::Text(text)) = &item.display {
                            self.texts.push(text.clone());
                        }
                        if let Some(value) = &item.value {
                            self.values.insert(item.id.clone(), value.clone());
                        }
                        if item.batch.is_some() {
                            self.answers.insert(item.id.clone(), item);
                        }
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
        self.values.get(id)
    }
}

pub struct Session {
    pub plugin: Plugin,
    pub observed: watch::Receiver<Observed>,
    pub wait: Duration,
    /// 最後一次設定的編號
    batch: u64,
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
            batch: 0,
        }
    }

    /// 等到條件成立；時限內沒有成立，或插件已經結束時回傳 `false`。
    pub async fn wait_until(&mut self, condition: impl FnMut(&Observed) -> bool) -> bool {
        matches!(
            timeout(self.wait, self.observed.wait_for(condition)).await,
            Ok(Ok(_))
        )
    }

    /// 設定一個項目，並等插件回答。
    pub async fn ask(&mut self, id: &str, value: &Value) -> Result<StateItem, String> {
        self.batch += 1;
        let batch = self.batch;
        let request = Set {
            batch,
            items: vec![SetItem {
                id: id.to_owned(),
                value: value.clone(),
                create: false,
            }],
        };
        self.plugin
            .request(&request)
            .await
            .map_err(|error| format!("設定「{id}」：{error}"))?;
        let is_answer = |observed: &Observed| {
            let answer = observed.answers.get(id);
            answer.is_some_and(|answer| answer.batch == Some(batch))
        };
        if !self.wait_until(is_answer).await {
            return Err(format!("設定「{id}」後沒有用 state 回答 batch {batch}"));
        }
        Ok(self.observed.borrow().answers[id].clone())
    }

    /// 設定一個項目，並確認插件回答的值。
    pub async fn set(&mut self, id: &str, value: &Value) -> Result<(), String> {
        let before = self.observed.borrow().value(id).cloned();
        let answer = self.ask(id, value).await?;
        if answer.reason.is_some() {
            return Err(format!("設定「{id}」為 {value:?} 沒有成功"));
        }
        let Some(now) = answer.value else {
            return Err(format!("設定「{id}」的回答沒有值，也沒有原因"));
        };
        if is_close(&now, value) {
            Ok(())
        } else if Some(&now) == before.as_ref() {
            // 沒有原因時 SoundFader 會當成軟體的刻度，使用者不會知道沒有成功
            Err(format!(
                "設定「{id}」為 {value:?} 後仍是 {now:?}，沒有附上原因"
            ))
        } else if matches!(now, Value::Level(_)) {
            Ok(())
        } else {
            Err(format!("設定「{id}」為 {value:?}，但回答 {now:?}"))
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
