//! 所有要求、系統通知與定時工作都在同一個執行緒處理，規則不需要考慮同時執行。

use std::io;
use std::process;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use sf_protocol::plugin::{self, Beat, Notifier, Plugin, Ticker};
use sf_protocol::{Catalog, Configure, Icon, KnownRoute, RunEvent, Set, Watch};

use crate::audio::Audio;
use crate::mixer::Mixer;

const METER_INTERVAL: Duration = Duration::from_millis(33);
/// 沒有任何工作時的等待時間，只是為了讓等待有上限。
const IDLE: Duration = Duration::from_secs(3600);

type Call<A> = Box<dyn FnOnce(&mut Mixer<A>, Duration) + Send>;

enum Message<A: Audio> {
    Signal(A::Signal),
    MeterTick(Beat),
    Call(Call<A>),
}

/// 讓系統通知從任何執行緒送到工作執行緒。
pub struct Signals<S>(Box<dyn Fn(S) + Send + Sync>);

impl<S> Signals<S> {
    pub fn new(send: impl Fn(S) + Send + Sync + 'static) -> Self {
        Self(Box::new(send))
    }

    pub fn send(&self, signal: S) {
        (self.0)(signal);
    }
}

/// 執行插件，直到 SoundFader 要求結束。`open` 在工作執行緒執行，因為 COM 以執行緒為單位啟用。
pub fn serve<A: Audio + 'static>(
    open: impl FnOnce(Signals<A::Signal>) -> Result<A, String> + Send + 'static,
) -> io::Result<()> {
    plugin::serve(|notifier| WindowsPlugin::start(notifier, open))
}

struct WindowsPlugin<A: Audio> {
    messages: Sender<Message<A>>,
    meters: Ticker,
}

impl<A: Audio + 'static> WindowsPlugin<A> {
    fn start(
        notifier: Notifier,
        open: impl FnOnce(Signals<A::Signal>) -> Result<A, String> + Send + 'static,
    ) -> Self {
        let (messages, received) = mpsc::channel();
        plugin::spawn_worker({
            let messages = messages.clone();
            move || {
                // 接收端只會和整個插件一起結束，送不出去時不需要處理
                let signals =
                    Signals::new(move |signal| drop(messages.send(Message::Signal(signal))));
                match open(signals) {
                    Ok(audio) => work(&received, Mixer::new(audio, notifier)),
                    Err(error) => {
                        // 結束後由插件管理員隔一段時間重新啟動
                        eprintln!("無法使用 Windows 音效：{error}");
                        process::exit(1);
                    }
                }
            }
        });
        let meters = Ticker::new(METER_INTERVAL, {
            let messages = messages.clone();
            move |beat| drop(messages.send(Message::MeterTick(beat)))
        });
        Self { messages, meters }
    }

    /// 交給工作執行緒處理，並等待結果。
    fn call<T: Send + 'static>(
        &self,
        action: impl FnOnce(&mut Mixer<A>, Duration) -> T + Send + 'static,
    ) -> T {
        let (reply, result) = mpsc::channel();
        let call = Message::Call(Box::new(move |mixer: &mut Mixer<A>, now| {
            drop(reply.send(action(mixer, now)));
        }));
        self.messages
            .send(call)
            .unwrap_or_else(|_| panic!("工作執行緒不會提早結束"));
        result.recv().expect("每個要求都會得到結果")
    }
}

impl<A: Audio + 'static> Plugin for WindowsPlugin<A> {
    fn list(&mut self, _: Vec<KnownRoute>) -> Catalog {
        self.call(|mixer, _| mixer.list())
    }

    fn watch(&mut self, watch: Watch) {
        let has_meters = self.call(move |mixer, _| mixer.watch(watch));
        self.meters.set_running(has_meters);
    }

    fn set(&mut self, set: Set) {
        self.call(move |mixer, now| mixer.set(now, set));
    }

    fn run(&mut self, command: &str, _: RunEvent) -> plugin::Result<()> {
        let id = command.to_owned();
        let open = self.call(move |mixer, _| mixer.command(&id))?;
        // 開啟 App 可能要很久：先回覆，否則會被當成卡住而重新啟動
        let (id, messages) = (command.to_owned(), self.messages.clone());
        plugin::spawn_worker(move || {
            if let Err(error) = open() {
                eprintln!("無法執行 {id}：{error}");
                let failed = move |mixer: &mut Mixer<A>, _| mixer.command_failed(&id);
                drop(messages.send(Message::Call(Box::new(failed))));
            }
        });
        Ok(())
    }

    fn configure(&mut self, Configure { values, .. }: Configure) -> plugin::Result<()> {
        self.call(move |mixer, _| mixer.configure(&values))
    }

    fn icon(&mut self, id: &str) -> plugin::Result<Icon> {
        let id = id.to_owned();
        self.call(move |mixer, _| mixer.icon(&id))
    }
}

fn work<A: Audio>(messages: &Receiver<Message<A>>, mut mixer: Mixer<A>) {
    let started = Instant::now();
    loop {
        let wait = mixer
            .next_deadline()
            .map_or(IDLE, |deadline| deadline.saturating_sub(started.elapsed()));
        match messages.recv_timeout(wait) {
            Ok(Message::Signal(signal)) => mixer.signal(started.elapsed(), signal),
            Ok(Message::MeterTick(_beat)) => mixer.tick_meters(),
            Ok(Message::Call(call)) => call(&mut mixer, started.elapsed()),
            Err(RecvTimeoutError::Timeout) => mixer.advance(started.elapsed()),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
