//! Chạy thiết bị giả lập và cầu nối trên kết nối thật: TCP, cổng COM có sẵn, cổng COM ảo.

mod bridge;
mod capture;
#[cfg(windows)]
mod com0com;
pub mod firewall;
mod learn;
mod link;
#[cfg(windows)]
pub mod manage;
mod names;
pub mod plugins;
pub mod ports;
pub mod remote;
mod rfc2217;
mod serial;
pub mod system;
pub mod update;
pub mod usbipd;
mod vport;

pub use bridge::{RunningBridge, SideStatus, start_bridge};
pub use capture::{Chunk, Replay, ReplayOptions, ReplayStatus, read_capture, start_replay};
pub use learn::{Learned, learn};
pub use link::Line;

use framelab_core::{tr, ts};
use framelab_core::config::Transport;
use capture::Recorder;
use framelab_core::{ConnId, Device, Engine, Fault, Input, LogEvent, Output};
use link::{Conn, Hub, Link, LinkEvent, Out};
use std::collections::{HashMap, HashSet};
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time::Instant;

/// Số lượt gửi được xếp hàng cho một kết nối. Đầu nhận chậm hơn mức này thì bị ngắt.
const SEND_QUEUE: usize = 256;

pub enum Command {
    Button(String),
    SetVariable(String, String),
    /// Gửi tay một bản tin, kèm giá trị các trường.
    Send(String, Vec<(String, String)>),
    SendRaw(Vec<u8>),
    Fault(Option<Fault>, Option<u32>),
    Preview(String, Vec<(String, String)>, oneshot::Sender<Result<Vec<u8>, String>>),
    Restart,
    /// Mô phỏng rút cáp.
    Unplug(oneshot::Sender<io::Result<()>>),
    Plug(oneshot::Sender<io::Result<()>>),
    Stop,
    Status(oneshot::Sender<Status>),
}

#[derive(Debug, Clone)]
pub struct Status {
    pub connections: usize,
    pub states: Vec<(String, String)>,
    pub variables: Vec<(String, String)>,
    /// Lỗi đang bật và số lần còn lại.
    pub fault: Option<(Fault, Option<u32>)>,
    /// Tổng số byte nhận từ phần mềm và gửi cho phần mềm.
    pub received: u64,
    pub sent: u64,
    pub plugged: bool,
}

/// Thiết bị đang chạy; dừng khi bị huỷ.
pub struct Running {
    pub commands: mpsc::Sender<Command>,
    /// Nơi phần mềm kết nối vào: "tcp://…" hoặc tên cổng COM.
    pub address: String,
    task: JoinHandle<()>,
}

impl Running {
    /// Dừng hẳn và chờ cổng ảo biến mất. Nên gọi trước khi thoát chương trình: nếu FrameLab đang mở
    /// chính cổng ảo của nó mà thoát ngang, Windows có thể treo tiến trình một lúc.
    pub async fn stop(mut self) {
        let _ = self.commands.send(Command::Stop).await;
        let _ = (&mut self.task).await;
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Đường ghi log. Không bao giờ chặn thiết bị: người đọc chậm thì log bị bỏ và được đếm.
#[derive(Clone)]
pub struct LogSink {
    tx: mpsc::Sender<(Duration, LogEvent)>,
    dropped: Arc<AtomicU64>,
    started: Instant,
}

impl LogSink {
    pub fn new(capacity: usize) -> (Self, mpsc::Receiver<(Duration, LogEvent)>) {
        let (tx, rx) = mpsc::channel(capacity);
        (Self { tx, dropped: Arc::default(), started: Instant::now() }, rx)
    }

    /// Số dòng log đã bỏ kể từ lần hỏi trước.
    pub fn take_dropped(&self) -> u64 {
        self.dropped.swap(0, Ordering::Relaxed)
    }

    pub fn send(&self, e: LogEvent) {
        if self.tx.try_send((self.started.elapsed(), e)).is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

pub(crate) fn unplug_error(plugged: bool) -> io::Error {
    io::Error::other(if plugged { ts!("đang cắm rồi", "already plugged in", "已经插入") } else { ts!("đã rút rồi", "already unplugged", "已经拔出") })
}

pub async fn start(device: Device, log: LogSink) -> io::Result<Running> {
    let record = device.record.as_deref().map(Recorder::open).transpose()?;
    let (hub, events) = Hub::new(log.clone(), SEND_QUEUE);
    let (commands, command_rx) = mpsc::channel(32);
    let link = Link::start(&device.name, &device.transport, hub.clone()).await?;
    let address = link.address.clone();
    let expected = match &device.transport {
        Transport::Serial(s) => Some(Line::of(s)),
        _ => None,
    };
    let engine = Engine::new(Arc::new(device));
    let session = Session { engine, peers: HashMap::new(), stalled: HashSet::new(), log, started: Instant::now(), expected, record, bytes: [0; 2] };
    let task = tokio::spawn(session.run(link, hub, events, command_rx));
    Ok(Running { commands, address, task })
}

struct Session {
    engine: Engine,
    peers: HashMap<ConnId, Conn>,
    /// Các cổng COM đang bị bỏ dữ liệu vì không ai đọc.
    stalled: HashSet<ConnId>,
    log: LogSink,
    started: Instant,
    /// Thông số khai báo cho cổng COM, để cảnh báo khi phần mềm mở lệch.
    expected: Option<Line>,
    record: Option<Recorder>,
    /// Byte nhận từ phần mềm, byte gửi đi.
    bytes: [u64; 2],
}

impl Session {
    async fn run(
        mut self,
        link: Link,
        hub: Hub,
        mut events: mpsc::Receiver<LinkEvent>,
        mut commands: mpsc::Receiver<Command>,
    ) {
        let mut link = Ok(link); // Err: đang rút
        loop {
            let deadline = self.engine.next_deadline().and_then(|ms| self.started.checked_add(Duration::from_millis(ms)));
            tokio::select! {
                Some(e) = events.recv() => self.event(e),
                command = commands.recv() => match command {
                    None => return,
                    Some(Command::Stop) => {
                        if let Ok(l) = link {
                            l.unplug().await;
                        }
                        return;
                    }
                    Some(Command::Button(b)) => self.input(Input::Button(&b)),
                    Some(Command::SetVariable(n, v)) => self.input(Input::SetVariable(&n, &v)),
                    Some(Command::Restart) => self.input(Input::Restart),
                    Some(Command::Send(m, with)) => self.input(Input::Send(&m, &with)),
                    Some(Command::SendRaw(b)) => self.input(Input::SendRaw(&b)),
                    Some(Command::Fault(f, times)) => self.input(Input::Fault(f, times)),
                    Some(Command::Preview(m, with, reply)) => _ = reply.send(self.engine.preview(&m, &with)),
                    Some(Command::Status(reply)) => _ = reply.send(self.status(link.is_ok())),
                    Some(Command::Unplug(reply)) => {
                        let result;
                        (link, result) = match link {
                            Ok(l) => (Err(l.unplug().await), Ok(())),
                            Err(u) => (Err(u), Err(unplug_error(false))),
                        };
                        events = hub.renew().1; // bỏ những gì còn sót của lần cắm cũ
                        let ids: Vec<_> = self.peers.keys().copied().collect();
                        ids.into_iter().for_each(|id| self.close(id));
                        let _ = reply.send(result);
                    }
                    Some(Command::Plug(reply)) => {
                        let result = match &link {
                            Ok(_) => Err(unplug_error(true)),
                            Err(u) => {
                                let (hub, rx) = hub.renew();
                                match u.plug(hub).await {
                                    Ok(l) => {
                                        (link, events) = (Ok(l), rx);
                                        Ok(())
                                    }
                                    Err(e) => Err(e),
                                }
                            }
                        };
                        let _ = reply.send(result);
                    }
                },
                _ = async { tokio::time::sleep_until(deadline.unwrap_or(self.started)).await }, if deadline.is_some() => {
                    self.input(Input::Tick)
                }
            }
        }
    }

    fn event(&mut self, e: LinkEvent) {
        match e {
            LinkEvent::Opened(id, conn) => {
                let name = conn.name.clone();
                self.peers.insert(id, conn);
                self.input(Input::Connected(id, name));
            }
            LinkEvent::Data(id, bytes) => {
                if self.peers.contains_key(&id) {
                    self.count(0, &bytes);
                    self.input(Input::Data(id, &bytes));
                }
            }
            // Đã ngắt từ phía thiết bị thì engine đã được báo rồi.
            LinkEvent::Closed(id) => self.close(id),
            LinkEvent::Control(..) => {}
            LinkEvent::Ready(line) => match self.expected {
                Some(want) if want != line => self.log.send(LogEvent::Error(tr!(
                    "Phần mềm mở cổng với {line}, thiết bị dùng {want}: với thiết bị thật dữ liệu sẽ bị sai", "The software opened the port with {line} but the device uses {want}: with the real device the data would be garbled", "软件以 {line} 打开端口，而设备使用 {want}：真实设备上数据会出错"
                ))),
                _ => self.log.send(LogEvent::Note(tr!("Phần mềm mở cổng với {line}", "The software opened the port with {line}", "软件打开端口，参数 {line}"))),
            },
        }
    }

    fn close(&mut self, id: ConnId) {
        // Bỏ `Conn` thì dữ liệu đang chờ được gửi nốt rồi kết nối đóng.
        self.stalled.remove(&id);
        if self.peers.remove(&id).is_some() {
            self.input(Input::Disconnected(id));
        }
    }

    fn input(&mut self, input: Input) {
        let now = self.started.elapsed().as_millis() as u64;
        let mut to_close = Vec::new();
        // Gộp những gì gửi cùng lúc thành một lượt: một lần đọc có thể chứa hàng trăm lệnh, và trả lời
        // từng lệnh sẽ làm đầy hàng đợi trước khi tác vụ gửi kịp chạy.
        let mut sends: Vec<(ConnId, Vec<u8>)> = Vec::new();
        for out in self.engine.handle(now, input) {
            match out {
                Output::Log(e) => self.log.send(e),
                Output::Close(id) => to_close.push(id),
                Output::Send(id, bytes) if self.peers.contains_key(&id) => {
                    self.count(1, &bytes);
                    match sends.iter_mut().find(|(i, _)| *i == id) {
                        Some((_, all)) => all.extend(bytes),
                        None => sends.push((id, bytes)),
                    }
                }
                Output::Send(..) => {}
            }
        }
        for (id, bytes) in sends {
            let p = &self.peers[&id];
            match p.writer.try_send(Out::Data(bytes)) {
                Err(mpsc::error::TrySendError::Full(_)) if p.serial => {
                    if self.stalled.insert(id) {
                        self.log.send(LogEvent::Error(tr!("{}: không ai đọc, dữ liệu bị bỏ", "{}: nobody is reading, data dropped", "{}：没有程序读取，数据被丢弃", p.name)));
                    }
                }
                Err(mpsc::error::TrySendError::Full(_)) => {
                    self.log.send(LogEvent::Error(ts!("Đầu nhận không đọc kịp, ngắt kết nối", "The receiver reads too slowly, disconnected", "接收方读取过慢，已断开连接").into()));
                    to_close.push(id);
                }
                _ => _ = self.stalled.remove(&id),
            }
        }
        to_close.into_iter().for_each(|id| self.close(id));
    }

    fn count(&mut self, side: usize, bytes: &[u8]) {
        self.bytes[side] += bytes.len() as u64;
        if let Some(r) = &self.record {
            r.data(side, bytes);
        }
    }

    fn status(&self, plugged: bool) -> Status {
        let e = &self.engine;
        Status {
            connections: e.connection_count(),
            states: e.states(),
            variables: e.variables().into_iter().map(|(k, v)| (k, v.to_string())).collect(),
            fault: e.fault(),
            received: self.bytes[0],
            sent: self.bytes[1],
            plugged,
        }
    }
}
