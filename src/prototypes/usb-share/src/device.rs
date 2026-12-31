//! Máy chủ USB/IP với một thiết bị HID thử: gói nhận ở endpoint OUT được trả lại ở endpoint IN.
//!
//! Trang dùng riêng của hãng (0xFF00), nên Windows không coi là chuột hay bàn phím.

use crate::say;
use std::collections::VecDeque;
use std::io;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// Mã thử của pid.codes.
pub const VID: u16 = 0x1209;
pub const PID: u16 = 0x0002;
pub const REPORT: usize = 64;
const BUS: &[u8] = b"1-1";
const STALL: i32 = -32;
const UNLINKED: i32 = -104;

const REPORT_DESCRIPTOR: [u8; 27] = [
    0x06, 0x00, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x75, 0x08, 0x95, REPORT as u8, 0x09, 0x01, 0x81, 0x02, 0x95,
    REPORT as u8, 0x09, 0x01, 0x91, 0x02, 0xC0,
];
/// Bàn phím ba phím, không bao giờ gửi phím nào.
const KEYBOARD: [u8; 21] = [0x05, 1, 0x09, 6, 0xA1, 1, 0x05, 7, 0x19, 4, 0x29, 6, 0x15, 0, 0x25, 1, 0x75, 8, 0x95, 3, 0x81];

/// Để thử việc chặn bàn phím giả: mỗi loại một PID, vì Windows nhớ loại theo VID:PID.
#[derive(Clone, Copy, PartialEq)]
pub enum Role {
    Vendor,
    /// Khai là bàn phím ngay trong phần mô tả cấu hình.
    Keyboard,
    /// Chỉ khai trong mô tả HID, đọc sau khi thiết bị đã được cấu hình.
    HiddenKeyboard,
}

static ROLE: std::sync::OnceLock<Role> = std::sync::OnceLock::new();

fn role() -> Role {
    *ROLE.get().unwrap_or(&Role::Vendor)
}

fn pid() -> u16 {
    PID + role() as u16
}

fn report() -> Vec<u8> {
    if role() == Role::Vendor { REPORT_DESCRIPTOR.to_vec() } else { [&KEYBOARD[..], &[0, 0xC0]].concat() }
}

fn hid() -> [u8; 9] {
    [9, 0x21, 0x11, 0x01, 0, 1, 0x22, report().len() as u8, 0]
}

pub async fn run(port: u16, role: Role) -> io::Result<()> {
    let _ = ROLE.set(role);
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    say(format!("thiết bị thử ở 127.0.0.1:{port}, busid 1-1"));
    loop {
        let (c, _) = listener.accept().await?;
        // Một thiết bị chỉ có một chủ: phục vụ lần lượt.
        let end = serve(c).await;
        say(format!("phiên USB kết thúc: {end:?}"));
    }
}

async fn serve(mut c: TcpStream) -> io::Result<()> {
    c.set_nodelay(true)?;
    let mut head = [0; 40];
    c.read_exact(&mut head).await?;
    let known = head[2..4] == [0x80, 0x03] && head[8..].split(|b| *b == 0).next() == Some(BUS);
    c.write_all(&[0x01, 0x11, 0x00, 0x03, 0, 0, 0, !known as u8]).await?;
    if !known {
        return Ok(());
    }
    c.write_all(&record()).await?;
    say("thiết bị được dùng");
    let mut waiting = VecDeque::<(u32, usize)>::new();
    let mut echo = VecDeque::<Vec<u8>>::new();
    loop {
        let mut h = [0; 48];
        c.read_exact(&mut h).await?;
        let field = |at: usize| u32::from_be_bytes(h[at..at + 4].try_into().unwrap());
        let seq = field(4);
        let mut reply = Vec::new();
        match field(0) {
            1 => {
                let (is_in, ep, len) = (field(12) == 1, field(16), field(24) as usize);
                if len > 1 << 20 {
                    return Err(io::Error::other("lượt truyền quá lớn"));
                }
                let mut out = vec![0; if is_in { 0 } else { len }];
                c.read_exact(&mut out).await?;
                match (ep, is_in) {
                    (0, _) => {
                        let (status, data) = control(h[40..48].try_into().unwrap());
                        ret(&mut reply, seq, status, if is_in { data.len() } else { out.len() }, if is_in { &data } else { &[] });
                    }
                    (1, true) => waiting.push_back((seq, len)),
                    (1, false) => {
                        ret(&mut reply, seq, 0, out.len(), &[]);
                        echo.push_back(out);
                    }
                    _ => ret(&mut reply, seq, STALL, 0, &[]),
                }
            }
            2 => {
                let before = waiting.len();
                waiting.retain(|w| w.0 != field(20));
                let status = if waiting.len() != before { UNLINKED as u32 } else { 0 };
                for v in [4, seq, 0, 0, 0, status, 0, 0, 0, 0, 0, 0] {
                    reply.extend(v.to_be_bytes());
                }
            }
            other => return Err(io::Error::other(format!("lệnh USB/IP lạ {other}"))),
        }
        while !waiting.is_empty() && !echo.is_empty() {
            let ((seq, len), data) = (waiting.pop_front().unwrap(), echo.pop_front().unwrap());
            let n = data.len().min(len);
            ret(&mut reply, seq, 0, n, &data[..n]);
        }
        c.write_all(&reply).await?;
    }
}

fn ret(reply: &mut Vec<u8>, seq: u32, status: i32, actual: usize, data: &[u8]) {
    for v in [3, seq, 0, 0, 0, status as u32, actual as u32, 0, 0, 0, 0, 0] {
        reply.extend(v.to_be_bytes());
    }
    reply.extend(data);
}

fn control(s: [u8; 8]) -> (i32, Vec<u8>) {
    let mut data = match (s[0], s[1]) {
        (0x80, 0x06) => match descriptor(s[3], s[2]) {
            Some(d) => d,
            None => return (STALL, vec![]),
        },
        (0x81, 0x06) if s[3] == 0x22 => report(),
        (0x81, 0x06) if s[3] == 0x21 => hid().to_vec(),
        (0x80..=0x82, 0x00) => vec![0, 0],
        (0x80, 0x08) => vec![1],
        (0x81, 0x0A) => vec![0],
        (0x00..=0x02, 0x01 | 0x03 | 0x05 | 0x09 | 0x0B) => vec![],
        (0x21, 0x0A) => vec![], // SET_IDLE
        _ => return (STALL, vec![]),
    };
    data.truncate(u16::from_le_bytes([s[6], s[7]]) as usize);
    (0, data)
}

fn descriptor(kind: u8, index: u8) -> Option<Vec<u8>> {
    let ([v0, v1], [p0, p1]) = (VID.to_le_bytes(), pid().to_le_bytes());
    Some(match (kind, index) {
        (1, _) => vec![18, 1, 0x00, 0x02, 0, 0, 0, 64, v0, v1, p0, p1, 0x01, 0x00, 1, 2, 3, 1],
        (2, 0) => {
            let mut d = vec![9, 2, 41, 0, 1, 1, 0, 0x80, 50];
            d.extend(if role() == Role::Keyboard { [9, 4, 0, 0, 2, 3, 1, 1, 0] } else { [9, 4, 0, 0, 2, 3, 0, 0, 0] });
            d.extend(hid());
            d.extend([7, 5, 0x81, 3, REPORT as u8, 0, 1]);
            d.extend([7, 5, 0x01, 3, REPORT as u8, 0, 1]);
            d
        }
        (3, 0) => vec![4, 3, 0x09, 0x04],
        (3, 1..=3) => {
            let s = ["FrameLab", "FrameLab USB test", "FLUSBTEST"][index as usize - 1];
            let mut d = vec![0, 3];
            d.extend(s.encode_utf16().flat_map(u16::to_le_bytes));
            d[0] = d.len() as u8;
            d
        }
        _ => return None,
    })
}

fn record() -> Vec<u8> {
    let mut r = vec![0; 312];
    r[..13].copy_from_slice(b"/framelab/1-1");
    r[256..259].copy_from_slice(BUS);
    r[291] = 1;
    r[295] = 1;
    r[299] = 2; // full speed
    r[300..302].copy_from_slice(&VID.to_be_bytes());
    r[302..304].copy_from_slice(&pid().to_be_bytes());
    r[304..306].copy_from_slice(&1u16.to_be_bytes());
    r[306..312].copy_from_slice(&[0, 0, 0, 1, 1, 1]);
    r
}
