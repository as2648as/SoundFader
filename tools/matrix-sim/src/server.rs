use std::io::{self, ErrorKind};
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::Matrix;

/// 用 UDP 提供服務的假 Matrix，只接受本機連線；丟棄時停止。
///
/// 連接埠一律由系統分配，不會和真的 Matrix 相同。
pub struct Server {
    port: u16,
    matrix: Arc<Mutex<Matrix>>,
    stopped: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    pub fn start(matrix: Matrix) -> io::Result<Self> {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = socket.local_addr()?.port();
        let matrix = Arc::new(Mutex::new(matrix));
        let stopped = Arc::new(AtomicBool::new(false));
        let thread = thread::spawn({
            let (matrix, stopped) = (matrix.clone(), stopped.clone());
            move || serve(&socket, &matrix, &stopped)
        });
        Ok(Self {
            port,
            matrix,
            stopped,
            thread: Some(thread),
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// 讀取或改變假 Matrix 的狀態。
    pub fn matrix(&self) -> MutexGuard<'_, Matrix> {
        lock(&self.matrix)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            // 服務執行緒只在程式有錯時失敗，錯誤訊息已經印出
            let _ = thread.join();
        }
    }
}

fn lock(matrix: &Mutex<Matrix>) -> MutexGuard<'_, Matrix> {
    matrix.lock().unwrap_or_else(PoisonError::into_inner)
}

fn serve(socket: &UdpSocket, matrix: &Mutex<Matrix>, stopped: &AtomicBool) {
    /// 多久確認一次要不要停止。
    const CHECK_INTERVAL: Duration = Duration::from_millis(50);

    let started = Instant::now();
    let mut client: Option<SocketAddr> = None;
    let (sender, received) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(|| receive(socket, &sender, stopped));
        while !stopped.load(Ordering::Relaxed) {
            let next = {
                let mut matrix = lock(matrix);
                while let Some(reply) = matrix.reply(started.elapsed()) {
                    if let Some(client) = client {
                        // 對方已經關閉時會失敗，和真的網路一樣不處理
                        let _ = socket.send_to(&reply, client);
                    }
                }
                matrix.next_reply()
            };
            let wait = next.map_or(CHECK_INTERVAL, |at| {
                at.saturating_sub(started.elapsed()).min(CHECK_INTERVAL)
            });
            if let Ok((from, datagram)) = received.recv_timeout(wait) {
                client = Some(from);
                lock(matrix).receive(started.elapsed(), &datagram);
            }
        }
        // 接收沒有逾時，要送一個封包給自己才會醒來
        if let Ok(own) = socket.local_addr() {
            let _ = socket.send_to(&[], own);
        }
    });
}

/// 在另一個執行緒一直接收。Windows 的接收設定逾時後，剛好在逾時的瞬間到達的封包可能遺失。
fn receive(socket: &UdpSocket, sender: &Sender<(SocketAddr, Vec<u8>)>, stopped: &AtomicBool) {
    let mut buffer = [0; 2048];
    while !stopped.load(Ordering::Relaxed) {
        match socket.recv_from(&mut buffer) {
            Ok((length, from)) => {
                let _ = sender.send((from, buffer[..length].to_vec()));
            }
            // Windows 用這個錯誤表示上一次的對象已經關閉
            Err(error) if error.kind() == ErrorKind::ConnectionReset => {}
            Err(error) => {
                eprintln!("假的 Matrix 停止：{error}");
                return;
            }
        }
    }
}
