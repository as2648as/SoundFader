//! 每個插件的連線變化。狀態改變時才有要記的內容，恢復時附上中斷多久。

use std::collections::BTreeMap;
use std::time::Duration;

use sf_core::Phase;
use tokio::time::Instant;

#[derive(Default)]
pub struct Links(BTreeMap<String, Link>);

#[derive(Default)]
struct Link {
    phase: Phase,
    /// 什麼時候中斷；還沒連線過，或目前連線中時是 `None`
    lost_at: Option<Instant>,
}

impl Links {
    /// 回傳要記的一行。`failure` 是插件這次失敗的原因，每次失敗都記，即使狀態沒有改變。
    pub fn change(
        &mut self,
        plugin: &str,
        phase: Phase,
        failure: Option<&str>,
        now: Instant,
    ) -> Option<String> {
        // 啟動中只是過程，接著就會有結果
        if phase == Phase::Starting {
            return None;
        }
        let link = self.0.entry(plugin.to_owned()).or_default();
        if phase == link.phase && failure.is_none() {
            return None;
        }
        let was_connected = std::mem::replace(&mut link.phase, phase) == Phase::Connected;
        let what = match phase {
            Phase::Connected => {
                let lost = link.lost_at.take();
                return Some(match lost {
                    Some(at) => format!("連線恢復，中斷了 {}", span(now - at)),
                    None => "已連線".to_owned(),
                });
            }
            Phase::Offline => "沒有連上軟體",
            Phase::Restarting if failure.is_some() => "插件重新啟動",
            Phase::Restarting => "軟體正在重新啟動",
            Phase::Failed => "插件已經停止，不再自動重新啟動",
            Phase::Incompatible => "插件的版本不相容，已經停止",
            Phase::Disabled => {
                // 使用者停用的不算中斷，之後重新計算
                link.lost_at = None;
                return Some("已停用".to_owned());
            }
            Phase::Starting => return None,
        };
        if was_connected {
            link.lost_at = Some(now);
        }
        let start = if was_connected { "連線中斷，" } else { "" };
        let reason = failure.map(|failure| format!("：{failure}"));
        Some(format!("{start}{what}{}", reason.unwrap_or_default()))
    }
}

fn span(time: Duration) -> String {
    let seconds = time.as_secs();
    match seconds {
        0..60 => format!("{:.1} 秒", time.as_secs_f64()),
        60..3600 => format!("{} 分 {} 秒", seconds / 60, seconds % 60),
        _ => format!("{} 小時 {} 分", seconds / 3600, seconds / 60 % 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 依序發生的變化，回傳記了哪些；數字是距離開始幾毫秒。
    fn noted(changes: &[(u64, Phase, Option<&str>)]) -> Vec<String> {
        let (mut links, start) = (Links::default(), Instant::now());
        let changes = changes.iter().filter_map(|(at, phase, failure)| {
            links.change("p", *phase, *failure, start + Duration::from_millis(*at))
        });
        changes.collect()
    }

    #[test]
    fn 狀態沒有改變_不重複記() {
        let changes = [
            (0, Phase::Starting, None),
            (100, Phase::Offline, None),
            (200, Phase::Offline, None),
            (300, Phase::Connected, None),
            (400, Phase::Connected, None),
        ];
        assert_eq!(noted(&changes), ["沒有連上軟體", "已連線"]);
    }

    #[test]
    fn 插件連續當掉_每次重新啟動各一行_恢復時從第一次中斷算起() {
        let changes = [
            (0, Phase::Connected, None),
            (1000, Phase::Restarting, Some("意外結束")),
            (2000, Phase::Starting, None),
            (3000, Phase::Restarting, Some("意外結束")),
            (4000, Phase::Starting, None),
            (4100, Phase::Offline, None),
            (64_000, Phase::Connected, None),
        ];
        assert_eq!(
            noted(&changes),
            [
                "已連線",
                "連線中斷，插件重新啟動：意外結束",
                "插件重新啟動：意外結束",
                "沒有連上軟體",
                "連線恢復，中斷了 1 分 3 秒",
            ]
        );
    }

    #[test]
    fn 使用者停用後再啟用_不算中斷() {
        let changes = [
            (0, Phase::Connected, None),
            (1000, Phase::Disabled, None),
            (9000, Phase::Connected, None),
        ];
        assert_eq!(noted(&changes), ["已連線", "已停用", "已連線"]);
    }

    #[test]
    fn 中斷的時間_依長短換單位() {
        for (seconds, text) in [
            (0.25, "0.2 秒"),
            (59.0, "59.0 秒"),
            (61.0, "1 分 1 秒"),
            (7260.0, "2 小時 1 分"),
        ] {
            assert_eq!(span(Duration::from_secs_f64(seconds)), text);
        }
    }
}
