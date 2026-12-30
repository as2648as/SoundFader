use std::io::ErrorKind;
use std::net::{Ipv4Addr, UdpSocket};
use std::process::{self, ExitCode};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use sf_plugin_matrix::engine::Engine;
use sf_plugin_matrix::page::Settings;
use sf_plugin_matrix::system::Windows;
use sf_plugin_matrix::{Target, page, target};
use sf_protocol::plugin::{self, Beat, Notifier, Plugin, Ticker};
use sf_protocol::{Catalog, Resolve, Resolved, SetFailure, SetItem, SettingValues, Watch};

const METER_INTERVAL: Duration = Duration::from_millis(33);

fn main() -> ExitCode {
    let target = match target(std::env::args().skip(1)) {
        Ok(target) => target,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0));
    let result = socket.and_then(|socket| {
        plugin::serve(move |notifier| MatrixPlugin::start(target, notifier, Arc::new(socket)))
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Matrix 插件停止：{error}");
            ExitCode::FAILURE
        }
    }
}

type Call = Box<dyn FnOnce(&mut Engine<Windows>, Duration) + Send>;

enum Event {
    Packet(Vec<u8>),
    MeterTick(Beat),
    Call(Call),
    Configure(Settings),
}

struct MatrixPlugin {
    target: Target,
    is_configured: bool,
    events: Sender<Event>,
    meters: Ticker,
}

impl MatrixPlugin {
    fn start(target: Target, notifier: Notifier, socket: Arc<UdpSocket>) -> Self {
        notifier.send(&page::form(target));
        let (events, received) = mpsc::channel();
        plugin::spawn_worker({
            let (socket, events) = (socket.clone(), events.clone());
            move || receive(&socket, &events)
        });
        plugin::spawn_worker(move || work(&received, &socket, notifier));
        let meters = Ticker::new(METER_INTERVAL, {
            let events = events.clone();
            // 工作執行緒只會和整個插件一起結束
            move |beat| drop(events.send(Event::MeterTick(beat)))
        });
        Self {
            target,
            is_configured: false,
            events,
            meters,
        }
    }

    /// 交給工作執行緒處理，並等待結果。
    fn call<T: Send + 'static>(
        &self,
        action: impl FnOnce(&mut Engine<Windows>, Duration, Box<dyn FnOnce(T) + Send>) + Send + 'static,
    ) -> T {
        let (reply, result) = mpsc::channel();
        let call = Event::Call(Box::new(move |engine, now| {
            action(engine, now, Box::new(move |value| drop(reply.send(value))));
        }));
        self.events.send(call).expect("工作執行緒不會提早結束");
        result.recv().expect("每個要求都會得到結果")
    }
}

impl Plugin for MatrixPlugin {
    fn list(&mut self) -> Catalog {
        self.call(|engine, _, reply| reply(engine.list()))
    }

    fn watch(&mut self, watch: Watch) {
        let has_meters = self.call(move |engine, now, reply| reply(engine.watch(now, &watch)));
        self.meters.set_running(has_meters);
    }

    fn set(&mut self, items: Vec<SetItem>) -> Vec<SetFailure> {
        self.call(move |engine, now, reply| engine.set(now, items, reply))
    }

    fn run(&mut self, command: &str) -> plugin::Result<()> {
        let command = command.to_owned();
        self.call(move |engine, now, reply| reply(engine.run(now, &command)))
    }

    fn configure(&mut self, values: SettingValues) -> plugin::Result<()> {
        let settings = page::settings(self.target, &values);
        // 第一次就不能接受時用預設值，否則會一直沒有連線
        let first = (!self.is_configured).then_some(Settings {
            port: self.target.port,
            recovers: false,
        });
        self.is_configured = true;
        if let Some(settings) = settings.as_ref().ok().copied().or(first) {
            // 工作執行緒只會和整個插件一起結束
            let _ = self.events.send(Event::Configure(settings));
        }
        settings.map(drop)
    }

    fn resolve(&mut self, route: Resolve) -> plugin::Result<Resolved> {
        self.call(move |engine, now, reply| engine.resolve(now, &route, reply))
    }
}

fn receive(socket: &UdpSocket, events: &Sender<Event>) {
    let mut buffer = [0; 65536];
    loop {
        match socket.recv(&mut buffer) {
            Ok(length) => {
                if events
                    .send(Event::Packet(buffer[..length].to_vec()))
                    .is_err()
                {
                    return;
                }
            }
            // Matrix 沒有開啟時，Windows 會用這個錯誤回應上一次送出的封包
            Err(error) if error.kind() == ErrorKind::ConnectionReset => {}
            Err(error) => {
                // 結束後由插件管理員重新啟動；只停止接收的話會一直顯示離線
                eprintln!("無法接收 Matrix 的回覆：{error}");
                process::exit(1);
            }
        }
    }
}

/// 只和本機的指定連接埠往來；其他來源的封包由系統略過。
fn connect(socket: &UdpSocket, port: u16) -> Option<u16> {
    match socket.connect((Ipv4Addr::LOCALHOST, port)) {
        Ok(()) => Some(port),
        Err(error) => {
            eprintln!("無法使用連接埠 {port}：{error}");
            None
        }
    }
}

fn work(events: &Receiver<Event>, socket: &UdpSocket, notifier: Notifier) {
    let started = Instant::now();
    let mut engine = Engine::new(Windows::open(), notifier);
    // 收到設定才知道要連到哪裡，在那之前不送出任何封包
    let mut current = None;
    while current.is_none() {
        match events.recv() {
            Ok(Event::Configure(settings)) => {
                engine.set_recovery(settings.recovers);
                current = connect(socket, settings.port);
            }
            Ok(Event::Call(call)) => call(&mut engine, started.elapsed()),
            Ok(Event::Packet(_) | Event::MeterTick(_)) => {}
            Err(_) => return,
        }
    }
    loop {
        engine.advance(started.elapsed());
        for packet in engine.take_packets() {
            // 沒有開啟 Matrix 時會失敗，由逾時判斷離線
            let _ = socket.send(&packet);
        }
        let wait = engine.next_deadline().saturating_sub(started.elapsed());
        match events.recv_timeout(wait) {
            Ok(Event::Packet(packet)) => engine.receive(started.elapsed(), &packet),
            Ok(Event::MeterTick(_beat)) => engine.tick_meters(started.elapsed()),
            Ok(Event::Call(call)) => call(&mut engine, started.elapsed()),
            Ok(Event::Configure(Settings { port, recovers })) => {
                engine.set_recovery(recovers);
                if current != Some(port) {
                    current = connect(socket, port).or(current);
                    engine.reconnect(started.elapsed());
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
