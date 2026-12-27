use std::io::ErrorKind;
use std::net::{Ipv4Addr, UdpSocket};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use sf_plugin_matrix::engine::Engine;
use sf_plugin_matrix::system::Windows;
use sf_plugin_matrix::target_port;
use sf_protocol::plugin::{self, Notifier, Plugin, Ticker};
use sf_protocol::{Catalog, Resolve, Resolved, SetFailure, SetItem, Watch};

const METER_INTERVAL: Duration = Duration::from_millis(33);

fn main() -> ExitCode {
    let port = match target_port(std::env::args().skip(1)) {
        Ok(port) => port,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let result = connect(port).and_then(|socket| {
        plugin::serve(move |notifier| MatrixPlugin::start(notifier, Arc::new(socket)))
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Matrix 插件停止：{error}");
            ExitCode::FAILURE
        }
    }
}

/// 只和本機的指定連接埠往來；其他來源的封包由系統略過。
fn connect(port: u16) -> std::io::Result<UdpSocket> {
    let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
    socket.connect((Ipv4Addr::LOCALHOST, port))?;
    Ok(socket)
}

type Call = Box<dyn FnOnce(&mut Engine<Windows>, Duration) + Send>;

enum Event {
    Packet(Vec<u8>),
    MeterTick,
    Call(Call),
}

struct MatrixPlugin {
    events: Sender<Event>,
    meters: Ticker,
}

impl MatrixPlugin {
    fn start(notifier: Notifier, socket: Arc<UdpSocket>) -> Self {
        let (events, received) = mpsc::channel();
        thread::spawn({
            let (socket, events) = (socket.clone(), events.clone());
            move || receive(&socket, &events)
        });
        thread::spawn(move || work(&received, &socket, notifier));
        let meters = Ticker::new(METER_INTERVAL, {
            let events = events.clone();
            // 工作執行緒只會和整個插件一起結束
            move || drop(events.send(Event::MeterTick))
        });
        Self { events, meters }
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
                eprintln!("無法接收 Matrix 的回覆：{error}");
                return;
            }
        }
    }
}

fn work(events: &Receiver<Event>, socket: &UdpSocket, notifier: Notifier) {
    let started = Instant::now();
    let mut engine = Engine::new(Windows::new(), notifier);
    loop {
        engine.advance(started.elapsed());
        for packet in engine.take_packets() {
            // 沒有開啟 Matrix 時會失敗，由逾時判斷離線
            let _ = socket.send(&packet);
        }
        let wait = engine.next_deadline().saturating_sub(started.elapsed());
        match events.recv_timeout(wait) {
            Ok(Event::Packet(packet)) => engine.receive(started.elapsed(), &packet),
            Ok(Event::MeterTick) => engine.tick_meters(started.elapsed()),
            Ok(Event::Call(call)) => call(&mut engine, started.elapsed()),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
