//! Chạy một thiết bị: nhận dữ liệu và thời gian, trả về việc cần làm.
//!
//! Quy tắc:
//! - Sự kiện được xử lý lần lượt. Trong lúc một hành động chờ, sự kiện mới được xếp hàng.
//! - Mũi tên của trạng thái hiện tại được xét trước, rồi tới `any`; mũi tên đầu tiên khớp sẽ chạy.
//! - Đi theo `goto` thì timer của trạng thái cũ bị huỷ, kể cả khi quay về chính trạng thái đó.
//! - Bản tin gửi do một kết nối gây ra thì trả về kết nối đó; do timer hoặc nút bấm thì gửi cho tất cả.

use crate::{tr, ts};
use crate::codec::{self, Condition};
use crate::command::Store;
use crate::config::{ModbusMode, Scope};
use crate::modbus::{Answer, Outcome};
use crate::fault::Fault;
use crate::frame::{Decoder, Item};
use crate::model::{Action, Body, Device, Event, Transition};
use crate::value::{Operand, Value, hex, one_line};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fmt;
use std::sync::Arc;

pub type ConnId = u64;
const MAX_QUEUE: usize = 1024;

#[derive(Debug)]
pub enum Input<'a> {
    Connected(ConnId, String),
    Data(ConnId, &'a [u8]),
    Disconnected(ConnId),
    Button(&'a str),
    SetVariable(&'a str, &'a str),
    /// Gửi tay một bản tin cho mọi kết nối, kèm giá trị cho các trường.
    Send(&'a str, &'a [(String, String)]),
    SendRaw(&'a [u8]),
    /// Áp dụng lỗi cho các lượt gửi sau; số lần là None thì kéo dài tới khi tắt.
    Fault(Option<Fault>, Option<u32>),
    /// Tắt rồi bật lại thiết bị. Biến giữ nguyên, thiết lập tạm thời bị huỷ.
    Restart,
    /// Tới hạn `next_deadline`.
    Tick,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Output {
    Send(ConnId, Vec<u8>),
    Close(ConnId),
    Log(LogEvent),
}

#[derive(Debug, Clone, PartialEq)]
pub enum LogEvent {
    Connected(String),
    Disconnected(String),
    Received { from: String, bytes: Vec<u8> },
    Sent { to: String, message: Option<String>, bytes: Vec<u8> },
    Decoded { message: String, fields: Vec<(String, Value)> },
    Unmatched { bytes: Vec<u8>, reasons: Vec<String> },
    Junk { bytes: Vec<u8>, reason: String },
    State { from: String, to: String },
    /// Mũi tên vừa chạy: trạng thái chứa nó (None: `any`) và thứ tự.
    Fired { state: Option<String>, index: usize },
    Fault(String),
    Note(String),
    Error(String),
}

enum Ev {
    Start,
    Connected(ConnId),
    Disconnected(ConnId),
    Frame(ConnId, Vec<u8>),
    Received(ConnId, String),
    Unmatched(ConnId),
    Set(ConnId, String, String),
    Button(String),
}

struct Connection {
    name: String,
    decoder: Decoder,
}

struct Timer {
    transition: Arc<Transition>,
    due: u64,
    period: Option<u64>,
}

struct Running {
    transition: Arc<Transition>,
    next: usize,
    resume_at: u64,
    conn: Option<ConnId>,
}

struct Machine {
    state: String,
    timers: Vec<Timer>,
    queue: VecDeque<Ev>,
    running: Option<Running>,
    variables: HashMap<String, Value>,
    /// Các trường của bản tin nhận gần nhất.
    msg: Vec<(String, Value)>,
}

/// None: máy trạng thái chung của thiết bị.
type Key = Option<ConnId>;

pub struct Engine {
    device: Arc<Device>,
    variables: HashMap<String, Value>,
    stores: HashMap<String, Store>,
    connections: BTreeMap<ConnId, Connection>,
    machines: BTreeMap<Key, Machine>,
    /// Bản tin có thể nhận, theo thứ tự khai báo.
    candidates: Vec<String>,
    fault: Option<(Fault, Option<u32>)>,
    /// Phần gửi trễ do lỗi tạo ra, theo thứ tự gửi: (thời điểm, kết nối, dữ liệu, bản tin).
    later: VecDeque<(u64, ConnId, Vec<u8>, Option<String>)>,
    out: Vec<Output>,
}

impl Engine {
    pub fn new(device: Arc<Device>) -> Self {
        let transitions = || device.flow.states.values().flatten().chain(&device.flow.any);
        let candidates = device
            .messages
            .iter()
            .filter(|(name, m)| {
                matches!(m.body, Body::Commands(_) | Body::Modbus(_))
                    || transitions().any(|t| matches!(&t.event, Event::Received(r) if r == *name))
            })
            .map(|(name, _)| name.clone())
            .collect();
        let stores = device
            .messages
            .iter()
            .filter_map(|(name, m)| match &m.body {
                Body::Commands(c) => Some((name.clone(), Store::new(c))),
                _ => None,
            })
            .collect();
        let variables = device.variables.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let mut e = Self {
            variables,
            stores,
            connections: BTreeMap::new(),
            machines: BTreeMap::new(),
            candidates,
            fault: None,
            later: VecDeque::new(),
            out: Vec::new(),
            device,
        };
        if e.device.flow.scope == Scope::Device {
            e.start_machine(0, None);
        }
        e
    }

    pub fn device(&self) -> &Device {
        &self.device
    }

    /// Đưa một sự kiện vào tại thời điểm `now` (ms, không giảm).
    pub fn handle(&mut self, now: u64, input: Input) -> Vec<Output> {
        // Việc tới hạn trước phải xong trước khi xử lý sự kiện mới.
        self.advance(now);
        match input {
            Input::Tick => {}
            Input::Connected(id, name) => {
                self.log(LogEvent::Connected(name.clone()));
                let decoder = Decoder::new(self.device.framing.clone());
                self.connections.insert(id, Connection { name, decoder });
                let key = self.key(id);
                if key.is_some() {
                    self.start_machine(now, key);
                }
                self.push(key, Ev::Connected(id));
            }
            Input::Data(id, bytes) => {
                let Some(c) = self.connections.get_mut(&id) else { return self.take() };
                let items = c.decoder.feed(now, bytes);
                let from = c.name.clone();
                self.log(LogEvent::Received { from, bytes: bytes.into() });
                self.items(id, items);
            }
            Input::Disconnected(id) => {
                let key = self.key(id);
                self.push(key, Ev::Disconnected(id));
                self.pump(now, key);
                if let Some(c) = self.connections.remove(&id) {
                    self.log(LogEvent::Disconnected(c.name));
                }
                self.later.retain(|l| l.1 != id);
                if key.is_some() {
                    self.machines.remove(&key);
                }
            }
            Input::Button(name) => {
                if !self.device.buttons().contains(&name) {
                    self.log(LogEvent::Error(tr!("Không có nút '{name}'", "There is no button '{name}'", "没有按钮 '{name}'")));
                } else {
                    for key in self.keys() {
                        self.push(key, Ev::Button(name.into()));
                    }
                }
            }
            Input::SetVariable(name, text) => self.set_variable(name, text),
            Input::Send(message, with) => match self.preview(message, with) {
                Ok(bytes) => self.send(now, self.everyone(), (bytes, false), Some(message)),
                Err(e) => self.log(LogEvent::Error(tr!("Không tạo được '{message}': {e}", "Could not build '{message}': {e}", "无法生成 '{message}'：{e}"))),
            },
            Input::SendRaw(bytes) => self.send(now, self.everyone(), (bytes.into(), false), None),
            Input::Fault(fault, times) => {
                self.fault = fault.map(|f| (f, times));
                self.log(LogEvent::Fault(fault.map_or(ts!("đã tắt tạo lỗi", "turned off", "已关闭").into(), |f| tr!("sẽ {}", "will {}", "将{}", f.describe()))));
            }
            Input::Restart => {
                self.stores.values_mut().for_each(Store::restart);
                for c in self.connections.values_mut() {
                    c.decoder = Decoder::new(self.device.framing.clone());
                }
                for key in self.keys() {
                    self.start_machine(now, key);
                }
                self.log(LogEvent::Note(ts!("Thiết bị khởi động lại", "The device restarted", "设备已重启").into()));
            }
        }
        for key in self.keys() {
            self.pump(now, key);
        }
        self.take()
    }

    /// Thời điểm cần gọi `handle(.., Tick)` nếu không có sự kiện nào khác.
    pub fn next_deadline(&self) -> Option<u64> {
        let machines = self.machines.values().filter_map(|m| match &m.running {
            Some(r) => Some(r.resume_at),
            None => m.timers.iter().map(|t| t.due).min(),
        });
        let decoders = self.connections.values().filter_map(|c| c.decoder.deadline());
        machines.chain(decoders).chain(self.later.iter().map(|l| l.0)).min()
    }

    /// Trạng thái hiện tại, theo từng máy trạng thái.
    pub fn states(&self) -> Vec<(String, String)> {
        self.machines
            .iter()
            .map(|(key, m)| {
                let who = key.and_then(|id| self.connections.get(&id)).map_or(ts!("thiết bị", "device", "设备"), |c| &c.name);
                (who.to_string(), m.state.clone())
            })
            .collect()
    }

    pub fn variables(&self) -> Vec<(String, Value)> {
        self.device.variables.keys().map(|k| (k.clone(), self.variables[k].clone())).collect()
    }

    /// Lỗi đang bật và số lần còn lại.
    pub fn fault(&self) -> Option<(Fault, Option<u32>)> {
        self.fault
    }

    /// Byte của một bản tin với biến và thiết lập hiện tại; `with` thay giá trị của các trường.
    pub fn preview(&self, message: &str, with: &[(String, String)]) -> Result<Vec<u8>, String> {
        if !self.device.messages.contains_key(message) {
            return Err(tr!("không có bản tin '{message}'", "there is no message '{message}'", "没有报文 '{message}'"));
        }
        let with = with.iter().map(|(k, v)| (k.clone(), Operand::Literal(Value::Text(v.clone())))).collect();
        Ok(self.build(&self.new_machine(), message, &with)?.0)
    }

    pub fn connection_count(&self) -> usize {
        self.connections.len()
    }

    fn take(&mut self) -> Vec<Output> {
        std::mem::take(&mut self.out)
    }

    fn log(&mut self, e: LogEvent) {
        self.out.push(Output::Log(e));
    }

    fn key(&self, id: ConnId) -> Key {
        (self.device.flow.scope == Scope::Connection).then_some(id)
    }

    fn keys(&self) -> Vec<Key> {
        self.machines.keys().copied().collect()
    }

    fn advance(&mut self, now: u64) {
        for id in self.connections.keys().copied().collect::<Vec<_>>() {
            let items = self.connections.get_mut(&id).map(|c| c.decoder.poll(now)).unwrap_or_default();
            self.items(id, items);
        }
        self.flush_later(now);
        for key in self.keys() {
            self.pump(now, key);
        }
    }

    fn flush_later(&mut self, now: u64) {
        while let Some(i) = self.later.iter().position(|l| l.0 <= now) {
            let (_, id, bytes, message) = self.later.remove(i).expect("vừa tìm thấy");
            self.emit(id, bytes, message);
        }
    }

    fn items(&mut self, id: ConnId, items: Vec<Item>) {
        for item in items {
            match item {
                Item::Frame(f) => self.push(self.key(id), Ev::Frame(id, f)),
                Item::Junk(bytes, reason) => self.log(LogEvent::Junk { bytes, reason: reason.into() }),
            }
        }
    }

    fn push(&mut self, key: Key, ev: Ev) {
        let Some(m) = self.machines.get_mut(&key) else { return };
        if m.queue.len() < MAX_QUEUE {
            m.queue.push_back(ev);
        } else {
            self.log(LogEvent::Error(ts!("Hàng đợi đầy, bỏ một sự kiện", "Queue is full, one event dropped", "队列已满，丢弃一个事件").into()));
        }
    }

    fn set_variable(&mut self, name: &str, text: &str) {
        let sessions = self.machines.values_mut().filter_map(|m| m.variables.get_mut(name));
        let mut found = false;
        for v in self.variables.get_mut(name).into_iter().chain(sessions) {
            found = true;
            match Value::parse_like(v, text) {
                Ok(new) => *v = new,
                Err(e) => return self.log(LogEvent::Error(format!("{name}: {e}"))),
            }
        }
        self.log(if found {
            LogEvent::Note(format!("{name} = {text}"))
        } else {
            LogEvent::Error(tr!("Không có biến '{name}'", "There is no variable '{name}'", "没有变量 '{name}'"))
        });
    }

    // --- Máy trạng thái ---

    fn start_machine(&mut self, now: u64, key: Key) {
        let mut m = self.new_machine();
        m.queue.push_back(Ev::Start);
        self.arm_timers(now, &mut m);
        self.machines.insert(key, m);
    }

    fn new_machine(&self) -> Machine {
        Machine {
            state: self.device.flow.initial.clone(),
            timers: Vec::new(),
            queue: VecDeque::new(),
            running: None,
            variables: self.device.session_variables.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            msg: Vec::new(),
        }
    }

    fn arm_timers(&self, now: u64, m: &mut Machine) {
        let flow = &self.device.flow;
        m.timers = flow.states[&m.state]
            .iter()
            .chain(&flow.any)
            .filter_map(|t| {
                let (wait, period) = match t.event {
                    Event::After(ms) => (ms, None),
                    Event::Every(ms) => (ms, Some(ms)),
                    _ => return None,
                };
                Some(Timer { transition: t.clone(), due: now.saturating_add(wait), period })
            })
            .collect();
    }

    fn pump(&mut self, now: u64, key: Key) {
        // Lấy máy ra khỏi bảng để vừa sửa nó vừa dùng phần còn lại của engine.
        let Some(mut m) = self.machines.remove(&key) else { return };
        loop {
            if let Some(r) = m.running.take_if(|r| r.resume_at <= now) {
                self.run(now, key, &mut m, r);
            } else if m.running.is_some() {
                break;
            } else if let Some(ev) = m.queue.pop_front() {
                self.process(now, key, &mut m, ev);
            } else if let Some(t) = due_timer(&mut m.timers, now) {
                if self.conditions_hold(&m, &t) {
                    self.run(now, key, &mut m, Running { transition: t, next: 0, resume_at: now, conn: None });
                }
            } else {
                break;
            }
        }
        self.machines.insert(key, m);
    }

    fn process(&mut self, now: u64, key: Key, m: &mut Machine, ev: Ev) {
        let Ev::Frame(id, frame) = ev else {
            let button = matches!(ev, Ev::Button(_));
            if !self.fire(now, key, m, &ev) && button {
                self.log(LogEvent::Note(tr!("Nút bấm không có tác dụng ở trạng thái '{}'", "The button does nothing in state '{}'", "按钮在状态 '{}' 下不起作用", m.state)));
            }
            return;
        };
        let device = self.device.clone();
        let mut reasons = Vec::new();
        let mut unsupported = None;
        let mut foreign = None;
        for name in self.candidates.clone() {
            let raw = ("raw".to_string(), Value::Bytes(frame.clone()));
            match &device.messages[&name].body {
                Body::Fields(fields) => match codec::decode(fields, &frame) {
                    Ok(fields) => {
                        self.log(LogEvent::Decoded { message: name.clone(), fields: fields.clone() });
                        m.msg = fields;
                        m.msg.push(raw);
                        if !self.fire(now, key, m, &Ev::Received(id, name.clone())) {
                            self.log(LogEvent::Note(tr!(
                                "Không có mũi tên nào nhận '{name}' ở trạng thái '{}'", "No transition accepts '{name}' in state '{}'", "没有转换接收 '{name}'（状态 '{}'）",
                                m.state
                            )));
                        }
                        return;
                    }
                    Err(e) => reasons.push(format!("{name}: {e}")),
                },
                Body::Commands(set) => {
                    let store = self.stores.get_mut(&name).expect("mỗi danh sách lệnh có một store");
                    let Some((reply, changes)) = set.execute(store, &frame) else {
                        reasons.push(tr!("{name}: thiếu ký tự đầu lệnh", "{name}: missing the command prefix", "{name}：缺少命令起始字符"));
                        continue;
                    };
                    self.log(LogEvent::Decoded { message: name.clone(), fields: vec![] });
                    m.msg = vec![raw];
                    self.send(now, vec![id], (device.framing.encode(&reply), false), Some(&name));
                    for (p, v) in changes.into_iter().rev() {
                        m.queue.push_front(Ev::Set(id, p, v));
                    }
                    self.fire(now, key, m, &Ev::Received(id, name));
                    return;
                }
                Body::Modbus(table) => {
                    let spoil = matches!(self.fault, Some((Fault::BadChecksum, _))) && table.mode != ModbusMode::Tcp;
                    match table.answer(&frame, &|op| self.resolve(m, op), &|c| self.holds(m, c), spoil) {
                        Outcome::Done(a) => return self.answered(now, key, m, id, name, frame, a, spoil),
                        Outcome::Unsupported(a) => unsupported = unsupported.or(Some((name, a, spoil))),
                        Outcome::Foreign(unit) => foreign = foreign.or(Some(unit)),
                        Outcome::Not(e) => reasons.push(format!("{name}: {e}")),
                    }
                }
            }
        }
        // Không bản tin nào khác nhận lệnh này.
        if let Some((name, a, spoil)) = unsupported {
            return self.answered(now, key, m, id, name, frame, a, spoil);
        }
        if let Some(unit) = foreign {
            return self.log(LogEvent::Note(tr!("Bỏ qua lệnh Modbus cho địa chỉ {unit}", "Ignored a Modbus command for address {unit}", "忽略发往地址 {unit} 的 Modbus 命令")));
        }
        self.log(LogEvent::Unmatched { bytes: frame.clone(), reasons });
        m.msg = vec![("raw".into(), Value::Bytes(frame))];
        self.fire(now, key, m, &Ev::Unmatched(id));
    }

    /// Trả lời một lệnh Modbus, gán các biến vừa được ghi rồi báo cho luồng.
    #[allow(clippy::too_many_arguments)]
    fn answered(&mut self, now: u64, key: Key, m: &mut Machine, id: ConnId, name: String, frame: Vec<u8>, a: Answer, spoil: bool) {
        self.log(LogEvent::Decoded { message: name.clone(), fields: a.fields() });
        m.msg = a.fields();
        m.msg.push(("raw".into(), Value::Bytes(frame)));
        for (var, v) in &a.changes {
            self.store(m, var, v.clone());
        }
        if let Some((code, why)) = &a.exception {
            let text = tr!("Trả lỗi Modbus {code}: {why}", "Modbus exception {code}: {why}", "返回 Modbus 异常 {code}：{why}");
            // Lỗi 4 là do cấu hình của thiết bị giả lập, không phải do lệnh.
            self.log(if *code == 4 { LogEvent::Error(text) } else { LogEvent::Note(text) });
        }
        if let Some(reply) = &a.reply {
            let bytes = self.device.framing.encode(reply);
            self.send(now, vec![id], (bytes, spoil), Some(&name));
        }
        for (var, v) in a.changes.into_iter().rev() {
            m.queue.push_front(Ev::Set(id, var, v.to_string()));
        }
        if a.exception.is_none() {
            self.fire(now, key, m, &Ev::Received(id, name));
        }
    }

    /// Chạy mũi tên đầu tiên khớp; false nếu không có.
    fn fire(&mut self, now: u64, key: Key, m: &mut Machine, ev: &Ev) -> bool {
        let device = self.device.clone();
        let found = device.flow.states[&m.state]
            .iter()
            .chain(&device.flow.any)
            .find(|t| matches(&t.event, ev) && self.conditions_hold(m, t));
        let Some(t) = found else { return false };
        let conn = match ev {
            Ev::Connected(c) | Ev::Disconnected(c) | Ev::Unmatched(c) => Some(*c),
            Ev::Received(c, _) | Ev::Set(c, ..) | Ev::Frame(c, _) => Some(*c),
            Ev::Start | Ev::Button(_) => None,
        };
        self.run(now, key, m, Running { transition: t.clone(), next: 0, resume_at: now, conn });
        true
    }

    fn conditions_hold(&self, m: &Machine, t: &Transition) -> bool {
        t.conditions.iter().all(|c| self.holds(m, c))
    }

    fn holds(&self, m: &Machine, (a, op, b): &Condition) -> bool {
        let (Ok(a), Ok(b)) = (self.resolve(m, a), self.resolve(m, b)) else { return false };
        op.holds(&a, &b)
    }

    fn run(&mut self, now: u64, key: Key, m: &mut Machine, mut r: Running) {
        let t = r.transition.clone();
        if r.next == 0 {
            let (state, index) = t.origin.clone();
            self.log(LogEvent::Fired { state, index });
        }
        for (i, action) in t.actions.iter().enumerate().skip(r.next) {
            match action {
                Action::Delay(ms) => {
                    r.next = i + 1;
                    r.resume_at = now.saturating_add(*ms);
                    m.running = Some(r);
                    return;
                }
                Action::Send { message, with, to_all } => match self.build(m, message, with) {
                    Ok(bytes) => {
                        let to = self.targets(key, r.conn, *to_all);
                        self.send(now, to, bytes, Some(message));
                    }
                    Err(e) => self.log(LogEvent::Error(tr!("Không tạo được '{message}': {e}", "Could not build '{message}': {e}", "无法生成 '{message}'：{e}"))),
                },
                Action::SendRaw { bytes, to_all } => {
                    let to = self.targets(key, r.conn, *to_all);
                    self.send(now, to, (bytes.clone(), false), None);
                }
                Action::Assign(list) => {
                    for (name, v) in list {
                        match self.resolve(m, v) {
                            Ok(v) => self.store(m, name, v),
                            Err(e) => self.log(LogEvent::Error(format!("{name}: {e}"))),
                        }
                    }
                }
                Action::Increment(list) => {
                    for (name, v) in list {
                        let old = self.resolve(m, &Operand::Ref(name.clone()));
                        match add(old, self.resolve(m, v)) {
                            Ok(v) => self.store(m, name, v),
                            Err(e) => self.log(LogEvent::Error(format!("{name}: {e}"))),
                        }
                    }
                }
                Action::Disconnect => {
                    for id in self.targets(key, r.conn, false) {
                        self.out.push(Output::Close(id));
                    }
                }
                Action::Log(text) => {
                    let text = self.interpolate(m, text);
                    self.log(LogEvent::Note(text));
                }
            }
        }
        if let Some(to) = &t.goto {
            if *to != m.state {
                self.log(LogEvent::State { from: m.state.clone(), to: to.clone() });
                m.state = to.clone();
            }
            self.arm_timers(now, m);
        }
    }

    /// Trả về byte và việc checksum có bị cố ý ghi sai không.
    fn build(
        &self,
        m: &Machine,
        message: &str,
        with: &indexmap::IndexMap<String, Operand>,
    ) -> Result<(Vec<u8>, bool), String> {
        let msg = &self.device.messages[message];
        let Body::Fields(fields) = &msg.body else { return Err(ts!("không phải bản tin gửi được", "not a message that can be sent", "不是可发送的报文").into()) };
        let get = |name: &str, preset: Option<&Operand>| {
            self.resolve(m, with.get(name).or(preset).ok_or(ts!("chưa có giá trị", "has no value yet", "还没有值"))?)
        };
        let spoil = matches!(self.fault, Some((Fault::BadChecksum, _)))
            && fields.iter().any(|f| matches!(f.kind, codec::Kind::Checksum { .. }));
        let body = codec::encode_with(fields, &get, &|c| self.holds(m, c), spoil)?;
        Ok((if msg.framed { self.device.framing.encode(&body) } else { body }, spoil))
    }

    fn targets(&self, key: Key, conn: Option<ConnId>, to_all: bool) -> Vec<ConnId> {
        match conn.or(key) {
            Some(id) if !to_all => vec![id],
            _ => self.connections.keys().copied().collect(),
        }
    }

    fn everyone(&self) -> Vec<ConnId> {
        self.connections.keys().copied().collect()
    }

    fn send(&mut self, now: u64, to: Vec<ConnId>, (bytes, spoiled): (Vec<u8>, bool), message: Option<&str>) {
        if to.is_empty() {
            return self.log(LogEvent::Note(ts!("Chưa có kết nối nào để gửi", "No connection to send to", "没有可发送的连接").into()));
        }
        let fault = self.fault.map(|f| f.0);
        let pieces = match fault {
            Some(f) => {
                self.log(LogEvent::Fault(f.describe()));
                if let Some((_, Some(left))) = &mut self.fault {
                    *left = left.saturating_sub(1);
                    if *left == 0 {
                        self.fault = None;
                    }
                }
                f.apply(bytes, spoiled)
            }
            None => vec![(0, bytes)],
        };
        for id in to {
            // Không vượt lên trước phần còn đang chờ của cùng kết nối.
            let waiting = self.later.iter().rev().find(|l| l.1 == id).map(|l| l.0);
            let mut due = waiting.unwrap_or(now).max(now);
            let mut queued = waiting.is_some();
            for (wait, part) in &pieces {
                due = due.saturating_add(*wait);
                queued |= *wait > 0;
                if queued {
                    self.later.push_back((due, id, part.clone(), message.map(Into::into)));
                } else {
                    self.emit(id, part.clone(), message.map(Into::into));
                }
            }
            if fault == Some(Fault::Drop) {
                self.out.push(Output::Close(id));
            }
        }
    }

    fn emit(&mut self, id: ConnId, bytes: Vec<u8>, message: Option<String>) {
        let Some(c) = self.connections.get(&id).filter(|_| !bytes.is_empty()) else { return };
        let sent = LogEvent::Sent { to: c.name.clone(), message, bytes: bytes.clone() };
        self.log(sent);
        self.out.push(Output::Send(id, bytes));
    }

    fn resolve(&self, m: &Machine, op: &Operand) -> Result<Value, String> {
        let name = match op {
            Operand::Literal(v) => return Ok(v.clone()),
            Operand::Ref(name) => name,
        };
        let found = match name.split_once('.') {
            Some(("msg", field)) => m.msg.iter().find(|f| f.0 == field).map(|f| f.1.clone()),
            Some((list, param)) => {
                self.stores.get(list).and_then(|s| s.current.get(param)).map(|v| Value::Text(v.clone()))
            }
            None => m.variables.get(name).or_else(|| self.variables.get(name)).cloned(),
        };
        found.ok_or(tr!("chưa có giá trị '${name}'", "'${name}' has no value yet", "'${name}' 还没有值"))
    }

    fn store(&mut self, m: &mut Machine, name: &str, v: Value) {
        match m.variables.get_mut(name) {
            Some(slot) => *slot = v,
            None => {
                self.variables.insert(name.into(), v);
            }
        }
    }

    /// Thay "$tên" trong câu ghi log.
    fn interpolate(&self, m: &Machine, text: &str) -> String {
        let mut parts = text.split('$');
        let mut out = parts.next().unwrap_or("").to_string();
        for part in parts {
            let end = part.find(|c: char| !c.is_alphanumeric() && c != '_' && c != '.').unwrap_or(part.len());
            let name = part[..end].trim_end_matches('.');
            match self.resolve(m, &Operand::Ref(name.into())) {
                Ok(v) => out.push_str(&v.to_string()),
                Err(_) => out.push_str(&format!("${name}")),
            }
            out.push_str(&part[name.len()..]);
        }
        out
    }
}

fn due_timer(timers: &mut Vec<Timer>, now: u64) -> Option<Arc<Transition>> {
    let (i, _) = timers.iter().enumerate().filter(|(_, t)| t.due <= now).min_by_key(|(_, t)| t.due)?;
    match timers[i].period {
        None => Some(timers.remove(i).transition),
        Some(p) => {
            // Bỏ các nhịp đã lỡ thay vì chạy dồn.
            timers[i].due += ((now - timers[i].due) / p + 1) * p;
            Some(timers[i].transition.clone())
        }
    }
}

fn matches(event: &Event, ev: &Ev) -> bool {
    match (event, ev) {
        (Event::Received(a), Ev::Received(_, b)) | (Event::Button(a), Ev::Button(b)) => a == b,
        (Event::Set { parameter, to }, Ev::Set(_, p, v)) => {
            parameter == p && to.as_ref().is_none_or(|to| to == v)
        }
        (Event::Start, Ev::Start)
        | (Event::Unmatched, Ev::Unmatched(_))
        | (Event::Connected, Ev::Connected(_))
        | (Event::Disconnected, Ev::Disconnected(_)) => true,
        _ => false,
    }
}

fn add(a: Result<Value, String>, b: Result<Value, String>) -> Result<Value, String> {
    let (a, b) = (a?, b?);
    if let (Value::Int(x), Value::Int(y)) = (&a, &b) {
        return x.checked_add(*y).map(Value::Int).ok_or(ts!("số quá lớn", "number is too large", "数字过大").into());
    }
    match (a.as_float(), b.as_float()) {
        (Some(x), Some(y)) => Ok(Value::Float(x + y)),
        _ => Err(tr!("không cộng được '{a}' với '{b}'", "cannot add '{a}' and '{b}'", "无法将 '{a}' 与 '{b}' 相加")),
    }
}

/// Byte in được giữ nguyên, byte khác thành dấu chấm.
fn printable(b: &[u8]) -> String {
    b.iter().map(|&b| if (32..127).contains(&b) { b as char } else { '.' }).collect()
}

/// Như `one_line` nhưng giữ chỗ xuống dòng, cho câu do FrameLab viết.
fn lines(s: &str) -> String {
    s.split('\n').map(one_line).collect::<Vec<_>>().join("\n")
}

impl fmt::Display for LogEvent {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let dump = |b: &[u8]| {
            let cut = &b[..b.len().min(256)];
            let more = if b.len() > 256 { format!(" ... ({} byte)", b.len()) } else { String::new() };
            format!("{}{more}  |{}|", hex(cut), printable(cut))
        };
        match self {
            LogEvent::Connected(c) => write!(f, "Đã kết nối: {}", one_line(c)),
            LogEvent::Disconnected(c) => write!(f, "Đã ngắt: {}", one_line(c)),
            LogEvent::Received { from, bytes } => write!(f, "RX {}  {}", one_line(from), dump(bytes)),
            LogEvent::Sent { to, message, bytes } => {
                write!(f, "TX {}  {}", one_line(to), dump(bytes))?;
                message.as_ref().map_or(Ok(()), |m| write!(f, "  {}", one_line(m)))
            }
            LogEvent::Decoded { message, fields } => {
                write!(f, "   {}", one_line(message))?;
                fields.iter().try_for_each(|(k, v)| write!(f, "  {}={}", one_line(k), one_line(&v.to_string())))
            }
            LogEvent::Unmatched { bytes, reasons } => {
                write!(f, "   Khung không khớp bản tin nào: {}", dump(bytes))?;
                reasons.iter().try_for_each(|r| write!(f, "\n      {}", one_line(r)))
            }
            LogEvent::Junk { bytes, reason } => write!(f, "   Bỏ qua ({reason}): {}", dump(bytes)),
            LogEvent::State { from, to } => write!(f, "   {} -> {}", one_line(from), one_line(to)),
            LogEvent::Fired { state, index } => {
                write!(f, "   mũi tên {} của {}", index + 1, one_line(state.as_deref().unwrap_or("mọi trạng thái")))
            }
            LogEvent::Fault(s) => write!(f, "TẠO LỖI {s}"),
            LogEvent::Note(s) => write!(f, "   {}", lines(s)),
            LogEvent::Error(s) => write!(f, "LỖI {}", lines(s)),
        }
    }
}
