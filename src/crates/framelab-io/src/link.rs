//! Đầu nối: TCP, cổng COM có sẵn hoặc cổng COM ảo, dưới cùng một dạng.
//!
//! Mỗi đầu nối là một tác vụ. Nó báo sự kiện qua `Hub`, và nhận dữ liệu gửi đi qua `Conn` của từng
//! kết nối. Bỏ `Conn` thì phần đang chờ được gửi nốt rồi kết nối đóng lại.

use framelab_core::tr;
use crate::remote::client::{self, Shared};
use crate::{LogSink, rfc2217, serial, vport};
use framelab_core::config::{Parity, PortRef, Serial, Transport};
use framelab_core::{ConnId, LogEvent};
use std::fmt;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, mpsc};
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::{Instant, sleep, timeout};

/// Client TCP không nhận thêm được byte nào trong thời gian này thì bị ngắt.
const TCP_STALL: Duration = Duration::from_secs(5);

/// Thông số đường truyền, theo cách ghi của USB CDC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub baud: u32,
    pub data_bits: u8,
    /// 0 none, 1 odd, 2 even, 3 mark, 4 space
    pub parity: u8,
    /// 0 là 1 bit, 1 là 1.5 bit, 2 là 2 bit
    pub stop: u8,
}

impl Line {
    pub fn of(s: &Serial) -> Self {
        let parity = match s.parity {
            Parity::None => 0,
            Parity::Odd => 1,
            Parity::Even => 2,
        };
        Self { baud: s.baud, data_bits: s.data_bits, parity, stop: if s.stop_bits == 2 { 2 } else { 0 } }
    }

    /// Thời gian để `bytes` byte đi qua dây.
    pub fn duration(&self, bytes: usize) -> Duration {
        let half_bits = 2 * (1 + self.data_bits as u64 + (self.parity != 0) as u64) + 2 + self.stop as u64;
        Duration::from_nanos(bytes as u64 * half_bits * 500_000_000 / self.baud.max(1) as u64)
    }
}

impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let parity = ["N", "O", "E", "M", "S"].get(self.parity as usize).unwrap_or(&"?");
        let stop = ["1", "1.5", "2"].get(self.stop as usize).unwrap_or(&"?");
        write!(f, "{} {}{parity}{stop}", self.baud, self.data_bits)
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Control {
    Line(Line),
    /// DTR, RTS
    Signals(bool, bool),
}

#[derive(Debug, Clone)]
pub enum Out {
    Data(Vec<u8>),
    /// Đi cùng hàng với dữ liệu, để đổi baud đúng thời điểm.
    Control(Control),
}

pub struct Conn {
    pub name: String,
    pub writer: mpsc::Sender<Out>,
    /// Cổng COM không có khái niệm ngắt: đầu kia không đọc thì mất dữ liệu.
    pub serial: bool,
}

pub enum LinkEvent {
    Opened(ConnId, Conn),
    Data(ConnId, Vec<u8>),
    Closed(ConnId),
    /// Phần mềm ở phía cổng ảo vừa đổi thông số hoặc tín hiệu.
    Control(Control),
    /// Phần mềm đã mở cổng ảo và thông số đã ổn định.
    Ready(Line),
}

#[derive(Clone)]
pub struct Hub {
    pub events: mpsc::Sender<LinkEvent>,
    pub log: LogSink,
    next_id: Arc<AtomicU64>,
    /// Số lượt gửi được xếp hàng cho mỗi kết nối.
    queue: usize,
}

impl Hub {
    pub fn new(log: LogSink, queue: usize) -> (Self, mpsc::Receiver<LinkEvent>) {
        let (events, rx) = mpsc::channel(256);
        (Self { events, log, next_id: Arc::default(), queue }, rx)
    }

    /// Hub cho lần cắm lại: kênh sự kiện mới, số kết nối đếm tiếp.
    pub fn renew(&self) -> (Self, mpsc::Receiver<LinkEvent>) {
        let (events, rx) = mpsc::channel(256);
        (Self { events, ..self.clone() }, rx)
    }

    pub(crate) fn conn(&self, name: String, serial: bool) -> (ConnId, Conn, mpsc::Receiver<Out>) {
        let (writer, rx) = mpsc::channel(self.queue);
        (self.next_id.fetch_add(1, Ordering::Relaxed) + 1, Conn { name, writer, serial }, rx)
    }

    pub(crate) async fn send(&self, e: LinkEvent) {
        let _ = self.events.send(e).await;
    }
}

/// Ghi log lỗi mở cổng một lần, không lặp ở mỗi lượt thử lại.
#[derive(Default)]
pub(crate) struct Once(String);

impl Once {
    pub fn report(&mut self, log: &LogSink, text: String) {
        if self.0 != text {
            log.send(LogEvent::Note(text.clone()));
            self.0 = text;
        }
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

pub struct Link {
    /// Nơi để kết nối vào: "tcp://…", "COM10"…
    pub address: String,
    /// Như cấu hình, nhưng địa chỉ nghe là địa chỉ thật được cấp.
    transport: Transport,
    owner: String,
    task: JoinHandle<()>,
    /// Chỉ có ở cổng ảo: yêu cầu rút qua driver thay vì cắt ngang.
    detach: Option<Arc<Notify>>,
    /// Chỉ có ở đầu nối tới máy khác.
    pub remote: Option<Arc<Shared>>,
}

impl Drop for Link {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Link {
    /// `owner` phải là duy nhất: số seri của cổng ảo được tính từ nó.
    pub async fn start(owner: &str, transport: &Transport, hub: Hub) -> io::Result<Self> {
        let mut transport = transport.clone();
        let mut detach = None;
        let mut remote = None;
        let (address, task) = match &mut transport {
            Transport::TcpServer { listen } => {
                let listener = TcpListener::bind(&*listen)
                    .await
                    .map_err(|e| io::Error::new(e.kind(), tr!("Không mở được {listen}: {e}", "Could not open {listen}: {e}", "无法打开 {listen}：{e}")))?;
                *listen = listener.local_addr()?.to_string();
                (format!("tcp://{listen}"), tokio::spawn(accept(listener, hub)))
            }
            Transport::TcpClient { connect, reconnect_ms } => {
                let wait = Duration::from_millis(*reconnect_ms);
                (format!("tcp://{connect}"), tokio::spawn(dial(connect.clone(), wait, hub)))
            }
            Transport::Serial(s) => match s.port_ref().map_err(io::Error::other)? {
                #[cfg(windows)]
                PortRef::Virtual if crate::com0com::chosen() => crate::com0com::start(owner, s, hub).await?,
                PortRef::Virtual => {
                    #[cfg(windows)]
                    if let Some(e) = crate::com0com::missing() {
                        return Err(e);
                    }
                    let (address, task, stop) = vport::start(owner, s, hub).await?;
                    detach = Some(stop);
                    (address, task)
                }
                port => (s.port.clone(), tokio::spawn(serial::run(port, None, s.clone(), hub))),
            },
            Transport::Rfc2217(r) => (format!("rfc2217://{}", r.connect), tokio::spawn(rfc2217::run(r.clone(), hub))),
            Transport::Remote(r) => {
                r.device = r.device.trim().into();
                let shared = Arc::new(Shared::new(r));
                remote = Some(shared.clone());
                (r.device.clone(), tokio::spawn(client::run(client::installed()?, r.clone(), shared, hub)))
            }
        };
        Ok(Self { address, transport, owner: owner.into(), task, detach, remote })
    }

    /// Rút cáp: mọi kết nối mất ngay, không gửi nốt.
    pub async fn unplug(mut self) -> Unplugged {
        if let Some(stop) = &self.detach {
            stop.notify_one();
            let _ = timeout(Duration::from_secs(8), &mut self.task).await;
            vport::wait_gone(&self.address).await;
        }
        if !self.task.is_finished() {
            self.task.abort();
            let _ = (&mut self.task).await;
        }
        Unplugged { transport: self.transport.clone(), owner: self.owner.clone() }
    }
}

pub struct Unplugged {
    transport: Transport,
    owner: String,
}

impl Unplugged {
    /// Đầu nối chưa mở lần nào.
    pub fn new(owner: &str, transport: &Transport) -> Self {
        Self { transport: transport.clone(), owner: owner.into() }
    }

    pub async fn plug(&self, hub: Hub) -> io::Result<Link> {
        Link::start(&self.owner, &self.transport, hub).await
    }
}

/// Số kết nối cùng lúc tới một thiết bị. Thiết bị thật chỉ nhận vài kết nối.
const MAX_PEERS: usize = 64;

async fn accept(listener: TcpListener, hub: Hub) {
    let mut peers = JoinSet::new(); // bị huỷ cùng tác vụ này
    let mut full = false; // đã báo, chưa có chỗ trống lại
    loop {
        tokio::select! {
            r = listener.accept() => match r {
                Ok((s, addr)) if peers.len() >= MAX_PEERS => {
                    drop(s);
                    if !std::mem::replace(&mut full, true) {
                        hub.log.send(LogEvent::Error(tr!("Đã có {MAX_PEERS} kết nối, không nhận thêm {addr}", "There are already {MAX_PEERS} connections, {addr} was refused", "已有 {MAX_PEERS} 个连接，已拒绝 {addr}")));
                    }
                }
                Ok((s, addr)) => _ = peers.spawn(tcp(s, addr.to_string(), hub.clone())),
                Err(e) => {
                    hub.log.send(LogEvent::Error(tr!("Không nhận được kết nối: {e}", "Could not accept a connection: {e}", "无法接受连接：{e}")));
                    sleep(Duration::from_millis(100)).await;
                }
            },
            Some(_) = peers.join_next() => full = false,
        }
    }
}

/// Kết nối tới máy chủ, và nối lại mỗi khi mất.
async fn dial(address: String, wait: Duration, hub: Hub) {
    let mut once = Once::default();
    loop {
        match TcpStream::connect(&address).await {
            Ok(s) => {
                once.clear();
                tcp(s, address.clone(), hub.clone()).await;
            }
            Err(e) => once.report(&hub.log, tr!("Chưa kết nối được {address}, sẽ thử lại: {e}", "Not connected to {address} yet, will retry: {e}", "尚未连接到 {address}，将重试：{e}")),
        }
        sleep(wait.max(Duration::from_millis(10))).await;
    }
}

async fn tcp(stream: TcpStream, name: String, hub: Hub) {
    let _ = stream.set_nodelay(true);
    let (mut r, mut w) = stream.into_split();
    let (id, conn, mut queue) = hub.conn(name.clone(), false);
    hub.send(LinkEvent::Opened(id, conn)).await;
    let read = async {
        let mut buf = vec![0; 4096];
        loop {
            match r.read(&mut buf).await {
                Ok(0) => return true,
                Ok(n) => hub.send(LinkEvent::Data(id, buf[..n].to_vec())).await,
                Err(_) => return false,
            }
        }
    };
    let write = async {
        while let Some(out) = queue.recv().await {
            let Out::Data(bytes) = out else { continue };
            match timeout(TCP_STALL, w.write_all(&bytes)).await {
                Ok(Ok(())) => {}
                Ok(Err(_)) => return,
                Err(_) => {
                    hub.log.send(LogEvent::Error(tr!("{name} không đọc dữ liệu, ngắt kết nối", "{name} is not reading data, disconnected", "{name} 未读取数据，已断开连接")));
                    return;
                }
            }
        }
        let _ = w.shutdown().await;
    };
    tokio::pin!(write);
    let half_closed = tokio::select! {
        r = read => r,
        _ = &mut write => false,
    };
    hub.send(LinkEvent::Closed(id)).await;
    if half_closed {
        // Đầu kia chỉ ngừng gửi: vẫn trả nốt phần đang chờ.
        let _ = timeout(Duration::from_secs(1), write).await;
    }
}

/// Tính thời điểm truyền xong, khi các lượt truyền nối đuôi nhau.
pub(crate) struct Pacer(pub Instant);

impl Pacer {
    pub fn add(&mut self, cost: Duration) -> Instant {
        self.0 = self.0.max(Instant::now()) + cost;
        self.0
    }
}
