//! Bảng thanh ghi Modbus: tự trả lời lệnh đọc và ghi theo giá trị của biến.
//! Hỗ trợ lệnh 1, 2, 3, 4, 5, 6, 15 và 16 trên RTU, ASCII và TCP.

use crate::codec::{Checksum, Condition};
use crate::config::{ModbusMode as Mode, RegisterKind as Kind, RegisterOrder as Order, RegisterTable as Area};
use crate::value::{Operand, Value, parse_hex};
use crate::{tr, ts};

#[derive(Debug)]
pub struct Modbus {
    pub mode: Mode,
    pub unit: Operand,
    /// Địa chỉ khác mà thiết bị cũng trả lời, ví dụ địa chỉ chung của hãng.
    pub also_units: Vec<u8>,
    /// Đọc thanh ghi không khai báo thì trả 0 thay vì báo lỗi 2.
    pub fill_gaps: bool,
    /// Trùng địa chỉ thì dòng đầu tiên có điều kiện đúng được dùng.
    pub registers: Vec<Register>,
}

#[derive(Debug)]
pub struct Register {
    pub table: Area,
    pub address: u16,
    pub kind: Kind,
    /// Số thanh ghi 16 bit, hoặc 1 với bit.
    pub words: usize,
    pub order: Order,
    /// Giá trị thật = số trong thanh ghi × scale.
    pub scale: f64,
    pub value: Operand,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub read_only: bool,
    pub condition: Option<Condition>,
}

/// Lệnh nhận được, để ghi nhật ký và dùng trong luồng.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Request {
    pub unit: u8,
    pub function: u8,
    pub address: u16,
    pub count: u16,
}

#[derive(Debug)]
pub struct Answer {
    pub request: Request,
    /// None: lệnh gửi cho mọi địa chỉ nên không trả lời.
    pub reply: Option<Vec<u8>>,
    /// Các biến phần mềm vừa ghi.
    pub changes: Vec<(String, Value)>,
    /// Mã lỗi Modbus đã trả và lý do.
    pub exception: Option<(u8, String)>,
}

impl Answer {
    /// Cho nhật ký và "$msg." trong luồng.
    pub fn fields(&self) -> Vec<(String, Value)> {
        let q = &self.request;
        let of = |n: &str, v: u16| (n.to_string(), Value::Int(v as i128));
        [of("unit", q.unit as u16), of("function", q.function as u16), of("address", q.address), of("count", q.count)]
            .into_iter()
            .chain(self.changes.iter().cloned())
            .collect()
    }
}

#[derive(Debug)]
pub enum Outcome {
    Done(Answer),
    /// Đúng địa chỉ nhưng là lệnh ngoài bảng; bản tin khác có thể nhận nó.
    Unsupported(Answer),
    /// Gửi cho thiết bị khác trên cùng đường dây.
    Foreign(u8),
    Not(String),
}

pub type Get<'a> = &'a dyn Fn(&Operand) -> Result<Value, String>;
pub type Holds<'a> = &'a dyn Fn(&Condition) -> bool;
type Refused = (u8, String);

const BROADCAST: u8 = 0;

impl Register {
    /// Biến nhận giá trị khi phần mềm ghi; None nếu chỉ đọc.
    pub fn writes(&self) -> Option<&str> {
        match &self.value {
            Operand::Ref(name) if !self.read_only && !name.contains('.') && self.table.writable() => Some(name),
            _ => None,
        }
    }

    pub fn covers(&self, table: Area, address: usize) -> bool {
        self.table == table && (self.address as usize..self.address as usize + self.words).contains(&address)
    }

    pub fn overlaps(&self, other: &Register) -> bool {
        self.table == other.table
            && (self.address as usize) < other.address as usize + other.words
            && (other.address as usize) < self.address as usize + self.words
    }

    fn label(&self) -> String {
        let value = match &self.value {
            Operand::Ref(name) => format!(" (${name})"),
            Operand::Literal(_) => String::new(),
        };
        format!("{} {}{value}", self.table.name(), self.address)
    }

    fn bit(&self, get: Get) -> Result<bool, Refused> {
        let v = get(&self.value).map_err(|e| self.broken(e))?;
        let n = v.as_float().ok_or_else(|| self.broken(not_a_number(&v)))?;
        Ok(n != 0.0)
    }

    fn broken(&self, e: String) -> Refused {
        (4, format!("{}: {e}", self.label()))
    }

    fn encode(&self, get: Get) -> Result<Vec<u16>, Refused> {
        let v = get(&self.value).map_err(|e| self.broken(e))?;
        self.words_of(&v).map_err(|e| self.broken(e))
    }

    fn words_of(&self, v: &Value) -> Result<Vec<u16>, String> {
        let number = || v.as_float().map(|x| x / self.scale).ok_or_else(|| not_a_number(v));
        let int = |signed: bool| -> Result<Vec<u8>, String> {
            let n = match v.as_int() {
                Some(n) if self.scale == 1.0 => n,
                _ => number()?.round() as i128,
            };
            let bits = self.words as u32 * 16;
            let (lo, hi) = if signed { (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1) } else { (0, (1i128 << bits) - 1) };
            if !(lo..=hi).contains(&n) {
                return Err(tr!("{n} ngoài khoảng {lo}..{hi}", "{n} is outside {lo}..{hi}", "{n} 超出范围 {lo}..{hi}"));
            }
            Ok(n.to_be_bytes()[16 - self.words * 2..].to_vec())
        };
        let bytes = match self.kind {
            Kind::Uint16 | Kind::Uint32 | Kind::Uint64 => int(false)?,
            Kind::Int16 | Kind::Int32 | Kind::Int64 => int(true)?,
            Kind::Float32 => (number()? as f32).to_be_bytes().to_vec(),
            Kind::Float64 => number()?.to_be_bytes().to_vec(),
            Kind::String => {
                let mut b = match v {
                    Value::Bytes(b) => b.clone(),
                    v => v.to_string().into_bytes(),
                };
                let n = self.words * 2;
                if b.len() > n {
                    return Err(tr!("chuỗi dài {} byte, tối đa {n}", "text is {} bytes long, maximum is {n}", "字符串长 {} 字节，最多 {n}", b.len()));
                }
                b.resize(n, 0);
                b
            }
        };
        let words = bytes.chunks(2).map(|w| u16::from_be_bytes([w[0], w[1]])).collect();
        Ok(self.reorder(words))
    }

    /// Đổi giữa thứ tự chuẩn (cao trước) và thứ tự của thiết bị; hai chiều như nhau.
    fn reorder(&self, mut words: Vec<u16>) -> Vec<u16> {
        if matches!(self.order, Order::Badc | Order::Dcba) {
            words.iter_mut().for_each(|w| *w = w.swap_bytes());
        }
        if matches!(self.order, Order::Cdab | Order::Dcba) {
            words.reverse();
        }
        words
    }

    fn decode(&self, words: Vec<u16>) -> Result<Value, Refused> {
        let bytes: Vec<u8> = self.reorder(words).into_iter().flat_map(u16::to_be_bytes).collect();
        let raw = bytes.iter().fold(0u64, |a, b| a << 8 | *b as u64);
        let scaled = |x: f64| Value::Float(tidy(x * self.scale));
        let int = |n: i128| if self.scale == 1.0 { Value::Int(n) } else { scaled(n as f64) };
        let v = match self.kind {
            Kind::Uint16 | Kind::Uint32 | Kind::Uint64 => int(raw as i128),
            Kind::Int16 | Kind::Int32 | Kind::Int64 => {
                let shift = 64 - self.words as u32 * 16;
                int(((raw << shift) as i64 >> shift) as i128)
            }
            // Qua chữ để 0.1 của float32 không thành 0.10000000149.
            Kind::Float32 => scaled(f32::from_bits(raw as u32).to_string().parse().unwrap_or(f64::NAN)),
            Kind::Float64 => scaled(f64::from_bits(raw)),
            Kind::String => {
                let end = bytes.iter().rposition(|b| *b != 0).map_or(0, |i| i + 1);
                Value::Text(String::from_utf8_lossy(&bytes[..end]).into_owned())
            }
        };
        let bad = || (3, tr!("{}: không nhận giá trị {v}", "{}: does not accept the value {v}", "{}：不接受值 {v}", self.label()));
        let out = |x: f64| !x.is_finite() || self.min.is_some_and(|m| x < m) || self.max.is_some_and(|m| x > m);
        if self.kind != Kind::String && v.as_float().is_some_and(out) {
            return Err(bad());
        }
        Ok(v)
    }
}

fn not_a_number(v: &Value) -> String {
    tr!("'{v}' không phải số", "'{v}' is not a number", "'{v}' 不是数字")
}

/// Bỏ phần lẻ do phép nhân số thực: 2203 × 0.1 thành 220.3.
fn tidy(x: f64) -> f64 {
    format!("{x:.12e}").parse().unwrap_or(x)
}

fn crc(data: &[u8]) -> [u8; 2] {
    (Checksum::by_name("crc16Modbus").expect("có sẵn").compute(data) as u16).to_le_bytes()
}

impl Modbus {
    /// `spoil`: cố ý ghi sai checksum; Modbus TCP không có checksum.
    pub fn answer(&self, frame: &[u8], get: Get, holds: Holds, spoil: bool) -> Outcome {
        let (head, unit, pdu) = match self.open(frame) {
            Ok(x) => x,
            Err(e) => return Outcome::Not(e),
        };
        let own = match get(&self.unit).map(|v| v.as_int()) {
            Ok(Some(n)) => n,
            Ok(None) => return Outcome::Not(ts!("địa chỉ của thiết bị không phải số nguyên", "the device address is not an integer", "设备地址不是整数").into()),
            Err(e) => return Outcome::Not(e),
        };
        let tcp = self.mode == Mode::Tcp;
        let function = pdu[0];
        let writes = matches!(function, 5 | 6 | 15 | 16);
        let everyone = !tcp && unit == BROADCAST && own != 0;
        // Modbus TCP: địa chỉ IP đã chỉ đúng thiết bị, 0 và 255 nghĩa là chính nó.
        let mine = unit as i128 == own || self.also_units.contains(&unit) || (tcp && matches!(unit, 0 | 255));
        if !(mine || everyone && writes) {
            return Outcome::Foreign(unit);
        }
        if function & 0x80 != 0 {
            return Outcome::Not(ts!("là câu trả lời của thiết bị, không phải lệnh", "is a reply from a device, not a command", "是设备的回复，不是命令").into());
        }
        let word = |i: usize| pdu.get(i..i + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]));
        let known = writes || matches!(function, 1..=4);
        let request = Request {
            unit,
            function,
            address: if known { word(1) } else { 0 },
            count: if matches!(function, 5 | 6) { 1 } else if known { word(3) } else { 0 },
        };
        let mut changes = Vec::new();
        let result = if known { self.run(request, pdu, get, holds, &mut changes) } else {
            Err((1, tr!("không hỗ trợ lệnh {function}", "function {function} is not supported", "不支持功能码 {function}")))
        };
        let (body, exception) = match result {
            Ok(body) => (body, None),
            Err(e) => {
                changes.clear();
                (vec![function | 0x80, e.0], Some(e))
            }
        };
        let reply = (!everyone).then(|| self.close(&head, unit, &body, spoil));
        let answer = Answer { request, reply, changes, exception };
        if known { Outcome::Done(answer) } else { Outcome::Unsupported(answer) }
    }

    /// Trả về số thứ tự lượt hỏi (chỉ có ở TCP), địa chỉ, và phần lệnh.
    fn open(&self, frame: &[u8]) -> Result<(Vec<u8>, u8, Vec<u8>), String> {
        let short = || tr!("dài {} byte, quá ngắn cho Modbus", "is {} bytes long, too short for Modbus", "长 {} 字节，对 Modbus 来说太短", frame.len());
        match self.mode {
            Mode::Rtu => {
                if frame.len() < 4 {
                    return Err(short());
                }
                let (body, sum) = frame.split_at(frame.len() - 2);
                let want = crc(body);
                if sum != want {
                    return Err(wrong_sum(sum, &want));
                }
                Ok((vec![], body[0], body[1..].to_vec()))
            }
            Mode::Ascii => {
                // Dấu ':' và CR LF do cách chia khung xử lý.
                let text = std::str::from_utf8(frame).ok().filter(|t| t.bytes().all(|b| b.is_ascii_hexdigit()));
                let b = text.and_then(|t| parse_hex(t).ok()).ok_or(ts!("không phải chữ số hex", "not hex digits", "不是十六进制字符"))?;
                if b.len() < 3 {
                    return Err(short());
                }
                let (body, sum) = b.split_at(b.len() - 1);
                let want = lrc(body);
                if sum[0] != want {
                    return Err(wrong_sum(sum, &[want]));
                }
                Ok((vec![], body[0], body[1..].to_vec()))
            }
            Mode::Tcp => {
                if frame.len() < 8 {
                    return Err(short());
                }
                if frame[2..4] != [0, 0] || u16::from_be_bytes([frame[4], frame[5]]) as usize != frame.len() - 6 {
                    return Err(ts!("phần đầu không phải Modbus TCP", "the header is not Modbus TCP", "报文头不是 Modbus TCP").into());
                }
                Ok((frame[..2].to_vec(), frame[6], frame[7..].to_vec()))
            }
        }
    }

    fn close(&self, head: &[u8], unit: u8, pdu: &[u8], spoil: bool) -> Vec<u8> {
        let mut body = [&[unit], pdu].concat();
        match self.mode {
            Mode::Rtu => {
                let sum = crc(&body);
                body.extend([sum[0] ^ spoil as u8, sum[1]]);
                body
            }
            Mode::Ascii => {
                body.push(lrc(&body) ^ spoil as u8);
                body.iter().flat_map(|b| format!("{b:02X}").into_bytes()).collect()
            }
            Mode::Tcp => [head, &[0, 0], &(body.len() as u16).to_be_bytes(), &body].concat(),
        }
    }

    fn find(&self, table: Area, address: usize, holds: Holds) -> Option<usize> {
        self.registers.iter().position(|r| r.covers(table, address) && r.condition.as_ref().is_none_or(holds))
    }

    fn run(&self, q: Request, pdu: Vec<u8>, get: Get, holds: Holds, changes: &mut Vec<(String, Value)>) -> Result<Vec<u8>, Refused> {
        let malformed = || (3, ts!("số lượng hoặc độ dài của lệnh không hợp lệ", "the count or length of the command is not valid", "命令的数量或长度无效").to_string());
        let (table, most) = match q.function {
            1 => (Area::Coil, 2000),
            2 => (Area::Discrete, 2000),
            3 => (Area::Holding, 125),
            4 => (Area::Input, 125),
            5 | 15 => (Area::Coil, 1968),
            _ => (Area::Holding, 123),
        };
        let many = matches!(q.function, 15 | 16);
        let data = if many { pdu.get(6..).unwrap_or(&[]) } else { &[] };
        let bytes = if q.function == 15 { (q.count as usize).div_ceil(8) } else { q.count as usize * 2 };
        let whole = if many { pdu.len() == 6 + bytes && pdu[5] as usize == bytes } else { pdu.len() == 5 };
        if !whole || !(1..=most).contains(&q.count) {
            return Err(malformed());
        }
        let range = q.address as usize..q.address as usize + q.count as usize;
        let missing = |at: usize| (2, tr!("{} {at} không có trong bảng", "{} {at} is not in the table", "{} {at} 不在表中", table.name()));
        if range.end > 0x10000 {
            return Err(missing(0x10000));
        }
        let writer = |at: usize| {
            let r = &self.registers[self.find(table, at, holds).ok_or_else(|| missing(at))?];
            let name = r.writes().ok_or_else(|| (2, tr!("{} chỉ đọc", "{} is read-only", "{} 为只读", r.label())))?;
            Ok::<_, Refused>((r, name))
        };
        match q.function {
            1 | 2 => {
                let mut out = vec![q.function, bytes_for(q.count)];
                out.resize(2 + (q.count as usize).div_ceil(8), 0);
                for (i, at) in range.enumerate() {
                    let on = match self.find(table, at, holds) {
                        Some(r) => self.registers[r].bit(get)?,
                        None if self.fill_gaps => false,
                        None => return Err(missing(at)),
                    };
                    out[2 + i / 8] |= (on as u8) << (i % 8);
                }
                Ok(out)
            }
            3 | 4 => {
                let mut out = vec![q.function, (q.count * 2) as u8];
                let mut last: Option<(usize, Vec<u16>)> = None;
                for at in range {
                    let word = match self.find(table, at, holds) {
                        Some(i) => {
                            if last.as_ref().is_none_or(|l| l.0 != i) {
                                last = Some((i, self.registers[i].encode(get)?));
                            }
                            last.as_ref().expect("vừa đặt").1[at - self.registers[i].address as usize]
                        }
                        None if self.fill_gaps => 0,
                        None => return Err(missing(at)),
                    };
                    out.extend(word.to_be_bytes());
                }
                Ok(out)
            }
            5 | 15 => {
                if q.function == 5 && !matches!(pdu[3..5], [0xFF, 0] | [0, 0]) {
                    return Err(malformed());
                }
                for (i, at) in range.enumerate() {
                    let on = if many { data[i / 8] >> (i % 8) & 1 == 1 } else { pdu[3] != 0 };
                    changes.push((writer(at)?.1.into(), Value::Int(on as i128)));
                }
                Ok(pdu[..5].to_vec())
            }
            _ => {
                let new = |at: usize| {
                    let i = (at - range.start) * 2;
                    let b = if many { &data[i..i + 2] } else { &pdu[3..5] };
                    u16::from_be_bytes([b[0], b[1]])
                };
                let mut at = range.start;
                while at < range.end {
                    let (r, name) = writer(at)?;
                    let own = r.address as usize..r.address as usize + r.words;
                    // Ghi một phần của số nhiều thanh ghi thì phần còn lại giữ nguyên.
                    let whole = own.start >= range.start && own.end <= range.end;
                    let mut words = if whole { vec![0; r.words] } else { r.encode(get)? };
                    while at < range.end.min(own.end) {
                        words[at - own.start] = new(at);
                        at += 1;
                    }
                    changes.push((name.into(), r.decode(words)?));
                }
                Ok(pdu[..5].to_vec())
            }
        }
    }
}

fn bytes_for(bits: u16) -> u8 {
    bits.div_ceil(8) as u8
}

fn lrc(data: &[u8]) -> u8 {
    data.iter().fold(0u8, |a, b| a.wrapping_add(*b)).wrapping_neg()
}

fn wrong_sum(got: &[u8], want: &[u8]) -> String {
    use crate::value::hex;
    tr!("checksum là {}, cần {}", "checksum is {}, needs {}", "校验和为 {}，应为 {}", hex(got), hex(want))
}
