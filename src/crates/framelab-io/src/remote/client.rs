//! Phía lập trình viên: ghép nối bằng mã mời, rồi dùng thiết bị ở máy khác như một đầu nối.

use super::*;
use crate::link::{Control, Hub, Line, LinkEvent, Once, Out};
use framelab_core::config::Remote;
use framelab_core::{ConnId, LogEvent};
use iroh::endpoint::Connection;
use std::collections::{BTreeSet, HashMap};
use crate::usbipd::Risk;
use std::sync::{Arc, Mutex, OnceLock, atomic::AtomicBool, atomic::Ordering::Relaxed};
use tokio::sync::{Notify, mpsc};
use tokio::time::{sleep, timeout};

const CONNECT_TIME: Duration = Duration::from_secs(20);
/// Người ở máy kia cần thời gian để đồng ý.
const PAIR_TIME: Duration = Duration::from_secs(200);

/// Máy đã ghép nối.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Machine {
    /// Khoá công khai của máy.
    pub id: String,
    pub name: String,
    pub(super) addr: EndpointAddr,
    pub relay: String,
    pub devices: Rights,
    #[serde(default)]
    pub setups: Setups,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct State {
    machines: Vec<Machine>,
    /// Luôn đi qua relay, kể cả khi đi trực tiếp được.
    relay_only: bool,
    /// Thiết bị USB đang cắm (máy, thiết bị), để lần mở sau cắm lại.
    usb: Vec<(String, String)>,
    /// Thiết bị USB đã từng cắm, và những loại đáng lo mà người dùng đã đồng ý cho nó.
    usb_kinds: Vec<UsbKinds>,
}

#[derive(Serialize, Deserialize)]
struct UsbKinds {
    machine: String,
    device: String,
    kinds: BTreeSet<Risk>,
}

pub struct Client {
    dir: PathBuf,
    identity: Identity,
    state: Mutex<State>,
    /// Theo địa chỉ relay.
    endpoints: tokio::sync::Mutex<HashMap<String, Endpoint>>,
    pub(super) plugs: Mutex<BTreeMap<(String, String), super::usb::Plug>>,
}

static INSTALLED: OnceLock<Arc<Client>> = OnceLock::new();

/// Client mà các đầu nối "remote" trong project sẽ dùng.
pub fn install(client: Arc<Client>) {
    let _ = INSTALLED.set(client);
}

pub(crate) fn installed() -> io::Result<Arc<Client>> {
    INSTALLED.get().cloned().ok_or_else(|| io::Error::other(ts!("phần kết nối từ xa chưa sẵn sàng", "remote access is not ready", "远程连接尚未就绪")))
}

impl Client {
    pub fn open(dir: &Path) -> io::Result<Self> {
        let identity = Identity::open(dir)?;
        let state = read_json(&dir.join("machines.json"))?;
        Ok(Self { dir: dir.into(), identity, state: Mutex::new(state), endpoints: Default::default(), plugs: Default::default() })
    }

    /// Đầu khoá của máy này, để người ở máy kia so trước khi đồng ý.
    pub fn key(&self) -> String {
        short(&self.identity.key.public())
    }

    pub fn machines(&self) -> Vec<Machine> {
        self.state.lock().unwrap().machines.clone()
    }

    pub fn relay_only(&self) -> bool {
        self.state.lock().unwrap().relay_only
    }

    /// Có hiệu lực với kết nối mở sau đó; kết nối đang có bị ngắt để nối lại.
    pub async fn set_relay_only(&self, on: bool) -> io::Result<()> {
        if std::mem::replace(&mut self.state.lock().unwrap().relay_only, on) != on {
            self.save()?;
            self.close().await;
        }
        Ok(())
    }

    pub fn forget(&self, id: &str) -> io::Result<()> {
        {
            let mut s = self.state.lock().unwrap();
            s.machines.retain(|m| m.id != id);
            s.usb.retain(|(m, _)| m != id);
            s.usb_kinds.retain(|k| k.machine != id);
        }
        self.save()
    }

    /// Thiết bị USB cần cắm lại khi mở chương trình.
    pub fn wanted_usb(&self) -> Vec<(String, String)> {
        self.state.lock().unwrap().usb.clone()
    }

    pub(super) fn remember_usb(&self, key: (String, String), on: bool) -> io::Result<()> {
        {
            let mut s = self.state.lock().unwrap();
            if s.usb.contains(&key) == on {
                return Ok(());
            }
            s.usb.retain(|k| *k != key);
            if on {
                s.usb.push(key);
            }
        }
        self.save()
    }

    /// Những thiết bị USB đã từng cắm (máy, thiết bị), nên không cần nhắc trước nữa.
    pub fn known_usb(&self) -> Vec<(String, String)> {
        self.state.lock().unwrap().usb_kinds.iter().map(|k| (k.machine.clone(), k.device.clone())).collect()
    }

    pub(super) fn usb_kinds(&self, (machine, device): &(String, String)) -> BTreeSet<Risk> {
        let s = self.state.lock().unwrap();
        s.usb_kinds.iter().find(|k| k.machine == *machine && k.device == *device).map(|k| k.kinds.clone()).unwrap_or_default()
    }

    /// Ghi là đã từng cắm, và đồng ý thêm những loại này.
    pub(super) fn agree_usb(&self, (machine, device): &(String, String), kinds: BTreeSet<Risk>) -> io::Result<()> {
        {
            let mut s = self.state.lock().unwrap();
            match s.usb_kinds.iter_mut().find(|k| k.machine == *machine && k.device == *device) {
                Some(k) if kinds.is_subset(&k.kinds) => return Ok(()),
                Some(k) => k.kinds.extend(kinds),
                None => s.usb_kinds.push(UsbKinds { machine: machine.clone(), device: device.clone(), kinds }),
            }
        }
        self.save()
    }

    /// Đóng mọi kết nối; cần gọi trước khi thoát để máy kia biết ngay.
    pub async fn close(&self) {
        for (_, e) in self.endpoints.lock().await.drain() {
            e.close().await;
        }
    }

    fn save(&self) -> io::Result<()> {
        write_json(&self.dir.join("machines.json"), &*self.state.lock().unwrap())
    }

    async fn connect(&self, addr: EndpointAddr, relay: &str) -> io::Result<Connection> {
        let endpoint = {
            let mut all = self.endpoints.lock().await;
            match all.get(relay) {
                Some(e) => e.clone(),
                None => {
                    let e = endpoint(&self.identity.key, relay, self.relay_only(), 0, false).await?;
                    all.insert(relay.into(), e.clone());
                    e
                }
            }
        };
        match timeout(CONNECT_TIME, endpoint.connect(addr, ALPN)).await {
            Ok(r) => r.map_err(foreign),
            Err(_) => Err(io::Error::other(ts!("máy đó không trả lời, có thể đang tắt hoặc mất mạng", "that machine does not answer, it may be off or offline", "对方机器无响应，可能已关机或断网"))),
        }
    }

    pub(super) async fn request(&self, addr: EndpointAddr, relay: &str, r: &Request) -> io::Result<(Connection, SendStream, RecvStream)> {
        let conn = self.connect(addr, relay).await?;
        let (mut tx, rx) = conn.open_bi().await.map_err(foreign)?;
        write_frame(&mut tx, &Frame::message(r)).await?;
        Ok((conn, tx, rx))
    }

    /// Dùng mã mời. `waiting` được gọi khi mã đúng và đang chờ người ở máy kia đồng ý.
    /// `password` chỉ dùng cho mã cố định.
    pub async fn pair(&self, code: &str, password: Option<&str>, waiting: impl FnOnce()) -> Result<Machine, String> {
        let invite = Invite::decode(code)?;
        let name = machine_name();
        let request = match password.map(str::trim).filter(|p| !p.is_empty()) {
            _ if !invite.password => Request::Pair { secret: invite.secret.clone(), name },
            Some(p) if p.len() <= 1024 => Request::Password { password: p.into(), name },
            Some(_) => return Err(Refusal::BadPassword.text().into()),
            None => return Err(ts!("Mã này cần mật khẩu do người chia sẻ đặt", "This code needs the password set by the person sharing", "此码需要共享者设置的密码").into()),
        };
        let (conn, _tx, mut rx) = self.request(invite.addr.clone(), &invite.relay, &request).await.map_err(|e| e.to_string())?;
        let mut waiting = Some(waiting);
        let answer = async {
            loop {
                match read_message(&mut rx).await? {
                    Reply::Waiting => {
                        if let Some(w) = waiting.take() {
                            w();
                        }
                    }
                    r => return Ok::<_, io::Error>(r),
                }
            }
        };
        let reply = timeout(PAIR_TIME, answer).await.map_err(|_| Refusal::Denied.text())?;
        conn.close(0u32.into(), b"");
        let (name, devices, newer) = devices(reply.map_err(|e| e.to_string())?)?;
        let mut setups = invite.setups.clone();
        setups.extend(newer);
        setups.retain(|d, _| devices.contains_key(d));
        let machine = Machine { id: invite.machine(), name, addr: invite.addr, relay: invite.relay, devices, setups };
        {
            let mut s = self.state.lock().unwrap();
            s.machines.retain(|m| m.id != machine.id);
            s.machines.push(machine.clone());
        }
        self.save().map_err(|e| e.to_string())?;
        Ok(machine)
    }

    /// Cấu hình của thiết bị ở máy kia, theo lần hỏi gần nhất.
    pub fn setup(&self, r: &Remote) -> Option<Setup> {
        self.machine(&r.machine).ok()?.setups.remove(&r.device)
    }

    /// Phần giả lập của thiết bị ở máy kia: mọi thứ của một thiết bị trong project trừ tên và đầu nối.
    pub async fn definition(&self, id: &str, device: &str) -> Result<serde_json::Value, String> {
        let m = self.machine(id).map_err(|e| e.to_string())?;
        let request = Request::Definition { device: device.into() };
        let (conn, _tx, mut rx) = self.request(m.addr, &m.relay, &request).await.map_err(|e| e.to_string())?;
        let read = async {
            let size = match read_message(&mut rx).await? {
                Reply::Definition { size } if size <= MAX_DEFINITION => size,
                Reply::Refused { why } => return Err(io::Error::other(why.text())),
                _ => return Err(io::Error::other(Refusal::Other.text())),
            };
            let mut body = Vec::with_capacity(size);
            while body.len() < size {
                match read_frame(&mut rx, MAX_FRAME).await? {
                    Frame::Data(b) => body.extend(b),
                    _ => return Err(io::Error::other(Refusal::Other.text())),
                }
            }
            parse(&body)
        };
        let answer = timeout(Duration::from_secs(60), read).await;
        conn.close(0u32.into(), b"");
        definition(answer.map_err(|e| e.to_string())?.map_err(|e| e.to_string())?)
    }

    pub(super) fn machine(&self, id: &str) -> io::Result<Machine> {
        let found = self.state.lock().unwrap().machines.iter().find(|m| m.id.eq_ignore_ascii_case(id)).cloned();
        found.ok_or_else(|| io::Error::other(tr!("chưa ghép nối với máy {}…", "not paired with machine {}…", "尚未与机器 {}… 配对", id.get(..10).unwrap_or(id))))
    }

    /// Hỏi lại máy đó đang chia sẻ những gì.
    pub async fn refresh(&self, id: &str) -> Result<Machine, String> {
        let mut m = self.machine(id).map_err(|e| e.to_string())?;
        let (conn, _tx, mut rx) = self.request(m.addr.clone(), &m.relay, &Request::Devices).await.map_err(|e| e.to_string())?;
        let reply = timeout(CONNECT_TIME, read_message(&mut rx)).await.map_err(|e| e.to_string())?;
        conn.close(0u32.into(), b"");
        let setups;
        (m.name, m.devices, setups) = devices(reply.map_err(|e| e.to_string())?)?;
        m.setups.extend(setups);
        m.setups.retain(|d, _| m.devices.contains_key(d));
        if let Some(old) = self.state.lock().unwrap().machines.iter_mut().find(|o| o.id == m.id) {
            *old = m.clone();
        }
        self.save().map_err(|e| e.to_string())?;
        Ok(m)
    }
}

pub(super) fn devices(r: Reply) -> Result<(String, Rights, Setups), String> {
    match r {
        Reply::Devices { name, devices, setups } => Ok((clean_name(&name), known(devices), checked(setups))),
        Reply::Refused { why } => Err(why.text().into()),
        _ => Err(Refusal::Other.text().into()),
    }
}

/// Tình trạng một đầu nối từ xa, để hiện trên sơ đồ.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteStatus {
    pub machine: String,
    pub device: String,
    /// Đã nối tới máy kia.
    pub connected: bool,
    /// Máy kia đang mở được thiết bị thật.
    pub open: bool,
    /// Đang đi trực tiếp; false là qua relay. None khi chưa biết.
    pub direct: Option<bool>,
    pub latency_ms: Option<f64>,
    /// Trễ quá mức trong nhiều giây.
    pub slow: bool,
    /// Được phép điều khiển.
    pub allowed: bool,
    /// Đang điều khiển.
    pub control: bool,
    pub controller: Option<String>,
    pub asking: Vec<String>,
}

pub(crate) struct Shared {
    pub status: Mutex<RemoteStatus>,
    ask: Notify,
    give: Notify,
}

impl Shared {
    pub fn new(cfg: &Remote) -> Self {
        let status = RemoteStatus { device: cfg.device.clone(), ..Default::default() };
        Self { status: Mutex::new(status), ask: Notify::new(), give: Notify::new() }
    }

    /// Xin (true) hoặc giao (false) quyền điều khiển.
    pub fn control(&self, ask: bool) -> io::Result<()> {
        let s = self.status.lock().unwrap();
        if !s.connected {
            return Err(io::Error::other(ts!("chưa nối tới máy kia", "not connected to the other machine", "尚未连接到对方机器")));
        }
        if ask && !s.allowed {
            return Err(io::Error::other(ts!("máy này chỉ được quyền xem", "this machine only has view access", "本机仅有查看权限")));
        }
        if ask { self.ask.notify_one() } else { self.give.notify_one() }
        Ok(())
    }
}

/// Giữ phiên với thiết bị ở xa, và nối lại mỗi khi mất.
pub(crate) async fn run(client: Arc<Client>, cfg: Remote, shared: Arc<Shared>, hub: Hub) {
    let mut raw = [0; 8];
    raw.copy_from_slice(&SecretKey::generate().to_bytes()[..8]);
    let instance = u64::from_le_bytes(raw);
    let mut once = Once::default();
    loop {
        let name = client.machine(&cfg.machine).map(|m| m.name);
        shared.status.lock().unwrap().machine = name.unwrap_or_else(|_| cfg.machine[..10].into());
        if let Err(e) = session(&client, &cfg, instance, &shared, &hub, &mut once).await {
            let place = format!("{}/{}", shared.status.lock().unwrap().machine, cfg.device);
            once.report(&hub.log, tr!("Chưa dùng được {place}, sẽ thử lại: {e}", "{place} is not available yet, will retry: {e}", "{place} 暂不可用，将重试：{e}"));
        }
        {
            let mut s = shared.status.lock().unwrap();
            *s = RemoteStatus { machine: s.machine.clone(), device: s.device.clone(), ..Default::default() };
        }
        sleep(Duration::from_millis(cfg.reconnect_ms.max(100))).await;
    }
}

/// Báo mất kết nối cho phía dùng, kể cả khi phiên kết thúc giữa chừng.
struct Opened {
    id: Option<ConnId>,
}

impl Opened {
    async fn close(&mut self, hub: &Hub) {
        if let Some(id) = self.id.take() {
            hub.send(LinkEvent::Closed(id)).await;
        }
    }
}

async fn session(client: &Client, cfg: &Remote, instance: u64, shared: &Shared, hub: &Hub, once: &mut Once) -> io::Result<()> {
    let m = client.machine(&cfg.machine)?;
    let request = Request::Open { device: cfg.device.clone(), instance, view: cfg.view };
    let (conn, mut tx, mut rx) = client.request(m.addr.clone(), &m.relay, &request).await?;
    let (access, gap) = match timeout(CONNECT_TIME, read_message(&mut rx)).await.map_err(io::Error::other)?? {
        Reply::Opened { access, gap_ms } => (access, Duration::from_millis(gap_ms.min(1000))),
        Reply::Refused { why } => return Err(io::Error::other(why.text())),
        _ => return Err(io::Error::other(Refusal::Other.text())),
    };
    once.clear();
    {
        let mut s = shared.status.lock().unwrap();
        (s.connected, s.allowed) = (true, access == Access::Control);
    }
    let place = format!("{}/{}", m.name, cfg.device);
    let (queues, mut new_queue) = mpsc::channel::<mpsc::Receiver<Out>>(4);
    let open = AtomicBool::new(false);
    let control = AtomicBool::new(false);
    let gained = Notify::new();
    let mut opened = Opened { id: None };

    let read = async {
        let mut role: Option<(bool, Option<String>)> = None;
        loop {
            match read_frame(&mut rx, MAX_FRAME).await? {
                Frame::Data(b) => {
                    if let Some(id) = opened.id {
                        hub.send(LinkEvent::Data(id, b)).await;
                    }
                }
                Frame::Seen(b) => {
                    let to = tr!("{place} (từ {})", "{place} (from {})", "{place}（来自 {}）", role.as_ref().and_then(|r| r.1.clone()).unwrap_or_default());
                    hub.log.send(LogEvent::Sent { to, message: None, bytes: b });
                }
                Frame::Message(m) => match parse(&m)? {
                    ToClient::Device { open: true } if opened.id.is_none() => {
                        let (id, c, queue) = hub.conn(place.clone(), false);
                        opened.id = Some(id);
                        open.store(true, Relaxed);
                        shared.status.lock().unwrap().open = true;
                        let _ = queues.send(queue).await;
                        hub.send(LinkEvent::Opened(id, c)).await;
                    }
                    ToClient::Device { open: true } => {}
                    ToClient::Device { open: false } => {
                        open.store(false, Relaxed);
                        shared.status.lock().unwrap().open = false;
                        opened.close(hub).await;
                    }
                    ToClient::Role { control: mine, controller, asking } => {
                        control.store(mine, Relaxed);
                        let controller = controller.map(|c| clean_name(&c));
                        let asking = asking.iter().take(20).map(|a| clean_name(a)).collect();
                        {
                            let mut s = shared.status.lock().unwrap();
                            (s.control, s.controller, s.asking) = (mine, controller.clone(), asking);
                        }
                        let now = Some((mine, controller));
                        if role != now {
                            let who = now.as_ref().and_then(|n| n.1.clone());
                            let text = match who {
                                _ if mine => tr!("Đang điều khiển {place}", "Controlling {place}", "正在控制 {place}"),
                                Some(w) => tr!("Chỉ xem {place}: {w} đang điều khiển", "Viewing {place} only: {w} is in control", "仅查看 {place}：{w} 正在控制"),
                                None => tr!("Chỉ xem {place}: chưa ai điều khiển", "Viewing {place} only: nobody is in control", "仅查看 {place}：无人控制"),
                            };
                            hub.log.send(LogEvent::Note(text));
                            if mine {
                                gained.notify_one();
                            }
                            role = now;
                        }
                    }
                },
            }
        }
        #[allow(unreachable_code)]
        Ok::<(), io::Error>(())
    };

    let write = async {
        let mut queue: Option<mpsc::Receiver<Out>> = None;
        let (mut line, mut signals): (Option<Line>, Option<(bool, bool)>) = (None, None);
        let mut losing = false;
        let mut next = None;
        loop {
            let out = match next.take() {
                Some(out) => out,
                None => tokio::select! {
                    Some(q) = new_queue.recv() => {
                        queue = Some(q);
                        continue;
                    }
                    _ = shared.ask.notified() => {
                        write_frame(&mut tx, &Frame::message(&ToAgent::Ask)).await?;
                        continue;
                    }
                    _ = shared.give.notified() => {
                        write_frame(&mut tx, &Frame::message(&ToAgent::Give)).await?;
                        continue;
                    }
                    _ = gained.notified() => {
                        // Người trước có thể đã đổi thông số.
                        if let Some(l) = line {
                            write_frame(&mut tx, &line_message(l)).await?;
                        }
                        if let Some((dtr, rts)) = signals {
                            write_frame(&mut tx, &Frame::message(&ToAgent::Signals { dtr, rts })).await?;
                        }
                        continue;
                    }
                    out = async { queue.as_mut().expect("đã kiểm tra").recv().await }, if queue.is_some() => match out {
                        Some(out) => out,
                        // Phía dùng chủ động ngắt; còn khi thiết bị mất thì chờ nó mở lại.
                        None if open.load(Relaxed) && new_queue.is_empty() => return Ok(()),
                        None => {
                            queue = None;
                            continue;
                        }
                    },
                },
            };
            let mine = control.load(Relaxed);
            match out {
                Out::Control(Control::Line(l)) => {
                    line = Some(l);
                    if mine {
                        write_frame(&mut tx, &line_message(l)).await?;
                    }
                }
                Out::Control(Control::Signals(dtr, rts)) => {
                    signals = Some((dtr, rts));
                    if mine {
                        write_frame(&mut tx, &Frame::message(&ToAgent::Signals { dtr, rts })).await?;
                    }
                }
                Out::Data(mut bytes) => {
                    while !gap.is_zero()
                        && bytes.len() < MAX_FRAME
                        && let Some(q) = &mut queue
                        && let Ok(Some(out)) = timeout(gap, q.recv()).await
                    {
                        match out {
                            Out::Data(b) => bytes.extend(b),
                            c => {
                                next = Some(c);
                                break;
                            }
                        }
                    }
                    if mine {
                        losing = false;
                        write_frame(&mut tx, &Frame::Data(bytes)).await?;
                    } else if !std::mem::replace(&mut losing, true) {
                        hub.log.send(LogEvent::Error(tr!("Đang chỉ xem {place}, dữ liệu gửi đi bị bỏ", "Viewing {place} only, outgoing data dropped", "仅查看 {place}，发送的数据被丢弃")));
                    }
                }
            }
        }
    };

    let measure = async {
        let mut pace = pace::Pace::new(pace::SERIAL_MS);
        loop {
            if let Some(m) = pace.measure(&conn, &place, &hub.log) {
                let mut s = shared.status.lock().unwrap();
                (s.direct, s.latency_ms, s.slow) = (Some(m.direct), Some(m.ms), m.slow);
            }
            sleep(Duration::from_millis(500)).await;
        }
    };

    let end: io::Result<()> = tokio::select! {
        r = read => r,
        r = write => r,
        _ = measure => Ok(()),
    };
    opened.close(hub).await;
    let reason = conn.close_reason();
    conn.close(0u32.into(), b"");
    if let Err(e) = end {
        // Máy kia thu hồi quyền thì lần nối sau sẽ nói rõ.
        let why = reason.map_or(e.to_string(), |r| one_line(&r.to_string()));
        hub.log.send(LogEvent::Error(tr!("Mất {place}: {why}", "Lost {place}: {why}", "{place} 已断开：{why}")));
    }
    Ok(())
}

fn line_message(l: Line) -> Frame {
    Frame::message(&ToAgent::Line { baud: l.baud, data_bits: l.data_bits, parity: l.parity, stop: l.stop })
}
