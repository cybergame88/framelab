//! Giả lập máy quét Newland EM27 qua TCP, cổng serial có sẵn, hoặc cổng COM ảo.
mod ucs;
mod usb;

use std::io::{self, BufRead, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use ucs::{Action, Decoder, Item, Scanner};

const USAGE: &str = "em27-sim [--tcp 127.0.0.1:9027] [--serial COM3 [--baud 9600]]
         [--virtual on [--usb-id 1209:0001]]
         [--data <mã>] [--delay <ms>] [--repeat <ms>]

--virtual tạo cổng COM ảo (cần cài usbip-win2)
--usb-id  VID:PID của cổng ảo; đặt 1EAB:1D06 để phần mềm nhận ra như EM27 thật
--data    dữ liệu trả về khi máy quét được bật (SCNENA1)
--delay   thời gian từ lúc bật tới lúc đọc được mã (mặc định 200)
--repeat  đọc lại mã theo chu kỳ khi còn bật (mặc định: đọc một lần)

Lệnh khi đang chạy: set <mã> | scan | status | restart | quit";

struct State {
    scanner: Scanner,
    data: String,
    clients: Vec<(u64, String, Box<dyn Write + Send>)>,
    next_id: u64,
    /// Tăng mỗi lần bật/tắt, để huỷ lượt đọc đang chờ.
    generation: u64,
    delay: Duration,
    repeat: Option<Duration>,
    started: Instant,
}
type Shared = Arc<Mutex<State>>;

impl State {
    fn log(&self, dir: &str, who: &str, bytes: &[u8]) {
        let hex: Vec<_> = bytes.iter().map(|b| format!("{b:02X}")).collect();
        let text = String::from_utf8_lossy(bytes)
            .chars()
            .map(|c| if c.is_control() { '.' } else { c })
            .collect::<String>();
        println!("{:9.3} {dir} {who:<22} {text}\n{:14}{}", self.started.elapsed().as_secs_f64(), "", hex.join(" "));
    }

    fn emit(&mut self) {
        if self.data.is_empty() {
            println!("          Chưa có dữ liệu, dùng: set <mã>");
            return;
        }
        let out = self.scanner.output(&self.data);
        self.log("TX", "mã đọc được", &out);
        self.clients.retain_mut(|(_, name, w)| match w.write_all(&out).and_then(|_| w.flush()) {
            Ok(()) => true,
            Err(e) => {
                println!("          Bỏ kết nối {name}: {e}");
                false
            }
        });
    }
}

fn start_reading(shared: &Shared, st: &mut State) {
    st.generation += 1;
    let (generation, delay, repeat, shared) = (st.generation, st.delay, st.repeat, shared.clone());
    thread::spawn(move || {
        let mut wait = delay;
        loop {
            thread::sleep(wait);
            let mut st = shared.lock().unwrap();
            if st.generation != generation || !st.scanner.enabled() {
                return;
            }
            st.emit();
            match repeat {
                Some(r) => wait = r,
                None => return,
            }
        }
    });
}

fn serve(shared: Shared, name: String, mut reader: impl Read, writer: Box<dyn Write + Send>) {
    let id = {
        let mut st = shared.lock().unwrap();
        st.next_id += 1;
        let id = st.next_id;
        st.clients.push((id, name.clone(), writer));
        println!("          Đã kết nối: {name}");
        id
    };
    let mut decoder = Decoder::default();
    let mut buf = [0u8; 1024];
    loop {
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) => continue,
            Err(e) => {
                println!("          Lỗi đọc {name}: {e}");
                break;
            }
        };
        let mut st = shared.lock().unwrap();
        st.log("RX", &name, &buf[..n]);
        for item in decoder.feed(&buf[..n]) {
            match item {
                Item::Junk(b) => println!(
                    "          Bỏ qua {} byte ngoài khung; lệnh phải có dạng 7E 01 30 30 30 30 ... 3B 03",
                    b.len()
                ),
                Item::Command(body) => {
                    let (reply, actions) = st.scanner.execute(&body);
                    st.log("TX", &name, &reply);
                    if let Some(c) = st.clients.iter_mut().find(|c| c.0 == id) {
                        // Lỗi ghi sẽ lộ ra ở lần đọc kế tiếp.
                        let _ = c.2.write_all(&reply).and_then(|_| c.2.flush());
                    }
                    for a in actions {
                        match a {
                            Action::StartReading => start_reading(&shared, &mut st),
                            Action::StopReading => st.generation += 1,
                        }
                    }
                }
            }
        }
    }
    shared.lock().unwrap().clients.retain(|c| c.0 != id);
    println!("          Đã ngắt: {name}");
}

/// Mở máy chủ USB/IP trên loopback và nhờ usbip-win2 cắm thiết bị vào Windows.
fn plug_virtual(shared: Shared, (vid, pid): (u16, u16)) -> Result<(), Box<dyn std::error::Error>> {
    let ports = || serial2::SerialPort::available_ports().unwrap_or_default();
    let before = ports();
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let tcp_port = listener.local_addr()?.port().to_string();
    let id = usb::Identity {
        vid,
        pid,
        product: "EM27 Simulator".into(),
        serial: "FRAMELAB0001".into(),
    };
    thread::spawn(move || {
        usb::serve(listener, id, move |port| {
            let shared = shared.clone();
            thread::spawn(move || serve(shared, "COM ảo".into(), port.clone(), Box::new(port)));
        })
    });
    let exe = std::env::var("ProgramFiles")? + r"\USBip\usbip.exe";
    let out = std::process::Command::new(&exe)
        .args(["-t", &tcp_port, "attach", "-r", "127.0.0.1", "-b", "1-1", "--once"])
        .output()
        .map_err(|e| format!("Không chạy được {exe}: {e}. Đã cài usbip-win2 chưa?"))?;
    if !out.status.success() {
        return Err(format!("Không cắm được cổng ảo: {}", String::from_utf8_lossy(&out.stderr)).into());
    }
    for _ in 0..100 {
        if let Some(p) = ports().into_iter().find(|p| !before.contains(p)) {
            println!("EM27 ảo đã sẵn sàng tại {}", p.display());
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    println!("Đã cắm thiết bị nhưng chưa thấy cổng COM mới, xem Device Manager");
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (mut tcp, mut serial, mut baud) = (None, None, 9600u32);
    let (mut virtual_port, mut usb_id) = (false, (0x1209u16, 0x0001u16));
    let (mut data, mut delay, mut repeat) = (String::new(), 200u64, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--help" || a == "-h" {
            println!("{USAGE}");
            return Ok(());
        }
        let v = args.next().ok_or_else(|| format!("Thiếu giá trị cho {a}\n\n{USAGE}"))?;
        match a.as_str() {
            "--tcp" => tcp = Some(v),
            "--serial" => serial = Some(v),
            "--baud" => baud = v.parse()?,
            "--virtual" => virtual_port = v == "on",
            "--usb-id" => {
                let (a, b) = v.split_once(':').ok_or("--usb-id phải có dạng VID:PID")?;
                usb_id = (u16::from_str_radix(a, 16)?, u16::from_str_radix(b, 16)?);
            }
            "--data" => data = v,
            "--delay" => delay = v.parse()?,
            "--repeat" => repeat = Some(Duration::from_millis(v.parse::<u64>()?.max(10))),
            _ => return Err(format!("Không hiểu tham số {a}\n\n{USAGE}").into()),
        }
    }
    if tcp.is_none() && serial.is_none() && !virtual_port {
        tcp = Some("127.0.0.1:9027".into());
    }

    let shared: Shared = Arc::new(Mutex::new(State {
        scanner: Scanner::new(),
        data,
        clients: Vec::new(),
        next_id: 0,
        generation: 0,
        delay: Duration::from_millis(delay),
        repeat,
        started: Instant::now(),
    }));

    if let Some(addr) = tcp {
        let listener = TcpListener::bind(&addr).map_err(|e| format!("Không mở được {addr}: {e}"))?;
        println!("EM27 đang chờ tại tcp://{}", listener.local_addr()?);
        let shared = shared.clone();
        thread::spawn(move || {
            for s in listener.incoming().flatten() {
                let name = s.peer_addr().map_or("tcp".into(), |a| a.to_string());
                let _ = s.set_nodelay(true);
                let _ = s.set_write_timeout(Some(Duration::from_secs(1)));
                if let Ok(w) = s.try_clone() {
                    let shared = shared.clone();
                    thread::spawn(move || serve(shared, name, s, Box::new(w)));
                }
            }
        });
    }
    if let Some(port) = serial {
        let r = serial2::SerialPort::open(&port, baud).map_err(|e| format!("Không mở được {port}: {e}"))?;
        let w = r.try_clone()?;
        println!("EM27 đang mở {port}, {baud} 8N1");
        let shared = shared.clone();
        thread::spawn(move || serve(shared, port, r, Box::new(w)));
    }

    if virtual_port {
        plug_virtual(shared.clone(), usb_id)?;
    }

    for line in io::stdin().lock().lines() {
        let line = line?;
        let (cmd, arg) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        let mut st = shared.lock().unwrap();
        match cmd {
            "" => {}
            "set" => {
                st.data = arg.to_string();
                println!("          Dữ liệu mới: {arg}");
            }
            "scan" if st.scanner.enabled() => st.emit(),
            "scan" => println!("          Máy quét đang TẮT, không đọc mã"),
            "status" => println!(
                "          SCNENA={} SCNMOD={} kết nối={} dữ liệu={:?}",
                st.scanner.get("SCNENA"), st.scanner.get("SCNMOD"), st.clients.len(), st.data
            ),
            "restart" => {
                st.generation += 1;
                st.scanner.restart();
                println!("          Đã khởi động lại; thiết lập tạm thời (#) bị huỷ");
            }
            "quit" => return Ok(()),
            _ => println!("{USAGE}"),
        }
    }
    // Không có bàn phím (chạy nền): tiếp tục phục vụ.
    loop {
        thread::park();
    }
}
