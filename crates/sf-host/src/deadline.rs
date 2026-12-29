//! 等待插件的時限，只計算插件真的有機會回覆的時間。

use std::pin::pin;
use std::time::{Duration, Instant};

use tokio::time::timeout;
use windows::Win32::System::Diagnostics::Debug::CheckRemoteDebuggerPresent;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION};
use windows::core::{BOOL, Owned};

/// 分成幾段等待，每一段結束時確認時間是不是正常經過。
const STEPS: u32 = 10;
/// 一段比預定多等了這麼久，代表電腦睡眠過，或 SoundFader 自己停住了，例如停在中斷點。
const STALL: Duration = Duration::from_secs(1);

/// 等待結果，超過時限時回傳 `None`。
///
/// 電腦睡眠後重新計時：插件和它控制的裝置也才剛恢復。插件停在偵錯工具裡時不計時。
pub async fn within<T>(
    limit: Duration,
    process_id: u32,
    work: impl Future<Output = T>,
) -> Option<T> {
    let mut work = pin!(work);
    let step = limit / STEPS;
    let mut left = STEPS;
    while left > 0 {
        let started = Instant::now();
        if let Ok(result) = timeout(step, &mut work).await {
            return Some(result);
        }
        let is_stalled = started.elapsed() > step + STALL;
        left = if is_stalled || is_debugged(process_id) {
            STEPS
        } else {
            left - 1
        };
    }
    None
}

fn is_debugged(process_id: u32) -> bool {
    let mut result = BOOL::default();
    // SAFETY: 傳回的 handle 由 Owned 關閉；result 在呼叫期間有效。
    let checked = unsafe {
        OpenProcess(PROCESS_QUERY_INFORMATION, false, process_id).and_then(|process| {
            let process = Owned::new(process);
            CheckRemoteDebuggerPresent(*process, &mut result)
        })
    };
    checked.is_ok() && result.as_bool()
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use std::future::pending;

    use tokio::time::sleep;

    use super::*;

    const LIMIT: Duration = Duration::from_millis(500);

    #[tokio::test]
    async fn 沒有結果_到時限才放棄() {
        let started = Instant::now();
        let result = within(LIMIT, std::process::id(), pending::<()>()).await;
        assert_eq!(result, None);
        assert!(started.elapsed() >= LIMIT);
    }

    /// 停住整個執行緒：時間照走，但沒有機會收到回覆，和電腦睡眠相同。
    #[tokio::test]
    async fn 等待期間電腦睡眠_喚醒後重新計時() {
        let slow = async {
            sleep(LIMIT * 8 / 10).await;
            std::thread::sleep(STALL + LIMIT);
            sleep(LIMIT * 8 / 10).await;
        };
        let result = within(LIMIT, std::process::id(), slow).await;
        assert_eq!(result, Some(()));
    }
}
