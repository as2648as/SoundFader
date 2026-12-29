//! 判斷畫面是不是停住了。外部的排法、樣式與小工具和畫面在一起執行，寫錯時整個畫面都不會回應。
//!
//! 停住是指「問了之後，畫面程序執行了好幾秒的運算卻還沒有回覆」。只看經過的時間會誤判：電腦睡眠、
//! 系統忙碌、螢幕關閉與偵錯中斷時同樣沒有回覆，但畫面程序沒有在執行。

use std::future::pending;
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::{Instant, sleep};

pub struct Timing {
    /// 每隔多久問一次
    pub every: Duration,
    /// 沒有回覆時，每隔多久看一次畫面程序
    pub tick: Duration,
    /// 用掉多少處理器時間還沒有回覆，才算停住；正常的畫面不到幾十毫秒就會回覆
    pub patience: Duration,
}

pub const TIMING: Timing = Timing {
    every: Duration::from_secs(2),
    tick: Duration::from_secs(1),
    patience: Duration::from_secs(5),
};

pub trait Page: Sync {
    /// 請畫面回覆。還沒載入、不能接收時回傳 `false`。
    fn ask(&self) -> bool;
    /// 畫面程序到目前為止用掉的處理器時間；讀不到時是 `None`。
    fn used(&self) -> impl Future<Output = Option<Duration>> + Send;
}

/// 兩次讀取之間用掉的處理器時間；讀不到，或畫面程序已經換掉時是零。
pub fn spent(before: Option<Duration>, after: Option<Duration>) -> Duration {
    let used = before
        .zip(after)
        .and_then(|(from, to)| to.checked_sub(from));
    used.unwrap_or_default()
}

/// 直到畫面停住才返回。不需要看著時 (`needed` 是 `false`) 只等待改變，完全不詢問。
///
/// `answers` 在畫面每次回覆與重新載入時改變。
pub async fn until_stuck(
    page: &impl Page,
    needed: &mut watch::Receiver<bool>,
    answers: &mut watch::Receiver<u64>,
    timing: &Timing,
) {
    loop {
        turned(needed, true).await;
        tokio::select! {
            () = sleep(timing.every) => {}
            () = turned(needed, false) => continue,
        }
        answers.mark_unchanged();
        if page.ask() && is_stuck(page, needed, answers, timing).await {
            return;
        }
    }
}

async fn is_stuck(
    page: &impl Page,
    needed: &mut watch::Receiver<bool>,
    answers: &mut watch::Receiver<u64>,
    timing: &Timing,
) -> bool {
    let mut busy = Duration::ZERO;
    let mut last = (Instant::now(), None);
    while busy < timing.patience {
        tokio::select! {
            _ = answers.changed() => return false,
            () = turned(needed, false) => return false,
            () = sleep(timing.tick) => {}
        }
        // 平常馬上就會回覆，沒有回覆才需要讀取
        let now = (Instant::now(), page.used().await);
        let used = spent(last.1, now.1);
        // 停在中斷點時仍有零星的工作，時間久了不能累積成停住
        if used * 10 >= now.0 - last.0 {
            busy += used;
        }
        last = now;
    }
    true
}

async fn turned(needed: &mut watch::Receiver<bool>, to: bool) {
    if needed.wait_for(|on| *on == to).await.is_err() {
        // 程式正在結束
        pending().await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tokio::time::timeout;

    use super::*;

    const QUICK: Timing = Timing {
        every: Duration::from_millis(5),
        tick: Duration::from_millis(5),
        patience: Duration::from_millis(100),
    };
    const LONG: Duration = Duration::from_millis(600);

    struct Fake {
        asked: AtomicUsize,
        answers: Option<watch::Sender<u64>>,
        /// 畫面程序有多少時間在執行
        load: f64,
        started: Mutex<Instant>,
    }

    impl Fake {
        fn new(load: f64) -> Self {
            Self {
                asked: AtomicUsize::new(0),
                answers: None,
                load,
                started: Mutex::new(Instant::now()),
            }
        }
    }

    impl Page for Fake {
        fn ask(&self) -> bool {
            self.asked.fetch_add(1, Ordering::Relaxed);
            if let Some(answers) = &self.answers {
                answers.send_modify(|count| *count += 1);
            }
            true
        }

        async fn used(&self) -> Option<Duration> {
            Some(self.started.lock().unwrap().elapsed().mul_f64(self.load))
        }
    }

    async fn is_stuck_within(page: &Fake, needed: bool) -> bool {
        let needed = watch::Sender::new(needed);
        let silent = watch::Sender::new(0);
        let answers = page.answers.as_ref().unwrap_or(&silent);
        let (mut needed, mut answers) = (needed.subscribe(), answers.subscribe());
        let work = until_stuck(page, &mut needed, &mut answers, &QUICK);
        timeout(LONG, work).await.is_ok()
    }

    #[tokio::test]
    async fn 沒有外部排法或看不到視窗_完全不詢問() {
        let page = Fake::new(1.0);
        assert!(!is_stuck_within(&page, false).await);
        assert_eq!(page.asked.load(Ordering::Relaxed), 0);
    }

    #[tokio::test]
    async fn 沒有回覆而且一直在執行_算停住() {
        assert!(is_stuck_within(&Fake::new(1.0), true).await);
    }

    #[tokio::test]
    async fn 每次都有回覆_不算停住_繼續詢問() {
        let page = Fake {
            answers: Some(watch::Sender::new(0)),
            ..Fake::new(1.0)
        };
        assert!(!is_stuck_within(&page, true).await);
        assert!(page.asked.load(Ordering::Relaxed) > 1);
    }

    #[tokio::test]
    async fn 沒有回覆但幾乎沒有在執行_不算停住() {
        // 偵錯中斷、電腦睡眠、螢幕關閉，或系統忙碌而分不到時間
        for load in [0.0, 0.05] {
            assert!(!is_stuck_within(&Fake::new(load), true).await, "{load}");
        }
    }

    #[tokio::test]
    async fn 停住時系統也很忙_比較晚但仍然看得出來() {
        assert!(is_stuck_within(&Fake::new(0.5), true).await);
    }

    #[test]
    fn 用掉的處理器時間_讀不到或程序換掉時是零() {
        let [one, two] = [1, 2].map(|seconds| Some(Duration::from_secs(seconds)));
        assert_eq!(spent(one, two), Duration::from_secs(1));
        for (before, after) in [(two, one), (None, two), (one, None)] {
            assert_eq!(spent(before, after), Duration::ZERO);
        }
    }
}
