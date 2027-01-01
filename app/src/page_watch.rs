//! 判斷畫面是不是停住了。外部的排法、樣式與小工具和畫面在一起執行，寫錯時整個畫面都不會回應。
//!
//! 停住是指「問了之後，畫面程序執行了好幾秒的運算卻還沒有回覆」。只看經過的時間會誤判：電腦睡眠、
//! 系統忙碌、螢幕關閉與偵錯中斷時同樣沒有回覆，但畫面程序沒有在執行。

use std::collections::BTreeSet;
use std::future::pending;
use std::pin::pin;
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::{Instant, sleep};

use crate::report;

/// 好幾個畫面一起重新載入時，這一次進行到哪裡。
///
/// 結束停住的畫面時，同一個瀏覽器的畫面會全部結束，所以它們的通知只算一次失敗，也一起恢復。
#[derive(Default)]
pub struct Round {
    failed: BTreeSet<String>,
    answered: BTreeSet<String>,
    is_reloaded: bool,
}

/// 收到畫面結束的通知後要做的事。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// 算一次失敗，並恢復全部的畫面
    Recover,
    /// 和剛才是同一次，但已經重新載入過別的，這一個要補上
    Reload,
    /// 和剛才是同一次，會一起重新載入
    Wait,
}

impl Round {
    pub fn failed(&mut self, page: &str) -> Next {
        let is_same =
            !self.failed.is_empty() && !self.failed.contains(page) && !self.answered.contains(page);
        if !is_same {
            *self = Self::default();
        }
        self.failed.insert(page.to_owned());
        match (is_same, self.is_reloaded) {
            (false, _) => Next::Recover,
            (true, true) => Next::Reload,
            (true, false) => Next::Wait,
        }
    }

    /// 已經全部重新載入。
    pub fn reloaded(&mut self) {
        self.is_reloaded = true;
    }

    /// 畫面正常顯示了；`count` 個都正常時回傳 `true`。
    pub fn answered(&mut self, page: &str, count: usize) -> bool {
        self.answered.insert(page.to_owned());
        let is_done = self.answered.len() >= count;
        if is_done {
            *self = Self::default();
        }
        is_done
    }
}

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
    /// 讓畫面程序以一般的優先權執行；看不到視窗時它的優先權最低。
    fn hurry(&self) -> impl Future<Output = ()> + Send;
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

/// 結束程式時怎麼判斷畫面停住了。
pub struct Ending {
    /// 先等這麼久；正常的畫面不到幾十毫秒就會送完
    pub first: Duration,
    /// 還不能確定時，每隔多久再看一次
    pub tick: Duration,
    /// 用掉多少處理器時間還沒有送完，才算停住
    pub patience: Duration,
    /// 最多等這麼久，結束不能一直卡住
    pub most: Duration,
}

pub const ENDING: Ending = Ending {
    first: Duration::from_secs(2),
    tick: Duration::from_millis(500),
    patience: Duration::from_millis(500),
    most: Duration::from_secs(10),
};

/// 結束前等畫面送完操作 (`flushed`)，傳回它是不是停住了。
///
/// 視窗已經隱藏，系統忙碌時畫面會完全分不到時間執行，所以先提高優先權，還不夠時再多等一下；
/// 分不出來的話，下次開啟又會載入讓它停住的插件。
/// `may_wait` 是 `false` 時不多等，例如 Windows 正在關機。
pub async fn is_stuck_at_end(
    page: &impl Page,
    flushed: impl Future<Output = ()>,
    may_wait: impl Fn() -> bool,
    ending: &Ending,
) -> bool {
    let mut flushed = pin!(flushed);
    let start = Instant::now();
    let before = page.used().await;
    let mut wait = ending.first;
    loop {
        // 隱藏視窗後瀏覽器過一會兒才降低優先權，所以每次都要提高
        page.hurry().await;
        tokio::select! {
            () = &mut flushed => return false,
            () = sleep(wait) => {}
        }
        if spent(before, page.used().await) >= ending.patience {
            return true;
        }
        if start.elapsed() >= ending.most || !may_wait() {
            report::error("畫面沒有回報操作已經送完");
            return false;
        }
        wait = ending.tick;
    }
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
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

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
        /// 提高優先權後才開始執行
        is_starved: bool,
        hurried: AtomicBool,
        started: Mutex<Instant>,
    }

    impl Fake {
        fn new(load: f64) -> Self {
            Self {
                asked: AtomicUsize::new(0),
                answers: None,
                load,
                is_starved: false,
                hurried: AtomicBool::new(false),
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
            let is_running = !self.is_starved || self.hurried.load(Ordering::Relaxed);
            let load = if is_running { self.load } else { 0.0 };
            Some(self.started.lock().unwrap().elapsed().mul_f64(load))
        }

        async fn hurry(&self) {
            self.hurried.store(true, Ordering::Relaxed);
        }
    }

    #[test]
    fn 兩個畫面一起結束_只算一次失敗_晚到的通知只補重新載入() {
        let mut round = Round::default();
        assert_eq!(round.failed("main"), Next::Recover);
        assert_eq!(round.failed("flyout"), Next::Wait);

        let mut round = Round::default();
        assert_eq!(round.failed("main"), Next::Recover);
        round.reloaded();
        assert_eq!(round.failed("flyout"), Next::Reload);
    }

    #[test]
    fn 重新載入後又結束_再算一次失敗() {
        let mut round = Round::default();
        round.failed("main");
        round.reloaded();
        // 同一個畫面還沒畫好又結束
        assert_eq!(round.failed("main"), Next::Recover);
        round.reloaded();
        // 已經畫好的又結束，不論第一次是哪一個
        assert!(!round.answered("main", 2));
        assert_eq!(round.failed("main"), Next::Recover);
        round.reloaded();
        assert!(!round.answered("flyout", 2));
        assert_eq!(round.failed("flyout"), Next::Recover);
    }

    #[test]
    fn 全部的畫面都正常_才算恢復() {
        let mut round = Round::default();
        round.failed("flyout");
        round.reloaded();
        assert!(!round.answered("flyout", 2));
        assert!(round.answered("main", 2));
        assert_eq!(round.failed("main"), Next::Recover);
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

    const QUICK_ENDING: Ending = Ending {
        first: Duration::from_millis(20),
        tick: Duration::from_millis(5),
        patience: Duration::from_millis(50),
        most: Duration::from_millis(400),
    };

    #[tokio::test]
    async fn 結束時停住而系統也很忙_多等一下就看得出來() {
        // 先等的 20 毫秒裡只執行了 5 毫秒
        let page = Fake::new(0.25);
        assert!(is_stuck_at_end(&page, pending(), || true, &QUICK_ENDING).await);
    }

    #[tokio::test]
    async fn 結束時停住而優先權太低分不到時間_提高後就看得出來() {
        let page = Fake {
            is_starved: true,
            ..Fake::new(1.0)
        };
        assert!(is_stuck_at_end(&page, pending(), || true, &QUICK_ENDING).await);
    }

    #[tokio::test]
    async fn 結束時送完了操作_馬上結束而且不算停住() {
        let page = Fake::new(1.0);
        let start = Instant::now();
        assert!(!is_stuck_at_end(&page, async {}, || true, &QUICK_ENDING).await);
        assert!(start.elapsed() < QUICK_ENDING.first);
    }

    #[tokio::test]
    async fn 結束時幾乎沒有在執行_等到上限就結束_不算停住() {
        let page = Fake::new(0.0);
        let work = is_stuck_at_end(&page, pending(), || true, &QUICK_ENDING);
        assert_eq!(timeout(LONG, work).await, Ok(false));
    }

    #[tokio::test]
    async fn 正在關機_不多等() {
        let page = Fake::new(0.0);
        let start = Instant::now();
        assert!(!is_stuck_at_end(&page, pending(), || false, &QUICK_ENDING).await);
        assert!(start.elapsed() < QUICK_ENDING.most);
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
