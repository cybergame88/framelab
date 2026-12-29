//! Các thiết bị, cầu nối và lượt phát lại đang chạy, cùng việc báo log và trạng thái cho giao diện.

use framelab_core::{tr, ts};
use framelab_core::config::{Bridge, Transport};
use framelab_core::value::hex;
use framelab_core::{Device, Fault, LogEvent};
use framelab_io::{
    Chunk, Command, LogSink, Replay, ReplayOptions, Running, RunningBridge, start, start_bridge, start_replay,
};
use framelab_io::remote::agent::Status as ShareStatus;
use framelab_io::remote::client::RemoteStatus;
use framelab_io::remote::usb::UsbStatus;
use serde::Serialize;
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use tokio::sync::{Mutex, oneshot};
use tokio::time::timeout;

/// Số dòng log tối đa chờ giao diện; nhiều hơn thì bỏ dòng cũ nhất.
const LOG_LIMIT: usize = 4000;
const LOG_BATCH: usize = 1000;

pub enum Item {
    Device(Box<Device>),
    Bridge(Box<Bridge>),
}

enum Active {
    Device(Running),
    Bridge(Box<RunningBridge>),
}

#[derive(Default)]
pub struct Runtime {
    active: Mutex<BTreeMap<String, (Active, LogSink)>>,
    /// Đang khởi động; tạo cổng ảo mất vài giây.
    starting: StdMutex<HashSet<String>>,
    replay: Mutex<Option<Replay>>,
    log: Arc<StdMutex<LogBuffer>>,
    pub remote: crate::remote::Remote,
}

#[derive(Default)]
struct LogBuffer {
    rows: VecDeque<Row>,
    dropped: u64,
}

#[derive(Serialize, Clone)]
struct Row {
    /// Unix ms
    t: f64,
    item: String,
    kind: &'static str,
    /// Kết nối liên quan
    who: Option<String>,
    message: Option<String>,
    text: String,
    hex: Option<String>,
    /// Mũi tên vừa chạy: [trạng thái hoặc null, thứ tự]
    fired: Option<(Option<String>, usize)>,
}

fn row(t: f64, item: &str, e: LogEvent) -> Row {
    let mut r = Row {
        t,
        item: item.into(),
        kind: "note",
        who: None,
        message: None,
        text: String::new(),
        hex: None,
        fired: None,
    };
    match e {
        LogEvent::Connected(c) => (r.kind, r.text) = ("link", tr!("Đã kết nối: {c}", "Connected: {c}", "已连接：{c}")),
        LogEvent::Disconnected(c) => (r.kind, r.text) = ("link", tr!("Đã ngắt: {c}", "Disconnected: {c}", "已断开：{c}")),
        LogEvent::Received { from, bytes } => (r.kind, r.who, r.hex) = ("rx", Some(from), Some(hex(&bytes))),
        LogEvent::Sent { to, message, bytes } => {
            (r.kind, r.who, r.message, r.hex) = ("tx", Some(to), message, Some(hex(&bytes)))
        }
        LogEvent::Decoded { message, fields } => {
            let fields: Vec<_> = fields.iter().map(|(k, v)| format!("{k} = {v}")).collect();
            (r.kind, r.message, r.text) = ("decoded", Some(message), fields.join(", "));
        }
        LogEvent::Unmatched { bytes, reasons } => {
            r.kind = "unmatched";
            r.text = tr!("Khung không khớp bản tin nào. {}", "The frame matches no message. {}", "该帧不匹配任何报文。{}", reasons.join("; "));
            r.hex = Some(hex(&bytes));
        }
        LogEvent::Junk { bytes, reason } => {
            (r.kind, r.text, r.hex) = ("unmatched", tr!("Bỏ qua: {reason}", "Skipped: {reason}", "已忽略：{reason}"), Some(hex(&bytes)))
        }
        LogEvent::State { from, to } => (r.kind, r.text) = ("state", format!("{from} → {to}")),
        LogEvent::Fired { state, index } => (r.kind, r.fired) = ("fired", Some((state, index))),
        LogEvent::Fault(s) => (r.kind, r.text) = ("fault", tr!("Tạo lỗi: {s}", "Fault: {s}", "故障注入：{s}")),
        LogEvent::Note(s) => r.text = s,
        LogEvent::Error(s) => (r.kind, r.text) = ("error", s),
    }
    r
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "kind")]
enum Status {
    Device {
        name: String,
        address: String,
        connections: usize,
        states: Vec<(String, String)>,
        variables: Vec<(String, String)>,
        fault: Option<(Fault, Option<u32>)>,
        received: u64,
        sent: u64,
        plugged: bool,
    },
    Bridge {
        name: String,
        /// a, b, rồi các phần mềm dùng chung.
        sides: Vec<Side>,
    },
}

#[derive(Serialize, Clone)]
struct Side {
    name: String,
    address: String,
    connections: Vec<String>,
    bytes: u64,
    lost: u64,
    missed: u64,
    plugged: bool,
    waiting: bool,
    remote: Option<RemoteStatus>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ReplayView {
    address: String,
    sent: u64,
    total: u64,
    received: u64,
    first_difference: Option<u64>,
    done: bool,
}

#[derive(Serialize, Clone)]
struct Snapshot {
    items: Vec<Status>,
    replay: Option<ReplayView>,
    share: Option<ShareStatus>,
    usb: Vec<UsbStatus>,
}

fn unix_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64() * 1000.0
}

fn not_running() -> &'static str {
    ts!("Thiết bị chưa chạy", "The device is not running", "设备未运行")
}

impl Runtime {
    pub fn sink(&self, name: &str) -> LogSink {
        let (sink, mut rx) = LogSink::new(4096);
        let (name, buffer, started) = (name.to_string(), self.log.clone(), unix_ms());
        tauri::async_runtime::spawn(async move {
            while let Some((at, e)) = rx.recv().await {
                let row = row(started + at.as_secs_f64() * 1000.0, &name, e);
                let mut b = buffer.lock().unwrap();
                if b.rows.len() >= LOG_LIMIT {
                    b.rows.pop_front();
                    b.dropped += 1;
                }
                b.rows.push_back(row);
            }
        });
        sink
    }

    pub async fn start(&self, item: Item) -> Result<(), String> {
        let name = match &item {
            Item::Device(d) => d.name.clone(),
            Item::Bridge(b) => b.name.clone(),
        };
        if self.active.lock().await.contains_key(&name) || !self.starting.lock().unwrap().insert(name.clone()) {
            return Err(tr!("{name} đang chạy rồi", "{name} is already running", "{name} 已在运行"));
        }
        let sink = self.sink(&name);
        let transports = match &item {
            Item::Device(d) => vec![&d.transport],
            Item::Bridge(b) => vec![&b.a, &b.b],
        };
        if transports.iter().any(|t| matches!(t, Transport::Remote(_)))
            && let Err(e) = self.remote.client().await
        {
            self.starting.lock().unwrap().remove(&name);
            return Err(format!("{name}: {e}"));
        }
        let started = match item {
            Item::Device(d) => start(*d, sink.clone()).await.map(Active::Device),
            Item::Bridge(b) => start_bridge(&b, sink.clone()).await.map(|b| Active::Bridge(Box::new(b))),
        };
        let result = match started {
            Ok(a) => {
                self.active.lock().await.insert(name.clone(), (a, sink));
                Ok(())
            }
            Err(e) => Err(format!("{name}: {e}")),
        };
        self.starting.lock().unwrap().remove(&name);
        result
    }

    pub async fn stop(&self, name: &str) {
        let removed = self.active.lock().await.remove(name);
        match removed {
            Some((Active::Device(r), _)) => r.stop().await,
            Some((Active::Bridge(b), _)) => b.stop().await,
            None => {}
        }
    }

    pub async fn stop_all(&self) {
        let names: Vec<_> = self.active.lock().await.keys().cloned().collect();
        for n in names {
            self.stop(&n).await;
        }
        self.stop_replay().await;
    }

    pub async fn command(&self, name: &str, command: Command) -> Result<(), String> {
        let sender = match self.active.lock().await.get(name) {
            Some((Active::Device(r), _)) => r.commands.clone(),
            _ => return Err(not_running().into()),
        };
        sender.send(command).await.map_err(|_| not_running().into())
    }

    pub async fn set_plugged(&self, name: &str, side: usize, plugged: bool) -> Result<(), String> {
        let active = self.active.lock().await;
        let result = match active.get(name) {
            Some((Active::Bridge(b), _)) if side < b.status().len() => {
                if plugged { b.plug(side).await } else { b.unplug(side).await }
            }
            Some((Active::Device(r), _)) => {
                let (sender, (tx, rx)) = (r.commands.clone(), oneshot::channel());
                drop(active);
                let command = if plugged { Command::Plug(tx) } else { Command::Unplug(tx) };
                sender.send(command).await.map_err(|_| not_running())?;
                rx.await.map_err(|_| not_running())?
            }
            _ => return Err(not_running().into()),
        };
        result.map_err(|e| e.to_string())
    }

    pub async fn remote_control(&self, name: &str, side: usize, ask: bool) -> Result<(), String> {
        match self.active.lock().await.get(name) {
            Some((Active::Bridge(b), _)) if side < 2 => b.remote_control(side, ask).map_err(|e| e.to_string()),
            _ => Err(not_running().into()),
        }
    }

    pub async fn start_replay(&self, chunks: Vec<Chunk>, o: ReplayOptions, t: &Transport) -> Result<(), String> {
        self.stop_replay().await;
        let replay = start_replay(chunks, o, t, self.sink(ts!("Phát lại", "Replay", "回放"))).await.map_err(|e| e.to_string())?;
        *self.replay.lock().await = Some(replay);
        Ok(())
    }

    pub async fn stop_replay(&self) {
        let replay = self.replay.lock().await.take();
        if let Some(r) = replay {
            r.stop().await;
        }
    }

    /// None khi đang bận (cắm, rút): giao diện giữ trạng thái cũ thay vì tưởng thiết bị đã dừng.
    async fn snapshot(&self) -> Option<Snapshot> {
        enum Source {
            Device(tokio::sync::mpsc::Sender<Command>, String),
            Ready(Status),
        }
        let sources: Vec<_> = {
            let active = self.active.try_lock().ok()?;
            active
                .iter()
                .map(|(name, (a, sink))| {
                    let dropped = sink.take_dropped();
                    if dropped > 0 {
                        self.log.lock().unwrap().dropped += dropped;
                    }
                    let source = match a {
                        Active::Device(r) => Source::Device(r.commands.clone(), r.address.clone()),
                        Active::Bridge(b) => Source::Ready(Status::Bridge {
                            name: name.clone(),
                            sides: b.status().into_iter().map(|s| Side {
                                name: s.name,
                                address: s.address,
                                connections: s.connections,
                                bytes: s.bytes,
                                lost: s.lost,
                                missed: s.missed,
                                plugged: s.plugged,
                                waiting: s.waiting,
                                remote: s.remote,
                            }).collect(),
                        }),
                    };
                    (name.clone(), source)
                })
                .collect()
        };
        let mut items = Vec::new();
        for (name, source) in sources {
            items.push(match source {
                Source::Ready(s) => s,
                Source::Device(commands, address) => {
                    let (tx, rx) = oneshot::channel();
                    commands.try_send(Command::Status(tx)).ok()?;
                    let s = timeout(Duration::from_millis(200), rx).await.ok()?.ok()?;
                    Status::Device {
                        name,
                        address,
                        connections: s.connections,
                        states: s.states,
                        variables: s.variables,
                        fault: s.fault,
                        received: s.received,
                        sent: s.sent,
                        plugged: s.plugged,
                    }
                }
            });
        }
        let replay = self.replay.try_lock().ok()?.as_ref().map(|r| {
            let s = r.status();
            ReplayView {
                address: r.address.clone(),
                sent: s.sent,
                total: s.total,
                received: s.received,
                first_difference: s.first_difference,
                done: s.done,
            }
        });
        Some(Snapshot { items, replay, share: self.remote.share_status().ok()?, usb: self.remote.usb_status().ok()? })
    }
}

/// Gửi log 20 lần mỗi giây và trạng thái 5 lần mỗi giây.
pub fn publish(app: AppHandle, runtime: Arc<Runtime>) {
    let (a, r) = (app.clone(), runtime.clone());
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(50)).await;
            let (mut rows, dropped) = {
                let mut b = r.log.lock().unwrap();
                let n = b.rows.len().min(LOG_BATCH);
                (b.rows.drain(..n).collect::<Vec<_>>(), std::mem::take(&mut b.dropped))
            };
            if dropped > 0 {
                let text = tr!("Dữ liệu về quá nhanh, đã bỏ {dropped} dòng log", "Data is arriving too fast, {dropped} log lines dropped", "数据到达过快，已丢弃 {dropped} 行日志");
                rows.push(row(unix_ms(), "", LogEvent::Error(text)));
            }
            if !rows.is_empty() {
                let _ = a.emit("log", rows);
            }
        }
    });
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(200)).await;
            if let Some(s) = runtime.snapshot().await {
                let _ = app.emit("status", s);
            }
        }
    });
}
