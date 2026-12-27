use std::io::{self, ErrorKind};
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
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
    let mut buffer = [0; 2048];
    let mut client: Option<SocketAddr> = None;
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
            at.saturating_sub(started.elapsed())
                .clamp(Duration::from_millis(1), CHECK_INTERVAL)
        });
        socket
            .set_read_timeout(Some(wait))
            .expect("等待時間一定大於 0");
        match socket.recv_from(&mut buffer) {
            Ok((length, from)) => {
                client = Some(from);
                lock(matrix).receive(started.elapsed(), &buffer[..length]);
            }
            Err(error)
                if matches!(
                    error.kind(),
                    // Windows 會用 ConnectionReset 表示上一次的對象已經關閉
                    ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::ConnectionReset
                ) => {}
            Err(error) => {
                eprintln!("假的 Matrix 停止：{error}");
                return;
            }
        }
    }
}
