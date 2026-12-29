//! 裝置回到 Windows 後，判斷要不要重啟 Matrix 的音訊。
//!
//! 裝置消失再回來時，例如螢幕關閉後重新亮起，Matrix 不會自己恢復使用它，要重啟音訊才會。

use std::collections::BTreeMap;
use std::time::Duration;

use sf_protocol::plugin::Notifier;
use sf_protocol::{Level, Notice, Text, Withdraw};

use crate::devices::Devices;
use crate::system::System;
use crate::vban::Side;

/// 裝置回來後要連續看到它多久才算穩定；螢幕剛亮起時可能斷續出現。
const STABLE_TIME: Duration = Duration::from_secs(3);

pub struct Recovery {
    enabled: bool,
    /// 還沒檢查過裝置
    is_first: bool,
    /// 沒有執行的裝置，內容是插槽與裝置名稱；改選別的裝置時重新判斷
    stopped: BTreeMap<(Side, String), Stopped>,
}

struct Stopped {
    stage: Stage,
    /// 從什麼時候起一直在 Windows
    present_since: Option<Duration>,
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    /// 沒有看過它消失，或已經由使用者重啟過
    Ignored,
    /// 消失過，或剛開啟時就沒有執行；回到 Windows 後要重啟
    Waiting,
    /// 自動重啟過，還不知道有沒有恢復
    Restarted,
    /// 自動重啟後仍沒有執行，已經提醒使用者
    Failed,
}

impl Default for Recovery {
    fn default() -> Self {
        Self {
            enabled: false,
            is_first: true,
            stopped: BTreeMap::new(),
        }
    }
}

impl Recovery {
    pub fn set_enabled(&mut self, enabled: bool, notifier: &Notifier) {
        self.enabled = enabled;
        if !enabled {
            for ((side, _), stopped) in std::mem::take(&mut self.stopped) {
                stopped.withdraw(&side, notifier);
            }
        }
    }

    /// 現在看不出裝置有沒有恢復，之後要重新確認穩定。
    pub fn pause(&mut self) {
        for stopped in self.stopped.values_mut() {
            stopped.present_since = None;
        }
    }

    /// 音訊重啟了，已經回來的裝置不再為它們重啟。
    pub fn restarted(&mut self, is_automatic: bool) {
        for stopped in self.stopped.values_mut() {
            let is_present = stopped.present_since.take().is_some();
            if is_present && stopped.stage == Stage::Waiting {
                stopped.stage = if is_automatic {
                    Stage::Restarted
                } else {
                    Stage::Ignored
                };
            }
        }
    }

    /// 每次讀完裝置後檢查，回傳現在要不要重啟。`running` 只有這一次收到回覆的插槽。
    pub fn check(
        &mut self,
        now: Duration,
        devices: &Devices,
        running: &BTreeMap<String, bool>,
        system: &impl System,
        notifier: &Notifier,
    ) -> bool {
        let is_first = std::mem::take(&mut self.is_first);
        if !self.enabled {
            return false;
        }
        self.stopped.retain(|(side, name), stopped| {
            let is_selected = devices
                .find(side)
                .is_some_and(|active| active.device.as_ref() == Some(name));
            let running = running.get(&side.to_string());
            if running.is_none() {
                stopped.present_since = None;
            }
            let keep = is_selected && running != Some(&true);
            if !keep {
                stopped.withdraw(side, notifier);
            }
            keep
        });

        let mut windows = BTreeMap::new();
        for active in &devices.sides {
            let side = &active.side;
            let name = active.device.as_ref().filter(|name| !name.is_empty());
            let is_stopped = running.get(&side.to_string()) == Some(&false);
            let (Some(name), true) = (name, is_stopped && side.slot().starts_with("WIN")) else {
                continue;
            };
            let stopped = self
                .stopped
                .entry((side.clone(), name.clone()))
                .or_insert(Stopped {
                    stage: if is_first {
                        Stage::Waiting
                    } else {
                        Stage::Ignored
                    },
                    present_since: None,
                });
            let windows = windows
                .entry(side.is_input)
                .or_insert_with(|| system.active_devices(side.is_input));
            match windows.as_deref().map(|windows| matches(name, windows)) {
                Some(0) => {
                    stopped.withdraw(side, notifier);
                    stopped.stage = Stage::Waiting;
                    stopped.present_since = None;
                }
                Some(1) => {
                    stopped.present_since.get_or_insert(now);
                }
                // 查詢失敗，或分不出是哪一個
                _ => stopped.present_since = None,
            }
        }

        for ((side, name), stopped) in &mut self.stopped {
            if stopped.stage == Stage::Restarted && stopped.is_stable(now) {
                stopped.stage = Stage::Failed;
                notifier.send(&Notice {
                    id: notice_id(side),
                    level: Level::Warning,
                    title: Text::new("notice.notRecovered.title").arg("device", name.as_str()),
                    body: Some(Text::new("notice.notRecovered.body")),
                    ..Notice::default()
                });
            }
        }

        // 一起回來的都穩定後才重啟，只中斷一次
        let returned: Vec<_> = self
            .stopped
            .iter()
            .filter(|(_, stopped)| {
                stopped.stage == Stage::Waiting && stopped.present_since.is_some()
            })
            .collect();
        let is_due =
            !returned.is_empty() && returned.iter().all(|(_, stopped)| stopped.is_stable(now));
        if is_due {
            let names: Vec<&str> = returned
                .iter()
                .map(|((_, name), _)| name.as_str())
                .collect();
            eprintln!(
                "裝置已回到 Windows，但沒有在 Matrix 執行，自動重啟 Matrix 音訊：{}",
                names.join("、")
            );
        }
        is_due
    }
}

impl Stopped {
    fn is_stable(&self, now: Duration) -> bool {
        self.present_since
            .is_some_and(|since| now - since >= STABLE_TIME)
    }

    fn withdraw(&self, side: &Side, notifier: &Notifier) {
        if self.stage == Stage::Failed {
            notifier.send(&Withdraw {
                id: notice_id(side),
            });
        }
    }
}

fn notice_id(side: &Side) -> String {
    format!("notRecovered:{side}")
}

/// 名稱對應到幾個 Windows 裝置。用 MME 開啟的裝置，Matrix 只有名稱的開頭。
fn matches(name: &str, windows: &[String]) -> usize {
    let count = |matches: fn(&str, &str) -> bool| {
        windows
            .iter()
            .filter(|device| matches(device, name))
            .count()
    };
    match count(|device, name| device == name) {
        0 => count(|device, name| device.starts_with(name)),
        same => same,
    }
}
