//! Chạy trên cổng COM ảo thật của Windows, cần cài usbip-win2:
//! `cargo test -p framelab-io --test serial -- --ignored`
//!
//! Tên thiết bị cố định để mỗi lần chạy không chiếm thêm số COM mới.
#![cfg(windows)]

use framelab_core::config::{Bridge, Serial, Transport};
use framelab_core::{LogEvent, load};
use framelab_io::{Command, LogSink, Running, ports, start, start_bridge};
use serial2_tokio::{CharSize, Parity, SerialPort, Settings, StopBits};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::oneshot;
use tokio::time::{Instant, sleep, timeout};

const EM27: &str = include_str!("../../../examples/em27.json");
const SCALE: &str = include_str!("../../../examples/scale.json");

type Log = Arc<Mutex<Vec<String>>>;

fn logger() -> (LogSink, Log) {
    let (sink, mut rx) = LogSink::new(10_000);
    let log = Log::default();
    let l = log.clone();
    tokio::spawn(async move {
        while let Some((_, e)) = rx.recv().await {
            if !matches!(e, LogEvent::Received { .. }) {
                l.lock().unwrap().push(e.to_string());
            }
        }
    });
    (sink, log)
}

/// Project mẫu, chỉ đổi tên và `transport`.
async fn device(json: &str, name: &str, transport: &str) -> (Running, Log) {
    let mut v: serde_json::Value = serde_json::from_str(json).unwrap();
    v["devices"][0]["name"] = name.into();
    v["devices"][0]["transport"] = serde_json::from_str(transport).unwrap();
    let (sink, log) = logger();
    let device = load(&v.to_string()).unwrap().devices.remove(0);
    (start(device, sink).await.unwrap(), log)
}

async fn wait_log(log: &Log, text: &str) {
    for _ in 0..500 {
        if log.lock().unwrap().iter().any(|l| l.contains(text)) {
            return;
        }
        sleep(Duration::from_millis(10)).await;
    }
    panic!("log không có '{text}': {:#?}", log.lock().unwrap());
}

/// Mở cổng như một phần mềm bên ngoài. Tokio đóng cổng trễ một chút nên thử lại khi còn bận.
async fn open_with(name: &str, set: fn(Settings) -> std::io::Result<Settings>) -> SerialPort {
    for _ in 0..100 {
        let n = name.to_string();
        let handle = tokio::runtime::Handle::current();
        let opened = tokio::task::spawn_blocking(move || {
            let _guard = handle.enter();
            SerialPort::open(n, set)
        });
        match opened.await.unwrap() {
            Ok(p) => return p,
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => sleep(Duration::from_millis(20)).await,
            Err(e) => panic!("{name}: {e}"),
        }
    }
    panic!("{name} vẫn bận");
}

async fn open(name: &str) -> SerialPort {
    open_with(name, |mut s| {
        s.set_raw();
        s.set_baud_rate(9600)?;
        Ok(s)
    })
    .await
}

async fn expect(p: &SerialPort, want: &[u8]) {
    let mut got: Vec<u8> = Vec::new();
    let mut buf = [0; 4096];
    while got.len() < want.len() {
        match timeout(Duration::from_secs(5), p.read(&mut buf)).await {
            Ok(r) => got.extend(&buf[..r.unwrap()]),
            Err(_) => panic!("hết giờ\n  cần {want:02X?}\n  có  {got:02X?}"),
        }
    }
    assert_eq!(got, want);
}

fn cmd(s: &str) -> Vec<u8> {
    [b"~\x010000", s.as_bytes(), b";\x03"].concat()
}
fn ok(s: &str) -> Vec<u8> {
    [b"\x02\x010000", s.as_bytes(), b"\x06;\x03"].concat()
}

async fn exercise_em27(app: &SerialPort) {
    for b in cmd("#SCNENA1") {
        app.write_all(&[b]).await.unwrap();
    }
    expect(app, &[ok("#SCNENA1"), b"QR-0001\r".to_vec()].concat()).await;
    app.write_all(&[cmd("#SCNENA1"), cmd("#SCNENA0"), cmd("@SCNENA^")].concat()).await.unwrap();
    expect(app, &[ok("#SCNENA1"), ok("#SCNENA0"), ok("@SCNENA0-1")].concat()).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "cần usbip-win2"]
async fn em27_over_virtual_port() {
    let (r, log) = device(EM27, "FrameLab test 1", r#"{"type":"serial","port":"virtual"}"#).await;
    let app = open(&r.address).await;
    wait_log(&log, "Phần mềm mở cổng với 9600 8N1").await;
    exercise_em27(&app).await;
    drop(app);

    // Mở lại với baud sai: vẫn chạy nhưng có cảnh báo.
    sleep(Duration::from_millis(100)).await;
    let app = open_with(&r.address, |mut s| {
        s.set_raw();
        s.set_baud_rate(19200)?;
        Ok(s)
    })
    .await;
    wait_log(&log, "Phần mềm mở cổng với 19200 8N1, thiết bị dùng 9600 8N1").await;
    exercise_em27(&app).await;

    // Rút cáp: phần mềm đang chờ đọc phải nhận lỗi. Cắm lại thì vẫn là số COM cũ.
    let (tx, rx) = oneshot::channel();
    let pending = tokio::spawn(async move { app.read(&mut [0; 16]).await });
    r.commands.send(Command::Unplug(tx)).await.unwrap();
    rx.await.unwrap().unwrap();
    let read = timeout(Duration::from_secs(10), pending).await.expect("phần mềm bị treo khi rút cáp").unwrap();
    assert!(read.is_err(), "{read:?}");
    assert!(!ports::list().unwrap().iter().any(|p| p.name == r.address), "cổng chưa biến mất");
    let (tx, rx) = oneshot::channel();
    r.commands.send(Command::Plug(tx)).await.unwrap();
    rx.await.unwrap().unwrap();
    let app = open(&r.address).await;
    exercise_em27(&app).await;
    r.stop().await;
}

/// Phần mềm ── COM ảo a ═ cầu nối ═ COM ảo b ── thiết bị mở b như một cổng có sẵn.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "cần usbip-win2"]
async fn em27_on_an_existing_port_through_a_bridge() {
    let (sink, _) = logger();
    let end = || Transport::Serial(Serial::new("virtual", 9600));
    let b = Bridge { name: "FrameLab test 2".into(), a: end(), b: end(), extra: vec![], record: None };
    let bridge = start_bridge(&b, sink).await.unwrap();
    let [a, b] = bridge.addresses().try_into().unwrap();
    let id = ports::list().unwrap().into_iter().find(|p| p.name == b).unwrap().usb.unwrap().reference();

    // Tìm theo VID:PID:seri thay vì số COM.
    let (r, log) = device(EM27, "x", &format!(r#"{{"type":"serial","port":"{id}","reconnectMs":50}}"#)).await;
    wait_log(&log, &b).await;
    let app = open(&a).await;
    sleep(Duration::from_millis(100)).await;
    exercise_em27(&app).await;

    bridge.unplug(1).await.unwrap();
    wait_log(&log, &format!("Mất {b}")).await;
    wait_log(&log, "chưa cắm thiết bị này").await;
    log.lock().unwrap().clear();
    bridge.plug(1).await.unwrap();
    wait_log(&log, &b).await;
    sleep(Duration::from_millis(300)).await;
    exercise_em27(&app).await;
    bridge.stop().await;
    r.stop().await;
}

/// Phần mềm đặt baud ở cổng ảo thì cổng có sẵn ở đầu kia phải đổi theo.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "cần usbip-win2"]
async fn bridge_follows_line_settings() {
    let (r, device_log) =
        device(SCALE, "FrameLab test 3", r#"{"type":"serial","port":"virtual","baud":115200,"parity":"even","dataBits":7,"stopBits":2}"#).await;
    let (sink, log) = logger();
    let b = Bridge {
        name: "FrameLab test 4".into(),
        a: Transport::Serial(Serial::new("virtual", 9600)),
        b: Transport::Serial(Serial::new(&r.address, 9600)),
        extra: vec![], record: None,
    };
    let bridge = start_bridge(&b, sink).await.unwrap();
    wait_log(&device_log, "9600 8N1, thiết bị dùng 115200 7E2").await;
    let app = open_with(&bridge.addresses()[0], |mut s| {
        s.set_raw();
        s.set_baud_rate(115_200)?;
        s.set_char_size(CharSize::Bits7);
        s.set_parity(Parity::Even);
        s.set_stop_bits(StopBits::Two);
        Ok(s)
    })
    .await;
    wait_log(&log, "đổi sang 115200 7E2").await;
    wait_log(&device_log, "Phần mềm mở cổng với 115200 7E2").await;
    app.write_all(b"\x02R\x03\x51").await.unwrap();
    expect(&app, b"\x02WA   12.50\x03\x1D").await;
    r.stop().await;
    bridge.stop().await;
}

/// Cấu hình của bên mời được giữ tới khi phần mềm mở cổng, và mở lệch thì có cảnh báo.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "cần usbip-win2"]
async fn invited_side_follows_the_inviter() {
    use framelab_io::remote::agent::{Agent, Config, Shared};
    use framelab_io::remote::{Access, NO_RELAY, client};
    let port = r#"{"type":"serial","port":"virtual","baud":115200,"parity":"even","dataBits":7,"stopBits":2}"#;
    let (r, device_log) = device(SCALE, "FrameLab test 7", port).await;
    let dir = std::env::temp_dir().join(format!("framelab-invite-{}", std::process::id()));
    let mut shared = Serial::new(&r.address, 115_200);
    (shared.data_bits, shared.parity, shared.stop_bits) = (7, framelab_core::config::Parity::Even, 2);
    let devices = vec![Shared { name: "can".into(), transport: Transport::Serial(shared), gap_ms: 0, definition: None }];
    let agent = Agent::start(&dir.join("b"), Config { name: "B".into(), relay: NO_RELAY.into(), devices, ..Default::default() }, logger().0).await.unwrap();
    let c = Arc::new(client::Client::open(&dir.join("a")).unwrap());
    client::install(c.clone());
    let code = agent.invite([("can".to_string(), Access::Control)].into(), None).await.unwrap();
    let (m, _) = tokio::join!(c.pair(&code, None, || {}), async {
        while agent.status().pending.is_empty() {
            sleep(Duration::from_millis(20)).await;
        }
        agent.answer(agent.status().pending[0].no, true)
    });
    let m = m.unwrap();
    assert_eq!(m.setups["can"].to_string(), "115200 7E2, USB 1209:0001");

    let mut a = Serial::new("virtual", 9600);
    m.setups["can"].apply(&mut a);
    a.usb_id = None;
    let far = framelab_core::config::Remote { machine: m.id, device: "can".into(), view: false, reconnect_ms: 1000 };
    let (sink, log) = logger();
    let b = Bridge { name: "FrameLab test 8".into(), a: Transport::Serial(a), b: Transport::Remote(far), extra: vec![], record: None };
    let bridge = start_bridge(&b, sink).await.unwrap();
    wait_log(&device_log, "Phần mềm mở cổng với 115200 7E2").await;
    let name = loop {
        match bridge.addresses()[0].clone() {
            n if n.starts_with("COM") => break n,
            _ => sleep(Duration::from_millis(50)).await,
        }
    };
    sleep(Duration::from_secs(2)).await;
    assert!(!device_log.lock().unwrap().iter().any(|l| l.contains("9600")), "chưa ai mở cổng thì thiết bị giữ cấu hình của nó");

    let right = |mut s: Settings| {
        s.set_raw();
        s.set_baud_rate(115_200)?;
        s.set_char_size(CharSize::Bits7);
        s.set_parity(Parity::Even);
        s.set_stop_bits(StopBits::Two);
        Ok(s)
    };
    let app = open_with(&name, right).await;
    wait_log(&log, "Phần mềm mở cổng ở đầu a với 115200 7E2").await;
    app.write_all(b"\x02R\x03\x51").await.unwrap();
    expect(&app, b"\x02WA   12.50\x03\x1D").await;
    drop(app);
    let app = open(&name).await;
    wait_log(&log, "với 9600 8N1, còn thiết bị ở máy kia được cấu hình 115200 7E2").await;
    drop(app);
    bridge.stop().await;
    c.close().await;
    agent.stop().await;
    r.stop().await;
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "cần usbip-win2"]
async fn simulated_baud_takes_real_time() {
    let text = "x".repeat(960);
    let json = r#"{"schemaVersion":1,"devices":[{"name":"","transport":{"type":"tcpServer","listen":"x"},
        "framing":{"type":"delimiter","end":"0A"},"messages":{"Any":{"fields":[{"name":"t","type":"string"}]},
        "Out":{"fields":[{"type":"string","value":"TEXT"}]}},
        "flow":{"initial":"a","states":{"a":{"on":[{"event":{"received":"Any"},"do":[{"send":"Out"}]}]}}}}]}"#
        .replace("TEXT", &text);
    let (r, _log) =
        device(&json, "FrameLab test 5", r#"{"type":"serial","port":"virtual","simulateBaud":true}"#).await;
    let app = open(&r.address).await;
    sleep(Duration::from_millis(100)).await;
    let t = Instant::now();
    app.write_all(b"a\n").await.unwrap();
    expect(&app, format!("{text}\n").as_bytes()).await;
    // 963 byte x 10 bit / 9600 = 1.003 s
    let took = t.elapsed().as_secs_f64();
    println!("963 byte ở 9600 baud: {took:.3} s");
    assert!((0.99..1.1).contains(&took), "{took}");

    let t = Instant::now();
    app.write_all(&[&[b'b'; 959][..], b"\n"].concat()).await.unwrap();
    expect(&app, format!("{text}\n").as_bytes()).await;
    let took = t.elapsed().as_secs_f64();
    println!("960 byte vào, 961 byte ra: {took:.3} s");
    assert!((1.98..2.15).contains(&took), "{took}");
    r.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "cần usbip-win2"]
async fn bulk_data_survives_com_to_com() {
    let (sink, _) = logger();
    let end = || Transport::Serial(Serial::new("virtual", 9600));
    let b = Bridge { name: "FrameLab test 6".into(), a: end(), b: end(), extra: vec![], record: None };
    let bridge = start_bridge(&b, sink).await.unwrap();
    let [a, b] = bridge.addresses().try_into().unwrap();
    let (a, b) = (Arc::new(open(&a).await), Arc::new(open(&b).await));
    sleep(Duration::from_millis(100)).await;
    let data = |seed: u32| (0..1_000_000u32).map(|i| (i.wrapping_mul(seed) >> 13) as u8).collect::<Vec<u8>>();
    let (x, y) = (data(2654435761), data(40503));
    let send = |p: &Arc<SerialPort>, d: &[u8]| {
        let (p, d) = (p.clone(), d.to_vec());
        tokio::spawn(async move { p.write_all(&d).await.unwrap() })
    };
    let t = Instant::now();
    // Nhiều vòng, vì driver chỉ thỉnh thoảng mới huỷ một lượt đọc giữa chừng.
    for round in 0..40 {
        let writers = [send(&a, &x), send(&b, &y)];
        if round % 10 == 9 {
            sleep(Duration::from_millis(1500)).await; // phần mềm ngừng đọc một lúc
        }
        tokio::join!(expect(&b, &x), expect(&a, &y));
        for w in writers {
            w.await.unwrap();
        }
    }
    println!("40 vòng, 1 MB mỗi chiều: {:.2} s", t.elapsed().as_secs_f64());

    // Đóng cổng khi còn dữ liệu chưa đọc: phiên sau chỉ nhận dữ liệu mới.
    a.write_all(&x[..300_000]).await.unwrap();
    sleep(Duration::from_millis(300)).await;
    let name = &bridge.addresses()[1];
    drop(b);
    sleep(Duration::from_millis(300)).await;
    let b = open(name).await;
    sleep(Duration::from_millis(100)).await;
    a.write_all(b"moi").await.unwrap();
    expect(&b, b"moi").await;
    drop(b);
    bridge.stop().await;
}

/// Tạo cổng trước khi chạy: Windows nhớ số, và số đó không đổi khi chạy thật.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "cần usbip-win2"]
async fn a_port_can_be_created_ahead() {
    use framelab_io::manage;
    assert!(matches!(manage::driver().await, manage::Driver::Ready { .. }), "{:?}", manage::driver().await);
    let owner = "FrameLab test 5";
    let com = manage::reserve(owner, None).await.unwrap();
    let known = manage::known().unwrap().into_iter().find(|k| k.instance == manage::instance_of(owner, None)).unwrap();
    assert_eq!((known.com.as_str(), known.owner.as_str(), known.present), (com.as_str(), owner, false));
    assert_eq!(manage::reserve(owner, None).await.unwrap(), com);
    // Bài test không chạy với quyền quản trị, nên không gì được đổi.
    let free = (1..=manage::LAST).rev().find(|n| !manage::taken().unwrap().contains_key(n)).unwrap();
    assert!(manage::renumber(&known.instance, com[3..].parse::<u16>().unwrap() - 1).is_err());
    assert_eq!(manage::renumber(&known.instance, free), Err(manage::Refusal::NoPermission));
    assert_eq!(manage::forget(&known.instance), Err(manage::Refusal::NoPermission));
    assert!(manage::known().unwrap().contains(&known));
}
