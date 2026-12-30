//! 寫插件用的共用程式：處理收發、版本交換與錯誤，插件只需要實作 [`Plugin`]。

use std::io::{self, BufRead, Write};
use std::panic::{self, AssertUnwindSafe};
use std::process;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::value::RawValue;

use crate::wire::{self, EncodeError, Incoming, Line, LineDecoder, MAX_MESSAGE_BYTES};
use crate::{
    Catalog, Configure, Done, GetIcon, Icon, Initialize, Initialized, List, Notification,
    PROTOCOL_VERSION, Request, Resolve, Resolved, RpcError, Run, Set, SetFailure, SetItem,
    SetResult, SettingValues, Shutdown, Watch,
};

pub type Result<T, E = RpcError> = std::result::Result<T, E>;

/// 插件要提供的功能。每個方法都要盡快返回，耗時的工作放到其他執行緒。
pub trait Plugin {
    /// 目前可以控制的內容；內容改變時送出 [`crate::Changed`]，SoundFader 會再問一次。
    fn list(&mut self) -> Catalog;

    /// 改變要回報的項目，並馬上用 [`crate::State`] 回報每個項目目前的值。
    fn watch(&mut self, watch: Watch);

    /// 設定項目並回傳做不到的部分；之後要用 [`crate::State`] 回報實際的值。
    fn set(&mut self, items: Vec<SetItem>) -> Vec<SetFailure>;

    fn run(&mut self, command: &str) -> Result<()> {
        Err(RpcError::invalid_params(format!(
            "unknown command {command}"
        )))
    }

    /// 套用設定，見 [`Configure`]。有送出 [`crate::Form`] 時才需要實作。
    ///
    /// 啟動後一定先呼叫一次；設定會影響怎麼連線時，在這裡才開始連線。
    fn configure(&mut self, _values: SettingValues) -> Result<()> {
        Ok(())
    }

    /// 有提供來源時才需要實作。
    fn resolve(&mut self, _route: Resolve) -> Result<Resolved> {
        Err(RpcError::method_not_found(Resolve::METHOD))
    }

    /// 有提供圖示代號時才需要實作。
    fn icon(&mut self, _id: &str) -> Result<Icon> {
        Err(RpcError::method_not_found(GetIcon::METHOD))
    }

    /// 結束前的收尾；超過 2 秒會被強制關閉。
    fn shutdown(&mut self) {}
}

/// 主動送出通知，可以複製到其他執行緒使用。
#[derive(Clone)]
pub struct Notifier(Arc<Mutex<dyn Write + Send>>);

impl Notifier {
    /// 把訊息寫到指定的地方。[`serve`] 會建立寫到標準輸出的那一個，這裡是給插件的測試使用。
    pub fn new(output: impl Write + Send + 'static) -> Self {
        Self(Arc::new(Mutex::new(output)))
    }

    pub fn send<N: Notification>(&self, params: &N) {
        self.write(N::METHOD, wire::notification(params));
    }

    fn reply<T: Serialize>(&self, id: u64, result: Result<T>) {
        self.write("回覆", wire::reply(id, result.as_ref()));
    }

    fn write(&self, name: &str, line: Result<Vec<u8>, EncodeError>) {
        match line {
            Ok(line) => {
                let mut output = self.0.lock().unwrap_or_else(PoisonError::into_inner);
                // 寫入失敗代表 SoundFader 已經結束，讀取端會收到同樣的訊號並離開
                let _ = output.write_all(&line).and_then(|()| output.flush());
            }
            Err(error) => eprintln!("{name} 沒有送出：{error}"),
        }
    }
}

/// 在另一個執行緒執行插件的主要工作。它因程式錯誤停止時，整個插件馬上結束，由 SoundFader 重新啟動。
///
/// 只有那個執行緒停止的話，畫面會一直停在已連線，下次操作才會發現。
pub fn spawn_worker(work: impl FnOnce() + Send + 'static) {
    thread::spawn(move || {
        // 錯誤的內容已經寫到標準錯誤；程式接著就結束，不會再用到停在一半的資料
        if panic::catch_unwind(AssertUnwindSafe(work)).is_err() {
            process::exit(101);
        }
    });
}

/// 固定間隔的節拍，用來送出電平。暫停時執行緒完全停下來，不耗用 CPU。
///
/// 還沒處理完的節拍最多一個：上一個 [`Beat`] 還在時略過這一次，之後也不補送。
/// 讀電平比間隔慢時才不會愈積愈多，擋住後面的要求。
pub struct Ticker(Arc<(Mutex<Tick>, Condvar)>);

/// 一次節拍。處理完才能丟棄；交給其他執行緒處理時，要和工作一起送過去。
pub struct Beat(Arc<AtomicBool>);

impl Drop for Beat {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

#[derive(PartialEq)]
enum Tick {
    Paused,
    Running,
    Stopped,
}

impl Ticker {
    /// 建立時是暫停的，用 [`Ticker::set_running`] 開始。
    pub fn new(interval: Duration, mut tick: impl FnMut(Beat) + Send + 'static) -> Self {
        let shared = Arc::new((Mutex::new(Tick::Paused), Condvar::new()));
        thread::spawn({
            let shared = shared.clone();
            move || {
                let (state, changed) = &*shared;
                let mut next = Instant::now();
                let is_pending = Arc::new(AtomicBool::new(false));
                loop {
                    let state = changed
                        .wait_while(
                            state.lock().unwrap_or_else(PoisonError::into_inner),
                            |state| *state == Tick::Paused,
                        )
                        .unwrap_or_else(PoisonError::into_inner);
                    if *state == Tick::Stopped {
                        return;
                    }
                    drop(state);
                    if !is_pending.swap(true, Ordering::Relaxed) {
                        tick(Beat(is_pending.clone()));
                    }
                    // 暫停過或來不及時，從現在重新算起，不連續補送
                    next = (next + interval).max(Instant::now());
                    thread::sleep(next.saturating_duration_since(Instant::now()));
                }
            }
        });
        Self(shared)
    }

    pub fn set_running(&self, running: bool) {
        self.set(if running { Tick::Running } else { Tick::Paused });
    }

    fn set(&self, tick: Tick) {
        let (state, changed) = &*self.0;
        *state.lock().unwrap_or_else(PoisonError::into_inner) = tick;
        changed.notify_one();
    }
}

impl Drop for Ticker {
    fn drop(&mut self) {
        self.set(Tick::Stopped);
    }
}

/// 開始服務，直到 SoundFader 要求結束。
///
/// 完成版本交換後才呼叫 `build`，所以可以在裡面連線到軟體並開始送出通知。
/// 標準輸出專門用來傳訊息，偵錯文字請用 `eprintln!`，會寫進 SoundFader 的紀錄檔。
pub fn serve<P: Plugin>(build: impl FnOnce(Notifier) -> P) -> io::Result<()> {
    run(&mut io::stdin().lock(), Notifier::new(io::stdout()), build)
}

fn run<P: Plugin>(
    input: &mut impl BufRead,
    notifier: Notifier,
    build: impl FnOnce(Notifier) -> P,
) -> io::Result<()> {
    let mut decoder = LineDecoder::new(MAX_MESSAGE_BYTES);
    let mut build = Some(build);
    let mut plugin = None;

    while let Some(line) = wire::read_line(input, &mut decoder)? {
        let line = match line {
            Line::Text(line) if line.trim_ascii().is_empty() => continue,
            Line::Text(line) => line,
            Line::TooLong(length) => {
                eprintln!("略過 {length} bytes 的訊息，上限是 1 MB");
                continue;
            }
        };
        let (id, method, params) = match wire::parse(&line) {
            Ok(Incoming::Call { id, method, params }) => (id, method, params),
            Ok(Incoming::Reply { .. }) => {
                eprintln!("略過不需要的回覆");
                continue;
            }
            Err(error) => {
                eprintln!("略過無法解讀的訊息：{error}");
                continue;
            }
        };

        match (id, &mut plugin) {
            (None, Some(plugin)) if method == Shutdown::METHOD => {
                Plugin::shutdown(plugin);
                return Ok(());
            }
            (None, None) if method == Shutdown::METHOD => return Ok(()),
            (None, _) => eprintln!("略過不認得的通知 {method}"),
            (Some(id), Some(plugin)) => dispatch(plugin, &notifier, id, &method, params),
            (Some(id), None) if method == Initialize::METHOD => {
                notifier.reply(
                    id,
                    Ok(Initialized {
                        protocol: PROTOCOL_VERSION.to_owned(),
                    }),
                );
                plugin = build.take().map(|build| build(notifier.clone()));
            }
            (Some(id), None) => notifier.reply::<Done>(
                id,
                Err(RpcError::new(
                    RpcError::INVALID_REQUEST,
                    "initialize must be the first request",
                )),
            ),
        }
    }
    Ok(())
}

fn dispatch(
    plugin: &mut impl Plugin,
    notifier: &Notifier,
    id: u64,
    method: &str,
    params: Option<&RawValue>,
) {
    fn handle<R: Request>(
        notifier: &Notifier,
        id: u64,
        params: Option<&RawValue>,
        action: impl FnOnce(R) -> Result<R::Result>,
    ) {
        let result = wire::params(params)
            .map_err(RpcError::invalid_params)
            .and_then(action);
        notifier.reply(id, result);
    }

    match method {
        List::METHOD => handle(notifier, id, params, |List {}| Ok(plugin.list())),
        Resolve::METHOD => handle(notifier, id, params, |route| plugin.resolve(route)),
        Watch::METHOD => handle(notifier, id, params, |watch| {
            plugin.watch(watch);
            Ok(Done {})
        }),
        Set::METHOD => handle(notifier, id, params, |Set { items }| {
            let count = items.len();
            let failed = plugin.set(items);
            Ok(SetResult {
                sent: count.saturating_sub(failed.len()),
                failed,
            })
        }),
        Run::METHOD => handle(notifier, id, params, |Run { command }| {
            plugin.run(&command).map(|()| Done {})
        }),
        Configure::METHOD => handle(notifier, id, params, |Configure { values }| {
            plugin.configure(values).map(|()| Done {})
        }),
        GetIcon::METHOD => handle(notifier, id, params, |GetIcon { id }| plugin.icon(&id)),
        _ => notifier.reply::<Done>(id, Err(RpcError::method_not_found(method))),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use serde_json::{Value as Json, json};

    use super::*;

    struct Fake;

    impl Plugin for Fake {
        fn list(&mut self) -> Catalog {
            Catalog::default()
        }

        fn watch(&mut self, _: Watch) {}

        fn set(&mut self, items: Vec<SetItem>) -> Vec<SetFailure> {
            items
                .into_iter()
                .filter(|item| item.id == "unknown")
                .map(|item| SetFailure {
                    id: item.id,
                    reason: None,
                })
                .collect()
        }
    }

    /// 完成版本交換後送出幾行訊息，取得插件之後的回覆。
    fn replies_after_initialize(lines: &[&str]) -> Vec<Json> {
        let mut input = br#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocol":"0.1","host":{"name":"test","version":"0"}}}"#.to_vec();
        for line in lines {
            input.push(b'\n');
            input.extend_from_slice(line.as_bytes());
        }
        let output = Arc::new(Mutex::new(Vec::new()));
        run(&mut input.as_slice(), Notifier(output.clone()), |_| Fake).unwrap();

        let output = output.lock().unwrap();
        let mut replies = output
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_slice(line).unwrap());
        assert_eq!(
            replies.next(),
            Some(json!({"jsonrpc":"2.0","id":1,"result":{"protocol":"0.1"}}))
        );
        replies.collect()
    }

    #[test]
    fn 上一次節拍還沒處理完_不送出下一次_處理完後繼續() {
        const INTERVAL: Duration = Duration::from_millis(5);
        const WATCHDOG: Duration = Duration::from_secs(20);
        let (sender, beats) = mpsc::channel();
        let ticker = Ticker::new(INTERVAL, move |beat| drop(sender.send(beat)));
        ticker.set_running(true);
        for _ in 0..2 {
            let beat = beats.recv_timeout(WATCHDOG).unwrap();
            assert!(beats.recv_timeout(INTERVAL * 10).is_err());
            drop(beat);
        }
    }

    #[test]
    fn 收到壞訊息_略過後照常回應下一個要求() {
        let replies =
            replies_after_initialize(&["{oops", r#"{"jsonrpc":"2.0","id":2,"method":"list"}"#]);
        assert_eq!(replies, [json!({"jsonrpc":"2.0","id":2,"result":{}})]);
    }

    #[test]
    fn 不認得的方法_回覆找不到方法() {
        let replies =
            replies_after_initialize(&[r#"{"jsonrpc":"2.0","id":2,"method":"dance","params":{}}"#]);
        assert_eq!(replies[0]["error"]["code"], -32601);
    }

    #[test]
    fn 參數格式錯誤_回覆參數錯誤() {
        let replies = replies_after_initialize(&[
            r#"{"jsonrpc":"2.0","id":2,"method":"set","params":{"items":7}}"#,
        ]);
        assert_eq!(replies[0]["error"]["code"], -32602);
    }

    #[test]
    fn 部分項目設定失敗_回覆送出的數量與失敗的項目() {
        let replies = replies_after_initialize(&[
            r#"{"jsonrpc":"2.0","id":2,"method":"set","params":{"items":[{"id":"a","value":-6},{"id":"unknown","value":true}]}}"#,
        ]);
        assert_eq!(
            replies[0]["result"],
            json!({"sent":1,"failed":[{"id":"unknown"}]})
        );
    }
}
