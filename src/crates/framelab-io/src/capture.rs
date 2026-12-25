//! File lưu lượng: mỗi dòng một JSON `{"ms":…,"from":"a"|"b","hex":"…"}`, và phát lại file đó.
//! "a" là phía phần mềm, "b" là phía thiết bị.

use framelab_core::{tr, ts};
use crate::link::{Hub, Link, LinkEvent, Out};
use crate::LogSink;
use framelab_core::LogEvent;
use framelab_core::config::Transport;
use framelab_core::value::parse_hex;
use serde::Deserialize;
use std::fs::File;
use std::io::{self, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, mpsc as std_mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::task::JoinHandle;

pub(crate) const SIDES: [&str; 2] = ["a", "b"];

#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    pub ms: f64,
    /// 0 là a, 1 là b.
    pub side: usize,
    pub bytes: Vec<u8>,
}

/// Đọc file lưu lượng. File ghi nhiều lần thì lấy lần cuối.
pub fn read_capture(text: &str) -> Result<Vec<Chunk>, String> {
    #[derive(Deserialize)]
    struct Row {
        #[serde(rename = "framelabCapture")]
        header: Option<u32>,
        ms: Option<f64>,
        from: Option<String>,
        hex: Option<String>,
    }
    let mut out = Vec::new();
    let mut seen = false;
    for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let bad = |why: String| tr!("Dòng {}: {why}", "Line {}: {why}", "第 {} 行：{why}", i + 1);
        let row: Row = serde_json::from_str(line).map_err(|e| bad(e.to_string()))?;
        match row {
            Row { header: Some(1), .. } => {
                seen = true;
                out.clear();
            }
            Row { header: Some(v), .. } => return Err(bad(tr!("phiên bản {v} chưa được hỗ trợ", "version {v} is not supported", "不支持版本 {v}"))),
            Row { ms: Some(ms), from: Some(from), hex: Some(hex), .. } if ms.is_finite() && ms >= 0.0 => {
                let side = SIDES.iter().position(|s| *s == from).ok_or(bad(tr!("from '{from}' phải là a hoặc b", "from '{from}' must be a or b", "from '{from}' 必须为 a 或 b")))?;
                out.push(Chunk { ms, side, bytes: parse_hex(&hex).map_err(bad)? });
            }
            _ => return Err(bad(ts!("cần có ms, from và hex", "needs ms, from and hex", "需要 ms、from 和 hex").into())),
        }
    }
    if !seen {
        return Err(ts!("Đây không phải file lưu lượng của FrameLab", "This is not a FrameLab recording", "这不是 FrameLab 的录制文件").into());
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReplayStatus {
    pub sent: u64,
    pub total: u64,
    pub received: u64,
    /// Số byte nhận được khác với bản ghi, tính từ chỗ khác đầu tiên.
    pub first_difference: Option<u64>,
    pub done: bool,
}

pub struct ReplayOptions {
    /// Đóng vai phía nào: 0 là phần mềm, 1 là thiết bị.
    pub side: usize,
    pub speed: f64,
    /// Chỉ gửi khi đã nhận đủ số byte mà phía kia gửi trước đó trong bản ghi.
    pub wait: bool,
}

/// Lượt phát lại đang chạy.
pub struct Replay {
    pub address: String,
    task: JoinHandle<()>,
    link: Option<Link>,
    counters: Arc<Counters>,
    total: u64,
}

#[derive(Default)]
struct Counters {
    sent: AtomicU64,
    received: AtomicU64,
    /// Vị trí khác đầu tiên + 1; 0 nếu chưa khác.
    differs: AtomicU64,
    done: AtomicU64,
}

impl Drop for Replay {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Replay {
    pub fn status(&self) -> ReplayStatus {
        let get = |a: &AtomicU64| a.load(Ordering::Relaxed);
        ReplayStatus {
            sent: get(&self.counters.sent),
            total: self.total,
            received: get(&self.counters.received),
            first_difference: get(&self.counters.differs).checked_sub(1),
            done: get(&self.counters.done) != 0,
        }
    }

    pub async fn stop(mut self) {
        self.task.abort();
        if let Some(l) = self.link.take() {
            l.unplug().await;
        }
    }
}

/// Đóng vai một phía của bản ghi. Bắt đầu khi có kết nối; có kết nối mới thì phát lại từ đầu.
pub async fn start_replay(
    chunks: Vec<Chunk>,
    options: ReplayOptions,
    transport: &Transport,
    log: LogSink,
) -> io::Result<Replay> {
    if !(options.speed.is_finite() && options.speed > 0.0) {
        return Err(io::Error::other(ts!("tốc độ phải lớn hơn 0", "the speed must be greater than 0", "速度必须大于 0")));
    }
    let total = chunks.iter().filter(|c| c.side == options.side).count() as u64;
    if total == 0 {
        return Err(io::Error::other(tr!("bản ghi không có dữ liệu từ phía {}", "the recording has no data from side {}", "录制中没有来自 {} 侧的数据", SIDES[options.side.min(1)])));
    }
    let (hub, events) = Hub::new(log.clone(), 64);
    let counters = Arc::new(Counters::default());
    let link = Link::start("FrameLab replay", transport, hub).await?;
    let task = tokio::spawn(play(chunks, options, events, counters.clone(), log));
    Ok(Replay { address: link.address.clone(), task, link: Some(link), counters, total })
}

async fn play(
    chunks: Vec<Chunk>,
    o: ReplayOptions,
    mut events: tokio::sync::mpsc::Receiver<LinkEvent>,
    counters: Arc<Counters>,
    log: LogSink,
) {
    let expected: Vec<u8> = chunks.iter().filter(|c| c.side != o.side).flat_map(|c| c.bytes.clone()).collect();
    // (thời gian chờ sau mốc, số byte phải nhận trước, dữ liệu)
    let mut plan = Vec::new();
    let mut before = 0;
    let mut previous = chunks[0].ms;
    for c in &chunks {
        if c.side == o.side {
            let wait = Duration::from_secs_f64(((c.ms - previous) / 1000.0 / o.speed).clamp(0.0, 1e6));
            plan.push((wait, before, c.bytes.clone()));
        } else {
            before += c.bytes.len();
        }
        previous = c.ms;
    }
    let mut peer: Option<(u64, String, tokio::sync::mpsc::Sender<Out>)> = None;
    let (mut next, mut got) = (0, 0usize);
    let mut mark = tokio::time::Instant::now();
    loop {
        let step = plan.get(next).filter(|p| peer.is_some() && (!o.wait || got >= p.1));
        let due = step.map(|p| mark + p.0);
        tokio::select! {
            e = events.recv() => match e {
                None => return,
                Some(LinkEvent::Opened(id, conn)) => {
                    log.send(LogEvent::Connected(conn.name.clone()));
                    peer = Some((id, conn.name.clone(), conn.writer));
                    (next, got, mark) = (0, 0, tokio::time::Instant::now());
                    for c in [&counters.sent, &counters.received, &counters.differs, &counters.done] {
                        c.store(0, Ordering::Relaxed);
                    }
                }
                Some(LinkEvent::Closed(id)) => if let Some((_, name, _)) = peer.take_if(|p| p.0 == id) {
                    log.send(LogEvent::Disconnected(name));
                },
                Some(LinkEvent::Data(id, bytes)) if peer.as_ref().is_some_and(|p| p.0 == id) => {
                    let name = peer.as_ref().map(|p| p.1.clone()).unwrap_or_default();
                    let same = expected[got.min(expected.len())..].iter().zip(&bytes).take_while(|(a, b)| a == b).count();
                    if same < bytes.len() && counters.differs.load(Ordering::Relaxed) == 0 {
                        counters.differs.store((got + same) as u64 + 1, Ordering::Relaxed);
                        log.send(LogEvent::Error(tr!("Dữ liệu nhận được khác bản ghi từ byte thứ {}", "Received data differs from the recording from byte {}", "收到的数据从第 {} 个字节起与录制不同", got + same + 1)));
                    }
                    let needed = plan.get(next).map_or(0, |p| p.1);
                    if o.wait && got < needed && got + bytes.len() >= needed {
                        mark = tokio::time::Instant::now();
                    }
                    got += bytes.len();
                    counters.received.store(got as u64, Ordering::Relaxed);
                    log.send(LogEvent::Received { from: name, bytes });
                }
                Some(_) => {}
            },
            _ = tokio::time::sleep_until(due.unwrap_or(mark)), if due.is_some() => {
                let bytes = plan[next].2.clone();
                if let Some((_, name, writer)) = &peer {
                    log.send(LogEvent::Sent { to: name.clone(), message: None, bytes: bytes.clone() });
                    let _ = writer.send(Out::Data(bytes)).await;
                }
                mark = due.unwrap_or(mark);
                next += 1;
                counters.sent.store(next as u64, Ordering::Relaxed);
                if next == plan.len() {
                    counters.done.store(1, Ordering::Relaxed);
                    log.send(LogEvent::Note(ts!("Đã phát hết bản ghi", "The recording has been played to the end", "录制已回放完毕").into()));
                }
            }
        }
    }
}

/// Ghi lưu lượng ở luồng riêng. File đang có được ghi nối tiếp, không bị xoá.
#[derive(Clone)]
pub(crate) struct Recorder {
    tx: std_mpsc::Sender<(Duration, usize, Vec<u8>)>,
    started: Instant,
}

impl Recorder {
    pub fn open(path: &str) -> io::Result<Self> {
        let mut file = File::options()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| io::Error::new(e.kind(), tr!("Không ghi được vào {path}: {e}", "Could not write to {path}: {e}", "无法写入 {path}：{e}")))?;
        let unix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        writeln!(file, r#"{{"framelabCapture":1,"startedUnixMs":{unix}}}"#)?;
        let (tx, rx) = std_mpsc::channel::<(Duration, usize, Vec<u8>)>();
        std::thread::spawn(move || {
            let mut file = io::BufWriter::new(file);
            while let Ok(first) = rx.recv() {
                for (t, side, bytes) in std::iter::once(first).chain(rx.try_iter()) {
                    let hex: String = bytes.iter().map(|b| format!("{b:02X}")).collect();
                    let t = t.as_micros() as f64 / 1000.0;
                    if writeln!(file, r#"{{"ms":{t:.3},"from":"{}","hex":"{hex}"}}"#, SIDES[side]).is_err() {
                        return;
                    }
                }
                if file.flush().is_err() {
                    return;
                }
            }
        });
        Ok(Self { tx, started: Instant::now() })
    }

    pub fn data(&self, side: usize, bytes: &[u8]) {
        let _ = self.tx.send((self.started.elapsed(), side, bytes.to_vec()));
    }
}
