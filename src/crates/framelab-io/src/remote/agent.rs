//! Chia sẻ thiết bị ở máy này cho máy khác.
//!
//! Chỉ mở những thiết bị có trong cấu hình, và chỉ cho máy nằm trong danh sách tin cậy. Máy mới vào
//! danh sách bằng mã mời dùng một lần, sau khi người ở máy này đồng ý.

use super::password::{Hash, Tries};
use super::usb::{Lent, SharedUsb};
use super::*;
use crate::usbipd::Usbipd;
use crate::LogSink;
use crate::link::{Conn, Control, Hub, Line, Link, LinkEvent, Out};
use data_encoding::BASE32_NOPAD;
use framelab_core::LogEvent;
use framelab_core::config::{PortRef, Transport};
use iroh::Watcher;
use iroh::endpoint::{Connection, Incoming};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use tokio::sync::{mpsc, oneshot};
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::{Instant, sleep_until, timeout};

/// Thời gian chờ người ở máy này trả lời một yêu cầu ghép nối.
const ANSWER_TIME: Duration = Duration::from_secs(180);
const HELLO_TIME: Duration = Duration::from_secs(10);
/// Số bản tin chờ gửi cho một máy. Mạng chậm hơn mức này thì phiên bị cắt.
const QUEUE: usize = 256;
const MAX_CONNECTIONS: usize = 128;
/// Số kết nối của các máy chưa được tin, để chúng không chiếm hết chỗ của máy đã ghép nối.
const MAX_STRANGERS: usize = 32;
const MAX_PER_STRANGER: usize = 4;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    /// Tên máy hiện cho người khác; bỏ trống thì lấy tên máy tính.
    #[serde(default)]
    pub name: String,
    /// "public", "none", hoặc địa chỉ relay riêng, cách nhau bằng dấu phẩy.
    #[serde(default = "public")]
    pub relay: String,
    #[serde(default)]
    pub devices: Vec<Shared>,
    /// Cả thiết bị USB, qua usbipd-win.
    #[serde(default)]
    pub usb: Vec<SharedUsb>,
    #[serde(skip)]
    pub usbipd: Usbipd,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Shared {
    pub name: String,
    pub transport: Transport,
    /// Cho giao thức nhận khung theo khoảng lặng (Modbus RTU): gom byte tới khi im lặng chừng này ms.
    #[serde(default)]
    pub gap_ms: u64,
    /// Thiết bị giả lập gửi kèm cho máy được mời, viết như một mục trong `devices` của project.
    #[serde(default)]
    pub definition: Option<serde_json::Value>,
}

fn public() -> String {
    PUBLIC_RELAY.into()
}

impl Default for Config {
    fn default() -> Self {
        Self { name: String::new(), relay: public(), devices: vec![], usb: vec![], usbipd: Usbipd::default() }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, String> {
        let config: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        config.check()?;
        Ok(config)
    }

    fn check(&self) -> Result<(), String> {
        check_relay(&self.relay)?;
        let mut names = HashSet::new();
        let bad = |name: &str, why: String| tr!("Thiết bị chia sẻ '{name}': {why}", "Shared device '{name}': {why}", "共享设备 '{name}'：{why}");
        for name in self.devices.iter().map(|d| &d.name).chain(self.usb.iter().map(|u| &u.name)) {
            if name.trim().is_empty() || clean_name(name) != *name {
                return Err(bad(name, ts!("tên chỉ gồm chữ, số, dấu cách và - _ . ( ), tối đa 40 ký tự", "the name may only contain letters, digits, spaces and - _ . ( ), up to 40 characters", "名称只能包含字母、数字、空格和 - _ . ( )，最多 40 个字符").into()));
            }
            if !names.insert(name) {
                return Err(bad(name, ts!("trùng tên", "duplicate name", "名称重复").into()));
            }
        }
        for d in &self.devices {
            let bad = |why| bad(&d.name, why);
            d.transport.validate().map_err(bad)?;
            let real = match &d.transport {
                Transport::Serial(s) => s.port_ref().is_ok_and(|p| p != PortRef::Virtual),
                Transport::TcpClient { .. } => true,
                _ => false,
            };
            if !real {
                return Err(bad(ts!("chỉ chia sẻ được cổng COM có sẵn hoặc thiết bị TCP", "only an existing COM port or a TCP device can be shared", "只能共享已有的串口或 TCP 设备").into()));
            }
            if let Some(x) = &d.definition
                && definition(x.clone()).map_err(bad)?.to_string().len() > MAX_DEFINITION
            {
                return Err(bad(ts!("phần giả lập quá lớn", "the simulated part is too large", "模拟部分过大").into()));
            }
            if d.gap_ms > 1000 {
                return Err(bad(ts!("gapMs tối đa 1000", "gapMs can be at most 1000", "gapMs 最大为 1000").into()));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trusted {
    /// Khoá công khai của máy.
    pub id: String,
    pub name: String,
    pub devices: Rights,
    /// Giây Unix
    pub added: u64,
    /// Vào bằng mã cố định, không ai bấm đồng ý.
    #[serde(default)]
    pub fixed: bool,
    /// Thiết bị thật đứng sau mỗi tên lúc được cho phép. Bản cũ không ghi, nên phải hỏi lại.
    #[serde(default)]
    targets: Targets,
}

/// Tên thiết bị và dấu nhận dạng của thiết bị thật, xem `target`.
type Targets = BTreeMap<String, String>;

/// Đổi baud hay cách gom khung vẫn là thiết bị cũ; đổi cổng hay địa chỉ thì là thiết bị khác.
fn target(t: &Transport) -> String {
    match t {
        Transport::Serial(s) => format!("serial {}", s.port.trim().to_lowercase()),
        Transport::TcpClient { connect, .. } => format!("tcp {}", connect.trim().to_lowercase()),
        _ => String::new(), // không chia sẻ được
    }
}

/// Mã cố định: máy nào biết mật khẩu thì vào được ngay.
#[derive(Clone, Serialize, Deserialize)]
struct Fixed {
    password: Hash,
    devices: Rights,
    targets: Targets,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Issued {
    secret: String,
    devices: Rights,
    expires: u64,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct State {
    /// Giữ nguyên cổng UDP, để máy trong mạng LAN tìm lại được mà không cần relay.
    port: u16,
    trusted: Vec<Trusted>,
    invites: Vec<Issued>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fixed: Option<Fixed>,
}

/// Yêu cầu ghép nối đang chờ người ở máy này trả lời.
#[derive(Debug, Clone, Serialize)]
pub struct Pending {
    pub no: u64,
    pub name: String,
    /// Đầu khoá của máy xin vào, để đọc cho nhau so.
    pub key: String,
    pub devices: Rights,
    /// Máy đã được tin, xin lại vì thiết bị mang tên này đã đổi.
    pub again: bool,
}

enum Answer {
    /// Phiên ghép nối đang chờ.
    New(oneshot::Sender<bool>),
    /// Cho máy có khoá này dùng lại. Máy đó tự thử lại, nên không có ai chờ.
    Again(String),
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStatus {
    pub name: String,
    pub open: bool,
    pub controller: Option<String>,
    /// Mọi máy đang dùng, kể cả máy điều khiển.
    pub users: Vec<String>,
    pub asking: Vec<String>,
    pub usb: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub name: String,
    pub key: String,
    /// None khi không dùng relay.
    pub relay_connected: Option<bool>,
    pub devices: Vec<DeviceStatus>,
    pub pending: Vec<Pending>,
    pub trusted: Vec<Trusted>,
    /// Số mã mời còn dùng được.
    pub invites: usize,
    /// Thiết bị và quyền của mã cố định, khi đang bật.
    pub fixed: Option<Rights>,
    /// Thiết bị trong mã cố định không còn là thiết bị lúc đặt mã, nên không dùng được.
    pub fixed_changed: Vec<String>,
}

/// Thiết bị USB được chia sẻ, theo tên.
pub(super) type Shares = BTreeMap<String, Lent>;

struct Inner {
    dir: PathBuf,
    name: String,
    relay: String,
    endpoint: Endpoint,
    state: Mutex<State>,
    devices: HashMap<String, Handle>,
    usb: Shares,
    usbipd: Usbipd,
    pending: Mutex<BTreeMap<u64, (Pending, Answer)>>,
    connections: Mutex<HashMap<u64, (EndpointId, Connection)>>,
    /// Khoá của máy chưa được tin, mỗi kết nối một mục.
    strangers: Mutex<Vec<EndpointId>>,
    next: std::sync::atomic::AtomicU64,
    tries: Mutex<Tries>,
    log: LogSink,
    _identity: Identity,
}

struct Handle {
    commands: mpsc::Sender<ToDevice>,
    status: Arc<Mutex<DeviceStatus>>,
    transport: Transport,
    definition: Option<String>,
    gap_ms: u64,
    order: usize,
    task: JoinHandle<()>,
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Agent đang chạy.
pub struct Agent {
    inner: Arc<Inner>,
    task: JoinHandle<()>,
}

impl Drop for Agent {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Agent {
    pub async fn start(dir: &Path, config: Config, log: LogSink) -> io::Result<Self> {
        config.check().map_err(io::Error::other)?;
        let identity = Identity::open(dir)?;
        let mut state: State = read_json(&dir.join("state.json"))?;
        let endpoint = endpoint(&identity.key, &config.relay, false, state.port, true).await?;
        if let Some(a) = endpoint.bound_sockets().iter().find(|a| a.is_ipv4()) {
            state.port = a.port();
        }
        let name = if config.name.trim().is_empty() { machine_name() } else { clean_name(&config.name) };
        let devices = config
            .devices
            .into_iter()
            .enumerate()
            .map(|(order, d)| (d.name.clone(), Handle::start(d, order, log.clone())))
            .collect();
        let inner = Arc::new(Inner {
            dir: dir.into(),
            name,
            relay: config.relay,
            endpoint,
            state: Mutex::new(state),
            devices,
            usb: usb::shares(config.usb),
            usbipd: config.usbipd,
            pending: Mutex::default(),
            connections: Mutex::default(),
            strangers: Mutex::default(),
            next: Default::default(),
            tries: Mutex::new(Tries::new(std::time::Instant::now())),
            log,
            _identity: identity,
        });
        inner.save()?;
        let task = tokio::spawn(accept(inner.clone()));
        Ok(Self { inner, task })
    }

    /// Đóng mọi phiên và báo cho các máy đang dùng biết.
    pub async fn stop(mut self) {
        self.inner.endpoint.close().await;
        if tokio::time::timeout(Duration::from_secs(5), &mut self.task).await.is_err() {
            self.task.abort();
            let _ = (&mut self.task).await;
        }
        for d in self.inner.devices.values() {
            let (tx, rx) = oneshot::channel();
            let _ = d.commands.send(ToDevice::Stop(tx)).await;
            let _ = rx.await;
        }
    }

    pub fn name(&self) -> &str {
        &self.inner.name
    }

    /// Tạo mã mời dùng một lần. `valid` là None thì mã không hết hạn, chỉ mất khi đã dùng hoặc bị huỷ.
    pub async fn invite(&self, devices: Rights, valid: Option<Duration>) -> Result<String, String> {
        self.check_rights(&devices)?;
        self.online().await;
        let mut raw = [0; 16];
        raw.copy_from_slice(&SecretKey::generate().to_bytes()[..16]);
        let secret = BASE32_NOPAD.encode(&raw);
        let expires = valid.map_or(NEVER, |v| now() + v.as_secs());
        {
            let mut s = self.inner.state.lock().unwrap();
            s.invites.retain(|i| i.expires > now());
            s.invites.push(Issued { secret: secret.clone(), devices: devices.clone(), expires });
        }
        self.inner.save().map_err(|e| e.to_string())?;
        Ok(self.code(secret, devices, expires, false))
    }

    /// Bật hoặc đổi mã cố định. `password` là None thì giữ mật khẩu cũ. Máy đã vào từ trước giữ nguyên quyền.
    pub fn set_fixed(&self, password: Option<&str>, devices: Rights) -> Result<(), String> {
        self.check_rights(&devices)?;
        let new = password.map(Hash::new).transpose()?;
        {
            let mut s = self.inner.state.lock().unwrap();
            let password = new.or_else(|| s.fixed.as_ref().map(|f| f.password.clone()));
            let password = password.ok_or(ts!("Chưa đặt mật khẩu", "No password set", "尚未设置密码"))?;
            let targets = self.inner.targets(&devices);
            s.fixed = Some(Fixed { password, devices, targets });
        }
        self.inner.save().map_err(|e| e.to_string())
    }

    pub fn clear_fixed(&self) -> io::Result<()> {
        self.inner.state.lock().unwrap().fixed = None;
        self.inner.save()
    }

    /// Chuỗi mã cố định, không chứa mật khẩu. Địa chỉ IP bên trong có thể đổi, nhưng chuỗi cũ vẫn tìm ra máy qua relay.
    pub async fn fixed(&self) -> Option<String> {
        self.inner.state.lock().unwrap().fixed.as_ref()?;
        self.online().await;
        let devices = {
            let s = self.inner.state.lock().unwrap();
            let f = s.fixed.as_ref()?;
            self.inner.same(&f.devices, &f.targets)
        };
        Some(self.code(String::new(), devices, NEVER, true))
    }

    fn check_rights(&self, devices: &Rights) -> Result<(), String> {
        if devices.is_empty() {
            return Err(ts!("Chưa chọn thiết bị để chia sẻ", "No device selected to share", "尚未选择要共享的设备").into());
        }
        if let Some(d) = devices.keys().find(|d| !self.inner.shares(d)) {
            return Err(tr!("Không có thiết bị chia sẻ tên '{d}'", "There is no shared device named '{d}'", "没有名为 '{d}' 的共享设备"));
        }
        if let Some(d) = devices.iter().find(|(d, a)| **a == Access::View && self.inner.usb.contains_key(*d)) {
            return Err(tr!("Thiết bị USB '{}' không có quyền chỉ xem: máy dùng nó giữ cả thiết bị. Chọn quyền điều khiển", "The USB device '{}' cannot be shared view-only: the machine using it holds the whole device. Choose control", "USB 设备 '{}' 不支持仅查看：使用它的机器会占用整个设备。请选择控制权限", d.0));
        }
        Ok(())
    }

    /// Mã mời cần có địa chỉ relay; không nối được thì vẫn dùng được trong mạng LAN.
    async fn online(&self) {
        if self.inner.relay != NO_RELAY {
            let _ = timeout(Duration::from_secs(8), self.inner.endpoint.online()).await;
        }
    }

    fn code(&self, secret: String, devices: Rights, expires: u64, password: bool) -> String {
        let invite = Invite {
            addr: self.inner.endpoint.addr(),
            relay: self.inner.relay.clone(),
            secret,
            name: self.inner.name.clone(),
            setups: self.inner.setups(&devices),
            devices,
            expires,
            password,
        };
        invite.encode()
    }

    /// Huỷ mọi mã mời chưa dùng.
    pub fn cancel_invites(&self) -> io::Result<()> {
        self.inner.state.lock().unwrap().invites.clear();
        self.inner.save()
    }

    /// Trả lời một yêu cầu ghép nối. Trả về false khi yêu cầu không còn.
    pub fn answer(&self, no: u64, yes: bool) -> bool {
        let found = self.inner.pending.lock().unwrap().remove(&no);
        match found {
            Some((_, Answer::New(tx))) => tx.send(yes).is_ok(),
            Some((p, Answer::Again(id))) => self.inner.answer_again(&id, &p, yes),
            None => false,
        }
    }

    pub fn trusted(&self) -> Vec<Trusted> {
        self.inner.state.lock().unwrap().trusted.clone()
    }

    /// Bỏ một máy khỏi danh sách tin cậy và cắt ngay các phiên của nó. Mã cố định cũng tắt theo: máy đó có thể
    /// biết mật khẩu, và đổi khoá là vào lại được. Các máy khác đã được tin nên không cần mật khẩu nữa.
    pub fn revoke(&self, id: &str) -> io::Result<bool> {
        let found = {
            let mut s = self.inner.state.lock().unwrap();
            let before = s.trusted.len();
            s.fixed = None;
            self.inner.pending.lock().unwrap().retain(|_, (_, a)| !matches!(a, Answer::Again(i) if i == id));
            s.trusted.retain(|t| t.id != id);
            s.trusted.len() != before
        };
        // Cắt trước khi ghi file, để lỗi ghi không giữ lại quyền trong phiên đang chạy.
        for (peer, c) in self.inner.connections.lock().unwrap().values() {
            if peer.to_string() == id {
                c.close(1u32.into(), b"revoked");
            }
        }
        self.inner.save()?;
        Ok(found)
    }

    pub fn status(&self) -> Status {
        let i = &self.inner;
        let mut devices: Vec<_> = i.devices.values().collect();
        devices.sort_by_key(|d| d.order);
        let state = i.state.lock().unwrap();
        Status {
            name: i.name.clone(),
            key: short(&i.endpoint.id()),
            relay_connected: (i.relay != NO_RELAY).then(|| i.endpoint.home_relay_status().get().iter().any(|r| r.is_connected())),
            devices: devices.into_iter().map(|d| d.status.lock().unwrap().clone()).chain(i.usb.values().map(Lent::status)).collect(),
            pending: i.pending.lock().unwrap().values().map(|(p, _)| p.clone()).collect(),
            trusted: state.trusted.clone(),
            invites: state.invites.iter().filter(|i| i.expires > now()).count(),
            fixed: state.fixed.as_ref().map(|f| i.same(&f.devices, &f.targets)),
            fixed_changed: state.fixed.iter().flat_map(|f| i.changed(&f.devices, &f.targets).into_keys()).collect(),
        }
    }
}

/// Danh sách tin cậy khi agent không chạy.
pub fn offline_trusted(dir: &Path) -> io::Result<Vec<Trusted>> {
    Ok(read_json::<State>(&dir.join("state.json"))?.trusted)
}

/// Thu hồi khi agent không chạy.
pub fn offline_revoke(dir: &Path, id: &str) -> io::Result<()> {
    let _identity = Identity::open(dir)?;
    let path = dir.join("state.json");
    let mut state: State = read_json(&path)?;
    state.trusted.retain(|t| t.id != id);
    state.fixed = None;
    write_json(&path, &state)
}

impl Inner {
    fn save(&self) -> io::Result<()> {
        write_json(&self.dir.join("state.json"), &*self.state.lock().unwrap())
    }

    fn trusted(&self, id: &EndpointId) -> Option<Trusted> {
        let id = id.to_string();
        self.state.lock().unwrap().trusted.iter().find(|t| t.id == id).cloned()
    }

    fn shares(&self, device: &str) -> bool {
        self.devices.contains_key(device) || self.usb.contains_key(device)
    }

    fn number(&self) -> u64 {
        self.next.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
    }

    fn setups(&self, rights: &Rights) -> Setups {
        let setup = |d: &String| match self.devices.get(d) {
            Some(h) => Some(h.setup()),
            None => self.usb.contains_key(d).then(|| Setup { usb: true, ..Setup::default() }),
        };
        rights.keys().filter_map(|d| Some((d.clone(), setup(d)?))).collect()
    }

    /// Tên thì kể hết, để máy kia không bỏ thiết bị đang chờ cho phép lại; cấu hình chỉ gửi của thiết bị được dùng.
    fn devices_reply(&self, t: &Trusted) -> Reply {
        Reply::Devices { name: self.name.clone(), devices: self.devices_for(&t.devices), setups: self.setups(&self.same(&t.devices, &t.targets)) }
    }

    fn target(&self, device: &str) -> Option<String> {
        self.devices.get(device).map(|h| target(&h.transport)).or_else(|| self.usb.get(device).map(|u| format!("usb {}", u.shared.instance.to_lowercase())))
    }

    fn targets(&self, rights: &Rights) -> Targets {
        rights.keys().filter_map(|d| Some((d.clone(), self.target(d)?))).collect()
    }

    /// Phần quyền mà thiết bị vẫn đúng là thiết bị lúc được cho phép.
    fn same(&self, rights: &Rights, targets: &Targets) -> Rights {
        rights.iter().filter(|(d, _)| self.target(d).is_some_and(|now| targets.get(*d) == Some(&now))).map(|(d, a)| (d.clone(), *a)).collect()
    }

    /// Phần quyền mà tên còn được chia sẻ, nhưng là thiết bị khác.
    fn changed(&self, rights: &Rights, targets: &Targets) -> Rights {
        rights.iter().filter(|(d, _)| self.target(d).is_some_and(|now| targets.get(*d) != Some(&now))).map(|(d, a)| (d.clone(), *a)).collect()
    }

    /// Hỏi lại người ở máy này về những thiết bị đã đổi. Máy kia thử lại liên tục, nên mỗi máy chỉ có một câu hỏi.
    fn ask_again(&self, t: &Trusted) {
        // Đọc lại trong lúc giữ khoá: câu trả lời có thể vừa tới, và không được hỏi thêm lần nữa.
        let state = self.state.lock().unwrap();
        let Some(t) = state.trusted.iter().find(|x| x.id == t.id) else { return };
        let devices = self.changed(&t.devices, &t.targets);
        if devices.is_empty() {
            return;
        }
        let no = {
            let mut pending = self.pending.lock().unwrap();
            if pending.values().any(|(_, a)| matches!(a, Answer::Again(id) if *id == t.id)) {
                return;
            }
            let no = self.number();
            let request = Pending { no, name: t.name.clone(), key: t.id[..10].into(), devices: devices.clone(), again: true };
            pending.insert(no, (request, Answer::Again(t.id.clone())));
            no
        };
        self.log.send(LogEvent::Note(tr!(
            "Máy {} cần được cho phép lại để dùng: {}. Yêu cầu số {no}, chờ đồng ý",
            "Machine {} has to be allowed again to use: {}. Request {no}, waiting for approval",
            "机器 {} 需要重新允许才能使用：{}。请求 {no}，等待同意",
            t.name,
            describe(&devices)
        )));
    }

    /// Không cho thì bỏ hẳn quyền đó, để khỏi bị hỏi mãi.
    fn answer_again(&self, id: &str, p: &Pending, yes: bool) -> bool {
        {
            let mut s = self.state.lock().unwrap();
            let Some(t) = s.trusted.iter_mut().find(|t| t.id == id) else { return false };
            if yes {
                t.targets.extend(self.targets(&p.devices));
            } else {
                t.devices.retain(|d, _| !p.devices.contains_key(d));
                t.targets.retain(|d, _| !p.devices.contains_key(d));
            }
            s.trusted.retain(|t| !t.devices.is_empty());
        }
        if let Err(e) = self.save() {
            self.log.send(LogEvent::Error(e.to_string()));
        }
        true
    }

    /// Thiết bị còn được chia sẻ trong số những thiết bị một máy được phép dùng.
    fn devices_for(&self, rights: &Rights) -> Rights {
        rights.iter().filter(|(d, _)| self.shares(d)).map(|(d, a)| (d.clone(), *a)).collect()
    }
}

async fn accept(inner: Arc<Inner>) {
    let mut peers = JoinSet::new(); // bị huỷ cùng tác vụ này
    loop {
        tokio::select! {
            incoming = inner.endpoint.accept() => match incoming {
                Some(i) if peers.len() >= MAX_CONNECTIONS => i.refuse(),
                Some(i) => _ = peers.spawn(serve(inner.clone(), i)),
                // Đợi các phiên nhả hết, để bật lại ngay thì khoá và cổng UDP đã trống.
                None => return peers.shutdown().await,
            },
            Some(_) = peers.join_next() => {}
        }
    }
}

/// Ghi tên kết nối để thu hồi được, và xoá khi xong.
struct Registered<'a>(&'a Inner, u64);

impl Drop for Registered<'_> {
    fn drop(&mut self) {
        self.0.connections.lock().unwrap().remove(&self.1);
    }
}

/// Chỗ của một kết nối từ máy chưa được tin, trả lại khi xong.
struct Stranger<'a>(&'a Inner, EndpointId);

impl<'a> Stranger<'a> {
    /// Err: hết chỗ.
    fn admit(inner: &'a Inner, id: EndpointId) -> Result<Option<Self>, ()> {
        let key = id.to_string();
        if inner.state.lock().unwrap().trusted.iter().any(|t| t.id == key) {
            return Ok(None);
        }
        let mut all = inner.strangers.lock().unwrap();
        if all.len() >= MAX_STRANGERS || all.iter().filter(|s| **s == id).count() >= MAX_PER_STRANGER {
            return Err(());
        }
        all.push(id);
        Ok(Some(Self(inner, id)))
    }
}

impl Drop for Stranger<'_> {
    fn drop(&mut self) {
        let mut all = self.0.strangers.lock().unwrap();
        if let Some(i) = all.iter().position(|s| *s == self.1) {
            all.swap_remove(i);
        }
    }
}

async fn serve(inner: Arc<Inner>, incoming: Incoming) {
    let Ok(Ok(conn)) = timeout(HELLO_TIME, incoming).await else { return };
    let Ok(_stranger) = Stranger::admit(&inner, conn.remote_id()) else {
        return conn.close(1u32.into(), b"busy");
    };
    let hello = async {
        let (tx, mut rx) = conn.accept_bi().await.map_err(foreign)?;
        let request: Request = read_message(&mut rx).await?;
        Ok::<_, io::Error>((conn, tx, rx, request))
    };
    let Ok(Ok((conn, mut tx, mut rx, request))) = timeout(HELLO_TIME, hello).await else { return };
    let id = conn.remote_id();
    let no = inner.number();
    // Ghi tên trước rồi mới xét quyền: thu hồi xen vào giữa vẫn cắt được kết nối này.
    inner.connections.lock().unwrap().insert(no, (id, conn.clone()));
    let _registered = Registered(&inner, no);
    let mut body = Vec::new();
    let reply = match request {
        Request::Pair { secret, name } => pair(&inner, &conn, &mut tx, id, secret, clean_name(&name)).await,
        Request::Password { password, name } => enter(&inner, id, password, clean_name(&name)).await,
        Request::Devices => match inner.trusted(&id) {
            Some(t) => {
                inner.ask_again(&t);
                inner.devices_reply(&t)
            }
            None => Reply::Refused { why: Refusal::NotTrusted },
        },
        Request::Open { device, instance, view } => match inner.trusted(&id) {
            None => Reply::Refused { why: Refusal::NotTrusted },
            Some(t) if inner.changed(&t.devices, &t.targets).contains_key(&device) => {
                inner.ask_again(&t);
                Reply::Refused { why: Refusal::Changed }
            }
            Some(t) => match (t.devices.get(&device), inner.devices.get(&device)) {
                (Some(access), Some(handle)) => {
                    let access = if view { Access::View } else { *access };
                    let who = Who { no, id, instance, name: t.name, access };
                    return session(who, handle, conn, tx, rx).await;
                }
                _ => Reply::Refused { why: Refusal::NoDevice },
            },
        },
        Request::Usb { device, ask } => match inner.trusted(&id) {
            None => Reply::Refused { why: Refusal::NotTrusted },
            Some(t) if inner.changed(&t.devices, &t.targets).contains_key(&device) => {
                inner.ask_again(&t);
                Reply::Refused { why: Refusal::Changed }
            }
            Some(t) => match (t.devices.get(&device), inner.usb.get(&device)) {
                (Some(Access::Control), Some(usb)) if ask => {
                    usb.ask(&t.name).await;
                    Reply::Refused { why: Refusal::InUse }
                }
                (Some(Access::Control), Some(usb)) => {
                    usb::lend(usb, &inner.usbipd, &inner.log, &t.name, &conn, &mut tx, &mut rx).await;
                    let _ = tx.finish();
                    let _ = timeout(Duration::from_secs(3), conn.closed()).await;
                    return;
                }
                _ => Reply::Refused { why: Refusal::NoDevice },
            },
        },
        Request::Definition { device } => match inner.trusted(&id) {
            None => Reply::Refused { why: Refusal::NotTrusted },
            Some(t) => {
                let handle = inner.devices.get(&device).filter(|_| inner.same(&t.devices, &t.targets).contains_key(&device));
                match handle.and_then(|h| h.definition.as_ref()) {
                    Some(d) => {
                        body = d.clone().into_bytes();
                        Reply::Definition { size: body.len() }
                    }
                    None => Reply::Refused { why: Refusal::NoDevice },
                }
            }
        },
    };
    let sent = async {
        write_frame(&mut tx, &Frame::message(&reply)).await?;
        write_frame(&mut tx, &Frame::Data(body)).await
    };
    let _ = timeout(Duration::from_secs(60), sent).await;
    let _ = tx.finish();
    let _ = timeout(Duration::from_secs(3), conn.closed()).await; // để câu trả lời kịp tới
}

async fn pair(inner: &Inner, conn: &Connection, tx: &mut SendStream, id: EndpointId, secret: String, name: String) -> Reply {
    let refused = |why| Reply::Refused { why };
    let issued = {
        let mut s = inner.state.lock().unwrap();
        let at = s.invites.iter().position(|i| i.secret == secret && i.expires > now());
        at.map(|i| s.invites.remove(i))
    };
    let Some(issued) = issued else {
        inner.log.send(LogEvent::Note(tr!("{name} ({}) dùng mã mời sai hoặc hết hạn", "{name} ({}) used a wrong or expired invite code", "{name}（{}）使用了错误或过期的邀请码", short(&id))));
        return refused(Refusal::BadInvite);
    };
    // Mã đã dùng phải mất hẳn trước khi đi tiếp, để không dùng lại được sau khi khởi động lại.
    if let Err(e) = inner.save() {
        inner.log.send(LogEvent::Error(e.to_string()));
        return refused(Refusal::Other);
    }
    if write_frame(tx, &Frame::message(&Reply::Waiting)).await.is_err() {
        return refused(Refusal::Other);
    }
    let devices = inner.devices_for(&issued.devices);
    let no = inner.number();
    let (answer_tx, answer) = oneshot::channel();
    let request = Pending { no, name: name.clone(), key: short(&id), devices: devices.clone(), again: false };
    inner.pending.lock().unwrap().insert(no, (request, Answer::New(answer_tx)));
    inner.log.send(LogEvent::Note(tr!(
        "Máy {name} (khoá {}) xin dùng: {}. Yêu cầu số {no}, chờ đồng ý",
        "Machine {name} (key {}) asks to use: {}. Request {no}, waiting for approval",
        "机器 {name}（密钥 {}）请求使用：{}。请求 {no}，等待同意",
        short(&id),
        describe(&devices)
    )));
    let yes = tokio::select! {
        r = timeout(ANSWER_TIME, answer) => matches!(r, Ok(Ok(true))),
        _ = conn.closed() => false,
    };
    inner.pending.lock().unwrap().remove(&no);
    if !yes {
        inner.log.send(LogEvent::Note(tr!("Không cho {name} vào", "{name} was not admitted", "未允许 {name} 接入")));
        return refused(Refusal::Denied);
    }
    let trusted = inner.trust(&mut inner.state.lock().unwrap(), &id, &name, devices, false);
    if let Err(e) = inner.save() {
        inner.log.send(LogEvent::Error(e.to_string()));
    }
    inner.log.send(LogEvent::Note(tr!("Đã tin máy {name}", "{name} is now trusted", "已信任机器 {name}")));
    inner.devices_reply(&trusted)
}

impl Inner {
    /// Thêm máy vào danh sách tin cậy, với thiết bị đang mang những tên này.
    fn trust(&self, s: &mut State, id: &EndpointId, name: &str, devices: Rights, fixed: bool) -> Trusted {
        let key = id.to_string();
        let targets = self.targets(&devices);
        match s.trusted.iter_mut().find(|t| t.id == key) {
            // Mời thêm thiết bị cho máy đã quen; mã mới thay quyền cũ của cùng thiết bị.
            Some(t) => {
                t.name = name.into();
                t.devices.extend(devices);
                t.targets.extend(targets);
                t.clone()
            }
            None => {
                let t = Trusted { id: key, name: name.into(), devices, added: now(), fixed, targets };
                s.trusted.push(t.clone());
                t
            }
        }
    }
}

/// Vào bằng mã cố định.
async fn enter(inner: &Inner, id: EndpointId, password: String, name: String) -> Reply {
    let refused = |why| Reply::Refused { why };
    let wrong = || {
        inner.log.send(LogEvent::Error(tr!("{name} ({}) dùng sai mật khẩu của mã cố định", "{name} ({}) used a wrong password for the fixed code", "{name}（{}）输入了错误的固定码密码", short(&id))));
        refused(Refusal::BadPassword)
    };
    let Some(hash) = inner.state.lock().unwrap().fixed.as_ref().map(|f| f.password.clone()) else {
        return refused(Refusal::BadPassword);
    };
    if !inner.tries.lock().unwrap().take(std::time::Instant::now()) {
        return refused(Refusal::TooManyTries);
    }
    let checked = hash.clone();
    if !tokio::task::spawn_blocking(move || checked.matches(&password)).await.unwrap_or(false) {
        return wrong();
    }
    inner.tries.lock().unwrap().give_back();
    let trusted = {
        let mut s = inner.state.lock().unwrap();
        // Mã có thể vừa bị tắt hoặc đổi mật khẩu trong lúc băm.
        let Some(devices) = s.fixed.as_ref().filter(|f| f.password == hash).map(|f| inner.same(&f.devices, &f.targets)) else {
            return refused(Refusal::BadPassword);
        };
        if devices.is_empty() {
            return refused(Refusal::NoDevice);
        }
        inner.trust(&mut s, &id, &name, devices, true)
    };
    if let Err(e) = inner.save() {
        inner.log.send(LogEvent::Error(e.to_string()));
    }
    inner.log.send(LogEvent::Note(tr!(
        "Máy {name} (khoá {}) đã vào bằng mã cố định, dùng được: {}",
        "Machine {name} (key {}) came in with the fixed code and can use: {}",
        "机器 {name}（密钥 {}）已通过固定码接入，可使用：{}",
        short(&id),
        describe(&trusted.devices)
    )));
    inner.devices_reply(&trusted)
}

struct Who {
    no: u64,
    id: EndpointId,
    instance: u64,
    name: String,
    access: Access,
}

/// Chỗ ghi vào thiết bị thật; chỉ có khi phiên đang điều khiển và thiết bị đang mở.
type Gate = Arc<Mutex<Option<mpsc::Sender<Out>>>>;

async fn session(who: Who, device: &Handle, conn: Connection, mut tx: SendStream, mut rx: RecvStream) {
    let no = who.no;
    let opened = Reply::Opened { access: who.access, gap_ms: device.gap_ms };
    if write_frame(&mut tx, &Frame::message(&opened)).await.is_err() {
        return;
    }
    let gate = Gate::default();
    let (out, mut queue) = mpsc::channel(QUEUE);
    if device.commands.send(ToDevice::Join(Session { who, out, gate: gate.clone() })).await.is_err() {
        return;
    }
    let read = async {
        while let Ok(f) = read_frame(&mut rx, MAX_FRAME).await {
            let out = match f {
                Frame::Data(b) => Out::Data(b),
                Frame::Seen(_) => return,
                Frame::Message(m) => match parse(&m) {
                    Ok(ToAgent::Line { baud, data_bits, parity, stop }) => Out::Control(Control::Line(Line { baud, data_bits, parity, stop })),
                    Ok(ToAgent::Signals { dtr, rts }) => Out::Control(Control::Signals(dtr, rts)),
                    Ok(ToAgent::Ask) => {
                        let _ = device.commands.send(ToDevice::Ask(no)).await;
                        continue;
                    }
                    Ok(ToAgent::Give) => {
                        let _ = device.commands.send(ToDevice::Give(no)).await;
                        continue;
                    }
                    Err(_) => return,
                },
            };
            let writer = gate.lock().unwrap().clone();
            // Thiết bị chậm thì chờ ở đây, nên phần mềm ở máy kia cũng bị chặn lại.
            let Some(writer) = writer else { continue };
            let seen = if let Out::Data(b) = &out { Some(b.clone()) } else { None };
            if writer.send(out).await.is_ok()
                && let Some(b) = seen
            {
                let _ = device.commands.send(ToDevice::Seen(no, b)).await;
            }
        }
    };
    let write = async {
        while let Some(f) = queue.recv().await {
            if write_frame(&mut tx, &f).await.is_err() {
                return;
            }
        }
    };
    tokio::select! {
        _ = read => {}
        _ = write => {}
        _ = conn.closed() => {}
    }
    let _ = device.commands.send(ToDevice::Leave(no)).await;
    conn.close(0u32.into(), b"");
}

enum ToDevice {
    Join(Session),
    Leave(u64),
    Ask(u64),
    Give(u64),
    Seen(u64, Vec<u8>),
    Stop(oneshot::Sender<()>),
}

struct Session {
    who: Who,
    out: mpsc::Sender<Frame>,
    gate: Gate,
}

/// Một thiết bị được chia sẻ. Cổng chỉ mở khi có người dùng.
struct Device {
    shared: Shared,
    log: LogSink,
    sessions: Vec<Session>,
    controller: Option<u64>,
    asking: VecDeque<u64>,
    link: Option<Link>,
    conn: Option<(u64, Conn)>,
    status: Arc<Mutex<DeviceStatus>>,
}

impl Handle {
    /// Hỏi lại mỗi lần, vì thiết bị có thể được cắm sau khi bật chia sẻ.
    fn setup(&self) -> Setup {
        Setup { simulated: self.definition.is_some(), ..Setup::of(&self.transport) }
    }

    fn start(mut shared: Shared, order: usize, log: LogSink) -> Self {
        let (commands, rx) = mpsc::channel(64);
        let status = Arc::new(Mutex::new(DeviceStatus { name: shared.name.clone(), ..Default::default() }));
        let (gap_ms, transport) = (shared.gap_ms, shared.transport.clone());
        let definition = shared.definition.take().and_then(|d| Some(definition(d).ok()?.to_string()));
        let device = Device {
            shared,
            log,
            sessions: vec![],
            controller: None,
            asking: VecDeque::new(),
            link: None,
            conn: None,
            status: status.clone(),
        };
        Self { commands, status, transport, definition, gap_ms, order, task: tokio::spawn(device.run(rx)) }
    }
}

impl Device {
    async fn run(mut self, mut commands: mpsc::Receiver<ToDevice>) {
        let (hub, mut events) = Hub::new(self.log.clone(), 64);
        let gap = Duration::from_millis(self.shared.gap_ms);
        let mut held = Vec::new();
        let mut due = Instant::now();
        loop {
            tokio::select! {
                c = commands.recv() => match c {
                    None => return,
                    Some(ToDevice::Stop(done)) => {
                        self.close().await;
                        let _ = done.send(());
                        return;
                    }
                    Some(c) => self.command(c, &hub).await,
                },
                Some(e) = events.recv() => match e {
                    LinkEvent::Opened(id, conn) if self.link.is_some() => {
                        self.conn = Some((id, conn));
                        self.changed(true);
                    }
                    LinkEvent::Closed(id) if self.conn.as_ref().is_some_and(|c| c.0 == id) => {
                        self.conn = None;
                        held.clear();
                        self.changed(true);
                    }
                    LinkEvent::Data(id, bytes) if self.conn.as_ref().is_some_and(|c| c.0 == id) => {
                        if gap.is_zero() {
                            self.broadcast(Frame::Data(bytes), None);
                        } else {
                            held.extend(bytes);
                            due = Instant::now() + gap;
                            if held.len() >= MAX_FRAME {
                                self.broadcast(Frame::Data(std::mem::take(&mut held)), None);
                            }
                        }
                    }
                    _ => {}
                },
                _ = sleep_until(due), if !held.is_empty() => {
                    self.broadcast(Frame::Data(std::mem::take(&mut held)), None);
                }
            }
        }
    }

    async fn command(&mut self, c: ToDevice, hub: &Hub) {
        match c {
            ToDevice::Join(s) => {
                // Cùng một đầu nối vừa nối lại: phiên cũ của nó đã chết mà chưa hết giờ.
                let old = self.sessions.iter().find(|o| (o.who.id, o.who.instance) == (s.who.id, s.who.instance)).map(|o| o.who.no);
                if let Some(no) = old {
                    self.leave(no);
                }
                self.log.send(LogEvent::Connected(format!("{} → {} ({})", s.who.name, self.shared.name, s.who.access.text())));
                if self.controller.is_none() && s.who.access == Access::Control {
                    self.controller = Some(s.who.no);
                }
                self.sessions.push(s);
                if self.link.is_none() {
                    // Tên chủ chỉ dùng cho cổng ảo, mà cổng ảo thì không chia sẻ được.
                    match Link::start("", &self.shared.transport, hub.clone()).await {
                        Ok(l) => self.link = Some(l),
                        Err(e) => self.log.send(LogEvent::Error(format!("{}: {e}", self.shared.name))),
                    }
                }
                self.changed(true);
            }
            ToDevice::Leave(no) => {
                self.leave(no);
                if self.sessions.is_empty() {
                    self.close().await;
                }
                self.changed(false);
            }
            ToDevice::Ask(no) => {
                let allowed = self.sessions.iter().any(|s| s.who.no == no && s.who.access == Access::Control);
                if allowed && self.controller != Some(no) && !self.asking.contains(&no) {
                    self.asking.push_back(no);
                    if self.controller.is_none() {
                        self.controller = self.asking.pop_front();
                    }
                }
                self.changed(false);
            }
            ToDevice::Give(no) => {
                if self.controller == Some(no) {
                    self.controller = self.asking.pop_front();
                }
                self.changed(false);
            }
            ToDevice::Seen(no, bytes) => self.broadcast(Frame::Seen(bytes), Some(no)),
            ToDevice::Stop(_) => unreachable!("đã xử lý ở vòng lặp"),
        }
    }

    fn leave(&mut self, no: u64) {
        let Some(at) = self.sessions.iter().position(|s| s.who.no == no) else { return };
        let s = self.sessions.remove(at);
        *s.gate.lock().unwrap() = None;
        self.asking.retain(|a| *a != no);
        if self.controller == Some(no) {
            self.controller = self.asking.pop_front();
        }
        self.log.send(LogEvent::Disconnected(format!("{} → {}", s.who.name, self.shared.name)));
    }

    async fn close(&mut self) {
        self.conn = None;
        if let Some(l) = self.link.take() {
            l.unplug().await;
        }
    }

    fn name_of(&self, no: u64) -> Option<String> {
        self.sessions.iter().find(|s| s.who.no == no).map(|s| s.who.name.clone())
    }

    /// Cập nhật quyền ghi của từng phiên và báo cho mọi máy.
    fn changed(&mut self, device: bool) {
        let controller = self.controller.and_then(|c| self.name_of(c));
        let asking: Vec<_> = self.asking.iter().filter_map(|a| self.name_of(*a)).collect();
        for s in &self.sessions {
            let control = self.controller == Some(s.who.no);
            *s.gate.lock().unwrap() = self.conn.as_ref().filter(|_| control).map(|(_, c)| c.writer.clone());
        }
        // Vai trò đi trước: máy đó biết mình được gửi hay chưa khi mở cổng cho phần mềm.
        let roles: Vec<_> = self
            .sessions
            .iter()
            .map(|s| ToClient::Role { control: self.controller == Some(s.who.no), controller: controller.clone(), asking: asking.clone() })
            .collect();
        let mut i = 0;
        self.each(|_| {
            i += 1;
            Some(Frame::message(&roles[i - 1]))
        });
        if device {
            let open = Frame::message(&ToClient::Device { open: self.conn.is_some() });
            self.broadcast(open, None);
        }
        *self.status.lock().unwrap() = DeviceStatus {
            name: self.shared.name.clone(),
            open: self.conn.is_some(),
            controller,
            users: self.sessions.iter().map(|s| s.who.name.clone()).collect(),
            asking,
            usb: false,
        };
    }

    fn broadcast(&mut self, f: Frame, except: Option<u64>) {
        self.each(|s| (Some(s.who.no) != except).then(|| f.clone()));
    }

    /// Gửi mà không chờ. Máy nhận chậm quá thì bị cắt phiên, để không giữ chân thiết bị.
    fn each(&mut self, mut f: impl FnMut(&Session) -> Option<Frame>) {
        let log = &self.log;
        self.sessions.iter_mut().for_each(|s| {
            if let Some(frame) = f(s)
                && let Err(mpsc::error::TrySendError::Full(_)) = s.out.try_send(frame)
            {
                log.send(LogEvent::Error(tr!("Mạng tới {} quá chậm, cắt phiên", "The network to {} is too slow, session closed", "到 {} 的网络太慢，会话已关闭", s.who.name)));
                // Bỏ đầu gửi: phía ghi thấy hàng đợi đóng, kết thúc phiên rồi báo Leave.
                s.out = mpsc::channel(1).0;
            }
        });
    }
}
