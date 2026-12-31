//! Dùng thiết bị ở máy khác qua iroh: mã hoá hai đầu, đi trực tiếp nếu được, không thì qua relay.
//!
//! `agent` chạy ở máy có thiết bị, `client` ở máy của lập trình viên. Mỗi phiên là một kết nối QUIC
//! với một luồng hai chiều: một `Request`, một hoặc hai `Reply`, rồi các `Frame`.

pub mod agent;
pub mod client;
mod password;
mod pace;
pub mod qr;
mod setup;
pub mod usb;
mod usbguard;
#[cfg(test)]
mod tests;

use framelab_core::{one_line, tr, ts};
use data_encoding::BASE64URL_NOPAD;
use iroh::endpoint::{QuicTransportConfig, RecvStream, SendStream, presets};
use iroh::{Endpoint, EndpointAddr, EndpointId, RelayMode, RelayUrl, SecretKey};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{File, TryLockError};
use std::io;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
pub use setup::Setup;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const ALPN: &[u8] = b"framelab/remote/1";
/// Mất mạng quá thời gian này thì phiên bị cắt. Ngắn, để lệnh cũ không tới thiết bị quá muộn.
const LOST_AFTER: Duration = Duration::from_secs(5);
const MAX_FRAME: usize = 64 * 1024;
/// Giới hạn cho phần chào hỏi, khi chưa biết bên kia là ai.
const MAX_HELLO: usize = 4 * 1024;
const MAX_DEFINITION: usize = 1024 * 1024;

pub const PUBLIC_RELAY: &str = "public";
pub const NO_RELAY: &str = "none";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Access {
    View,
    Control,
}

impl Access {
    pub fn text(self) -> &'static str {
        match self {
            Access::View => ts!("chỉ xem", "view only", "仅查看"),
            Access::Control => ts!("điều khiển", "control", "控制"),
        }
    }
}

/// Tên thiết bị và quyền.
pub type Rights = BTreeMap<String, Access>;
/// Tên thiết bị và cấu hình của nó ở máy chia sẻ.
pub type Setups = BTreeMap<String, Setup>;

/// Hạn của mã không giới hạn: cuối năm 9999. Bản cũ cũng hiểu đây là chưa hết hạn.
pub const NEVER: u64 = 253_402_300_799;

pub fn describe(rights: &Rights) -> String {
    rights.iter().map(|(d, a)| format!("{d} ({})", a.text())).collect::<Vec<_>>().join(", ")
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Request {
    /// Dùng mã mời.
    Pair { secret: String, name: String },
    /// Dùng mã cố định: vào ngay, không chờ ai đồng ý.
    Password { password: String, name: String },
    Devices,
    /// `instance` nhận ra lần nối lại của cùng một đầu nối.
    Open { device: String, instance: u64, view: bool },
    /// Phần giả lập của thiết bị; chỉ hỏi khi `Setup::simulated`.
    Definition { device: String },
    /// Dùng cả thiết bị USB. `ask`: chỉ nhờ máy đang giữ nhường.
    Usb { device: String, ask: bool },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Reply {
    /// Mã mời đúng, đang chờ người ở máy đó đồng ý.
    Waiting,
    Devices {
        name: String,
        devices: Rights,
        /// Trống khi máy kia dùng bản cũ.
        #[serde(default)]
        setups: Setups,
    },
    /// Gom byte tới khi im lặng `gap_ms` rồi mới gửi, để khung không bị vỡ trên mạng.
    Opened { access: Access, gap_ms: u64 },
    /// Theo sau là chừng này byte JSON trong các `Frame::Data`.
    Definition { size: usize },
    /// Theo sau là câu trả lời OP_REP_IMPORT trong một `Frame::Data`, rồi byte USB/IP thô hai chiều.
    Usb { bus: String },
    Refused { why: Refusal },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    NotTrusted,
    BadInvite,
    /// Mật khẩu của mã cố định sai, hoặc máy đó đã tắt mã.
    BadPassword,
    TooManyTries,
    /// Tên này đã chuyển sang thiết bị khác từ lúc được cho phép.
    Changed,
    Denied,
    NoDevice,
    /// Máy khác đang giữ thiết bị USB.
    InUse,
    Unplugged,
    UsbNotReady,
    #[serde(other)]
    Other,
}

impl Refusal {
    pub fn text(self) -> &'static str {
        match self {
            Refusal::NotTrusted => ts!("máy đó không tin máy này: chưa ghép nối hoặc đã bị thu hồi", "that machine does not trust this one: not paired, or access was revoked", "对方机器不信任本机：尚未配对或权限已被撤销"),
            Refusal::BadInvite => ts!("mã mời sai, đã dùng hoặc hết hạn", "the invite code is wrong, already used or expired", "邀请码错误、已使用或已过期"),
            Refusal::BadPassword => ts!("mật khẩu sai, hoặc máy đó đã tắt mã cố định", "the password is wrong, or that machine has turned its fixed code off", "密码错误，或对方机器已关闭固定码"),
            Refusal::TooManyTries => ts!("máy đó vừa nhận quá nhiều mật khẩu sai. Chờ vài phút rồi thử lại", "that machine has just received too many wrong passwords. Wait a few minutes, then try again", "对方机器刚收到过多错误密码。请等待几分钟后再试"),
            Refusal::Changed => ts!("đang chờ người ở máy đó cho phép lại, vì thiết bị đã đổi hoặc FrameLab ở đó vừa được cập nhật", "waiting for the person at that machine to allow it again, because the device changed or FrameLab there was updated", "正在等待对方机器的使用者重新允许，因为设备已更改或对方的 FrameLab 刚更新"),
            Refusal::Denied => ts!("người ở máy đó không đồng ý", "the person at that machine declined", "对方机器的使用者已拒绝"),
            Refusal::NoDevice => ts!("máy đó không chia sẻ thiết bị này cho máy này", "that machine does not share this device with this one", "对方机器未向本机共享此设备"),
            Refusal::InUse => ts!("một máy khác đang dùng thiết bị này", "another machine is using this device", "另一台机器正在使用此设备"),
            Refusal::Unplugged => ts!("thiết bị không cắm ở máy đó", "the device is not plugged in at that machine", "设备未插在对方机器上"),
            Refusal::UsbNotReady => ts!("máy đó chưa sẵn sàng chia sẻ thiết bị USB này, xem log ở máy đó", "that machine is not ready to share this USB device, see the log there", "对方机器尚未准备好共享此 USB 设备，请查看其日志"),
            Refusal::Other => ts!("máy đó từ chối", "that machine refused", "对方机器已拒绝"),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum ToAgent {
    Line { baud: u32, data_bits: u8, parity: u8, stop: u8 },
    Signals { dtr: bool, rts: bool },
    /// Xin quyền điều khiển.
    Ask,
    /// Giao quyền cho người xin trước nhất; không ai xin thì bỏ quyền.
    Give,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum ToClient {
    /// Thiết bị thật có đang mở được không.
    Device { open: bool },
    Role { control: bool, controller: Option<String>, asking: Vec<String> },
}

#[derive(Debug, Clone)]
enum Frame {
    Data(Vec<u8>),
    /// Byte mà người đang điều khiển gửi, cho người chỉ xem.
    Seen(Vec<u8>),
    Message(Vec<u8>),
}

impl Frame {
    fn message(m: &impl Serialize) -> Self {
        Frame::Message(serde_json::to_vec(m).expect("bản tin luôn ghi được"))
    }
}

async fn write_frame(tx: &mut SendStream, f: &Frame) -> io::Result<()> {
    let (tag, body) = match f {
        Frame::Data(b) => (0, b),
        Frame::Seen(b) => (1, b),
        Frame::Message(b) => (2, b),
    };
    for part in body.chunks(MAX_FRAME) {
        let mut out = Vec::with_capacity(5 + part.len());
        out.push(tag);
        out.extend((part.len() as u32).to_be_bytes());
        out.extend(part);
        tx.write_all(&out).await.map_err(foreign)?;
    }
    Ok(())
}

async fn read_frame(rx: &mut RecvStream, max: usize) -> io::Result<Frame> {
    let mut head = [0; 5];
    rx.read_exact(&mut head).await.map_err(foreign)?;
    let n = u32::from_be_bytes([head[1], head[2], head[3], head[4]]) as usize;
    if n > max {
        return Err(io::Error::other(ts!("bản tin quá dài", "message too long", "消息过长")));
    }
    let mut body = vec![0; n];
    rx.read_exact(&mut body).await.map_err(foreign)?;
    match head[0] {
        0 => Ok(Frame::Data(body)),
        1 => Ok(Frame::Seen(body)),
        2 => Ok(Frame::Message(body)),
        _ => Err(io::Error::other(ts!("bản tin lạ", "unknown message", "未知消息"))),
    }
}

async fn read_message<T: DeserializeOwned>(rx: &mut RecvStream) -> io::Result<T> {
    match read_frame(rx, MAX_HELLO).await? {
        Frame::Message(b) => parse(&b),
        _ => Err(io::Error::other(ts!("bản tin lạ", "unknown message", "未知消息"))),
    }
}

fn parse<T: DeserializeOwned>(b: &[u8]) -> io::Result<T> {
    serde_json::from_slice(b).map_err(foreign)
}

/// Lỗi có thể chứa chữ của máy khác, như lý do đóng kết nối.
fn foreign(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(one_line(&e.to_string()))
}

/// Nội dung mã mời: địa chỉ, chuỗi bí mật dùng một lần, và phần để người nhận đọc trước.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Invite {
    #[serde(rename = "a")]
    addr: EndpointAddr,
    #[serde(rename = "r")]
    relay: String,
    #[serde(rename = "s")]
    secret: String,
    #[serde(rename = "n")]
    pub name: String,
    #[serde(rename = "d")]
    pub devices: Rights,
    #[serde(rename = "c", default)]
    pub setups: Setups,
    /// Giây Unix, hoặc `NEVER`.
    #[serde(rename = "e")]
    pub expires: u64,
    /// Mã cố định: `secret` trống, phải nhập thêm mật khẩu mà người chia sẻ đặt.
    #[serde(rename = "p", default, skip_serializing_if = "std::ops::Not::not")]
    pub password: bool,
}

const INVITE_PREFIX: &str = "FRAMELAB1-";

impl Invite {
    fn encode(&self) -> String {
        format!("{INVITE_PREFIX}{}", BASE64URL_NOPAD.encode(&serde_json::to_vec(self).expect("mã mời luôn ghi được")))
    }

    pub fn decode(code: &str) -> Result<Self, String> {
        // Chương trình chat hay chèn xuống dòng.
        let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        let bad = || ts!("Đây không phải mã mời của FrameLab, hoặc bị thiếu một phần", "This is not a FrameLab invite code, or part of it is missing", "这不是 FrameLab 邀请码，或内容不完整").to_string();
        let raw = BASE64URL_NOPAD.decode(code.strip_prefix(INVITE_PREFIX).ok_or_else(bad)?.as_bytes()).map_err(|_| bad())?;
        let mut invite: Self = serde_json::from_slice(&raw).map_err(|_| bad())?;
        invite.name = clean_name(&invite.name);
        invite.devices = known(invite.devices);
        invite.setups = checked(invite.setups);
        check_relay(&invite.relay).map_err(|_| bad())?;
        Ok(invite)
    }

    pub fn machine(&self) -> String {
        self.addr.id.to_string()
    }
}

/// Bỏ thiết bị có tên mà máy chia sẻ không bao giờ đặt được, xem `Config::check`.
fn known<T>(devices: BTreeMap<String, T>) -> BTreeMap<String, T> {
    devices.into_iter().filter(|(d, _)| clean_name(d) == *d).collect()
}

fn checked(s: Setups) -> Setups {
    known(s).into_iter().map(|(d, s)| (d, s.checked())).collect()
}

/// Tên do máy khác gửi tới: bỏ ký tự điều khiển, để không giả được dòng trên màn hình.
fn clean_name(s: &str) -> String {
    let s: String = s.chars().filter(|c| c.is_alphanumeric() || " -_.()".contains(*c)).take(40).collect();
    if s.trim().is_empty() { "?".into() } else { s.trim().into() }
}

fn machine_name() -> String {
    clean_name(&std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "FrameLab".into()))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

fn relay_urls(relay: &str) -> Result<Vec<RelayUrl>, String> {
    relay
        .split(',')
        .map(|u| {
            let u = u.trim();
            let bad = || tr!("Địa chỉ relay '{u}' không hợp lệ, ví dụ đúng: https://relay.example.com", "The relay address '{u}' is not valid, a correct example: https://relay.example.com", "中继地址 '{u}' 无效，正确示例：https://relay.example.com");
            if !u.starts_with("https://") && !u.starts_with("http://") {
                return Err(bad());
            }
            u.parse().map_err(|_| bad())
        })
        .collect()
}

pub fn check_relay(relay: &str) -> Result<(), String> {
    match relay {
        PUBLIC_RELAY | NO_RELAY => Ok(()),
        urls => relay_urls(urls).map(|_| ()),
    }
}

/// Khoá riêng của máy, và khoá file để hai chương trình không dùng chung một khoá cùng lúc.
struct Identity {
    key: SecretKey,
    _lock: File,
}

impl Identity {
    fn open(dir: &Path) -> io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let lock = File::options().create(true).truncate(false).write(true).open(dir.join("lock"))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(io::Error::other(tr!("một chương trình FrameLab khác đang dùng thư mục {}", "another FrameLab program is using the folder {}", "另一个 FrameLab 程序正在使用文件夹 {}", dir.display())));
            }
            Err(TryLockError::Error(e)) => return Err(e),
        }
        let path = dir.join("key");
        let key = match std::fs::read(&path) {
            Ok(b) => {
                let b: [u8; 32] = b.try_into().map_err(|_| io::Error::other(tr!("file khoá {} bị hỏng", "the key file {} is damaged", "密钥文件 {} 已损坏", path.display())))?;
                SecretKey::from_bytes(&b)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let key = SecretKey::generate();
                write_file(&path, &key.to_bytes())?;
                key
            }
            Err(e) => return Err(e),
        };
        Ok(Self { key, _lock: lock })
    }
}

/// Ghi ra file tạm rồi đổi tên, để mất điện giữa chừng không hỏng file cũ.
fn write_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, bytes)?;
    std::fs::rename(&temp, path)
}

fn read_json<T: DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    match std::fs::read(path) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| io::Error::other(format!("{}: {e}", path.display()))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e),
    }
}

fn write_json(path: &Path, value: &impl Serialize) -> io::Result<()> {
    write_file(path, &serde_json::to_vec_pretty(value)?)
}

/// Thư mục dữ liệu của người dùng; `part` tách khoá của ứng dụng, dòng lệnh và agent.
pub fn data_dir(part: &str) -> PathBuf {
    let base = std::env::var_os("FRAMELAB_DATA").map(PathBuf::from).unwrap_or_else(|| {
        let home = std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
        PathBuf::from(home).join("FrameLab")
    });
    base.join(part)
}

/// Số byte một máy gửi trước được khi bên chia sẻ chưa đọc. Đủ cho thiết bị USB qua mạng trễ 100 ms.
const UNREAD: u32 = 1280 * 1024;

/// `sharing`: bên chia sẻ, nơi máy lạ cũng nối vào được. Mỗi phiên chỉ cần đúng một luồng hai chiều.
async fn endpoint(key: &SecretKey, relay: &str, relay_only: bool, port: u16, sharing: bool) -> io::Result<Endpoint> {
    let mut quic = QuicTransportConfig::builder();
    if sharing {
        quic = quic
            .max_concurrent_bidi_streams(1u32.into())
            .max_concurrent_uni_streams(0u32.into())
            .stream_receive_window(UNREAD.into())
            .receive_window(UNREAD.into())
            .datagram_receive_buffer_size(None);
    }
    let quic = quic
        .max_idle_timeout(Some(LOST_AFTER.try_into().expect("nằm trong giới hạn")))
        .keep_alive_interval(Duration::from_secs(1))
        .default_path_max_idle_timeout(LOST_AFTER)
        .default_path_keep_alive_interval(Duration::from_secs(1))
        .build();
    let build = |port: u16| {
        let b = match relay {
            PUBLIC_RELAY => Endpoint::builder(presets::N0),
            NO_RELAY => Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled),
            urls => Endpoint::builder(presets::Minimal).relay_mode(RelayMode::custom(relay_urls(urls).map_err(io::Error::other)?)),
        };
        let b = b.secret_key(key.clone()).alpns(vec![ALPN.to_vec()]).transport_config(quic.clone());
        if relay_only {
            return Ok(b.clear_ip_transports());
        }
        b.bind_addr((Ipv4Addr::UNSPECIFIED, port)).map_err(io::Error::other)
    };
    // Các máy đã ghép nối nhớ cổng cũ, mà Windows có thể nhả nó chậm một chút sau lần chạy trước.
    if port != 0 {
        for _ in 0..20 {
            if let Ok(e) = build(port)?.bind().await {
                return Ok(e);
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        // Cổng cũ đang bị chương trình khác dùng.
    }
    build(0)?.bind().await.map_err(io::Error::other)
}

/// Phần giả lập (khung, bản tin, biến, luồng) của một thiết bị trong project, đã kiểm tra là chạy được.
/// Bỏ tên, đầu nối và file ghi: chúng thuộc về máy này, và của máy khác thì không được dùng.
fn definition(mut device: serde_json::Value) -> Result<serde_json::Value, String> {
    let bad = |e: String| tr!("Phần giả lập không dùng được: {e}", "The simulated part cannot be used: {e}", "模拟部分无法使用：{e}");
    let fields = device.as_object_mut().ok_or_else(|| bad("JSON".into()))?;
    ["name", "transport", "record"].iter().for_each(|k| _ = fields.shift_remove(*k));
    let mut whole = device.clone();
    whole["name"] = "x".into();
    whole["transport"] = serde_json::json!({ "type": "tcpServer", "listen": "127.0.0.1:0" });
    let project = serde_json::json!({ "schemaVersion": 1, "devices": [whole] });
    framelab_core::load(&project.to_string()).map_err(|e| bad(e.iter().map(|e| one_line(e)).collect::<Vec<_>>().join("\n")))?;
    Ok(device)
}

/// Vài ký tự đầu của khoá, để hai người đọc cho nhau so.
fn short(id: &EndpointId) -> String {
    id.to_string()[..10].into()
}
