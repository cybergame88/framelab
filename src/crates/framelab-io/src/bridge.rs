//! Cầu nối: chuyển nguyên vẹn dữ liệu giữa hai đầu, theo cả hai chiều.
//!
//! Đầu 0 là a (phần mềm), đầu 1 là b (thiết bị), từ đầu 2 trở đi là những phần mềm dùng chung thiết bị
//! với a. Chỉ a được quyết định baud, DTR, RTS và làm chậm thiết bị; phần mềm dùng chung mà không đọc
//! kịp thì tự mất dữ liệu của nó.

use framelab_core::{tr, ts};
use crate::capture::Recorder;
use crate::link::{Conn, Control, Hub, Line, Link, LinkEvent, Once, Out, Unplugged};
use crate::remote::client::{RemoteStatus, Shared, installed};
use crate::{LogSink, unplug_error};
use framelab_core::config::{Bridge as Config, Remote, Transport};
use framelab_core::{ConnId, LogEvent};
use std::collections::BTreeMap;
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::timeout;

/// Ngắn, để phần mềm bị chặn lại khi đầu kia chậm thay vì dồn dữ liệu trong FrameLab.
const QUEUE: usize = 4;
/// Phần mềm dùng chung không được làm chậm thiết bị, nên có hàng chờ dài hơn, đầy thì bỏ.
const EXTRA_QUEUE: usize = 256;

/// Phía của một đầu: 0 là phần mềm, 1 là thiết bị.
fn group(end: usize) -> usize {
    (end == 1) as usize
}

#[derive(Default)]
struct Side {
    name: String,
    /// Dữ liệu đầu này gửi thì bị bỏ.
    view: bool,
    conns: Mutex<BTreeMap<ConnId, Conn>>,
    /// Thông số và tín hiệu phần mềm ở đầu này đặt gần nhất.
    line: Mutex<Option<Control>>,
    signals: Mutex<Option<Control>>,
    bytes: AtomicU64,
    lost: AtomicU64,
    missed: AtomicU64,
    /// Có kết nối nào không.
    up: watch::Sender<bool>,
    /// Thiết bị ở máy khác mà đầu này nối tới.
    far: Option<Remote>,
}

impl Side {
    fn new(name: &str, view: bool, t: &Transport) -> Self {
        let far = if let Transport::Remote(r) = t { Some(r.clone()) } else { None };
        Self { name: name.into(), view, far, ..Self::default() }
    }

    /// Thông số mà máy kia đã khai cho thiết bị của nó.
    fn declared(&self) -> Option<Line> {
        installed().ok()?.setup(self.far.as_ref()?)?.line()
    }

    fn clear(&self) {
        self.conns.lock().unwrap().clear();
        self.up.send_replace(false);
    }
}

enum Plugged {
    In(Link),
    Out(Unplugged),
}

/// Một đầu của cầu nối cùng việc cắm, rút nó.
struct End {
    link: Option<Plugged>,
    hub: Hub,
    task: JoinHandle<()>,
    /// Người dùng đang rút.
    held: bool,
}

impl Drop for End {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Phần của `End` đọc được cả khi đang cắm hoặc rút dở.
#[derive(Default)]
struct View {
    address: Option<String>,
    held: bool,
    remote: Option<Arc<Shared>>,
}

struct Core {
    sides: Arc<Vec<Side>>,
    ends: Vec<tokio::sync::Mutex<End>>,
    views: Vec<Mutex<View>>,
    /// Đầu này chỉ mở khi đầu kia, ở máy khác, đang có kết nối. Mất mạng thì phần mềm phải thấy cổng
    /// biến mất, chứ không phải một cổng im lặng.
    follows: Vec<bool>,
    log: LogSink,
    record: Option<Recorder>,
}

/// Cầu nối đang chạy; dừng khi bị huỷ.
pub struct RunningBridge {
    core: Arc<Core>,
    followers: Vec<JoinHandle<()>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SideStatus {
    /// "a", "b" hoặc tên phần mềm dùng chung.
    pub name: String,
    pub address: String,
    /// Tên các kết nối đang mở ở đầu này.
    pub connections: Vec<String>,
    /// Số byte nhận từ đầu này.
    pub bytes: u64,
    /// Số byte bị bỏ vì đầu kia không có kết nối.
    pub lost: u64,
    /// Số byte phần mềm dùng chung không nhận được vì đọc quá chậm.
    pub missed: u64,
    pub plugged: bool,
    /// Đang đóng để chờ đầu ở máy khác nối được.
    pub waiting: bool,
    pub remote: Option<RemoteStatus>,
}

impl Drop for RunningBridge {
    fn drop(&mut self) {
        self.followers.iter().for_each(JoinHandle::abort);
    }
}

pub async fn start_bridge(cfg: &Config, log: LogSink) -> io::Result<RunningBridge> {
    let record = match &cfg.record {
        Some(path) => Some(Recorder::open(path)?),
        None => None,
    };
    let mut ends = vec![("a", false, &cfg.a), ("b", false, &cfg.b)];
    ends.extend(cfg.extra.iter().map(|x| (x.name.as_str(), x.view, &x.transport)));
    let distant = [cfg.a.is_distant(), cfg.b.is_distant()];
    let end = |(i, &(name, _, t)): (usize, &(&str, bool, &Transport))| {
        tokio::sync::Mutex::new(End {
            link: Some(Plugged::Out(Unplugged::new(&format!("{} {name}", cfg.name), t))),
            hub: Hub::new(log.clone(), if i < 2 { QUEUE } else { EXTRA_QUEUE }).0,
            task: tokio::spawn(async {}),
            held: false,
        })
    };
    let core = Arc::new(Core {
        sides: Arc::new(ends.iter().map(|(name, view, t)| Side::new(name, *view, t)).collect()),
        ends: ends.iter().enumerate().map(end).collect(),
        views: ends.iter().map(|_| Mutex::default()).collect(),
        follows: ends.iter().enumerate().map(|(i, (.., t))| distant[1 - group(i)] && !t.is_distant()).collect(),
        log,
        record,
    });
    let followers = (0..ends.len()).filter(|i| core.follows[*i]).map(|i| tokio::spawn(follow(core.clone(), i))).collect();
    let running = RunningBridge { core, followers };
    for (i, (side, ..)) in ends.iter().enumerate() {
        // Đầu đi theo do `follow` mở, và nó tự thử lại khi có lỗi.
        if !running.core.follows[i] {
            running.core.apply(i).await.map_err(|e| io::Error::new(e.kind(), tr!("đầu {side}: {e}", "end {side}: {e}", "{side} 端：{e}")))?;
        }
    }
    Ok(running)
}

/// Mở và đóng một đầu theo kết nối của đầu ở máy khác.
async fn follow(core: Arc<Core>, side: usize) {
    let mut up = core.sides[1 - group(side)].up.subscribe();
    let mut once = Once::default();
    loop {
        up.mark_unchanged();
        match core.apply(side).await {
            Ok(()) => {
                once.clear();
                if up.changed().await.is_err() {
                    return;
                }
            }
            Err(e) => {
                once.report(&core.log, tr!("Chưa mở được đầu {}, sẽ thử lại: {e}", "End {} is not open yet, will retry: {e}", "{} 端尚未打开，将重试：{e}", core.sides[side].name));
                let _ = timeout(Duration::from_secs(1), up.changed()).await;
            }
        }
    }
}

impl Core {
    fn waiting(&self, side: usize) -> bool {
        self.follows[side] && !*self.sides[1 - group(side)].up.borrow()
    }

    /// Cắm hoặc rút một đầu cho đúng tình trạng cần có.
    async fn apply(self: &Arc<Self>, side: usize) -> io::Result<()> {
        let mut end = self.ends[side].lock().await;
        let open = !end.held && !self.waiting(side);
        match end.link.take() {
            Some(Plugged::Out(u)) if open => {
                let (hub, rx) = end.hub.renew();
                end.task.abort();
                end.task = tokio::spawn(forward(side, rx, self.sides.clone(), self.log.clone(), self.record.clone()));
                match u.plug(hub).await {
                    Ok(l) => {
                        let mut v = self.views[side].lock().unwrap();
                        (v.address, v.remote) = (Some(l.address.clone()), l.remote.clone());
                        end.link = Some(Plugged::In(l));
                    }
                    Err(e) => {
                        end.link = Some(Plugged::Out(u));
                        return Err(e);
                    }
                }
            }
            Some(Plugged::In(l)) if !open => {
                {
                    let mut v = self.views[side].lock().unwrap();
                    (v.address, v.remote) = (None, None);
                }
                end.link = Some(Plugged::Out(l.unplug().await));
                end.task.abort();
                self.sides[side].clear();
            }
            same => end.link = same,
        }
        Ok(())
    }

    async fn hold(self: &Arc<Self>, side: usize, held: bool) -> io::Result<()> {
        {
            let mut end = self.ends[side].lock().await;
            if end.held == held {
                return Err(unplug_error(!held));
            }
            end.held = held;
            self.views[side].lock().unwrap().held = held;
        }
        let r = self.apply(side).await;
        if r.is_err() && !held {
            // Chưa cắm được thì vẫn là đang rút, để bấm lại được.
            self.ends[side].lock().await.held = true;
            self.views[side].lock().unwrap().held = true;
        }
        r
    }
}

impl RunningBridge {
    /// Theo thứ tự a, b, rồi các phần mềm dùng chung.
    pub fn status(&self) -> Vec<SideStatus> {
        let of = |(i, s): (usize, &Side)| {
            let v = self.core.views[i].lock().unwrap();
            SideStatus {
                name: s.name.clone(),
                address: match &v.address {
                    Some(a) => a.clone(),
                    None if v.held => ts!("đã rút", "unplugged", "已拔出").into(),
                    None => ts!("chờ máy ở xa", "waiting for the remote machine", "等待远程机器").into(),
                },
                connections: s.conns.lock().unwrap().values().map(|c| c.name.clone()).collect(),
                bytes: s.bytes.load(Ordering::Relaxed),
                lost: s.lost.load(Ordering::Relaxed),
                missed: s.missed.load(Ordering::Relaxed),
                plugged: !v.held,
                waiting: self.core.waiting(i),
                remote: v.remote.as_ref().map(|r| r.status.lock().unwrap().clone()),
            }
        };
        self.core.sides.iter().enumerate().map(of).collect()
    }

    /// Nơi để kết nối vào mỗi đầu.
    pub fn addresses(&self) -> Vec<String> {
        self.status().into_iter().map(|s| s.address).collect()
    }

    /// Thứ tự của đầu có tên này.
    pub fn end(&self, name: &str) -> Option<usize> {
        self.core.sides.iter().position(|s| s.name == name)
    }

    /// Xin (true) hoặc giao (false) quyền điều khiển thiết bị ở máy khác.
    pub fn remote_control(&self, side: usize, ask: bool) -> io::Result<()> {
        let remote = self.core.views.get(side).and_then(|v| v.lock().unwrap().remote.clone());
        remote.ok_or_else(|| io::Error::other(ts!("đầu này không phải thiết bị ở máy khác", "this end is not a remote device", "此端不是远程设备")))?.control(ask)
    }

    /// Mô phỏng rút cáp ở một đầu, theo thứ tự của `status`.
    pub async fn unplug(&self, side: usize) -> io::Result<()> {
        self.core.hold(side, true).await?;
        self.core.log.send(LogEvent::Note(tr!("Đã rút đầu {}", "End {} unplugged", "{} 端已拔出", self.core.sides[side].name)));
        Ok(())
    }

    pub async fn plug(&self, side: usize) -> io::Result<()> {
        self.core.hold(side, false).await?;
        self.core.log.send(LogEvent::Note(tr!("Đã cắm lại đầu {}", "End {} plugged back in", "{} 端已重新插入", self.core.sides[side].name)));
        Ok(())
    }

    /// Dừng hẳn và chờ cổng ảo biến mất, xem `Running::stop`.
    pub async fn stop(self) {
        for side in 0..self.core.sides.len() {
            let _ = self.unplug(side).await;
        }
    }
}

async fn forward(
    side: usize,
    mut events: mpsc::Receiver<LinkEvent>,
    sides: Arc<Vec<Side>>,
    log: LogSink,
    record: Option<Recorder>,
) {
    let from = &sides[side];
    // Đầu mà baud, DTR, RTS được trao đổi với.
    let to = &sides[1 - group(side)];
    let others: Vec<_> = sides.iter().enumerate().filter(|(i, _)| group(*i) != group(side)).collect();
    let writers = |s: &Side| s.conns.lock().unwrap().values().map(|c| c.writer.clone()).collect::<Vec<_>>();
    let mut losing = false;
    let mut ignoring = false;
    while let Some(e) = events.recv().await {
        let out = match e {
            LinkEvent::Opened(id, conn) => {
                log.send(LogEvent::Connected(format!("{} {}", from.name, conn.name)));
                // Cổng mở sau vẫn phải theo thông số mà phần mềm ở đầu kia đã đặt.
                let now = [*to.line.lock().unwrap(), *to.signals.lock().unwrap()];
                for c in now.into_iter().flatten() {
                    let _ = conn.writer.try_send(Out::Control(c));
                }
                from.conns.lock().unwrap().insert(id, conn);
                from.up.send_replace(true);
                continue;
            }
            LinkEvent::Closed(id) => {
                let removed = from.conns.lock().unwrap().remove(&id);
                from.up.send_replace(!from.conns.lock().unwrap().is_empty());
                if let Some(c) = removed {
                    log.send(LogEvent::Disconnected(format!("{} {}", from.name, c.name)));
                }
                continue;
            }
            LinkEvent::Ready(line) => {
                let name = &from.name;
                let main = *sides[0].line.lock().unwrap();
                log.send(if let Some(want) = to.declared().filter(|w| *w != line) {
                    LogEvent::Error(tr!("Phần mềm mở cổng ở đầu {name} với {line}, còn thiết bị ở máy kia được cấu hình {want}", "The software opened the port at end {name} with {line}, but the device at the other machine is configured as {want}", "软件在 {name} 端以 {line} 打开端口，而对方机器上的设备配置为 {want}"))
                } else if let (2.., Some(Control::Line(want))) = (side, main)
                    && want != line
                {
                    LogEvent::Error(tr!("Phần mềm mở cổng ở đầu {name} với {line}, nhưng thiết bị đang theo đầu a: {want}", "The software opened the port at end {name} with {line}, but the device follows end a: {want}", "软件在 {name} 端以 {line} 打开端口，但设备以 a 端为准：{want}"))
                } else {
                    LogEvent::Note(tr!("Phần mềm mở cổng ở đầu {name} với {line}", "The software opened the port at end {name} with {line}", "软件在 {name} 端打开端口，参数 {line}"))
                });
                continue;
            }
            LinkEvent::Control(_) if side > 1 => continue,
            LinkEvent::Control(c) => {
                *match c {
                    Control::Line(_) => from.line.lock().unwrap(),
                    Control::Signals(..) => from.signals.lock().unwrap(),
                } = Some(c);
                Out::Control(c)
            }
            LinkEvent::Data(id, bytes) => {
                from.bytes.fetch_add(bytes.len() as u64, Ordering::Relaxed);
                if from.view {
                    from.lost.fetch_add(bytes.len() as u64, Ordering::Relaxed);
                    if !std::mem::replace(&mut ignoring, true) {
                        log.send(LogEvent::Error(tr!("Đầu {} chỉ được xem, dữ liệu nó gửi bị bỏ", "End {} is view-only, the data it sends is dropped", "{} 端仅可查看，其发送的数据被丢弃", from.name)));
                    }
                    continue;
                }
                if let Some(r) = &record {
                    r.data(group(side), &bytes);
                }
                let name = from.conns.lock().unwrap().get(&id).map(|c| c.name.clone()).unwrap_or_default();
                log.send(LogEvent::Received { from: format!("{} {name}", from.name), bytes: bytes.clone() });
                Out::Data(bytes)
            }
        };
        let mut delivered = false;
        for (i, other) in &others {
            for w in writers(other) {
                if *i < 2 {
                    // Chờ khi đầu kia chậm. Kết nối đã đóng thì trả lỗi ngay, không kẹt.
                    delivered |= w.send(out.clone()).await.is_ok();
                    continue;
                }
                match (w.try_send(out.clone()), &out) {
                    (Ok(()), _) => delivered = true,
                    (Err(mpsc::error::TrySendError::Full(_)), Out::Data(b)) => {
                        delivered = true;
                        if other.missed.fetch_add(b.len() as u64, Ordering::Relaxed) == 0 {
                            log.send(LogEvent::Error(tr!("Phần mềm ở đầu {} đọc quá chậm nên mất dữ liệu", "The software at end {} reads too slowly and is losing data", "{} 端的软件读取过慢，正在丢失数据", other.name)));
                        }
                    }
                    _ => {}
                }
            }
        }
        if let Out::Data(b) = &out {
            if !delivered {
                from.lost.fetch_add(b.len() as u64, Ordering::Relaxed);
                if !losing {
                    log.send(LogEvent::Error(tr!("Đầu {} không có kết nối, dữ liệu bị bỏ", "End {} is not connected, data dropped", "{} 端未连接，数据被丢弃", to.name)));
                }
            }
            losing = !delivered;
        }
    }
}
