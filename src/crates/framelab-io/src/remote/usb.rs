//! Dùng cả thiết bị USB ở máy khác: luồng USB/IP của usbipd-win đi qua phiên P2P tới usbip-win2.
//!
//! Bên chia sẻ tự xin thiết bị từ usbipd-win rồi mới trả lời, nên bên dùng biết rõ lý do bị từ chối
//! trước khi gọi driver. Sau câu trả lời, luồng chỉ còn là byte USB/IP thô; bên dùng đọc nó để chặn thiết bị
//! giả dạng, xem `usbguard`.

use super::agent::Shares;
use super::client::Client;
use super::usbguard::{Blocked, Guard};
use super::*;
use crate::LogSink;
use crate::link::Once;
use crate::usbipd::{Risk, Usbipd, is_bus, seen_by_windows};
use crate::vport::{self, usbip};
use framelab_core::LogEvent;
use iroh::endpoint::Connection;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

/// Tách thiết bị khỏi driver của Windows có thể mất vài giây.
const CLAIM_TIME: Duration = Duration::from_secs(30);
const RETRY: Duration = Duration::from_secs(1);
const DETACH_TIME: Duration = Duration::from_secs(5);
/// OP_REQ_IMPORT, rồi 32 byte busid.
const IMPORT: [u8; 8] = [0x01, 0x11, 0x80, 0x03, 0, 0, 0, 0];
/// OP_REP_IMPORT: 8 byte đầu và mô tả thiết bị.
const IMPORTED: usize = 8 + 312;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharedUsb {
    pub name: String,
    /// Tên thiết bị trong Windows, xem `framelab-agent usb`.
    pub instance: String,
}

/// Máy đang giữ thiết bị.
struct Holder {
    name: String,
    conn: Connection,
    asking: Vec<String>,
}

/// Một thiết bị USB được chia sẻ. Mỗi lúc chỉ một máy giữ được.
pub(super) struct Lent {
    pub shared: SharedUsb,
    holder: Mutex<Option<Holder>>,
}

struct Held<'a>(&'a Lent);

impl Drop for Held<'_> {
    fn drop(&mut self) {
        *self.0.holder.lock().unwrap() = None;
    }
}

impl Lent {
    pub fn new(shared: SharedUsb) -> Self {
        Self { shared, holder: Mutex::default() }
    }

    pub fn status(&self) -> super::agent::DeviceStatus {
        let holder = self.holder.lock().unwrap();
        let name = holder.as_ref().map(|h| h.name.clone());
        super::agent::DeviceStatus {
            name: self.shared.name.clone(),
            open: name.is_some(),
            users: name.iter().cloned().collect(),
            controller: name,
            asking: holder.as_ref().map(|h| h.asking.clone()).unwrap_or_default(),
            usb: true,
        }
    }

    fn take(&self, name: &str, conn: &Connection) -> Option<Held<'_>> {
        let mut holder = self.holder.lock().unwrap();
        if holder.is_some() {
            return None;
        }
        *holder = Some(Holder { name: name.into(), conn: conn.clone(), asking: vec![] });
        Some(Held(self))
    }

    /// Báo cho máy đang giữ là có người cần.
    pub async fn ask(&self, name: &str) {
        let (conn, asking) = {
            let mut holder = self.holder.lock().unwrap();
            let Some(h) = holder.as_mut() else { return };
            if !h.asking.iter().any(|a| a == name) {
                h.asking.push(name.into());
            }
            (h.conn.clone(), h.asking.clone())
        };
        let send = async {
            let mut tx = conn.open_uni().await.map_err(io::Error::other)?;
            write_frame(&mut tx, &Frame::message(&asking)).await?;
            tx.finish().map_err(io::Error::other)
        };
        let _ = timeout(Duration::from_secs(5), send).await;
    }
}

/// Phía chia sẻ: giữ thiết bị cho một máy tới khi một bên ngắt.
pub(super) async fn lend(usb: &Lent, usbipd: &Usbipd, log: &LogSink, name: &str, conn: &Connection, tx: &mut SendStream, rx: &mut RecvStream) {
    let place = &usb.shared.name;
    let refused = |why| Frame::message(&Reply::Refused { why });
    let Some(_held) = usb.take(name, conn) else {
        let _ = write_frame(tx, &refused(Refusal::InUse)).await;
        return;
    };
    let claimed = tokio::select! {
        r = timeout(CLAIM_TIME, claim(usbipd, &usb.shared.instance)) => r.unwrap_or_else(|e| Err((Refusal::UsbNotReady, e.to_string()))),
        _ = conn.closed() => return,
    };
    let (mut device, bus, answer) = match claimed {
        Ok(c) => c,
        Err((why, detail)) => {
            log.send(LogEvent::Error(tr!("{name} chưa dùng được {place}: {detail}", "{name} could not use {place}: {detail}", "{name} 无法使用 {place}：{detail}")));
            let _ = write_frame(tx, &refused(why)).await;
            return;
        }
    };
    let opened = async {
        write_frame(tx, &Frame::message(&Reply::Usb { bus })).await?;
        write_frame(tx, &Frame::Data(answer)).await
    };
    if opened.await.is_err() {
        return;
    }
    log.send(LogEvent::Connected(format!("{name} → {place} (USB)")));
    splice(&mut device, tx, rx).await;
    log.send(LogEvent::Disconnected(format!("{name} → {place} (USB)")));
}

/// Xin thiết bị từ usbipd-win. Trả về kết nối, busid và nguyên câu trả lời.
async fn claim(usbipd: &Usbipd, instance: &str) -> Result<(TcpStream, String, Vec<u8>), (Refusal, String)> {
    let not_ready = |e: io::Error| (Refusal::UsbNotReady, e.to_string());
    let found = usbipd.devices().await.map_err(not_ready)?.into_iter().find(|d| d.instance.eq_ignore_ascii_case(instance));
    let Some(d) = found else {
        return Err((Refusal::Unplugged, ts!("thiết bị không cắm", "the device is not plugged in", "设备未插入").into()));
    };
    if !d.bound {
        return Err((Refusal::UsbNotReady, tr!("chưa cho phép chia sẻ, chạy bằng quyền quản trị: usbipd bind --busid {}", "sharing is not allowed yet, run as administrator: usbipd bind --busid {}", "尚未允许共享，请以管理员身份运行：usbipd bind --busid {}", d.bus)));
    }
    let ask = async {
        let mut tcp = TcpStream::connect(("127.0.0.1", usbipd.port)).await?;
        tcp.set_nodelay(true)?;
        let mut request = IMPORT.to_vec();
        request.extend(d.bus.bytes().chain(std::iter::repeat(0)).take(32));
        tcp.write_all(&request).await?;
        let mut answer = vec![0; IMPORTED];
        tcp.read_exact(&mut answer[..8]).await?;
        if answer[4..8] != [0; 4] {
            return Ok(None);
        }
        tcp.read_exact(&mut answer[8..]).await?;
        Ok(Some((tcp, answer)))
    };
    match ask.await.map_err(not_ready)? {
        Some((tcp, answer)) => Ok((tcp, d.bus, answer)),
        None => Err((Refusal::InUse, ts!("usbipd-win từ chối, thiết bị có thể đang được dùng", "usbipd-win refused, the device may be in use", "usbipd-win 拒绝，设备可能正在使用").into())),
    }
}

/// Chuyển tiếp tới khi một phía đóng.
async fn splice(tcp: &mut TcpStream, tx: &mut SendStream, rx: &mut RecvStream) {
    let (mut r, mut w) = tcp.split();
    tokio::select! {
        _ = tokio::io::copy(&mut r, tx) => {}
        _ = tokio::io::copy(rx, &mut w) => {}
    }
    let _ = tx.finish();
}

/// Tình trạng một thiết bị USB ở máy khác mà máy này đang dùng hoặc đang chờ.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsbStatus {
    /// Khoá của máy kia.
    pub machine: String,
    pub device: String,
    /// Đã hiện trong Windows.
    pub plugged: bool,
    pub direct: Option<bool>,
    pub latency_ms: Option<f64>,
    /// Trễ quá mức trong nhiều giây.
    pub slow: bool,
    /// Lý do chưa dùng được, vẫn đang thử lại.
    pub problem: Option<String>,
    /// Máy khác đang giữ.
    pub in_use: bool,
    /// Những máy xin dùng thiết bị mà máy này đang giữ.
    pub asking: Vec<String>,
    /// Đã rút ra vì thuộc những loại này, và đang chờ người dùng đồng ý.
    pub needs: Vec<Risk>,
}

pub(super) struct Plug {
    status: Arc<Mutex<UsbStatus>>,
    agreed: Arc<Notify>,
    stop: watch::Sender<bool>,
    task: JoinHandle<()>,
}

/// Thiết bị đã nhận từ máy kia, chưa cắm vào Windows.
pub(super) struct Borrowed {
    pub conn: Connection,
    pub tx: SendStream,
    pub rx: RecvStream,
    pub bus: String,
    pub answer: Vec<u8>,
}

impl Client {
    /// Xin thiết bị từ máy kia. Err thứ hai là lý do do máy đó nói.
    pub(super) async fn borrow_usb(&self, id: &str, device: &str) -> Result<Borrowed, (Option<Refusal>, String)> {
        let failed = |e: io::Error| (None, e.to_string());
        let m = self.machine(id).map_err(failed)?;
        let (conn, tx, mut rx) = self.request(m.addr, &m.relay, &Request::Usb { device: device.into(), ask: false }).await.map_err(failed)?;
        let read = async {
            match read_message(&mut rx).await? {
                Reply::Usb { bus } if is_bus(&bus) => match read_frame(&mut rx, IMPORTED).await? {
                    Frame::Data(answer) if answer.len() == IMPORTED => Ok(Ok((bus, answer))),
                    _ => Ok(Err(Refusal::Other)),
                },
                Reply::Refused { why } => Ok(Err(why)),
                _ => Ok(Err(Refusal::Other)),
            }
        };
        let answer: io::Result<_> = timeout(CLAIM_TIME + Duration::from_secs(10), read).await.unwrap_or_else(|e| Err(e.into()));
        let (bus, answer) = answer.map_err(failed)?.map_err(|why| {
            conn.close(0u32.into(), b"");
            (Some(why), why.text().into())
        })?;
        Ok(Borrowed { conn, tx, rx, bus, answer })
    }

    /// Xin máy đang giữ nhường thiết bị.
    pub async fn ask_usb(&self, id: &str, device: &str) -> Result<(), String> {
        let m = self.machine(id).map_err(|e| e.to_string())?;
        let (conn, _tx, mut rx) = self.request(m.addr, &m.relay, &Request::Usb { device: device.into(), ask: true }).await.map_err(|e| e.to_string())?;
        let answer = timeout(Duration::from_secs(20), read_message(&mut rx)).await;
        conn.close(0u32.into(), b"");
        match answer.map_err(|e| e.to_string())?.map_err(|e| e.to_string())? {
            Reply::Refused { why: Refusal::InUse } => Ok(()),
            Reply::Refused { why } => Err(why.text().into()),
            _ => Err(Refusal::Other.text().into()),
        }
    }

    /// Cắm thiết bị vào Windows của máy này và giữ, tự cắm lại khi mất, tới khi gọi `unplug_usb`.
    pub fn plug_usb(self: &Arc<Self>, machine: &str, device: &str, log: LogSink) -> io::Result<()> {
        self.machine(machine)?;
        // Windows quá cũ thì thử lại bao nhiêu lần cũng vô ích, và mỗi lần lại lấy mất thiết bị của máy kia.
        if vport::installed().is_err_and(|e| e.kind() == io::ErrorKind::Unsupported) {
            return Err(io::Error::new(io::ErrorKind::Unsupported, ts!(
                "Windows của máy này quá cũ để nhận cả thiết bị USB, cần Windows 10 phiên bản 1903 trở lên. com0com cũng không thay được. Nếu thiết bị có cổng COM, nhờ máy kia chia sẻ cổng COM đó thay cho thiết bị USB",
                "Windows on this computer is too old to receive a whole USB device; Windows 10 version 1903 or later is needed. com0com cannot replace it. If the device has a COM port, ask the other machine to share that COM port instead of the USB device",
                "此电脑的 Windows 过旧，无法接收整个 USB 设备，需要 Windows 10 版本 1903 或更高版本。com0com 也无法替代。如果设备有串口，请让对方共享该串口，而不是 USB 设备"
            )));
        }
        let key = (machine.to_string(), device.to_string());
        {
            let mut plugs = self.plugs.lock().unwrap();
            if plugs.contains_key(&key) {
                return Ok(());
            }
            let status = Arc::new(Mutex::new(UsbStatus { machine: key.0.clone(), device: key.1.clone(), ..Default::default() }));
            let (stop, stopped) = watch::channel(false);
            let agreed = Arc::new(Notify::new());
            let task = tokio::spawn(run(self.clone(), key.clone(), status.clone(), agreed.clone(), stopped, log));
            plugs.insert(key.clone(), Plug { status, agreed, stop, task });
        }
        self.agree_usb(&key, Default::default())?;
        self.remember_usb(key, true)
    }

    /// Đồng ý cho thiết bị đang chờ là bàn phím, chuột, ổ đĩa hoặc mạng, rồi cắm lại.
    pub fn agree_to_usb(&self, machine: &str, device: &str) -> io::Result<()> {
        let key = (machine.to_string(), device.to_string());
        let found = self.plugs.lock().unwrap().get(&key).map(|p| (p.status.lock().unwrap().needs.clone(), p.agreed.clone()));
        let Some((needs, agreed)) = found else { return Ok(()) };
        self.agree_usb(&key, needs.into_iter().collect())?;
        agreed.notify_one();
        Ok(())
    }

    /// Rút và chờ Windows gỡ xong.
    pub async fn unplug_usb(&self, machine: &str, device: &str) -> io::Result<()> {
        let key = (machine.to_string(), device.to_string());
        let plug = self.plugs.lock().unwrap().remove(&key);
        if let Some(p) = plug {
            p.end().await;
        }
        self.remember_usb(key, false)
    }

    /// Rút hết nhưng vẫn nhớ, để lần mở sau cắm lại.
    pub async fn close_usb(&self) {
        let plugs = std::mem::take(&mut *self.plugs.lock().unwrap());
        for p in plugs.into_values() {
            p.end().await;
        }
    }

    pub fn usb_status(&self) -> Vec<UsbStatus> {
        self.plugs.lock().unwrap().values().map(|p| p.status.lock().unwrap().clone()).collect()
    }
}

impl Plug {
    async fn end(mut self) {
        let _ = self.stop.send(true);
        if timeout(DETACH_TIME * 3, &mut self.task).await.is_err() {
            self.task.abort();
        }
    }
}

async fn run(client: Arc<Client>, key: (String, String), status: Arc<Mutex<UsbStatus>>, agreed: Arc<Notify>, mut stop: watch::Receiver<bool>, log: LogSink) {
    let (machine, device) = &key;
    let mut once = Once::default();
    let blank = status.lock().unwrap().clone();
    loop {
        let borrowed = tokio::select! {
            // Chưa có driver thì đừng mượn, để máy kia còn dùng thiết bị.
            b = async {
                vport::installed().map_err(|e| (None, e.to_string()))?;
                client.borrow_usb(machine, device).await
            } => b,
            _ = stop.wait_for(|s| *s) => return,
        };
        let end = match borrowed {
            Ok(b) => {
                once.clear();
                let conn = b.conn.clone();
                let guard = Guard::new(client.usb_kinds(&key));
                let end = plugged(b, device, &guard, &status, &mut stop, &log).await;
                conn.close(0u32.into(), b"");
                let end = match end.map_err(io::Error::downcast::<Blocked>) {
                    Err(Ok(Blocked(kinds))) => {
                        log.send(LogEvent::Error(tr!("Đã rút {device}: thiết bị này là loại cần bạn đồng ý. Trả lời ở trang Từ xa", "{device} was unplugged: this kind of device needs your approval. Answer on the Remote page", "已拔出 {device}：此类设备需要您同意。请在“远程”页面答复")));
                        *status.lock().unwrap() = UsbStatus { needs: kinds.into_iter().collect(), ..blank.clone() };
                        tokio::select! {
                            _ = agreed.notified() => {}
                            _ = stop.wait_for(|s| *s) => return,
                        }
                        *status.lock().unwrap() = blank.clone();
                        continue;
                    }
                    Err(Err(e)) => Err(e),
                    Ok(()) => Ok(()),
                };
                end.map_err(|e| (None, e.to_string()))
            }
            Err(e) => Err(e),
        };
        *status.lock().unwrap() = match end {
            Ok(()) => blank.clone(),
            Err((why, text)) => {
                once.report(&log, tr!("Chưa dùng được {device}, sẽ thử lại: {text}", "{device} is not available yet, will retry: {text}", "{device} 暂不可用，将重试：{text}"));
                UsbStatus { problem: Some(text), in_use: why == Some(Refusal::InUse), ..blank.clone() }
            }
        };
        tokio::select! {
            _ = sleep(RETRY) => {}
            _ = stop.wait_for(|s| *s) => return,
        }
    }
}

async fn plugged(b: Borrowed, device: &str, guard: &Guard, status: &Mutex<UsbStatus>, stop: &mut watch::Receiver<bool>, log: &LogSink) -> io::Result<()> {
    let Borrowed { conn, mut tx, mut rx, bus, answer } = b;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let wanted = bus.clone();
    let port = listener.local_addr()?.port();
    let mut driver = tokio::spawn(async move { vport::plug(port, &wanted).await });
    let hello = async {
        loop {
            let (mut tcp, _) = listener.accept().await?;
            // Kết nối lạ trên loopback không được làm hỏng lượt cắm.
            if matches!(timeout(Duration::from_secs(2), answered(&mut tcp, &bus, &answer)).await, Ok(Ok(()))) {
                return Ok::<_, io::Error>(tcp);
            }
        }
    };
    let mut tcp = tokio::select! {
        t = hello => t?,
        r = &mut driver => return Err(r.map_err(io::Error::other)?.err().unwrap_or_else(silent)),
        _ = sleep(Duration::from_secs(20)) => { driver.abort(); return Err(silent()) }
    };
    drop(listener);

    let watch = async {
        let mut pace = pace::Pace::new(pace::USB_MS);
        loop {
            tokio::select! {
                Ok(mut s) = conn.accept_uni() => {
                    if let Ok(names) = read_message::<Vec<String>>(&mut s).await {
                        let names: Vec<_> = names.iter().take(20).map(|n| clean_name(n)).collect();
                        log.send(LogEvent::Note(tr!("{} xin dùng {device}. Bấm Rút để nhường", "{} asks for {device}. Click Unplug to hand it over", "{} 请求使用 {device}。点击“拔出”即可让出", names.join(", "))));
                        status.lock().unwrap().asking = names;
                    }
                }
                _ = sleep(Duration::from_millis(500)) => {
                    if let Some(m) = pace.measure(&conn, device, log) {
                        let mut s = status.lock().unwrap();
                        (s.direct, s.latency_ms, s.slow) = (Some(m.direct), Some(m.ms), m.slow);
                    }
                }
            }
        }
    };
    let attached = async {
        let hub_port = match (&mut driver).await.map_err(io::Error::other)? {
            Ok(n) => n,
            Err(e) => return Err::<(), io::Error>(e),
        };
        {
            let mut s = status.lock().unwrap();
            (s.plugged, s.problem) = (true, None);
        }
        log.send(LogEvent::Connected(format!("{device} (USB)")));
        let _ = stop.wait_for(|s| *s).await;
        // Rút qua driver trong lúc vẫn chuyển tiếp, để phần mềm đang dùng nhận lỗi thay vì bị treo.
        let _ = timeout(DETACH_TIME, usbip(&["detach", "-p", &hub_port])).await;
        sleep(DETACH_TIME).await;
        Ok(())
    };
    // Lớp thứ hai: có thiết bị chỉ lộ loại của nó khi Windows chọn driver theo VID và PID.
    let windows = async {
        for tick in 0u32.. {
            sleep(Duration::from_secs(if tick < 30 { 1 } else { 15 })).await;
            guard.check(guard.ids().into_iter().flat_map(|(vid, pid)| seen_by_windows(vid, pid)))?;
        }
        Ok(())
    };
    let end = tokio::select! {
        r = guard.carry(tcp.split(), (&mut rx, &mut tx)) => r,
        r = windows => r,
        r = attached => r,
        _ = watch => Ok(()),
    };
    let _ = tx.finish();
    // Driver tự gỡ thiết bị khi TCP đóng.
    drop(tcp);
    let was = std::mem::take(&mut status.lock().unwrap().plugged);
    if was {
        log.send(LogEvent::Disconnected(format!("{device} (USB)")));
    } else if !driver.is_finished() {
        // Mất kết nối trong lúc cắm: chờ lệnh cắm xong để không chồng lên lần sau.
        if let (Ok(()), Ok(Ok(Err(e)))) = (&end, timeout(Duration::from_secs(20), driver).await) {
            return Err(e);
        }
    }
    end
}

fn silent() -> io::Error {
    io::Error::other(ts!("driver USB/IP không kết nối lại", "the USB/IP driver did not reconnect", "USB/IP 驱动未重新连接"))
}

/// Trả lời driver bằng câu trả lời đã nhận từ máy kia.
async fn answered(tcp: &mut TcpStream, bus: &str, answer: &[u8]) -> io::Result<()> {
    tcp.set_nodelay(true)?;
    let mut request = [0; 40];
    tcp.read_exact(&mut request).await?;
    if request[..8] != IMPORT || request[8..].split(|b| *b == 0).next() != Some(bus.as_bytes()) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    tcp.write_all(answer).await
}

/// Danh sách USB được chia sẻ, theo tên.
pub(super) fn shares(usb: Vec<SharedUsb>) -> Shares {
    usb.into_iter().map(|u| (u.name.clone(), Lent::new(u))).collect()
}
