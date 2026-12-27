use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::Timing;

/// 決定失敗後要等多久重啟，或是不再重啟。
pub struct RestartPolicy {
    delays: Vec<Duration>,
    window: Duration,
    max_failures: usize,
    recent: VecDeque<Instant>,
    /// 沒有穩定執行滿一個 `window` 之前，間隔會持續加長
    streak: usize,
}

impl RestartPolicy {
    pub fn new(timing: &Timing) -> Self {
        Self {
            delays: timing.restart_delays.clone(),
            window: timing.failure_window,
            max_failures: timing.max_failures,
            recent: VecDeque::new(),
            streak: 0,
        }
    }

    /// 記下一次失敗，回傳重啟前要等多久；短時間內失敗太多次時回傳 `None`。
    pub fn record_failure(&mut self, now: Instant) -> Option<Duration> {
        self.recent
            .retain(|failure| now.duration_since(*failure) < self.window);
        if self.recent.is_empty() {
            self.streak = 0;
        }
        self.recent.push_back(now);
        if self.recent.len() >= self.max_failures {
            return None;
        }
        let delay = self.delays.get(self.streak).or(self.delays.last()).copied();
        self.streak += 1;
        Some(delay.unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 在開始後的第幾秒失敗，回傳各次要等幾秒。
    fn delays(failures_at: &[u64]) -> Vec<Option<u64>> {
        let mut policy = RestartPolicy::new(&Timing::default());
        let start = Instant::now();
        failures_at
            .iter()
            .map(|second| {
                policy
                    .record_failure(start + Duration::from_secs(*second))
                    .map(|delay| delay.as_secs())
            })
            .collect()
    }

    #[test]
    fn 五分鐘內失敗5次_不再重啟() {
        assert_eq!(
            delays(&[0, 10, 20, 30, 299]),
            [Some(1), Some(2), Some(5), Some(10), None]
        );
    }

    #[test]
    fn 斷斷續續失敗_間隔加長到30秒為止() {
        assert_eq!(
            delays(&[0, 100, 200, 300, 400, 500]),
            [Some(1), Some(2), Some(5), Some(10), Some(30), Some(30)]
        );
    }

    #[test]
    fn 穩定執行5分鐘後才失敗_從最短的間隔開始() {
        assert_eq!(delays(&[0, 10, 310]), [Some(1), Some(2), Some(1)]);
    }
}
