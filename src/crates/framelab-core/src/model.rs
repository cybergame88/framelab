//! Kiểm tra file project và chuyển thành dạng engine dùng được.

use crate::{tr, ts};
use crate::codec::{BitPart, Checksum, Condition, Field, Kind as FieldKind, Num};
use crate::command::{self, CommandSet, parse_range};
use crate::config::{self as raw, FieldKind as RawKind, Scope, Transport, check_length, check_record, check_time};
use crate::modbus::{Modbus, Register};
use crate::frame::{Framing, Kind as FrameKind};
use crate::value::{Operand, Value, parse_hex};
use indexmap::IndexMap;
use serde_json::Value as Json;
use std::cell::Cell;
use std::collections::HashSet;
use std::sync::Arc;

#[derive(Debug)]
pub struct Project {
    pub devices: Vec<Device>,
    pub bridges: Vec<raw::Bridge>,
}

#[derive(Debug)]
pub struct Device {
    pub name: String,
    pub transport: Transport,
    pub framing: Framing,
    pub record: Option<String>,
    pub variables: IndexMap<String, Value>,
    pub session_variables: IndexMap<String, Value>,
    pub messages: IndexMap<String, Message>,
    pub flow: Flow,
}

#[derive(Debug)]
pub struct Message {
    pub framed: bool,
    pub body: Body,
}

#[derive(Debug)]
pub enum Body {
    Fields(Vec<Field>),
    Commands(CommandSet),
    Modbus(Modbus),
}

#[derive(Debug)]
pub struct Flow {
    pub scope: Scope,
    pub initial: String,
    pub states: IndexMap<String, Vec<Arc<Transition>>>,
    pub any: Vec<Arc<Transition>>,
}

#[derive(Debug)]
pub struct Transition {
    /// Trạng thái chứa mũi tên (None: `any`) và thứ tự trong đó.
    pub origin: (Option<String>, usize),
    pub event: Event,
    pub conditions: Vec<Condition>,
    pub actions: Vec<Action>,
    pub goto: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Received(String),
    Set { parameter: String, to: Option<String> },
    After(u64),
    Every(u64),
    Button(String),
    Unmatched,
    Connected,
    Disconnected,
    Start,
}

#[derive(Debug)]
pub enum Action {
    Send { message: String, with: IndexMap<String, Operand>, to_all: bool },
    SendRaw { bytes: Vec<u8>, to_all: bool },
    Delay(u64),
    Assign(Vec<(String, Operand)>),
    Increment(Vec<(String, Operand)>),
    Disconnect,
    Log(String),
}

impl Device {
    /// Tên các nút bấm mà luồng có dùng.
    pub fn buttons(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for t in self.flow.states.values().flatten().chain(&self.flow.any) {
            if let Event::Button(b) = &t.event
                && !out.contains(&b.as_str())
            {
                out.push(b);
            }
        }
        out
    }
}

/// Đọc file project. Khi có lỗi, trả về mọi lỗi tìm được.
pub fn load(json: &str) -> Result<Project, Vec<String>> {
    let project: raw::Project = serde_json::from_str(json.trim_start_matches('\u{feff}')).map_err(|e| {
        vec![tr!("Dòng {}, cột {}: {e}", "Line {}, column {}: {e}", "第 {} 行第 {} 列：{e}", e.line(), e.column())]
    })?;
    if project.schema_version != raw::SCHEMA_VERSION {
        return Err(vec![tr!(
            "schemaVersion {} chưa được hỗ trợ, cần {}", "schemaVersion {} is not supported, needs {}", "不支持 schemaVersion {}，需要 {}",
            project.schema_version,
            raw::SCHEMA_VERSION
        )]);
    }
    let mut errors = Vec::new();
    let mut names = HashSet::new();
    let mut devices = Vec::new();
    if project.devices.is_empty() && project.bridges.is_empty() {
        errors.push(ts!("cần ít nhất một thiết bị trong devices hoặc một cầu nối trong bridges", "needs at least one device in devices or one bridge in bridges", "devices 中至少需要一个设备，或 bridges 中至少需要一个桥接").into());
    }
    for (i, d) in project.devices.into_iter().enumerate() {
        let path = if d.name.is_empty() { format!("devices[{i}]") } else { d.name.clone() };
        if !names.insert(d.name.clone()) {
            errors.push(tr!("{path}: tên thiết bị bị trùng", "{path}: device name is already used", "{path}: 设备名称重复"));
        }
        let mut c = Compiler { errors: Vec::new(), broken: HashSet::new() };
        devices.extend(c.device(d));
        errors.extend(c.errors.into_iter().map(|e| format!("{path} > {e}")));
    }
    for (i, b) in project.bridges.iter().enumerate() {
        let path = if b.name.is_empty() { format!("bridges[{i}]") } else { b.name.clone() };
        if !names.insert(b.name.clone()) {
            errors.push(tr!("{path}: tên bị trùng", "{path}: name is already used", "{path}: 名称重复"));
        }
        for (side, t) in [("a", &b.a), ("b", &b.b)] {
            if let Err(e) = t.validate() {
                errors.push(format!("{path} > {side}: {e}"));
            }
        }
        if let Err(e) = check_record(b.record.as_deref()) {
            errors.push(format!("{path} > record: {e}"));
        }
        let mut ends = HashSet::from(["a", "b"]);
        for (i, x) in b.extra.iter().enumerate() {
            let mut bad = |e: String| errors.push(format!("{path} > extra[{i}]: {e}"));
            if x.name.trim().is_empty() || !ends.insert(&x.name) {
                bad(ts!("tên bị trống hoặc bị trùng", "the name is empty or already used", "名称为空或重复").into());
            }
            if x.transport.is_distant() {
                bad(ts!("phần mềm dùng chung chỉ nối qua TCP hoặc cổng COM", "sharing software can only connect over TCP or a COM port", "共用软件只能通过 TCP 或串口连接").into());
            } else if let Err(e) = x.transport.validate() {
                bad(e);
            }
        }
    }
    if errors.is_empty() { Ok(Project { devices, bridges: project.bridges }) } else { Err(errors) }
}

struct Compiler {
    errors: Vec<String>,
    /// Bản tin và tham số có khai báo nhưng bị lỗi, đã được báo ở chỗ khai báo.
    broken: HashSet<String>,
}

/// Những tên mà luồng được phép tham chiếu.
struct Scoped<'a> {
    variables: HashSet<&'a str>,
    messages: &'a IndexMap<String, Message>,
    broken: HashSet<String>,
    /// Lỗi vừa gặp chỉ là hệ quả của một mục trong `broken`.
    consequence: Cell<bool>,
}

impl Compiler {
    /// Ghi lỗi kèm vị trí và đi tiếp, để báo được nhiều lỗi một lần.
    fn check<T>(&mut self, path: &str, r: Result<T, String>) -> Option<T> {
        r.map_err(|e| self.errors.push(format!("{path}: {e}"))).ok()
    }

    fn device(&mut self, d: raw::Device) -> Option<Device> {
        self.check("transport", d.transport.validate());
        let framing = framing(d.framing).and_then(limited);
        let framing = self.check("framing", framing);
        let variables = self.variables("variables", &d.variables);
        let session_variables = self.variables("sessionVariables", &d.session_variables);
        for name in session_variables.keys().filter(|n| variables.contains_key(*n)) {
            self.errors.push(tr!("sessionVariables.{name}: trùng tên với variables", "sessionVariables.{name}: same name as in variables", "sessionVariables.{name}: 与 variables 中的名称重复"));
        }
        let mut messages = IndexMap::new();
        for (name, m) in d.messages {
            let path = format!("messages.{name}");
            if name.contains('.') || name == "msg" {
                self.errors.push(tr!("{path}: tên bản tin không được chứa '.' hoặc là 'msg'", "{path}: a message name must not contain '.' or be 'msg'", "{path}: 报文名称不能包含 '.'，也不能为 'msg'"));
            }
            let framed = m.framed;
            if let Some(body) = self.message(&path, m) {
                messages.insert(name, Message { framed, body });
            } else {
                self.broken.insert(name);
            }
        }
        let scoped = Scoped {
            variables: variables.keys().chain(session_variables.keys()).map(String::as_str).collect(),
            messages: &messages,
            broken: std::mem::take(&mut self.broken),
            consequence: Cell::new(false),
        };
        for (name, m) in &messages {
            let Body::Modbus(table) = &m.body else { continue };
            let known = |op: &Operand| if let Operand::Ref(r) = op { scoped.reference(r) } else { Ok(()) };
            self.check(&format!("messages.{name}.unit"), known(&table.unit));
            for (i, r) in table.registers.iter().enumerate() {
                let path = format!("messages.{name}.registers[{i}]");
                self.check(&path, known(&r.value));
                for op in r.condition.iter().flat_map(|c| [&c.0, &c.2]) {
                    self.check(&format!("{path}.if"), known(op));
                }
            }
        }
        let flow = self.flow(d.flow, &scoped);
        self.check("record", check_record(d.record.as_deref()));
        Some(Device {
            name: d.name,
            transport: d.transport,
            framing: framing?,
            record: d.record,
            variables,
            session_variables,
            messages,
            flow,
        })
    }

    fn variables(&mut self, path: &str, vars: &IndexMap<String, Json>) -> IndexMap<String, Value> {
        let mut out = IndexMap::new();
        for (name, v) in vars {
            let path = format!("{path}.{name}");
            if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                self.errors.push(tr!("{path}: tên biến chỉ gồm chữ, số và '_'", "{path}: a variable name may only use letters, digits and '_'", "{path}: 变量名只能包含文字、数字和 '_'"));
            }
            out.extend(self.check(&path, Value::from_json(v)).map(|v| (name.clone(), v)));
        }
        out
    }

    fn message(&mut self, path: &str, m: raw::Message) -> Option<Body> {
        let modbus = m.mode.is_some() || m.unit.is_some() || m.also_units.is_some() || m.fill_gaps.is_some() || m.registers.is_some();
        if modbus && m.kind != raw::MessageKind::Modbus {
            self.errors.push(tr!(
                "{path}: mode, unit, alsoUnits, fillGaps, registers chỉ dùng với \"type\": \"modbus\"", "{path}: mode, unit, alsoUnits, fillGaps and registers only work with \"type\": \"modbus\"", "{path}: mode、unit、alsoUnits、fillGaps、registers 只能与 \"type\": \"modbus\" 一起使用"
            ));
        }
        match m.kind {
            raw::MessageKind::Modbus => {
                if m.fields.is_some() || !m.framed || m.syntax.is_some() || m.reply.is_some() || m.parameters.is_some() {
                    self.errors.push(tr!("{path}: modbus chỉ dùng mode, unit, alsoUnits, fillGaps và registers", "{path}: modbus only uses mode, unit, alsoUnits, fillGaps and registers", "{path}: modbus 只使用 mode、unit、alsoUnits、fillGaps 和 registers"));
                }
                let unit = m.unit.unwrap_or(Json::from(1));
                let unit = Operand::from_json(&unit).and_then(|u| match &u {
                    Operand::Literal(v) if !v.as_int().is_some_and(|n| (0..=255).contains(&n)) => {
                        Err(ts!("địa chỉ phải là số từ 0 đến 255 hoặc $biến", "the address must be a number from 0 to 255 or a $variable", "地址必须是 0 到 255 的数字或 $变量").into())
                    }
                    _ => Ok(u),
                });
                let unit = self.check(&format!("{path}.unit"), unit);
                let mut registers: Vec<Register> = Vec::new();
                let mut whole = true;
                for (i, r) in m.registers.unwrap_or_default().into_iter().enumerate() {
                    let r = register(r).and_then(|r| match registers.iter().find(|x| x.condition.is_none() && x.overlaps(&r)) {
                        Some(x) => Err(tr!(
                            "trùng địa chỉ với {} {}; dòng có điều kiện phải đứng trước dòng không có", "same address as {} {}; a row with a condition must come before the one without", "与 {} {} 地址重叠；带条件的行必须位于无条件的行之前",
                            x.table.name(), x.address
                        )),
                        None => Ok(r),
                    });
                    match self.check(&format!("{path}.registers[{i}]"), r) {
                        Some(r) => registers.push(r),
                        None => whole = false,
                    }
                }
                let also_units = m.also_units.unwrap_or_default();
                whole.then_some(Body::Modbus(Modbus { mode: m.mode.unwrap_or_default(), unit: unit?, also_units, fill_gaps: m.fill_gaps.unwrap_or(false), registers }))
            }
            raw::MessageKind::Fields => {
                if m.syntax.is_some() || m.reply.is_some() || m.parameters.is_some() {
                    self.errors.push(tr!(
                        "{path}: syntax, reply, parameters chỉ dùng với \"type\": \"commandList\"", "{path}: syntax, reply and parameters only work with \"type\": \"commandList\"", "{path}: syntax、reply、parameters 只能与 \"type\": \"commandList\" 一起使用"
                    ));
                }
                let Some(list) = m.fields else {
                    self.errors.push(tr!("{path}: thiếu fields", "{path}: fields is missing", "{path}: 缺少 fields"));
                    return None;
                };
                let index: Vec<Option<String>> = list.iter().map(|f| f.name.clone()).collect();
                let count = list.len();
                let mut out = Vec::new();
                let mut names = HashSet::new();
                for (i, f) in list.into_iter().enumerate() {
                    let path = format!("{path}.fields[{i}]");
                    let parts = f.parts.iter().flatten().map(|p| p.name.clone());
                    for n in f.name.iter().cloned().chain(parts) {
                        if !names.insert(n.clone()) {
                            self.errors.push(tr!("{path}: tên trường '{n}' bị trùng", "{path}: field name '{n}' is already used", "{path}: 字段名称 '{n}' 重复"));
                        }
                    }
                    let f = field(f, i, &index);
                    out.extend(self.check(&path, f));
                }
                let total = out.iter().filter_map(|f| f.kind.width()).fold(0, usize::saturating_add);
                self.check(path, check_length(ts!("tổng độ dài các trường", "the total length of the fields", "字段总长度"), Some(total)))?;
                (out.len() == count).then_some(Body::Fields(out))
            }
            raw::MessageKind::CommandList => {
                let (Some(syntax), Some(reply), Some(params)) = (m.syntax, m.reply, m.parameters) else {
                    self.errors.push(tr!("{path}: commandList cần đủ syntax, reply và parameters", "{path}: commandList needs syntax, reply and parameters", "{path}: commandList 需要 syntax、reply 和 parameters"));
                    return None;
                };
                if m.fields.is_some() || !m.framed {
                    self.errors.push(tr!("{path}: commandList không dùng fields hay framed", "{path}: commandList does not use fields or framed", "{path}: commandList 不使用 fields 或 framed"));
                }
                let mut parameters = IndexMap::new();
                for (name, p) in params {
                    let path = format!("{path}.parameters.{name}");
                    if name.chars().count() != syntax.tag_length.saturating_add(syntax.name_length) {
                        self.errors.push(tr!(
                            "{path}: tên phải dài {} ký tự (tagLength + nameLength)", "{path}: the name must be {} characters long (tagLength + nameLength)", "{path}: 名称长度必须为 {} 个字符（tagLength + nameLength）",
                            syntax.tag_length.saturating_add(syntax.name_length)
                        ));
                    }
                    match self.check(&path, parameter(p)) {
                        Some(p) => _ = parameters.insert(name, p),
                        None => _ = self.broken.insert(name),
                    }
                }
                let text = |s: &str| parse_hex(s).map(|b| b.iter().map(|&b| b as char).collect::<String>());
                let ok = self.check(&format!("{path}.reply.ok"), text(&reply.ok));
                let bad_value = self.check(&format!("{path}.reply.badValue"), text(&reply.bad_value));
                let unknown = self.check(&format!("{path}.reply.unknown"), text(&reply.unknown));
                if ok.is_none() || bad_value.is_none() || unknown.is_none() {
                    self.broken.extend(parameters.keys().cloned());
                }
                Some(Body::Commands(CommandSet {
                    syntax,
                    ok: ok?,
                    bad_value: bad_value?,
                    unknown: unknown?,
                    parameters,
                }))
            }
        }
    }

    fn flow(&mut self, f: raw::Flow, scoped: &Scoped) -> Flow {
        let names: HashSet<String> = f.states.keys().cloned().collect();
        if !names.contains(&f.initial) {
            self.errors.push(tr!("flow.initial: không có trạng thái '{}'", "flow.initial: there is no state '{}'", "flow.initial: 没有状态 '{}'", f.initial));
        }
        let mut list = |path: String, state: Option<&String>, ts: Vec<raw::Transition>| -> Vec<Arc<Transition>> {
            let mut out = Vec::new();
            for (i, t) in ts.into_iter().enumerate() {
                let path = format!("{path}[{i}]");
                if let Some(g) = t.goto.as_ref().filter(|g| !names.contains(*g)) {
                    self.errors.push(tr!("{path}.goto: không có trạng thái '{g}'", "{path}.goto: there is no state '{g}'", "{path}.goto: 没有状态 '{g}'"));
                }
                scoped.consequence.set(false);
                match transition(t, (state.cloned(), i), scoped) {
                    Err(_) if scoped.consequence.get() => {}
                    r => out.extend(self.check(&path, r).map(Arc::new)),
                }
            }
            out
        };
        let any = list("flow.any".into(), None, f.any);
        let states =
            f.states.into_iter().map(|(n, s)| (n.clone(), list(format!("flow.states.{n}.on"), Some(&n), s.on))).collect();
        Flow { scope: f.scope, initial: f.initial, states, any }
    }
}

fn framing(f: raw::Framing) -> Result<Framing, String> {
    let pattern = |name: &str, s: &str| match parse_hex(s) {
        Ok(b) if b.is_empty() => Err(tr!("{name} không được rỗng", "{name} must not be empty", "{name} 不能为空")),
        r => r.map_err(|e| format!("{name}: {e}")),
    };
    let byte = |name: &str, s: &str| match parse_hex(s)?[..] {
        [b] => Ok(b),
        _ => Err(tr!("{name} phải là đúng một byte hex", "{name} must be exactly one hex byte", "{name} 必须是一个十六进制字节")),
    };
    Ok(match f {
        raw::Framing::Delimiter { end, max_length, timeout_ms } => {
            Framing::new(FrameKind::Delimiter { end: pattern("end", &end)? }, max_length, timeout_ms)
        }
        raw::Framing::Fixed { length, timeout_ms } => {
            if length == 0 {
                return Err(ts!("length phải lớn hơn 0", "length must be greater than 0", "length 必须大于 0").into());
            }
            Framing::new(FrameKind::Fixed { length }, Some(length), timeout_ms)
        }
        raw::Framing::LengthField { start, offset, size, endian, adjust, max_length, timeout_ms } => {
            let start = start.map(|s| pattern("start", &s)).transpose()?.unwrap_or_default();
            if !(1..=4).contains(&size) {
                return Err(ts!("size phải từ 1 đến 4", "size must be from 1 to 4", "size 必须为 1 到 4").into());
            }
            if offset > 1024 || offset < start.len() {
                return Err(ts!("offset phải nằm sau start và không quá 1024", "offset must be after start and at most 1024", "offset 必须位于 start 之后且不超过 1024").into());
            }
            Framing::new(FrameKind::LengthField { start, offset, size, endian, adjust }, max_length, timeout_ms)
        }
        raw::Framing::StartEnd {
            start,
            end,
            send_start,
            send_end,
            escape,
            trailer,
            max_length,
            timeout_ms,
        } => {
            let (start, end) = (pattern("start", &start)?, pattern("end", &end)?);
            let other = |name, s: Option<String>, d: &Vec<u8>| s.map_or(Ok(d.clone()), |s| pattern(name, &s));
            let send_start = other("sendStart", send_start, &start)?;
            let send_end = other("sendEnd", send_end, &end)?;
            let escape = match escape {
                None => None,
                Some(e) => {
                    let xor = e.xor.map_or(Ok(0), |x| byte("escape.xor", &x))?;
                    Some((byte("escape.byte", &e.byte)?, xor))
                }
            };
            let kind = FrameKind::StartEnd { start, end, send_start, send_end, escape, trailer };
            Framing::new(kind, max_length, timeout_ms)
        }
        raw::Framing::Idle { gap_ms, max_length } => {
            if gap_ms == 0 {
                return Err(ts!("gapMs phải lớn hơn 0", "gapMs must be greater than 0", "gapMs 必须大于 0").into());
            }
            Framing::new(FrameKind::Idle { gap_ms }, max_length, None)
        }
        raw::Framing::Raw => Framing::new(FrameKind::Raw, None, None),
    })
}

fn limited(f: Framing) -> Result<Framing, String> {
    match f.kind {
        FrameKind::Fixed { length } => check_length("length", Some(length))?,
        FrameKind::StartEnd { trailer, .. } => check_length("trailer", Some(trailer))?,
        FrameKind::Idle { gap_ms } => check_time("gapMs", Some(gap_ms))?,
        _ => {}
    }
    check_length("maxLength", Some(f.max_length))?;
    check_time("timeoutMs", f.timeout_ms)?;
    Ok(f)
}

fn field(f: raw::Field, i: usize, names: &[Option<String>]) -> Result<Field, String> {
    use RawKind::*;
    let allowed: &[&str] = match (&f.constant, f.kind) {
        (Some(_), None) => &["const"],
        (Some(_), Some(_)) => return Err(ts!("dùng const thì không khai báo type", "type cannot be used together with const", "使用 const 时不能声明 type").into()),
        (None, None) => return Err(ts!("cần const hoặc type", "needs const or type", "需要 const 或 type").into()),
        (None, Some(k)) => match k {
            Uint | Int => &["value", "size", "endian", "asciiHex"],
            Float => &["value", "size", "endian"],
            Bcd => &["value", "size"],
            AsciiNumber => &["value", "width", "decimals", "pad"],
            String => &["value", "length", "pad"],
            Bytes => &["value", "length"],
            Bits => &["size", "parts"],
            Enum => &["value", "size", "endian", "asciiHex", "values"],
            Length => &["size", "endian", "asciiHex", "from", "to", "adjust"],
            Checksum => &["algorithm", "crc", "endian", "asciiHex", "from", "to", "prefix", "suffix"],
        },
    };
    let given = [
        ("const", f.constant.is_some()),
        ("value", f.value.is_some()),
        ("size", f.size.is_some()),
        ("endian", f.endian.is_some()),
        ("width", f.width.is_some()),
        ("decimals", f.decimals.is_some()),
        ("length", f.length.is_some()),
        ("pad", f.pad.is_some()),
        ("values", f.values.is_some()),
        ("parts", f.parts.is_some()),
        ("algorithm", f.algorithm.is_some()),
        ("crc", f.crc.is_some()),
        ("from", f.from.is_some()),
        ("to", f.to.is_some()),
        ("prefix", f.prefix.is_some()),
        ("suffix", f.suffix.is_some()),
        ("adjust", f.adjust.is_some()),
        ("asciiHex", f.ascii_hex.is_some()),
    ];
    if let Some((name, _)) = given.iter().find(|(n, set)| *set && !allowed.contains(n)) {
        return Err(tr!("loại trường này không dùng '{name}'", "this field type does not use '{name}'", "此字段类型不使用 '{name}'"));
    }

    check_length("length", f.length)?;
    let endian = f.endian.unwrap_or_default();
    let ascii_hex = f.ascii_hex.unwrap_or(false);
    let size = |sizes: &[usize]| {
        f.size.filter(|s| sizes.contains(s)).ok_or(tr!("size phải là một trong {sizes:?}", "size must be one of {sizes:?}", "size 必须是 {sizes:?} 之一"))
    };
    let num = |sizes: &[usize]| size(sizes).map(|size| Num { size, endian, ascii_hex });
    let pad = |default: u8| match &f.pad {
        None => Ok(default),
        Some(p) if p.len() == 1 => Ok(p.as_bytes()[0]),
        Some(_) => Err(ts!("pad phải là đúng một ký tự", "pad must be exactly one character", "pad 必须是一个字符").to_string()),
    };
    // Vùng trường từ `from` tới `to`, gồm cả hai đầu.
    let over = |default: std::ops::Range<usize>| -> Result<std::ops::Range<usize>, std::string::String> {
        let at = |n: &std::string::String| {
            names.iter().position(|x| x.as_ref() == Some(n)).ok_or(tr!("không có trường '{n}'", "there is no field '{n}'", "没有字段 '{n}'"))
        };
        let start = f.from.as_ref().map(at).transpose()?.unwrap_or(default.start);
        let end = f.to.as_ref().map(at).transpose()?.map_or(default.end, |e| e + 1);
        if start > end || (start..end).contains(&i) {
            return Err(ts!("from/to không hợp lệ hoặc bao cả chính trường này", "from/to is not valid or includes this field itself", "from/to 无效或包含了该字段自身").into());
        }
        Ok(start..end)
    };
    let kind = match f.kind {
        None => FieldKind::Const(parse_hex(f.constant.as_deref().unwrap_or(""))?),
        Some(Uint) => FieldKind::Int { num: num(&[1, 2, 3, 4, 5, 6, 7, 8])?, signed: false },
        Some(Int) => FieldKind::Int { num: num(&[1, 2, 3, 4, 5, 6, 7, 8])?, signed: true },
        Some(Float) => FieldKind::Float { size: size(&[4, 8])?, endian },
        Some(Bcd) => FieldKind::Bcd { size: size(&[1, 2, 3, 4, 5, 6, 7, 8])? },
        Some(AsciiNumber) => FieldKind::AsciiNumber {
            width: f.width.filter(|w| (1..=64).contains(w)).ok_or(ts!("width phải từ 1 đến 64", "width must be from 1 to 64", "width 必须为 1 到 64"))?,
            decimals: match f.decimals.unwrap_or(0) {
                d @ 0..=64 => d,
                _ => return Err(ts!("decimals tối đa là 64", "decimals can be at most 64", "decimals 最大为 64").into()),
            },
            pad: pad(b' ')?,
        },
        Some(String) => FieldKind::Text { length: f.length, pad: pad(b' ')? },
        Some(Bytes) => FieldKind::Bytes { length: f.length },
        Some(Bits) => {
            let size = size(&[1, 2, 3, 4, 5, 6, 7, 8])?;
            let parts = f.parts.ok_or(ts!("thiếu parts", "parts is missing", "缺少 parts"))?;
            if parts.iter().any(|p| p.bits == 0)
                || parts.iter().map(|p| p.bits as u64).sum::<u64>() != size as u64 * 8
            {
                return Err(tr!("tổng số bit của parts phải bằng {}", "the bits of parts must add up to {}", "parts 的位数总和必须为 {}", size * 8));
            }
            let parts = parts
                .into_iter()
                .map(|p| {
                    let value = p.value.map(|v| Operand::from_json(&v)).transpose()?;
                    Ok(BitPart { name: p.name, bits: p.bits, value })
                })
                .collect::<Result<_, std::string::String>>()?;
            FieldKind::Bits { size, parts }
        }
        Some(Enum) => FieldKind::Enum {
            num: num(&[1, 2, 3, 4])?,
            values: f.values.filter(|v| !v.is_empty()).ok_or(ts!("thiếu values", "values is missing", "缺少 values"))?.into_iter().collect(),
        },
        Some(Length) => FieldKind::Length {
            num: num(&[1, 2, 3, 4])?,
            over: over(i + 1..names.len())?,
            adjust: f.adjust.unwrap_or(0),
        },
        Some(Checksum) => {
            let algorithm = match (&f.algorithm, &f.crc) {
                (Some(a), None) => self::Checksum::by_name(a)
                    .ok_or(tr!("không có thuật toán '{a}', chọn một trong: {}", "there is no algorithm '{a}', choose one of: {}", "没有算法 '{a}'，请选择：{}", self::Checksum::NAMES))?,
                (None, Some(c)) => self::Checksum::custom(c)?,
                _ => return Err(ts!("cần đúng một trong algorithm hoặc crc", "needs exactly one of algorithm or crc", "algorithm 和 crc 必须且只能有一个").into()),
            };
            FieldKind::Checksum {
                num: Num { size: algorithm.size(), endian, ascii_hex },
                algorithm,
                over: over(0..i)?,
                prefix: parse_hex(f.prefix.as_deref().unwrap_or(""))?,
                suffix: parse_hex(f.suffix.as_deref().unwrap_or(""))?,
            }
        }
    };
    let condition = f
        .condition
        .map(|c| Ok::<_, std::string::String>((Operand::from_json(&c.left)?, c.op, Operand::from_json(&c.right)?)))
        .transpose()?;
    Ok(Field { name: f.name, kind, value: f.value.map(|v| Operand::from_json(&v)).transpose()?, condition })
}

fn register(r: raw::Register) -> Result<Register, String> {
    use raw::RegisterKind as K;
    let bit = r.table.is_bit();
    if bit && (r.kind.is_some() || r.length.is_some() || r.order.is_some() || r.scale.is_some() || r.min.is_some() || r.max.is_some()) {
        return Err(ts!("coil và discrete chỉ là bit, không dùng type, length, order, scale, min, max", "coil and discrete are single bits and do not use type, length, order, scale, min or max", "coil 和 discrete 是单个位，不使用 type、length、order、scale、min、max").into());
    }
    let kind = r.kind.unwrap_or_default();
    let words = match kind {
        _ if bit => 1,
        K::Uint16 | K::Int16 => 1,
        K::Uint32 | K::Int32 | K::Float32 => 2,
        K::Uint64 | K::Int64 | K::Float64 => 4,
        K::String => r.length.filter(|n| (1..=123).contains(n)).ok_or(ts!("chuỗi cần length từ 1 đến 123 thanh ghi", "a string needs length from 1 to 123 registers", "字符串需要 length，取值 1 到 123 个寄存器"))?,
    };
    if kind != K::String && r.length.is_some() {
        return Err(ts!("length chỉ dùng với chuỗi", "length only works with a string", "length 只能用于字符串").into());
    }
    if kind == K::String && (r.scale.is_some() || r.min.is_some() || r.max.is_some()) {
        return Err(ts!("chuỗi không dùng scale, min, max", "a string does not use scale, min or max", "字符串不使用 scale、min、max").into());
    }
    if r.address as usize + words > 0x10000 {
        return Err(ts!("vượt quá thanh ghi 65535", "goes past register 65535", "超出寄存器 65535").into());
    }
    let scale = r.scale.unwrap_or(1.0);
    if !scale.is_finite() || scale == 0.0 {
        return Err(ts!("scale phải khác 0", "scale must not be 0", "scale 不能为 0").into());
    }
    let condition = r.condition.map(|c| Ok::<_, String>((Operand::from_json(&c.left)?, c.op, Operand::from_json(&c.right)?))).transpose()?;
    Ok(Register {
        table: r.table,
        address: r.address,
        kind,
        words,
        order: r.order.unwrap_or_default(),
        scale,
        value: Operand::from_json(&r.value)?,
        min: r.min,
        max: r.max,
        read_only: r.read_only,
        condition,
    })
}

fn parameter(p: raw::Parameter) -> Result<command::Parameter, String> {
    let kind = match (p.range, p.hex_max, p.info, p.reset) {
        (Some(r), None, false, false) => command::Kind::Range(parse_range(&r)?, r),
        (None, Some(n), false, false) => command::Kind::Hex(n),
        (None, None, true, false) => command::Kind::Info,
        (None, None, false, true) => command::Kind::Reset,
        _ => return Err(ts!("cần đúng một trong range, hexMax, info, reset", "needs exactly one of range, hexMax, info, reset", "range、hexMax、info、reset 必须且只能有一个").into()),
    };
    if !matches!(kind, command::Kind::Info) && !kind.accepts(&p.default) {
        return Err(tr!("default '{}' không hợp lệ", "default '{}' is not valid", "default '{}' 无效", p.default));
    }
    Ok(command::Parameter { default: p.default, kind, listed: p.listed })
}

impl Scoped<'_> {
    fn message(&self, name: &str) -> Option<&Message> {
        self.note(name);
        self.messages.get(name)
    }

    fn note(&self, name: &str) {
        if self.broken.contains(name) {
            self.consequence.set(true);
        }
    }

    fn operand(&self, v: &Json) -> Result<Operand, String> {
        let op = Operand::from_json(v)?;
        if let Operand::Ref(name) = &op {
            self.reference(name)?;
        }
        Ok(op)
    }

    fn reference(&self, name: &str) -> Result<(), String> {
        let known = match name.split_once('.') {
            Some(("msg", _)) => true,
            Some((list, param)) => {
                self.note(param);
                matches!(
                    self.message(list),
                    Some(Message { body: Body::Commands(c), .. }) if c.parameters.contains_key(param)
                )
            }
            None => self.variables.contains(name),
        };
        if known { Ok(()) } else { Err(tr!("không có biến '${name}'", "there is no variable '${name}'", "没有变量 '${name}'")) }
    }

    fn assignments(&self, m: &IndexMap<String, Json>) -> Result<Vec<(String, Operand)>, String> {
        m.iter()
            .map(|(name, v)| {
                if !self.variables.contains(name.as_str()) {
                    return Err(tr!("không có biến '{name}'", "there is no variable '{name}'", "没有变量 '{name}'"));
                }
                Ok((name.clone(), self.operand(v)?))
            })
            .collect()
    }

    fn send(&self, name: String, with: IndexMap<String, Json>, to_all: bool) -> Result<Action, String> {
        let message = self.message(&name).ok_or(tr!("không có bản tin '{name}'", "there is no message '{name}'", "没有报文 '{name}'"))?;
        let Body::Fields(fields) = &message.body else {
            return Err(tr!("'{name}' tự trả lời lệnh, không gửi trực tiếp được", "'{name}' answers commands by itself and cannot be sent directly", "'{name}' 自动回复命令，不能直接发送"));
        };
        let with: IndexMap<_, _> =
            with.into_iter().map(|(k, v)| Ok((k, self.operand(&v)?))).collect::<Result<_, String>>()?;
        // Mọi trường cần giá trị: (tên, giá trị khai báo sẵn).
        let mut needs: Vec<(&str, Option<&Operand>)> = Vec::new();
        for f in fields {
            if let Some((a, _, b)) = &f.condition {
                for op in [a, b] {
                    if let Operand::Ref(r) = op {
                        self.reference(r).map_err(|e| tr!("bản tin '{name}': {e}", "message '{name}': {e}", "报文 '{name}'：{e}"))?;
                    }
                }
            }
            match &f.kind {
                FieldKind::Const(_) | FieldKind::Length { .. } | FieldKind::Checksum { .. } => {}
                FieldKind::Bits { parts, .. } => {
                    needs.extend(parts.iter().map(|p| (p.name.as_str(), p.value.as_ref())))
                }
                _ => needs.push((f.name.as_deref().unwrap_or(""), f.value.as_ref())),
            }
        }
        for (field, value) in &needs {
            match value {
                _ if with.contains_key(*field) => {}
                Some(Operand::Ref(r)) => self.reference(r).map_err(|e| tr!("bản tin '{name}': {e}", "message '{name}': {e}", "报文 '{name}'：{e}"))?,
                Some(_) => {}
                None => return Err(tr!("bản tin '{name}': trường '{field}' chưa có giá trị, thêm vào with", "message '{name}': field '{field}' has no value, add it to with", "报文 '{name}'：字段 '{field}' 没有值，请添加到 with")),
            }
        }
        if let Some(extra) = with.keys().find(|k| !needs.iter().any(|n| n.0 == k.as_str())) {
            return Err(tr!("bản tin '{name}' không có trường '{extra}' để gán", "message '{name}' has no field '{extra}' to set", "报文 '{name}' 没有可赋值的字段 '{extra}'"));
        }
        Ok(Action::Send { message: name, with, to_all })
    }
}

fn transition(
    t: raw::Transition,
    origin: (Option<String>, usize),
    scoped: &Scoped,
) -> Result<Transition, String> {
    let e = t.event;
    let mut events = Vec::new();
    if let Some(m) = e.received {
        match scoped.message(&m) {
            None => return Err(tr!("event.received: không có bản tin '{m}'", "event.received: there is no message '{m}'", "event.received: 没有报文 '{m}'")),
            Some(x) if !x.framed => {
                return Err(tr!("event.received: '{m}' có framed = false nên không nhận được", "event.received: '{m}' has framed = false, so it cannot be received", "event.received: '{m}' 的 framed = false，无法接收"));
            }
            Some(Message { body: Body::Fields(f), .. }) if f.iter().any(|f| f.condition.is_some()) => {
                return Err(tr!("event.received: '{m}' có trường kèm 'if' nên chỉ dùng để gửi", "event.received: '{m}' has a field with 'if', so it can only be sent", "event.received: '{m}' 含有带 'if' 的字段，只能用于发送"));
            }
            Some(Message { body: Body::Fields(f), .. })
                if f.iter().filter(|f| f.kind.width().is_none()).count() > 1 =>
            {
                return Err(tr!(
                    "event.received: '{m}' có nhiều trường string/bytes không ghi length nên không tách được", "event.received: '{m}' has several string/bytes fields without length, so they cannot be told apart", "event.received: '{m}' 有多个未注明 length 的 string/bytes 字段，无法拆分"
                ));
            }
            _ => events.push(Event::Received(m)),
        }
    }
    if let Some(parameter) = e.set {
        scoped.note(&parameter);
        let bodies = || scoped.messages.values().map(|m| &m.body);
        let found = bodies().find_map(|b| if let Body::Commands(c) = b { c.parameters.get(&parameter) } else { None });
        // Thanh ghi Modbus mà phần mềm ghi được gọi theo tên biến.
        let register = bodies().any(|b| matches!(b, Body::Modbus(t) if t.registers.iter().any(|r| r.writes() == Some(&parameter))));
        if found.is_none() && !register {
            return Err(tr!("event.set: không có tham số '{parameter}'", "event.set: there is no parameter '{parameter}'", "event.set: 没有参数 '{parameter}'"));
        }
        if let Some(to) = e.to.as_ref().filter(|v| found.is_some_and(|p| !p.kind.accepts(v))) {
            return Err(tr!("event.to: '{to}' không phải giá trị hợp lệ của {parameter}", "event.to: '{to}' is not a valid value of {parameter}", "event.to: '{to}' 不是 {parameter} 的有效值"));
        }
        events.push(Event::Set { parameter, to: e.to });
    } else if e.to.is_some() {
        return Err(ts!("event.to chỉ dùng cùng event.set", "event.to only works together with event.set", "event.to 只能与 event.set 一起使用").into());
    }
    if e.after_ms == Some(0) || e.every_ms == Some(0) {
        return Err(ts!("afterMs và everyMs phải lớn hơn 0", "afterMs and everyMs must be greater than 0", "afterMs 和 everyMs 必须大于 0").into());
    }
    check_time("event.afterMs", e.after_ms)?;
    check_time("event.everyMs", e.every_ms)?;
    events.extend(e.after_ms.map(Event::After));
    events.extend(e.every_ms.map(Event::Every));
    events.extend(e.button.map(Event::Button));
    for (on, ev) in [
        (e.unmatched, Event::Unmatched),
        (e.connected, Event::Connected),
        (e.disconnected, Event::Disconnected),
        (e.start, Event::Start),
    ] {
        events.extend(on.then_some(ev));
    }
    if events.len() != 1 {
        return Err(tr!("event phải có đúng một loại sự kiện, đang có {}", "event must have exactly one kind of event, it has {}", "event 必须且只能有一种事件，现有 {} 种", events.len()));
    }
    let conditions = t
        .conditions
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let side = |v| scoped.operand(v).map_err(|e| format!("if[{i}]: {e}"));
            Ok((side(&c.left)?, c.op, side(&c.right)?))
        })
        .collect::<Result<_, String>>()?;
    let actions = t
        .actions
        .into_iter()
        .enumerate()
        .map(|(i, a)| action(a, scoped).map_err(|e| format!("do[{i}]: {e}")))
        .collect::<Result<_, String>>()?;
    Ok(Transition { origin, event: events.remove(0), conditions, actions, goto: t.goto })
}

fn action(a: raw::Action, scoped: &Scoped) -> Result<Action, String> {
    if a.with.is_some() && a.send.is_none() {
        return Err(ts!("with chỉ dùng cùng send", "with only works together with send", "with 只能与 send 一起使用").into());
    }
    if a.to_all && a.send.is_none() && a.send_raw.is_none() {
        return Err(ts!("toAll chỉ dùng cùng send hoặc sendRaw", "toAll only works together with send or sendRaw", "toAll 只能与 send 或 sendRaw 一起使用").into());
    }
    let mut out = Vec::new();
    if let Some(name) = a.send {
        out.push(scoped.send(name, a.with.unwrap_or_default(), a.to_all)?);
    }
    if let Some(h) = a.send_raw {
        out.push(Action::SendRaw { bytes: parse_hex(&h)?, to_all: a.to_all });
    }
    check_time("delayMs", a.delay_ms)?;
    out.extend(a.delay_ms.map(Action::Delay));
    if let Some(m) = a.assign {
        out.push(Action::Assign(scoped.assignments(&m)?));
    }
    if let Some(m) = a.increment {
        out.push(Action::Increment(scoped.assignments(&m)?));
    }
    if a.disconnect {
        out.push(Action::Disconnect);
    }
    out.extend(a.log.map(Action::Log));
    if out.len() != 1 {
        return Err(tr!("mỗi hành động phải có đúng một việc, đang có {}", "each action must do exactly one thing, it has {}", "每个动作必须且只能做一件事，现有 {} 件", out.len()));
    }
    Ok(out.remove(0))
}
