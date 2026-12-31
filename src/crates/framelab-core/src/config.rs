//! Dạng thô của file project, đúng như trong JSON. `model` kiểm tra và chuyển đổi.

use crate::{tr, ts};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

pub const SCHEMA_VERSION: u32 = 1;
/// Mức trần cho mọi thời gian và độ dài trong project. Project có thể do người khác gửi, nên số quá lớn
/// không được làm tràn phép tính hay hết bộ nhớ.
pub const MAX_MS: u64 = 30 * 24 * 60 * 60 * 1000;
pub const MAX_LENGTH: usize = 1024 * 1024;

pub(crate) fn check_time(name: &str, ms: Option<u64>) -> Result<(), String> {
    match ms {
        Some(ms) if ms > MAX_MS => Err(tr!("{name} tối đa là {MAX_MS} (30 ngày)", "{name} can be at most {MAX_MS} (30 days)", "{name} 最大为 {MAX_MS}（30 天）")),
        _ => Ok(()),
    }
}

pub(crate) fn check_length(name: &str, n: Option<usize>) -> Result<(), String> {
    match n {
        Some(n) if n > MAX_LENGTH => Err(tr!("{name} tối đa là {MAX_LENGTH} byte", "{name} can be at most {MAX_LENGTH} bytes", "{name} 最大为 {MAX_LENGTH} 字节")),
        _ => Ok(()),
    }
}

/// Windows gửi tên và mã băm mật khẩu của người dùng cho máy chủ của mọi đường dẫn mạng mà nó mở, nên project
/// không được tự chỉ ra đường dẫn như vậy. Gồm cả `\\?\`, `\\.\` và `\??\`, vì chúng cũng dẫn ra mạng được.
pub(crate) fn check_record(path: Option<&str>) -> Result<(), String> {
    let path = path.unwrap_or_default().trim_start().replace('/', r"\");
    if path.starts_with(r"\\") || path.starts_with(r"\??") {
        return Err(ts!("không ghi vào đường dẫn mạng được; chọn một thư mục trên máy này", "cannot record to a network path; choose a folder on this computer", "不能录制到网络路径；请选择本机上的文件夹").into());
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Project {
    pub schema_version: u32,
    #[serde(default)]
    pub devices: Vec<Device>,
    #[serde(default)]
    pub bridges: Vec<Bridge>,
}

/// Nối hai đầu với nhau, dữ liệu đi nguyên vẹn cả hai chiều.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bridge {
    pub name: String,
    pub a: Transport,
    pub b: Transport,
    /// Những phần mềm khác dùng chung thiết bị ở đầu b với phần mềm ở đầu a.
    #[serde(default)]
    pub extra: Vec<Extra>,
    /// File ghi lưu lượng, mỗi dòng một JSON.
    pub record: Option<String>,
}

/// Nhận mọi dữ liệu từ thiết bị; baud, DTR và RTS vẫn do đầu a quyết định.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Extra {
    /// Số COM của cổng ảo gắn với tên này.
    pub name: String,
    pub transport: Transport,
    /// Chỉ xem, không gửi được cho thiết bị.
    #[serde(default)]
    pub view: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Device {
    pub name: String,
    pub transport: Transport,
    pub framing: Framing,
    /// File ghi lưu lượng: "a" là phần mềm, "b" là thiết bị.
    pub record: Option<String>,
    /// Biến chung của thiết bị.
    #[serde(default)]
    pub variables: IndexMap<String, Json>,
    /// Biến riêng cho từng kết nối.
    #[serde(default)]
    pub session_variables: IndexMap<String, Json>,
    #[serde(default)]
    pub messages: IndexMap<String, Message>,
    pub flow: Flow,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum Transport {
    TcpServer {
        listen: String,
    },
    TcpClient {
        connect: String,
        #[serde(default = "one_second")]
        reconnect_ms: u64,
    },
    Serial(Serial),
    Remote(Remote),
    Rfc2217(Rfc2217),
}

/// Thiết bị ở máy khác, qua framelab-agent.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Remote {
    /// Khoá công khai của máy đó (64 chữ số hex), có sau khi ghép nối bằng mã mời.
    pub machine: String,
    pub device: String,
    /// Chỉ xem, kể cả khi được quyền điều khiển.
    #[serde(default)]
    pub view: bool,
    #[serde(default = "one_second")]
    pub reconnect_ms: u64,
}

/// Cổng COM ở máy khác qua RFC 2217 (hub4com, ser2net). Không mã hoá, không xác thực.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rfc2217 {
    pub connect: String,
    #[serde(default = "default_baud")]
    pub baud: u32,
    #[serde(default = "eight")]
    pub data_bits: u8,
    #[serde(default)]
    pub parity: Parity,
    #[serde(default = "one")]
    pub stop_bits: u8,
    #[serde(default = "yes")]
    pub dtr: bool,
    #[serde(default = "yes")]
    pub rts: bool,
    #[serde(default = "one_second")]
    pub reconnect_ms: u64,
}

impl Rfc2217 {
    /// Phần thông số cổng COM.
    pub fn serial(&self) -> Serial {
        Serial {
            data_bits: self.data_bits,
            parity: self.parity,
            stop_bits: self.stop_bits,
            dtr: self.dtr,
            rts: self.rts,
            ..Serial::new("rfc2217", self.baud)
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Serial {
    /// "COM3", "usb:1EAB:1D06", "usb:1EAB:1D06:SỐ-SERI" hoặc "virtual".
    pub port: String,
    #[serde(default = "default_baud")]
    pub baud: u32,
    #[serde(default = "eight")]
    pub data_bits: u8,
    #[serde(default)]
    pub parity: Parity,
    #[serde(default = "one")]
    pub stop_bits: u8,
    #[serde(default)]
    pub flow_control: FlowControl,
    /// Mức DTR và RTS khi mở cổng có sẵn.
    #[serde(default = "yes")]
    pub dtr: bool,
    #[serde(default = "yes")]
    pub rts: bool,
    #[serde(default = "one_second")]
    pub reconnect_ms: u64,
    /// Chỉ cho cổng ảo: truyền chậm đúng theo baud mà phần mềm đặt.
    #[serde(default)]
    pub simulate_baud: bool,
    /// Chỉ cho cổng ảo: VID:PID mà Windows nhìn thấy.
    pub usb_id: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Parity {
    #[default]
    None,
    Odd,
    Even,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FlowControl {
    #[default]
    None,
    RtsCts,
    XonXoff,
}

/// Cổng mà `Serial::port` chỉ tới.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortRef {
    Name(String),
    Usb { vid: u16, pid: u16, serial: Option<String> },
    Virtual,
}

pub fn parse_usb_id(s: &str) -> Option<(u16, u16)> {
    let (vid, pid) = s.split_once(':')?;
    let hex = |s: &str| (s.len() == 4).then(|| u16::from_str_radix(s, 16).ok()).flatten();
    Some((hex(vid)?, hex(pid)?))
}

impl Serial {
    pub fn new(port: &str, baud: u32) -> Self {
        Self {
            port: port.into(),
            baud,
            data_bits: 8,
            parity: Parity::None,
            stop_bits: 1,
            flow_control: FlowControl::None,
            dtr: true,
            rts: true,
            reconnect_ms: one_second(),
            simulate_baud: false,
            usb_id: None,
        }
    }

    pub fn port_ref(&self) -> Result<PortRef, String> {
        let lower = self.port.to_ascii_lowercase();
        if lower == "virtual" {
            return Ok(PortRef::Virtual);
        }
        if lower.starts_with("virtual") {
            return Err(ts!("cổng ảo chỉ viết là \"virtual\"; chọn số COM ở trang Cổng ảo của ứng dụng", "write a virtual port as just \"virtual\"; choose its COM number on the Virtual ports page of the application", "虚拟串口只写 \"virtual\"；请在应用程序的“虚拟串口”页面选择串口号").into());
        }
        if lower.starts_with("usb:") {
            let rest = &self.port[4..];
            let (id, serial) = match rest.match_indices(':').nth(1) {
                Some((i, _)) => (&rest[..i], Some(rest[i + 1..].to_string())),
                None => (rest, None),
            };
            let (vid, pid) = parse_usb_id(id)
                .filter(|_| serial.as_deref() != Some(""))
                .ok_or(ts!("cần dạng \"usb:1EAB:1D06\" hoặc \"usb:1EAB:1D06:SỐ-SERI\"", "must look like \"usb:1EAB:1D06\" or \"usb:1EAB:1D06:SERIAL\"", "格式应为 \"usb:1EAB:1D06\" 或 \"usb:1EAB:1D06:序列号\""))?;
            return Ok(PortRef::Usb { vid, pid, serial });
        }
        if self.port.trim().is_empty() {
            return Err(ts!("tên cổng không được rỗng", "the port name must not be empty", "端口名不能为空").into());
        }
        // `\\.\UNC\may\chung` là đường dẫn mạng chứ không phải cổng, xem `check_record`.
        let name = self.port.strip_prefix(r"\\.\").unwrap_or(&self.port);
        if name.contains(['\\', '/']) && (!name.starts_with("/dev/") || name.contains("..")) {
            return Err(ts!("tên cổng không được là đường dẫn", "the port name must not be a path", "端口名不能是路径").into());
        }
        Ok(PortRef::Name(self.port.clone()))
    }
}

impl Transport {
    /// Đi qua mạng tới cổng ở máy khác: mất mạng thì đầu bên kia của cầu nối phải đóng theo.
    pub fn is_distant(&self) -> bool {
        matches!(self, Transport::Remote(_) | Transport::Rfc2217(_))
    }

    pub fn validate(&self) -> Result<(), String> {
        check_time("reconnectMs", match self {
            Transport::TcpServer { .. } => None,
            Transport::TcpClient { reconnect_ms, .. } => Some(*reconnect_ms),
            Transport::Serial(s) => Some(s.reconnect_ms),
            Transport::Remote(r) => Some(r.reconnect_ms),
            Transport::Rfc2217(r) => Some(r.reconnect_ms),
        })?;
        let distant;
        let s = match self {
            Transport::Serial(s) => s,
            Transport::Rfc2217(r) => {
                if !r.connect.contains(':') {
                    return Err(ts!("connect phải có dạng máy:cổng", "connect must look like host:port", "connect 的格式应为 主机:端口").into());
                }
                distant = r.serial();
                &distant
            }
            Transport::Remote(r) => {
                if r.machine.len() != 64 || !r.machine.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(ts!("chưa chọn máy ở xa", "no remote machine selected", "尚未选择远程机器").into());
                }
                if r.device.trim().is_empty() {
                    return Err(ts!("chưa chọn thiết bị ở máy xa", "no device selected on the remote machine", "尚未选择远程机器上的设备").into());
                }
                return Ok(());
            }
            _ => return Ok(()),
        };
        let port = s.port_ref().map_err(|e| format!("port: {e}"))?;
        if s.baud == 0 {
            return Err(ts!("baud phải lớn hơn 0", "baud must be greater than 0", "baud 必须大于 0").into());
        }
        if !(5..=8).contains(&s.data_bits) {
            return Err(ts!("dataBits phải từ 5 đến 8", "dataBits must be from 5 to 8", "dataBits 必须为 5 到 8").into());
        }
        if !(1..=2).contains(&s.stop_bits) {
            return Err(ts!("stopBits phải là 1 hoặc 2", "stopBits must be 1 or 2", "stopBits 必须为 1 或 2").into());
        }
        if port != PortRef::Virtual && (s.simulate_baud || s.usb_id.is_some()) {
            return Err(ts!("simulateBaud và usbId chỉ dùng với \"port\": \"virtual\"", "simulateBaud and usbId only work with \"port\": \"virtual\"", "simulateBaud 和 usbId 只能与 \"port\": \"virtual\" 一起使用").into());
        }
        match &s.usb_id {
            Some(id) if parse_usb_id(id).is_none() => Err(tr!("usbId '{id}' phải có dạng 1EAB:1D06", "usbId '{id}' must look like 1EAB:1D06", "usbId '{id}' 的格式应为 1EAB:1D06")),
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum Framing {
    Delimiter {
        end: String,
        max_length: Option<usize>,
        timeout_ms: Option<u64>,
    },
    Fixed {
        length: usize,
        timeout_ms: Option<u64>,
    },
    LengthField {
        /// Byte đồng bộ đầu khung; là một phần của khung.
        start: Option<String>,
        offset: usize,
        size: usize,
        #[serde(default)]
        endian: Endian,
        /// Độ dài cả khung = giá trị trường độ dài + adjust.
        #[serde(default)]
        adjust: i64,
        max_length: Option<usize>,
        timeout_ms: Option<u64>,
    },
    StartEnd {
        start: String,
        end: String,
        /// Phần đầu và cuối khi gửi, nếu khác lúc nhận.
        send_start: Option<String>,
        send_end: Option<String>,
        escape: Option<Escape>,
        /// Số byte theo sau `end` vẫn thuộc khung, ví dụ checksum.
        #[serde(default)]
        trailer: usize,
        max_length: Option<usize>,
        timeout_ms: Option<u64>,
    },
    Idle {
        gap_ms: u64,
        max_length: Option<usize>,
    },
    Raw,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Escape {
    pub byte: String,
    /// Byte sau ký tự thoát được XOR với giá trị này.
    pub xor: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Endian {
    #[default]
    Big,
    Little,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Message {
    #[serde(rename = "type", default)]
    pub kind: MessageKind,
    /// false: gửi đúng các trường, không thêm phần đầu/cuối của khung.
    #[serde(default = "yes")]
    pub framed: bool,
    pub fields: Option<Vec<Field>>,
    pub syntax: Option<Syntax>,
    pub reply: Option<Reply>,
    pub parameters: Option<IndexMap<String, Parameter>>,
    /// Từ đây là phần của "modbus".
    pub mode: Option<ModbusMode>,
    /// Địa chỉ thiết bị, số hoặc "$biến"; mặc định 1.
    pub unit: Option<Json>,
    pub also_units: Option<Vec<u8>>,
    pub fill_gaps: Option<bool>,
    pub registers: Option<Vec<Register>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModbusMode {
    #[default]
    Rtu,
    Ascii,
    Tcp,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RegisterTable {
    Coil,
    Discrete,
    Input,
    #[default]
    Holding,
}

impl RegisterTable {
    pub fn name(self) -> &'static str {
        match self {
            Self::Coil => "coil",
            Self::Discrete => "discrete",
            Self::Input => "input",
            Self::Holding => "holding",
        }
    }
    pub fn writable(self) -> bool {
        matches!(self, Self::Coil | Self::Holding)
    }
    pub fn is_bit(self) -> bool {
        matches!(self, Self::Coil | Self::Discrete)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RegisterKind {
    #[default]
    Uint16,
    Int16,
    Uint32,
    Int32,
    Uint64,
    Int64,
    Float32,
    Float64,
    String,
}

/// Thứ tự byte của số nhiều thanh ghi; ABCD là cao trước.
#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum RegisterOrder {
    #[default]
    Abcd,
    Cdab,
    Badc,
    Dcba,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Register {
    #[serde(default)]
    pub table: RegisterTable,
    /// Tính từ 0, như trên đường truyền.
    pub address: u16,
    #[serde(rename = "type")]
    pub kind: Option<RegisterKind>,
    /// Số thanh ghi của chuỗi.
    pub length: Option<usize>,
    pub order: Option<RegisterOrder>,
    pub scale: Option<f64>,
    pub value: Json,
    pub min: Option<f64>,
    pub max: Option<f64>,
    #[serde(default)]
    pub read_only: bool,
    pub note: Option<String>,
    #[serde(rename = "if")]
    pub condition: Option<Condition>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MessageKind {
    #[default]
    Fields,
    CommandList,
    /// Bảng thanh ghi, tự trả lời lệnh đọc và ghi.
    Modbus,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Field {
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub kind: Option<FieldKind>,
    #[serde(rename = "const")]
    pub constant: Option<String>,
    pub value: Option<Json>,
    pub size: Option<usize>,
    pub endian: Option<Endian>,
    pub width: Option<usize>,
    pub decimals: Option<usize>,
    pub length: Option<usize>,
    pub pad: Option<String>,
    pub values: Option<IndexMap<String, i64>>,
    pub parts: Option<Vec<BitPart>>,
    pub algorithm: Option<String>,
    pub crc: Option<CrcSpec>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
    pub adjust: Option<i64>,
    /// Ghi số dưới dạng chữ số hex ASCII.
    pub ascii_hex: Option<bool>,
    /// Chỉ thêm trường này vào bản tin gửi đi khi điều kiện đúng.
    #[serde(rename = "if")]
    pub condition: Option<Condition>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FieldKind {
    Uint,
    Int,
    Float,
    Bcd,
    AsciiNumber,
    String,
    Bytes,
    Bits,
    Enum,
    Length,
    Checksum,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BitPart {
    pub name: String,
    pub bits: u32,
    pub value: Option<Json>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrcSpec {
    pub width: u32,
    pub poly: String,
    pub init: String,
    #[serde(default)]
    pub reflect: bool,
    pub xorout: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Syntax {
    /// Ký tự đầu lệnh khi muốn lưu vĩnh viễn / chỉ lưu tạm.
    pub permanent: char,
    pub temporary: char,
    pub group_separator: char,
    pub item_separator: char,
    pub tag_length: usize,
    pub name_length: usize,
    pub query_current: char,
    pub query_default: char,
    pub query_range: char,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Reply {
    pub ok: String,
    pub bad_value: String,
    pub unknown: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Parameter {
    #[serde(default)]
    pub default: String,
    /// Khoảng số hợp lệ, ví dụ "0|2-4|7".
    pub range: Option<String>,
    /// Giá trị là chuỗi hex, tối đa ngần này byte.
    pub hex_max: Option<usize>,
    /// Chỉ đọc, trả về `default`.
    #[serde(default)]
    pub info: bool,
    /// Lệnh đưa mọi tham số về mặc định.
    #[serde(default)]
    pub reset: bool,
    /// false: không xuất hiện khi hỏi cả nhóm.
    #[serde(default = "yes")]
    pub listed: bool,
    /// Ghi chú cho người đọc.
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Flow {
    #[serde(default)]
    pub scope: Scope,
    pub initial: String,
    pub states: IndexMap<String, State>,
    /// Mũi tên có hiệu lực ở mọi trạng thái, xét sau mũi tên của trạng thái hiện tại.
    #[serde(default)]
    pub any: Vec<Transition>,
    /// Vị trí ô "mọi trạng thái", chỉ giao diện dùng.
    pub any_position: Option<[f64; 2]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    /// Mỗi kết nối có trạng thái riêng.
    #[default]
    Connection,
    /// Cả thiết bị có một trạng thái chung.
    Device,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    #[serde(default)]
    pub on: Vec<Transition>,
    /// Vị trí trên sơ đồ, chỉ giao diện dùng.
    pub position: Option<[f64; 2]>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transition {
    pub event: Event,
    #[serde(rename = "if", default)]
    pub conditions: Vec<Condition>,
    #[serde(rename = "do", default)]
    pub actions: Vec<Action>,
    pub goto: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Event {
    pub received: Option<String>,
    pub set: Option<String>,
    pub to: Option<String>,
    pub after_ms: Option<u64>,
    pub every_ms: Option<u64>,
    pub button: Option<String>,
    #[serde(default)]
    pub unmatched: bool,
    #[serde(default)]
    pub connected: bool,
    #[serde(default)]
    pub disconnected: bool,
    #[serde(default)]
    pub start: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub left: Json,
    pub op: Op,
    pub right: Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub enum Op {
    #[serde(rename = "==")]
    Eq,
    #[serde(rename = "!=")]
    Ne,
    #[serde(rename = "<")]
    Lt,
    #[serde(rename = "<=")]
    Le,
    #[serde(rename = ">")]
    Gt,
    #[serde(rename = ">=")]
    Ge,
}

impl Op {
    pub fn holds(self, a: &crate::Value, b: &crate::Value) -> bool {
        use std::cmp::Ordering::*;
        let Some(o) = a.compare(b) else { return self == Op::Ne };
        match self {
            Op::Eq => o == Equal,
            Op::Ne => o != Equal,
            Op::Lt => o == Less,
            Op::Le => o != Greater,
            Op::Gt => o == Greater,
            Op::Ge => o != Less,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Action {
    pub send: Option<String>,
    pub with: Option<IndexMap<String, Json>>,
    pub send_raw: Option<String>,
    /// Gửi cho mọi kết nối thay vì chỉ kết nối gây ra sự kiện.
    #[serde(default)]
    pub to_all: bool,
    pub delay_ms: Option<u64>,
    pub assign: Option<IndexMap<String, Json>>,
    pub increment: Option<IndexMap<String, Json>>,
    #[serde(default)]
    pub disconnect: bool,
    pub log: Option<String>,
}

fn yes() -> bool {
    true
}
fn one_second() -> u64 {
    1000
}
fn default_baud() -> u32 {
    9600
}
fn eight() -> u8 {
    8
}
fn one() -> u8 {
    1
}
