//! Cổng COM ảo: thiết bị USB CDC-ACM phục vụ qua USB/IP cho driver usbip-win2.
//!
//! Windows nạp `usbser.sys` có sẵn, giống EM27 thật ở chế độ USB CDC.
//! Giao thức: https://docs.kernel.org/usb/usbip_protocol.html

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

const BUS_ID: &str = "1-1";
const STALL: i32 = -32;
const UNLINKED: i32 = -104;
const MAX_TRANSFER: usize = 1 << 20;
const TX_LIMIT: usize = 64 * 1024;
const BULK_PACKET: u8 = 64;

#[derive(Clone)]
pub struct Identity {
    pub vid: u16,
    pub pid: u16,
    pub product: String,
    pub serial: String,
}

#[derive(Default)]
struct Inner {
    /// Kết nối tới driver; None khi chưa cắm hoặc đã rút.
    host: Option<TcpStream>,
    closed: bool,
    from_app: VecDeque<u8>,
    to_app: VecDeque<u8>,
    /// Các lượt đọc bulk đang chờ dữ liệu: (seqnum, độ dài).
    bulk_in: VecDeque<(u32, usize)>,
    /// Các lượt đọc interrupt; giữ chờ vì chưa gửi thông báo trạng thái nào.
    notify_in: Vec<u32>,
    line_coding: [u8; 7],
    dtr: bool,
}

#[derive(Clone)]
pub struct VirtualPort(Arc<(Mutex<Inner>, Condvar)>);

impl Read for VirtualPort {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let (m, cv) = &*self.0;
        let mut st = cv.wait_while(m.lock().unwrap(), |s| s.from_app.is_empty() && !s.closed).unwrap();
        st.from_app.read(buf)
    }
}

impl Write for VirtualPort {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut st = self.0 .0.lock().unwrap();
        if st.closed {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        // Phần mềm không đọc: bỏ dữ liệu mới, như thiết bị thật đầy bộ đệm.
        if st.to_app.len() + buf.len() <= TX_LIMIT {
            st.to_app.extend(buf);
            st.pump()?;
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Inner {
    fn send(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.host.as_mut().ok_or(io::ErrorKind::NotConnected)?.write_all(bytes)
    }

    /// Trả dữ liệu cho các lượt đọc đang chờ.
    fn pump(&mut self) -> io::Result<()> {
        while !self.to_app.is_empty() {
            let Some((seq, len)) = self.bulk_in.pop_front() else { break };
            let n = len.min(self.to_app.len());
            let data: Vec<u8> = self.to_app.drain(..n).collect();
            self.send(&ret_submit(seq, 0, n, &data))?;
        }
        Ok(())
    }

    /// Trả về (trạng thái, dữ liệu) cho lệnh trên endpoint 0.
    fn control(&mut self, id: &Identity, setup: &[u8], out: &[u8]) -> (i32, Vec<u8>) {
        let value = u16::from_le_bytes([setup[2], setup[3]]);
        let length = u16::from_le_bytes([setup[6], setup[7]]) as usize;
        let mut data = match (setup[0], setup[1]) {
            (0x80, 0x06) => match descriptor(id, (value >> 8) as u8, value as u8) {
                Some(d) => d,
                None => return (STALL, vec![]),
            },
            (0x80 | 0x81 | 0x82, 0x00) => vec![0, 0], // GET_STATUS
            (0x80, 0x08) => vec![1],                  // GET_CONFIGURATION
            (0x81, 0x0A) => vec![0],                  // GET_INTERFACE
            (0x00..=0x02, 0x01 | 0x03 | 0x05 | 0x09 | 0x0B) => vec![],
            (0x21, 0x20) if out.len() == 7 => {
                if self.line_coding != out {
                    self.line_coding.copy_from_slice(out);
                    println!("          Phần mềm đặt cổng: {}", describe(&self.line_coding));
                }
                vec![]
            }
            (0xA1, 0x21) => self.line_coding.to_vec(),
            (0x21, 0x22) => {
                let dtr = value & 1 != 0;
                if dtr != self.dtr {
                    println!("          DTR {}", if dtr { "bật" } else { "tắt" });
                }
                if !dtr || !self.dtr {
                    self.to_app.clear(); // không giao dữ liệu cũ cho phiên mới
                }
                self.dtr = dtr;
                vec![]
            }
            (0x21, 0x23) => vec![], // SEND_BREAK
            _ => return (STALL, vec![]),
        };
        data.truncate(length);
        (0, data)
    }
}

fn describe(c: &[u8; 7]) -> String {
    let baud = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
    let stop = ["1", "1.5", "2"].get(c[4] as usize).unwrap_or(&"?");
    let parity = ["N", "O", "E", "M", "S"].get(c[5] as usize).unwrap_or(&"?");
    format!("{baud} {}{parity}{stop}", c[6])
}

fn descriptor(id: &Identity, kind: u8, index: u8) -> Option<Vec<u8>> {
    let [v0, v1] = id.vid.to_le_bytes();
    let [p0, p1] = id.pid.to_le_bytes();
    Some(match (kind, index) {
        (1, _) => vec![18, 1, 0x10, 0x01, 2, 2, 1, 64, v0, v1, p0, p1, 0x01, 0x00, 1, 2, 3, 1],
        (2, 0) => {
            let mut d = vec![9, 2, 0, 0, 2, 1, 0, 0x80, 50];
            d.extend([9, 4, 0, 0, 1, 2, 2, 1, 0]); // giao diện điều khiển
            d.extend([5, 0x24, 0, 0x10, 0x01]); // CDC header
            d.extend([5, 0x24, 1, 0, 1]); // call management
            d.extend([4, 0x24, 2, 0x02]); // ACM: hỗ trợ line coding và line state
            d.extend([5, 0x24, 6, 0, 1]); // union
            d.extend([7, 5, 0x81, 3, 16, 0, 16]); // interrupt IN
            d.extend([9, 4, 1, 0, 2, 0x0A, 0, 0, 0]); // giao diện dữ liệu
            d.extend([7, 5, 0x82, 2, BULK_PACKET, 0, 0]); // bulk IN
            d.extend([7, 5, 0x02, 2, BULK_PACKET, 0, 0]); // bulk OUT
            d[2] = d.len() as u8;
            d
        }
        (3, 0) => vec![4, 3, 0x09, 0x04],
        (3, 1..=3) => {
            let s = ["FrameLab", &id.product, &id.serial][index as usize - 1];
            let mut d = vec![0, 3];
            d.extend(s.encode_utf16().take(126).flat_map(u16::to_le_bytes));
            d[0] = d.len() as u8;
            d
        }
        _ => return None,
    })
}

fn ret_submit(seq: u32, status: i32, actual: usize, data: &[u8]) -> Vec<u8> {
    let mut r = Vec::with_capacity(48 + data.len());
    for v in [3, seq, 0, 0, 0, status as u32, actual as u32, 0, 0, 0, 0, 0] {
        r.extend(v.to_be_bytes());
    }
    r.extend(data);
    r
}

/// Bản ghi thiết bị trong OP_REP_DEVLIST / OP_REP_IMPORT (312 byte).
fn device_record(id: &Identity) -> Vec<u8> {
    let mut r = vec![0u8; 312];
    let path = b"/framelab/1-1";
    r[..path.len()].copy_from_slice(path);
    r[256..256 + BUS_ID.len()].copy_from_slice(BUS_ID.as_bytes());
    r[288..292].copy_from_slice(&1u32.to_be_bytes()); // bus
    r[292..296].copy_from_slice(&1u32.to_be_bytes()); // device
    r[296..300].copy_from_slice(&2u32.to_be_bytes()); // full speed
    r[300..302].copy_from_slice(&id.vid.to_be_bytes());
    r[302..304].copy_from_slice(&id.pid.to_be_bytes());
    r[304..306].copy_from_slice(&0x0001u16.to_be_bytes());
    r[306..312].copy_from_slice(&[2, 2, 1, 1, 1, 2]);
    r
}

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// Phục vụ trên `listener` (phải là loopback); gọi `on_plug` mỗi lần driver cắm thiết bị.
pub fn serve(listener: TcpListener, id: Identity, on_plug: impl Fn(VirtualPort) + Send + Sync + 'static) {
    let on_plug = Arc::new(on_plug);
    for conn in listener.incoming().flatten() {
        let (id, on_plug) = (id.clone(), on_plug.clone());
        thread::spawn(move || {
            if let Err(e) = handshake(conn, &id, &*on_plug) {
                if e.kind() != io::ErrorKind::UnexpectedEof {
                    println!("          USB/IP: {e}");
                }
            }
        });
    }
}

fn handshake(mut conn: TcpStream, id: &Identity, on_plug: &dyn Fn(VirtualPort)) -> io::Result<()> {
    conn.set_nodelay(true)?;
    let mut head = [0u8; 8];
    conn.read_exact(&mut head)?;
    let reply = |code: u16, status: u32| {
        let mut r = vec![0x01, 0x11];
        r.extend(code.to_be_bytes());
        r.extend(status.to_be_bytes());
        r
    };
    match u16::from_be_bytes([head[2], head[3]]) {
        0x8005 => {
            let mut r = reply(0x0005, 0);
            r.extend(1u32.to_be_bytes());
            r.extend(device_record(id));
            r.extend([2, 2, 1, 0, 0x0A, 0, 0, 0]); // hai giao diện
            conn.write_all(&r)
        }
        0x8003 => {
            let mut bus = [0u8; 32];
            conn.read_exact(&mut bus)?;
            if bus.split(|&b| b == 0).next() != Some(BUS_ID.as_bytes()) {
                return conn.write_all(&reply(0x0003, 1));
            }
            let mut r = reply(0x0003, 0);
            r.extend(device_record(id));
            conn.write_all(&r)?;
            let port = VirtualPort(Arc::new((
                Mutex::new(Inner {
                    host: Some(conn.try_clone()?),
                    line_coding: [0x80, 0x25, 0, 0, 0, 0, 8], // 9600 8N1
                    ..Default::default()
                }),
                Condvar::new(),
            )));
            on_plug(port.clone());
            let result = urb_loop(conn, id, &port);
            let mut st = port.0 .0.lock().unwrap();
            st.closed = true;
            st.host = None;
            port.0 .1.notify_all();
            result
        }
        other => Err(io::Error::other(format!("yêu cầu lạ 0x{other:04X}"))),
    }
}

fn urb_loop(mut conn: TcpStream, id: &Identity, port: &VirtualPort) -> io::Result<()> {
    let (m, cv) = &*port.0;
    let mut h = [0u8; 48];
    loop {
        conn.read_exact(&mut h)?;
        let (command, seq) = (be32(&h, 0), be32(&h, 4));
        match command {
            1 => {
                let (is_in, ep, len) = (be32(&h, 12) == 1, be32(&h, 16), be32(&h, 24) as usize);
                if len > MAX_TRANSFER {
                    return Err(io::Error::other("lượt truyền quá lớn"));
                }
                let mut out = vec![0u8; if is_in { 0 } else { len }];
                conn.read_exact(&mut out)?;
                let mut st = m.lock().unwrap();
                match (ep, is_in) {
                    (0, _) => {
                        let (status, data) = st.control(id, &h[40..48], &out);
                        let actual = if is_in { data.len() } else { out.len() };
                        st.send(&ret_submit(seq, status, actual, if is_in { &data } else { &[] }))?;
                    }
                    (1, true) => st.notify_in.push(seq),
                    (2, true) => {
                        st.bulk_in.push_back((seq, len));
                        st.pump()?;
                    }
                    (2, false) => {
                        st.from_app.extend(&out);
                        st.send(&ret_submit(seq, 0, out.len(), &[]))?;
                        cv.notify_all();
                    }
                    _ => st.send(&ret_submit(seq, STALL, 0, &[]))?,
                }
            }
            2 => {
                let target = be32(&h, 20);
                let mut st = m.lock().unwrap();
                let before = st.bulk_in.len() + st.notify_in.len();
                st.bulk_in.retain(|r| r.0 != target);
                st.notify_in.retain(|s| *s != target);
                let found = before != st.bulk_in.len() + st.notify_in.len();
                let mut r = Vec::with_capacity(48);
                for v in [4, seq, 0, 0, 0, if found { UNLINKED as u32 } else { 0 }, 0, 0, 0, 0, 0, 0] {
                    r.extend(v.to_be_bytes());
                }
                st.send(&r)?;
            }
            _ => return Err(io::Error::other(format!("lệnh lạ {command}"))),
        }
    }
}
