//! Cổng COM ảo: thiết bị USB CDC-ACM phục vụ qua USB/IP cho driver usbip-win2.
//!
//! Windows nạp `usbser.sys` có sẵn, giống thiết bị thật ở chế độ USB CDC.
//! Giao thức: https://docs.kernel.org/usb/usbip_protocol.html

use framelab_core::{tr, ts};
use crate::link::{Control, Hub, Line, LinkEvent, Once, Out, Pacer};
use crate::ports;
use framelab_core::config::{Serial, parse_usb_id};
use framelab_core::{ConnId, LogEvent};
use std::collections::VecDeque;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::process::Command;
use tokio::runtime::Runtime;
use tokio::sync::{Notify, mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep, sleep_until, timeout};

const BUS_ID: &str = "1-1";
const STALL: i32 = -32;
const UNLINKED: i32 = -104;
const MAX_TRANSFER: usize = 1 << 20;
const TX_LIMIT: usize = 16 * 1024;
const BULK_PACKET: u8 = 64;
/// Chờ phần mềm đặt xong thông số rồi mới xét, vì nhiều phần mềm đặt làm vài lượt.
const SETTLE: Duration = Duration::from_millis(300);
/// Thời gian tối đa chờ driver rút thiết bị.
const DETACH_LIMIT: Duration = Duration::from_secs(5);
/// Khi giả lập baud, dữ liệu được giao theo từng phần cỡ này.
const SLICE: Duration = Duration::from_millis(15);

#[derive(Clone)]
struct Identity {
    vid: u16,
    pid: u16,
    product: String,
    serial: String,
}

impl Identity {
    fn of(owner: &str, usb_id: Option<&str>) -> Self {
        // 1209:0001 là mã thử nghiệm của pid.codes, phải thay trước khi phát hành.
        let (vid, pid) = usb_id.and_then(parse_usb_id).unwrap_or((0x1209, 0x0001));
        Self { vid, pid, product: owner.into(), serial: serial_of(owner) }
    }
}

/// Số seri cố định theo tên, để Windows luôn cấp lại đúng số COM cũ.
pub fn serial_of(owner: &str) -> String {
    let hash = owner.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    format!("FL{:010X}", hash & 0xFF_FFFF_FFFF)
}

/// Tên thiết bị trong Windows của cổng ảo thuộc về `owner`.
pub fn instance_of(owner: &str, usb_id: Option<&str>) -> String {
    let id = Identity::of(owner, usb_id);
    format!(r"USB\VID_{:04X}&PID_{:04X}\{}", id.vid, id.pid, id.serial)
}

/// Cổng ảo chạy trên runtime riêng. Khi FrameLab mở hoặc đóng chính cổng ảo của nó như một cổng có
/// sẵn, lời gọi đó chờ Windows, Windows lại chờ cổng ảo; chung runtime thì hai bên khoá nhau.
fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("vport")
            .enable_all()
            .build()
            .expect("không tạo được luồng cho cổng ảo")
    })
}

/// Cắm cổng ảo. Trả về tên cổng được Windows cấp.
pub async fn start(owner: &str, cfg: &Serial, hub: Hub) -> io::Result<(String, JoinHandle<()>, Arc<Notify>)> {
    let id = Identity::of(owner, cfg.usb_id.as_deref());
    let (ready_tx, ready) = oneshot::channel();
    let cfg = cfg.clone();
    let stop = Arc::new(Notify::new());
    let stopped = stop.clone();
    let task = runtime().spawn(async move {
        let listener = match TcpListener::bind("127.0.0.1:0").await {
            Ok(l) => l,
            Err(e) => {
                let _ = ready_tx.send(Err(e));
                return;
            }
        };
        let mut ready = Some(ready_tx);
        let mut once = Once::default();
        loop {
            match attach(&listener, &id).await {
                Ok((host, hub_port)) => {
                    once.clear();
                    let end = Port::new(&cfg, &hub).serve(host, hub_port, &id, &mut ready, &stopped).await;
                    if matches!(end, Ok(true)) {
                        return;
                    }
                    if let Err(e) = end {
                        if ready.is_some() {
                            _ = ready.take().map(|r| r.send(Err(e)));
                            return;
                        }
                        hub.log.send(LogEvent::Error(tr!("Cổng ảo: {e}", "Virtual port: {e}", "虚拟串口：{e}")));
                    }
                }
                // Lần đầu thì báo cho bên gọi, những lần sau thì thử lại.
                Err(e) => match ready.take() {
                    Some(r) => {
                        let _ = r.send(Err(e));
                        return;
                    }
                    None => once.report(&hub.log, tr!("Chưa cắm lại được cổng ảo, sẽ thử lại: {e}", "Virtual port not plugged back in yet, will retry: {e}", "虚拟串口尚未重新插入，将重试：{e}")),
                },
            }
            sleep(Duration::from_millis(cfg.reconnect_ms.max(100))).await;
        }
    });
    match ready.await {
        Ok(Ok(name)) => Ok((name, task, stop)),
        Ok(Err(e)) => Err(e),
        Err(_) => Err(io::Error::other(ts!("tác vụ cổng ảo dừng đột ngột", "the virtual port task stopped unexpectedly", "虚拟串口任务意外停止"))),
    }
}

/// Chương trình điều khiển driver: usbip-win2 nếu có, không thì bản usbip-win cũ dành cho Windows cũ.
pub fn exe() -> PathBuf {
    let new = usbip_win2();
    if new.is_file() { new } else { old_exe().unwrap_or(new) }
}

/// Biến môi trường chỉ để bài test giả làm máy chưa có driver. Chương trình này không bao giờ chạy với quyền quản trị.
pub fn usbip_win2() -> PathBuf {
    std::env::var_os("FRAMELAB_USBIP").map_or_else(|| crate::system::programs().join(r"USBip\usbip.exe"), PathBuf::from)
}

/// usbip-win 0.3.6, nằm cạnh ứng dụng, dành cho Windows quá cũ cho usbip-win2.
pub fn old_tool() -> Option<PathBuf> {
    unsupported()?;
    std::env::current_exe().ok().map(|e| e.with_file_name("driver-old").join("usbip.exe")).filter(|e| e.is_file())
}

/// Chỉ dùng khi driver của nó đã cài.
fn old_exe() -> Option<PathBuf> {
    old_tool().filter(|_| old_driver_installed())
}

pub fn is_old(exe: &std::path::Path) -> bool {
    exe.parent().is_some_and(|d| d.ends_with("driver-old"))
}

pub fn old_driver_installed() -> bool {
    #[cfg(windows)]
    return ["usbip_vhci_ude", "usbip_vhci"].iter().any(|s| windows_registry::LOCAL_MACHINE.open(format!(r"SYSTEM\CurrentControlSet\Services\{s}")).is_ok());
    #[cfg(not(windows))]
    false
}

/// Nhờ driver cắm thiết bị `bus` mà FrameLab đưa ra ở `port`. Trả về số cổng trên hub ảo.
pub async fn plug(port: u16, bus: &str) -> io::Result<String> {
    let port = port.to_string();
    usbip(&attach_args(is_old(&exe()), &port, bus)).await
}

fn attach_args<'a>(old: bool, port: &'a str, bus: &'a str) -> Vec<&'a str> {
    let mut args = vec!["-t", port, "attach", "-t", "-r", "127.0.0.1", "-b", bus];
    if !old {
        // Bản cũ luôn chỉ cắm một lần và không biết tham số này.
        args.push("--once");
    }
    args
}

/// Bản dựng Windows cũ nhất mà bộ cài usbip-win2 nhận (Windows 10 1903). Cũ hơn thì nó thoát với mã 1.
const OLDEST: u32 = 18362;

fn too_old(build: u32) -> Option<String> {
    (build < OLDEST).then(|| tr!(
        "Windows của máy này (bản dựng {build}) quá cũ cho driver cổng COM ảo. Driver usbip-win2 cần Windows 10 phiên bản 1903 (bản dựng 18362) trở lên",
        "Windows on this computer (build {build}) is too old for the virtual COM port driver. The usbip-win2 driver needs Windows 10 version 1903 (build 18362) or later",
        "此电脑的 Windows（内部版本 {build}）过旧，无法使用虚拟串口驱动。usbip-win2 驱动需要 Windows 10 版本 1903（内部版本 18362）或更高版本"
    ))
}

/// Lý do driver không chạy được trên Windows này. Không đọc được số bản dựng thì coi như dùng được.
pub fn unsupported() -> Option<String> {
    #[cfg(windows)]
    {
        let key = windows_registry::LOCAL_MACHINE.open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").ok()?;
        too_old(key.get_string("CurrentBuildNumber").ok()?.parse().ok()?)
    }
    #[cfg(not(windows))]
    None
}

/// Driver đã cài chưa; Err là lý do, kèm cách xử lý. `Unsupported` nghĩa là máy này không bao giờ cài được.
pub fn installed() -> io::Result<()> {
    if !exe().is_file() {
        if old_tool().is_some() {
            return Err(io::Error::new(io::ErrorKind::NotFound, ts!("Windows của máy này cần driver cũ usbip-win. Mở trang “Cổng ảo” của FrameLab để cài", "Windows on this computer needs the older usbip-win driver. Open the “Virtual ports” page in FrameLab to install it", "此电脑的 Windows 需要旧版 usbip-win 驱动。请在 FrameLab 的“虚拟串口”页面安装")));
        }
        if let Some(why) = unsupported() {
            return Err(io::Error::new(io::ErrorKind::Unsupported, tr!("{why}. Trang “Cổng ảo” có cách thay thế", "{why}. The “Virtual ports” page has alternatives", "{why}。“虚拟串口”页提供了替代方法")));
        }
        return Err(io::Error::new(io::ErrorKind::NotFound, ts!("máy này chưa cài driver cổng COM ảo (usbip-win2). Mở trang “Cổng ảo” của FrameLab để cài", "the virtual COM port driver (usbip-win2) is not installed on this computer. Open the “Virtual ports” page in FrameLab to install it", "此电脑尚未安装虚拟串口驱动（usbip-win2）。请在 FrameLab 的“虚拟串口”页面安装")));
    }
    Ok(())
}

pub async fn usbip(args: &[&str]) -> io::Result<String> {
    installed()?;
    let exe = exe();
    let mut command = Command::new(&exe);
    command.args(args).kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let out = command.output().await.map_err(|e| {
        io::Error::new(e.kind(), tr!("Không chạy được {}: {e}", "Could not run {}: {e}", "无法运行 {}：{e}", exe.display()))
    })?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if out.status.success() {
        return Ok(text(&out.stdout));
    }
    Err(io::Error::other(tr!("usbip-win2 báo lỗi: {}", "usbip-win2 reported an error: {}", "usbip-win2 报错：{}", text(&[out.stderr, out.stdout].concat()))))
}

/// Kết quả của `usbip attach`: số cổng trên hub ảo, cần để rút ra.
type HubPort = JoinHandle<io::Result<String>>;

/// Nhờ usbip-win2 cắm thiết bị, và chờ driver kết nối tới `listener`.
async fn attach(listener: &TcpListener, id: &Identity) -> io::Result<(TcpStream, HubPort)> {
    let port = listener.local_addr()?.port();
    let mut hub_port: HubPort = tokio::spawn(plug(port, BUS_ID));
    let import = async {
        loop {
            let (conn, _) = listener.accept().await?;
            // Client lạ trên loopback không được làm hỏng lượt cắm.
            if let Ok(Ok(Some(host))) = timeout(Duration::from_secs(2), handshake(conn, id)).await {
                return Ok::<_, io::Error>(host);
            }
        }
    };
    tokio::pin!(import);
    let result = tokio::select! {
        r = &mut import => return r.map(|host| (host, hub_port)),
        r = &mut hub_port => match r.map_err(io::Error::other)? {
            Err(e) => Err(e),
            // Driver báo xong thì phần bắt tay cũng phải xong ngay.
            Ok(n) => match timeout(Duration::from_secs(2), &mut import).await {
                Ok(host) => return Ok((host?, tokio::spawn(async { Ok(n) }))),
                Err(_) => Err(io::Error::other(ts!("driver USB/IP không kết nối lại", "the USB/IP driver did not reconnect", "USB/IP 驱动未重新连接"))),
            },
        },
        _ = sleep(Duration::from_secs(40)) => Err(io::Error::other(ts!("hết thời gian chờ driver USB/IP", "timed out waiting for the USB/IP driver", "等待 USB/IP 驱动超时"))),
    };
    hub_port.abort();
    result
}

async fn handshake(mut conn: TcpStream, id: &Identity) -> io::Result<Option<TcpStream>> {
    conn.set_nodelay(true)?;
    let mut head = [0u8; 8];
    conn.read_exact(&mut head).await?;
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
            conn.write_all(&r).await?;
            Ok(None)
        }
        0x8003 => {
            let mut bus = [0u8; 32];
            conn.read_exact(&mut bus).await?;
            if bus.split(|&b| b == 0).next() != Some(BUS_ID.as_bytes()) {
                conn.write_all(&reply(0x0003, 1)).await?;
                return Ok(None);
            }
            let mut r = reply(0x0003, 0);
            r.extend(device_record(id));
            conn.write_all(&r).await?;
            Ok(Some(conn))
        }
        _ => Ok(None),
    }
}

/// Tên cổng Windows vừa cấp cho thiết bị.
async fn port_name(id: &Identity) -> io::Result<String> {
    for _ in 0..300 {
        let i = id.clone();
        let found = tokio::task::spawn_blocking(move || ports::find_usb(i.vid, i.pid, Some(&i.serial))).await;
        if let Ok(Ok(name)) = found {
            return Ok(name);
        }
        sleep(Duration::from_millis(100)).await;
    }
    Err(io::Error::other(ts!("đã cắm thiết bị nhưng Windows chưa tạo cổng COM, xem Device Manager", "the device is plugged in but Windows has not created a COM port, see Device Manager", "设备已插入，但 Windows 未创建串口，请查看设备管理器")))
}

/// Windows gỡ cổng sau khi mất kết nối một chút.
pub async fn wait_gone(name: &str) {
    for _ in 0..100 {
        let ports = tokio::task::spawn_blocking(ports::list).await;
        if !matches!(ports, Ok(Ok(p)) if p.iter().any(|p| p.name == name)) {
            return;
        }
        sleep(Duration::from_millis(30)).await;
    }
}

enum Urb {
    Submit { seq: u32, ep: u32, is_in: bool, len: usize, setup: [u8; 8], out: Vec<u8> },
    Unlink { seq: u32, target: u32 },
}

/// Đọc ở tác vụ riêng, vì đọc dở một URB mà bị huỷ thì mất đồng bộ.
async fn read_urbs(mut host: OwnedReadHalf, tx: mpsc::Sender<io::Result<Urb>>) {
    loop {
        let urb = read_urb(&mut host).await;
        let stop = urb.is_err();
        if tx.send(urb).await.is_err() || stop {
            return;
        }
    }
}

async fn read_urb(host: &mut OwnedReadHalf) -> io::Result<Urb> {
    let mut h = [0u8; 48];
    host.read_exact(&mut h).await?;
    let field = |at: usize| u32::from_be_bytes([h[at], h[at + 1], h[at + 2], h[at + 3]]);
    match field(0) {
        1 => {
            let (is_in, len) = (field(12) == 1, field(24) as usize);
            if len > MAX_TRANSFER {
                return Err(io::Error::other(ts!("lượt truyền USB quá lớn", "USB transfer is too large", "USB 传输过大")));
            }
            let mut out = vec![0; if is_in { 0 } else { len }];
            host.read_exact(&mut out).await?;
            Ok(Urb::Submit { seq: field(4), ep: field(16), is_in, len, setup: h[40..48].try_into().unwrap(), out })
        }
        2 => Ok(Urb::Unlink { seq: field(4), target: field(20) }),
        other => Err(io::Error::other(tr!("lệnh USB/IP lạ {other}", "unknown USB/IP command {other}", "未知的 USB/IP 命令 {other}"))),
    }
}

/// Việc chờ báo cho phía FrameLab, giữ đúng thứ tự phần mềm đã làm.
enum Pending {
    Data { seq: u32, bytes: Vec<u8>, ready: Instant },
    Control(Control),
    Ready(Line),
}

/// Một lần cắm.
struct Port<'a> {
    hub: &'a Hub,
    simulate_baud: bool,
    line: Line,
    line_set: bool,
    signals: (bool, bool),
    /// Phần mềm đang mở cổng. `usbser` chỉ xếp lượt đọc khi cổng mở, và huỷ lượt đọc khi đóng;
    /// DTR không dùng được vì nhiều phần mềm không bật.
    app_open: bool,
    pending: VecDeque<Pending>,
    to_app: VecDeque<u8>,
    /// Lượt giao đang chờ đủ thời gian truyền: (thời điểm, số byte).
    due: Option<(Instant, usize)>,
    /// Các lượt đọc bulk đang chờ dữ liệu: (seqnum, độ dài).
    bulk_in: VecDeque<(u32, usize)>,
    /// Lượt đọc vừa trả lời và dữ liệu đã giao trong đó.
    last_in: (u32, Vec<u8>),
    /// Các lượt đọc interrupt; giữ chờ vì chưa gửi thông báo trạng thái nào.
    /// `usbser` chỉ huỷ chúng khi phần mềm đóng cổng.
    notify_in: Vec<u32>,
    settle: Option<Instant>,
    /// Phần cần ghi cho driver.
    reply: Vec<u8>,
}

impl<'a> Port<'a> {
    fn new(cfg: &Serial, hub: &'a Hub) -> Self {
        Self {
            hub,
            simulate_baud: cfg.simulate_baud,
            line: Line::of(cfg),
            line_set: false,
            signals: (false, false),
            app_open: false,
            pending: VecDeque::new(),
            to_app: VecDeque::new(),
            due: None,
            bulk_in: VecDeque::new(),
            last_in: (0, Vec::new()),
            notify_in: Vec::new(),
            settle: None,
            reply: Vec::new(),
        }
    }

    /// Trả về true khi được yêu cầu dừng hẳn.
    async fn serve(
        mut self,
        host: TcpStream,
        hub_port: HubPort,
        id: &Identity,
        ready: &mut Option<oneshot::Sender<io::Result<String>>>,
        stop: &Notify,
    ) -> io::Result<bool> {
        let (r, mut w) = host.into_split();
        let (urb_tx, mut urbs) = mpsc::channel(64);
        let mut reader = tokio::task::JoinSet::new(); // bị huỷ khi hàm này kết thúc
        reader.spawn(read_urbs(r, urb_tx));
        let mut find = Box::pin(port_name(id));
        let mut open: Option<(ConnId, mpsc::Receiver<Out>)> = None;
        let mut closing: Option<Instant> = None;
        let mut hub_port = Some(hub_port);
        let mut stopping = false;
        let mut received = Pacer(Instant::now());

        let result = loop {
            let now = Instant::now();
            if (stopping || closing.is_some_and(|t| now >= t || self.to_app.is_empty()))
                && let Some(n) = hub_port.take()
            {
                // Rút qua driver và vẫn phục vụ tới khi nó ngắt: nó còn phải huỷ các lượt đọc dở.
                // Cắt ngang thì phần mềm đang đọc có thể bị treo và driver kẹt một lúc.
                let linger = if stopping { Duration::ZERO } else { Duration::from_millis(100) };
                tokio::spawn(async move {
                    sleep(linger).await; // cho phần mềm đọc nốt
                    if let Ok(Ok(n)) = n.await {
                        let _ = usbip(&["detach", "-p", &n]).await;
                    }
                });
                closing = Some(now + DETACH_LIMIT);
            } else if hub_port.is_none() && closing.is_some_and(|t| now >= t) {
                break Ok(());
            }
            if self.settle.is_some_and(|t| now >= t) {
                self.settle = None;
                if self.app_open {
                    self.pending.push_back(Pending::Ready(self.line));
                }
            }
            self.deliver(now);
            if !self.reply.is_empty() {
                let bytes = std::mem::take(&mut self.reply);
                if write(&mut w, &bytes).await.is_err() {
                    break Ok(());
                }
            }
            let front = self.pending.front().map(|p| match p {
                Pending::Data { ready, .. } => *ready,
                _ => now,
            });
            // Đang rút thì không báo gì thêm, để không chờ bên nhận.
            let can_report = hub_port.is_some() && open.is_some() && front.is_some_and(|t| t <= now);
            let wake = [front.filter(|t| *t > now && hub_port.is_some()), self.due.map(|d| d.0), self.settle, closing];
            let wake = wake.into_iter().flatten().min();
            let id_open = open.as_ref().map(|o| o.0);
            let room = closing.is_none() && self.to_app.len() < TX_LIMIT;

            tokio::select! {
                urb = urbs.recv() => match urb {
                    Some(Ok(urb)) => self.urb(urb, id, &mut received),
                    Some(Err(e)) if e.kind() == io::ErrorKind::Other => break Err(e),
                    _ => break Ok(()), // driver đã rút thiết bị
                },
                permit = self.hub.events.reserve(), if can_report => {
                    let (Ok(permit), Some(conn)) = (permit, id_open) else { break Ok(()) };
                    match self.pending.pop_front() {
                        Some(Pending::Data { seq, bytes, .. }) => {
                            // Trả lời driver sau khi đã giao, nên bên nhận chậm thì phần mềm phải chờ.
                            self.ret(seq, 0, bytes.len(), &[]);
                            permit.send(LinkEvent::Data(conn, bytes));
                        }
                        Some(Pending::Control(c)) => permit.send(LinkEvent::Control(c)),
                        Some(Pending::Ready(l)) => permit.send(LinkEvent::Ready(l)),
                        None => {}
                    }
                },
                out = async { open.as_mut().unwrap().1.recv().await }, if open.is_some() && room => match out {
                    // Chưa ai mở cổng thì dữ liệu mất, như trên dây thật.
                    Some(Out::Data(b)) if self.app_open => self.to_app.extend(b),
                    Some(_) => {}
                    None => closing = Some(now + Duration::from_secs(1)),
                },
                name = &mut find, if open.is_none() => match name {
                    Ok(name) => {
                        let (conn, c, queue) = self.hub.conn(name.clone(), true);
                        self.hub.send(LinkEvent::Opened(conn, c)).await;
                        open = Some((conn, queue));
                        _ = ready.take().map(|r| r.send(Ok(name)));
                    }
                    Err(e) => break Err(e),
                },
                _ = stop.notified(), if !stopping => stopping = true,
                _ = sleep_until(wake.unwrap_or(now)), if wake.is_some() => {}
            }
        };
        if let Some((conn, _)) = open {
            self.hub.send(LinkEvent::Closed(conn)).await;
        }
        result.map(|()| stopping)
    }

    fn set_open(&mut self, open: bool) {
        self.app_open = open;
        if open && self.line_set {
            self.pending.push_back(Pending::Control(Control::Line(self.line)));
        }
        self.to_app.clear(); // không giao dữ liệu cũ cho phiên mới
        self.due = None;
        self.settle = Some(Instant::now() + SETTLE);
    }

    fn cost(&self, bytes: usize) -> Duration {
        if self.simulate_baud { self.line.duration(bytes) } else { Duration::ZERO }
    }

    fn ret(&mut self, seq: u32, status: i32, actual: usize, data: &[u8]) {
        for v in [3, seq, 0, 0, 0, status as u32, actual as u32, 0, 0, 0, 0, 0] {
            self.reply.extend(v.to_be_bytes());
        }
        self.reply.extend(data);
    }

    /// Giao dữ liệu cho các lượt đọc đang chờ của phần mềm.
    fn deliver(&mut self, now: Instant) {
        let mut base = now;
        while !self.to_app.is_empty() {
            let mut allowed = self.to_app.len();
            if self.simulate_baud {
                let (at, n) = *self.due.get_or_insert_with(|| {
                    let per_slice = SLICE.as_nanos() / self.line.duration(1).as_nanos().max(1);
                    let n = (per_slice as usize).clamp(1, self.to_app.len());
                    (base + self.line.duration(n), n)
                });
                if now < at {
                    return;
                }
                (allowed, base) = (n, at);
            }
            let Some((seq, len)) = self.bulk_in.pop_front() else { return };
            let n = len.min(allowed).min(self.to_app.len());
            let data: Vec<u8> = self.to_app.drain(..n).collect();
            self.ret(seq, 0, n, &data);
            self.last_in = (seq, data);
            self.due = self.due.map(|(at, all)| (at, all - n)).filter(|d| d.1 > 0);
        }
        self.due = None;
    }

    fn urb(&mut self, urb: Urb, id: &Identity, received: &mut Pacer) {
        match urb {
            Urb::Submit { seq, ep: 0, is_in, setup, out, .. } => {
                let (status, data) = self.control(id, &setup, &out);
                let actual = if is_in { data.len() } else { out.len() };
                self.ret(seq, status, actual, if is_in { &data } else { &[] });
            }
            Urb::Submit { seq, ep: 1, is_in: true, .. } => self.notify_in.push(seq),
            Urb::Submit { seq, ep: 2, is_in: true, len, .. } => {
                self.bulk_in.push_back((seq, len));
                if !self.app_open {
                    self.set_open(true);
                }
            }
            Urb::Submit { seq, ep: 2, out, .. } => {
                let cost = self.cost(out.len());
                self.pending.push_back(Pending::Data { seq, bytes: out, ready: received.add(cost) });
            }
            Urb::Submit { seq, .. } => self.ret(seq, STALL, 0, &[]),
            Urb::Unlink { seq, target } => {
                let count = |p: &Self| p.bulk_in.len() + p.notify_in.len() + p.pending.len();
                let before = count(self);
                self.bulk_in.retain(|r| r.0 != target);
                if self.app_open && target == self.last_in.0 {
                    // Phần mềm đọc chậm thì bộ đệm của `usbser` đầy và nó huỷ lượt đọc. Lệnh huỷ và câu
                    // trả lời đi ngược chiều nhau, nên driver bỏ mất phần vừa giao: giao lại ở lượt sau.
                    for b in std::mem::take(&mut self.last_in.1).into_iter().rev() {
                        self.to_app.push_front(b);
                    }
                }
                if self.notify_in.contains(&target) {
                    self.notify_in.retain(|s| *s != target);
                    self.set_open(false);
                }
                self.pending.retain(|p| !matches!(p, Pending::Data { seq, .. } if *seq == target));
                let status = if count(self) != before { UNLINKED as u32 } else { 0 };
                for v in [4, seq, 0, 0, 0, status, 0, 0, 0, 0, 0, 0] {
                    self.reply.extend(v.to_be_bytes());
                }
            }
        }
    }

    /// Trả về (trạng thái, dữ liệu) cho lệnh trên endpoint 0.
    fn control(&mut self, id: &Identity, setup: &[u8; 8], out: &[u8]) -> (i32, Vec<u8>) {
        let value = u16::from_le_bytes([setup[2], setup[3]]);
        let length = u16::from_le_bytes([setup[6], setup[7]]) as usize;
        let mut data = match (setup[0], setup[1]) {
            (0x80, 0x06) => match descriptor(id, (value >> 8) as u8, value as u8) {
                Some(d) => d,
                None => return (STALL, vec![]),
            },
            (0x80..=0x82, 0x00) => vec![0, 0], // GET_STATUS
            (0x80, 0x08) => vec![1],                  // GET_CONFIGURATION
            (0x81, 0x0A) => vec![0],                  // GET_INTERFACE
            (0x00..=0x02, 0x01 | 0x03 | 0x05 | 0x09 | 0x0B) => vec![],
            (0x21, 0x20) => {
                let &[b0, b1, b2, b3, stop, parity, data_bits] = out else { return (STALL, vec![]) };
                let line = Line { baud: u32::from_le_bytes([b0, b1, b2, b3]), data_bits, parity, stop };
                self.line = line;
                self.line_set = true;
                // Windows cũng tự đặt 9600 khi chưa ai mở cổng; thiết bị ở đầu kia không được đổi theo.
                if self.app_open {
                    self.pending.push_back(Pending::Control(Control::Line(line)));
                }
                self.settle = Some(Instant::now() + SETTLE);
                vec![]
            }
            (0xA1, 0x21) => {
                let l = self.line;
                [&l.baud.to_le_bytes()[..], &[l.stop, l.parity, l.data_bits]].concat()
            }
            (0x21, 0x22) => {
                let signals = (value & 1 != 0, value & 2 != 0);
                if signals != self.signals {
                    self.signals = signals;
                    self.pending.push_back(Pending::Control(Control::Signals(signals.0, signals.1)));
                }
                vec![]
            }
            (0x21, 0x23) => vec![], // SEND_BREAK
            _ => return (STALL, vec![]),
        };
        data.truncate(length);
        (0, data)
    }
}

async fn write(w: &mut OwnedWriteHalf, bytes: &[u8]) -> io::Result<()> {
    w.write_all(bytes).await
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

#[cfg(test)]
mod windows_version {
    use super::{attach_args, is_old, too_old};

    #[test]
    fn the_older_tool_gets_only_arguments_it_knows() {
        assert!(is_old(r"C:\FrameLab\driver-old\usbip.exe".as_ref()) && !is_old(r"C:\Program Files\USBip\usbip.exe".as_ref()));
        assert_eq!(attach_args(true, "9", "1-4"), ["-t", "9", "attach", "-t", "-r", "127.0.0.1", "-b", "1-4"]);
        assert_eq!(attach_args(false, "9", "1-4").last(), Some(&"--once"));
    }


    #[test]
    fn driver_needs_windows_10_1903() {
        for old in [14393, 17763] {
            assert!(too_old(old).unwrap().contains(&old.to_string()));
        }
        for good in [18362, 19045, 26100] {
            assert_eq!(too_old(good), None);
        }
    }
}
