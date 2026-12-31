//! 主程式自己的錯誤寫進紀錄檔。正式版沒有主控台，只印出來的話看不到。
//!
//! 發生的地方不一定拿得到 [`Log`]，例如視窗的執行緒與程式當掉時，所以整個程式共用一份。

use std::panic;
use std::sync::OnceLock;
use std::time::Duration;

use sf_host::Log;

/// 程式可能接著就結束，最多等多久讓紀錄檔寫完。
const LIMIT: Duration = Duration::from_secs(1);

static LOG: OnceLock<Log> = OnceLock::new();

/// 之後的錯誤都寫進 `log`，包含程式當掉的位置。只有第一次呼叫有效。
pub fn begin(log: Log) {
    if LOG.set(log).is_err() {
        return;
    }
    let print = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        print(info);
        note("panic", &info.to_string());
        flush();
    }));
}

pub fn error(text: &str) {
    eprintln!("{text}");
    note("app", text);
}

/// 畫面沒有處理的例外。
pub fn page_error(text: &str) {
    note("page", text);
}

/// 程式馬上就要結束時，先等紀錄檔寫完。
pub fn flush() {
    if let Some(log) = LOG.get() {
        log.flush(LIMIT);
    }
}

fn note(source: &str, text: &str) {
    if let Some(log) = LOG.get() {
        log.error(source, text);
    }
}
