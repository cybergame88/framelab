//! Chặn thiết bị USB ở máy khác giả làm bàn phím, chuột, ổ đĩa hoặc mạng khi người dùng chưa đồng ý.
//!
//! Mọi byte USB/IP đều đi qua đây. Trước khi dùng một thiết bị, Windows phải đọc mô tả của nó, nên câu trả lời
//! đó được giữ lại để xem, và chưa đồng ý thì không tới Windows: thiết bị chưa kịp gõ phím nào.
//! Gặp gì không đúng giao thức thì cắt, vì đọc lệch là để lọt.

use crate::usbipd::Risk;
use framelab_core::ts;
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::io;
use std::sync::Mutex;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const HEADER: usize = 48;
const SUBMIT: u32 = 1;
const UNLINK: u32 = 2;
const RET_SUBMIT: u32 = 3;
const RET_UNLINK: u32 = 4;
/// Số yêu cầu đã huỷ còn nhớ. Câu trả lời của chúng có thể vẫn tới, hoặc không bao giờ tới.
const CANCELLED: usize = 4096;

/// Những loại thiết bị chưa được đồng ý.
#[derive(Debug)]
pub(super) struct Blocked(pub BTreeSet<Risk>);

impl std::fmt::Display for Blocked {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(ts!("thiết bị thuộc loại cần bạn đồng ý trước", "this kind of device needs your approval first", "此类设备需要您先同意"))
    }
}

impl std::error::Error for Blocked {}

/// Mô tả mà một yêu cầu đang hỏi.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Look {
    Device,
    Configuration,
    Report,
}

struct Asked {
    input: bool,
    length: usize,
    packets: usize,
    look: Option<Look>,
}

#[derive(Default)]
struct Requests {
    open: HashMap<u32, Asked>,
    cancelled: VecDeque<u32>,
}

pub(super) struct Guard {
    allowed: BTreeSet<Risk>,
    requests: Mutex<Requests>,
    /// VID và PID mà Windows đã đọc được.
    ids: Mutex<BTreeSet<(u16, u16)>>,
}

/// Một chiều của luồng: gom đầu bản tin, cho phần thân đi qua hoặc giữ lại để xem.
#[derive(Default)]
struct Lane {
    header: Vec<u8>,
    pass: usize,
    held: Option<(Look, usize, Vec<u8>)>,
}

fn broken() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, ts!("dữ liệu USB từ máy kia không đúng giao thức", "the USB data from the other machine breaks the protocol", "来自对方机器的 USB 数据不符合协议"))
}

fn field(header: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(header[at..at + 4].try_into().expect("đủ 4 byte"))
}

/// Không phải isochronous thì là 0 hoặc -1.
fn packets(header: &[u8]) -> usize {
    (field(header, 32) as i32).max(0) as usize
}

impl Lane {
    /// `body` xem đầu bản tin, trả về số byte theo sau và loại mô tả cần giữ lại.
    fn scan(&mut self, mut data: &[u8], out: &mut Vec<u8>, body: impl Fn(&[u8]) -> io::Result<(usize, Option<Look>)>, see: impl Fn(Look, &[u8]) -> io::Result<()>) -> io::Result<()> {
        while !data.is_empty() {
            if let Some((look, left, held)) = &mut self.held {
                let (now, rest) = data.split_at(data.len().min(*left));
                held.extend(now);
                *left -= now.len();
                data = rest;
                if *left == 0 {
                    see(*look, &held[HEADER..])?;
                    out.append(held);
                    self.held = None;
                }
            } else if self.pass > 0 {
                let (now, rest) = data.split_at(data.len().min(self.pass));
                out.extend(now);
                self.pass -= now.len();
                data = rest;
            } else {
                let (now, rest) = data.split_at(data.len().min(HEADER - self.header.len()));
                self.header.extend(now);
                data = rest;
                if self.header.len() < HEADER {
                    return Ok(());
                }
                let header = std::mem::take(&mut self.header);
                match body(&header)? {
                    (n, Some(look)) if n > 0 => self.held = Some((look, n, header)),
                    (n, _) => {
                        self.pass = n;
                        out.extend(header);
                    }
                }
            }
        }
        Ok(())
    }
}

impl Guard {
    pub fn new(allowed: BTreeSet<Risk>) -> Self {
        Self { allowed, requests: Mutex::default(), ids: Mutex::default() }
    }

    pub fn ids(&self) -> Vec<(u16, u16)> {
        self.ids.lock().unwrap().iter().copied().collect()
    }

    pub fn check(&self, found: impl IntoIterator<Item = Risk>) -> io::Result<()> {
        let new: BTreeSet<_> = found.into_iter().filter(|r| !self.allowed.contains(r)).collect();
        if new.is_empty() { Ok(()) } else { Err(io::Error::other(Blocked(new))) }
    }

    /// Chuyển tiếp giữa driver và máy kia tới khi một phía đóng, hoặc gặp thứ chưa được đồng ý.
    pub async fn carry(&self, driver: (impl AsyncRead + Unpin, impl AsyncWrite + Unpin), far: (impl AsyncRead + Unpin, impl AsyncWrite + Unpin)) -> io::Result<()> {
        let (mut out, mut back) = (Lane::default(), Lane::default());
        tokio::select! {
            r = pump(driver.0, far.1, |d, o| out.scan(d, o, |h| self.command(h), |_, _| Ok(()))) => r,
            r = pump(far.0, driver.1, |d, o| back.scan(d, o, |h| self.answer(h), |l, d| self.see(l, d))) => r,
        }
    }

    /// Lệnh của driver: nhớ lại để hiểu câu trả lời.
    fn command(&self, h: &[u8]) -> io::Result<(usize, Option<Look>)> {
        let mut all = self.requests.lock().unwrap();
        match field(h, 0) {
            SUBMIT => {
                let (input, length, packets) = (field(h, 12) == 1, field(h, 24) as usize, packets(h));
                let setup = &h[40..48];
                // GET_DESCRIPTOR, hỏi cả thiết bị hoặc một phần của nó.
                let look = (input && setup[0] & 0xE0 == 0x80 && setup[1] == 6).then_some(setup[3]).and_then(|kind| match kind {
                    0x01 => Some(Look::Device),
                    0x02 | 0x07 => Some(Look::Configuration),
                    0x22 => Some(Look::Report),
                    _ => None,
                });
                all.open.insert(field(h, 4), Asked { input, length, packets, look });
                Ok((if input { 0 } else { length } + packets * 16, None))
            }
            UNLINK => {
                all.cancelled.push_back(field(h, 20));
                if all.cancelled.len() > CANCELLED
                    && let Some(old) = all.cancelled.pop_front()
                {
                    all.open.remove(&old);
                }
                Ok((0, None))
            }
            _ => Err(broken()),
        }
    }

    fn answer(&self, h: &[u8]) -> io::Result<(usize, Option<Look>)> {
        match field(h, 0) {
            RET_SUBMIT => {
                let asked = self.requests.lock().unwrap().open.remove(&field(h, 4)).ok_or_else(broken)?;
                let (length, packets) = (field(h, 24) as usize, packets(h));
                if length > asked.length || packets > asked.packets {
                    return Err(broken());
                }
                Ok((if asked.input { length } else { 0 } + packets * 16, asked.look))
            }
            RET_UNLINK => Ok((0, None)),
            _ => Err(broken()),
        }
    }

    fn see(&self, look: Look, data: &[u8]) -> io::Result<()> {
        match look {
            Look::Device => {
                if let Some(d) = data.get(8..12) {
                    self.ids.lock().unwrap().insert((u16::from_le_bytes([d[0], d[1]]), u16::from_le_bytes([d[2], d[3]])));
                }
                self.check(data.get(4..7).map(kind).transpose()?.flatten())
            }
            Look::Configuration => self.check(configuration(data)?),
            Look::Report => self.check(types_or_points(data).then_some(Risk::Input)),
        }
    }
}

async fn pump(mut from: impl AsyncRead + Unpin, mut to: impl AsyncWrite + Unpin, mut scan: impl FnMut(&[u8], &mut Vec<u8>) -> io::Result<()>) -> io::Result<()> {
    let (mut buf, mut out) = (vec![0; 64 * 1024], Vec::new());
    loop {
        let n = match from.read(&mut buf).await {
            Ok(0) | Err(_) => return Ok(()),
            Ok(n) => n,
        };
        out.clear();
        scan(&buf[..n], &mut out)?;
        if to.write_all(&out).await.is_err() {
            return Ok(());
        }
    }
}

/// Loại theo ba số class, subclass, protocol của USB.
fn kind(c: &[u8]) -> io::Result<Option<Risk>> {
    Ok(match (c[0], c[1], c[2]) {
        (0x03, _, 1 | 2) => Some(Risk::Input),
        (0x08, ..) => Some(Risk::Storage),
        // Bluetooth, RNDIS, và các kiểu card mạng của CDC.
        (0xE0, ..) | (0xEF, 0x04, _) | (0x02, 0x06 | 0x0C | 0x0D | 0x0E, _) | (0x02, 0x02, 0xFF) => Some(Risk::Network),
        // Hub không đi qua USB/IP được, nên có là giả.
        (0x09, ..) => return Err(broken()),
        _ => None,
    })
}

/// Các phần của thiết bị. Windows có thể chỉ đọc phần đầu trước, nên mục cuối được phép thiếu.
fn configuration(mut d: &[u8]) -> io::Result<BTreeSet<Risk>> {
    let mut found = BTreeSet::new();
    while let [length, rest @ ..] = d {
        let length = *length as usize;
        if length < 2 {
            return Err(broken());
        }
        let class = match rest.first() {
            Some(4) => d.get(5..8),    // interface
            Some(0x0B) => d.get(4..7), // nhóm interface
            _ => None,
        };
        found.extend(class.map(kind).transpose()?.flatten());
        d = d.get(length..).unwrap_or_default();
    }
    Ok(found)
}

/// Mô tả HID có phím, chuột, cảm ứng hoặc phím chức năng không. Nhiều bàn phím không khai trong phần `configuration`.
fn types_or_points(mut d: &[u8]) -> bool {
    let (mut page, mut saved, mut usages) = (0u32, Vec::new(), Vec::new());
    while let [head, rest @ ..] = d {
        if *head == 0xFE {
            // Mục dài: byte sau là độ dài phần dữ liệu.
            d = rest.first().and_then(|n| rest.get(2 + *n as usize..)).unwrap_or_default();
            continue;
        }
        let size = [0, 1, 2, 4][(head & 3) as usize];
        let Some(data) = rest.get(..size) else { return false };
        let value = data.iter().rev().fold(0u32, |v, b| v << 8 | *b as u32);
        match head & 0xFC {
            0x04 => page = value,
            0xA4 => saved.push(page),
            0xB4 => page = saved.pop().unwrap_or(page),
            // Usage, và hai đầu của một dãy. Bốn byte thì gồm cả trang.
            0x08 | 0x18 | 0x28 => usages.push(if size == 4 { value } else { value | 0x8000_0000 }),
            // Input, Output, Feature, Collection, End Collection: trang lúc này mới có hiệu lực với các usage ở trên.
            0x80 | 0x90 | 0xB0 | 0xA0 | 0xC0 => {
                let full = |u: u32| if u & 0x8000_0000 != 0 { (page, u & 0xFFFF) } else { (u >> 16, u & 0xFFFF) };
                if usages.drain(..).map(full).any(|(page, usage)| match page {
                    // Con trỏ, chuột, bàn phím, phím số, phím nguồn.
                    0x01 => matches!(usage, 1 | 2 | 6 | 7 | 0x80..=0x83),
                    // Phím; phím chức năng; bút và cảm ứng.
                    0x07 | 0x0C | 0x0D => true,
                    _ => false,
                }) {
                    return true;
                }
            }
            _ => {}
        }
        d = &rest[size..];
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYBOARD: &[u8] = &[0x05, 1, 0x09, 6, 0xA1, 1, 0x05, 7, 0x19, 0, 0x29, 0x65, 0x81, 0, 0xC0];
    const VENDOR: &[u8] = &[0x06, 0, 0xFF, 0x09, 1, 0xA1, 1, 0x09, 2, 0x81, 2, 0xC0];

    fn message(words: [u32; 10], setup: [u8; 8]) -> Vec<u8> {
        [words.iter().flat_map(|w| w.to_be_bytes()).collect::<Vec<_>>(), setup.into()].concat()
    }
    fn ask(seq: u32, input: bool, length: u32, setup: [u8; 8]) -> Vec<u8> {
        message([SUBMIT, seq, 1, input as u32, 0, 0, length, 0, u32::MAX, 0], setup)
    }
    fn reply(seq: u32, actual: u32, data: &[u8]) -> Vec<u8> {
        [message([RET_SUBMIT, seq, 0, 0, 0, 0, actual, 0, 0, 0], [0; 8]), data.to_vec()].concat()
    }
    fn descriptor(kind: u8) -> [u8; 8] {
        [if kind == 0x22 { 0x81 } else { 0x80 }, 6, 0, kind, 0, 0, 0xFF, 0]
    }
    fn blocked(e: io::Error) -> Option<Vec<Risk>> {
        Some(e.downcast::<Blocked>().ok()?.0.into_iter().collect())
    }

    /// Đưa từng mẩu `step` byte qua cả hai chiều, trả về thứ tới được Windows.
    fn through(guard: &Guard, commands: &[u8], answers: &[u8], step: usize) -> io::Result<Vec<u8>> {
        let (mut out, mut back, mut sent, mut got) = (Lane::default(), Lane::default(), Vec::new(), Vec::new());
        for c in commands.chunks(step) {
            out.scan(c, &mut sent, |h| guard.command(h), |_, _| Ok(()))?;
        }
        assert_eq!(sent, commands);
        for a in answers.chunks(step) {
            back.scan(a, &mut got, |h| guard.answer(h), |l, d| guard.see(l, d))?;
        }
        Ok(got)
    }

    fn config(class: [u8; 3]) -> Vec<u8> {
        [&[9, 2, 18, 0, 1, 1, 0, 0x80, 50, 9, 4, 0, 0, 1][..], &class, &[0]].concat()
    }

    #[test]
    fn stops_risky_devices_before_windows_sees_them() {
        for (kind, data, want) in [
            (2, config([3, 1, 1]), Risk::Input),
            (2, config([3, 0, 2]), Risk::Input),
            (2, config([8, 6, 0x50]), Risk::Storage),
            (7, config([0xE0, 1, 1]), Risk::Network),
            (2, config([2, 6, 0]), Risk::Network),
            (1, vec![18, 1, 0, 2, 8, 0, 0, 64, 1, 2, 3, 4], Risk::Storage),
            (0x22, KEYBOARD.to_vec(), Risk::Input),
        ] {
            for step in [1, 7, 48, 4096] {
                let (commands, answers) = (ask(5, true, 255, descriptor(kind)), reply(5, data.len() as u32, &data));
                let e = through(&Guard::new(BTreeSet::new()), &commands, &answers, step).unwrap_err();
                assert_eq!(blocked(e), Some(vec![want]));
                assert_eq!(through(&Guard::new([want].into()), &commands, &answers, step).unwrap(), answers);
            }
        }
    }

    #[test]
    fn lets_ordinary_traffic_through_unchanged() {
        let guard = Guard::new(BTreeSet::new());
        let device = [18, 1, 0, 2, 2, 0, 0, 64, 0xAB, 0x1E, 6, 0x1D, 0, 1, 1, 2, 3, 1];
        let iso = |head: [u32; 10], body: usize| [message(head, [0; 8]), vec![9; body]].concat();
        let commands = [
            ask(1, true, 18, descriptor(1)),
            ask(2, true, 255, descriptor(2)),
            ask(3, true, 255, descriptor(0x22)),
            [ask(4, false, 5, [0; 8]), b"hello".to_vec()].concat(),
            iso([SUBMIT, 6, 1, 1, 1, 0, 300, 0, 3, 1], 48),
            iso([SUBMIT, 7, 1, 0, 1, 0, 30, 0, 2, 1], 30 + 32),
            ask(8, true, 64, [0; 8]),
            message([UNLINK, 9, 1, 0, 0, 8, 0, 0, 0, 0], [0; 8]),
        ];
        let answers = [
            reply(1, 18, &device),
            reply(2, 18, &config([2, 2, 1])),
            reply(3, VENDOR.len() as u32, VENDOR),
            reply(4, 5, &[]),
            iso([RET_SUBMIT, 6, 0, 0, 0, 0, 200, 0, 3, 0], 200 + 48),
            iso([RET_SUBMIT, 7, 0, 0, 0, 0, 30, 0, 2, 0], 32),
            message([RET_UNLINK, 9, 0, 0, 0, 0, 0, 0, 0, 0], [0; 8]),
            // Câu trả lời của yêu cầu đã huỷ vẫn có thể tới sau.
            reply(8, 3, b"abc"),
        ];
        for step in [1, 13, 4096] {
            assert_eq!(through(&guard, &commands.concat(), &answers.concat(), step).unwrap(), answers.concat());
        }
        assert_eq!(guard.ids(), [(0x1EAB, 0x1D06)]);
    }

    #[test]
    fn refuses_what_it_cannot_follow() {
        let asked = ask(1, true, 8, descriptor(2));
        for bad in [
            reply(2, 0, &[]),                                                  // không ai hỏi
            reply(1, 9, &[0; 9]),                                              // dài hơn đã hỏi
            message([RET_SUBMIT, 1, 0, 0, 0, 0, 0, 0, 4, 0], [0; 8]),          // thừa gói
            message([7, 1, 0, 0, 0, 0, 0, 0, 0, 0], [0; 8]),                   // bản tin lạ
            reply(1, 3, &[0, 4, 3]),                                           // mục dài 0 byte
        ] {
            let e = through(&Guard::new([Risk::Input, Risk::Storage, Risk::Network].into()), &asked, &bad, 5).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::InvalidData);
        }
        assert!(configuration(&config([9, 0, 0])).is_err(), "hub");
    }

    #[test]
    fn reads_what_a_hid_device_is_for() {
        assert!(types_or_points(KEYBOARD));
        assert!(!types_or_points(VENDOR));
        // Usage đứng trước trang, trang được cất đi rồi lấy lại, usage bốn byte, mục dài chen vào.
        assert!(types_or_points(&[0x09, 6, 0x05, 1, 0xA1, 1]));
        assert!(types_or_points(&[0x05, 1, 0xA4, 0x06, 0, 0xFF, 0xB4, 0x09, 2, 0xA1, 1]));
        assert!(types_or_points(&[0x0B, 6, 0, 1, 0, 0xA1, 1]));
        assert!(types_or_points(&[0xFE, 2, 0, 9, 9, 0x05, 0x0D, 0x09, 4, 0xA1, 1]));
        // Máy quét kiểu HID POS và tay cầm.
        assert!(!types_or_points(&[0x05, 0x8C, 0x09, 2, 0xA1, 1, 0x09, 0x12, 0x81, 2, 0xC0]));
        assert!(!types_or_points(&[0x05, 1, 0x09, 5, 0xA1, 1, 0x05, 9, 0x19, 1, 0x29, 8, 0x81, 2, 0xC0]));
    }
}
