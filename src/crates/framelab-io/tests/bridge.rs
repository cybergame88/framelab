//! Cầu nối trên TCP loopback; phần dùng cổng COM nằm ở `serial.rs`.

use framelab_core::config::{Bridge, Extra, Transport};
use framelab_io::{LogSink, RunningBridge, start_bridge};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{sleep, timeout};

async fn bridge(b: Transport, record: Option<String>) -> (RunningBridge, String) {
    let (sink, rx) = LogSink::new(1);
    std::mem::forget(rx);
    let a = Transport::TcpServer { listen: "127.0.0.1:0".into() };
    let r = start_bridge(&Bridge { name: "test".into(), a, b, extra: vec![], record }, sink).await.unwrap();
    let addr = r.addresses()[0].strip_prefix("tcp://").unwrap().to_string();
    (r, addr)
}

async fn within<T>(f: impl Future<Output = T>) -> T {
    timeout(Duration::from_secs(20), f).await.expect("quá thời gian chờ")
}

async fn until(what: &str, mut ok: impl FnMut() -> bool) {
    for _ in 0..500 {
        if ok() {
            return;
        }
        sleep(Duration::from_millis(10)).await;
    }
    panic!("không thấy: {what}");
}

/// 5 MB mỗi chiều cùng lúc, bên nhận chậm lúc đầu: không mất, không sai thứ tự, không kẹt.
#[tokio::test(flavor = "multi_thread")]
async fn bulk_data_survives_both_ways() {
    let device = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let connect = device.local_addr().unwrap().to_string();
    let (r, addr) = bridge(Transport::TcpClient { connect, reconnect_ms: 10 }, None).await;
    let (dev, _) = within(device.accept()).await.unwrap();
    let app = TcpStream::connect(addr).await.unwrap();
    until("hai đầu cùng mở", || r.status().iter().all(|s| s.connections.len() == 1)).await;

    let data = |seed: u32| (0..5_000_000u32).map(|i| (i.wrapping_mul(seed) >> 13) as u8).collect::<Vec<u8>>();
    let exchange = |s: TcpStream, send: Vec<u8>, want: Vec<u8>| async move {
        let (mut rd, mut wr) = s.into_split();
        let writer = tokio::spawn(async move { wr.write_all(&send).await.map(|_| wr).unwrap() });
        sleep(Duration::from_millis(500)).await;
        let mut got = vec![0; want.len()];
        rd.read_exact(&mut got).await.unwrap();
        assert!(got == want);
        writer.await.unwrap()
    };
    let (x, y) = (data(2654435761), data(40503));
    within(async { tokio::join!(exchange(app, x.clone(), y.clone()), exchange(dev, y, x)) }).await;
    assert_eq!(r.status().iter().map(|s| (s.bytes, s.lost)).collect::<Vec<_>>(), [(5_000_000, 0), (5_000_000, 0)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn missing_side_unplug_and_record() {
    let file = std::env::temp_dir().join(format!("framelab-test-{}.jsonl", std::process::id()));
    std::fs::write(&file, "có sẵn\n").unwrap();
    let record = Some(file.to_str().unwrap().to_string());
    let (r, addr) = bridge(Transport::TcpServer { listen: "127.0.0.1:0".into() }, record).await;
    let other = r.addresses()[1].strip_prefix("tcp://").unwrap().to_string();

    // Chưa ai ở đầu b: dữ liệu bị bỏ và được đếm.
    let mut a = TcpStream::connect(&addr).await.unwrap();
    a.write_all(b"lost").await.unwrap();
    until("đếm byte bị bỏ", || r.status()[0].lost == 4).await;

    let mut b = TcpStream::connect(&other).await.unwrap();
    until("đầu b mở", || r.status()[1].connections.len() == 1).await;
    let mut buf = [0; 5];
    a.write_all(b"hello").await.unwrap();
    within(b.read_exact(&mut buf)).await.unwrap();
    b.write_all(&[0, 255, 1, 2, 3]).await.unwrap();
    within(a.read_exact(&mut buf)).await.unwrap();
    assert_eq!(buf, [0, 255, 1, 2, 3]);

    // Rút đầu b: phía b mất kết nối và không nối lại được, phía a vẫn mở.
    r.unplug(1).await.unwrap();
    assert!(r.unplug(1).await.is_err());
    assert!(!matches!(within(b.read(&mut buf)).await, Ok(1..)));
    assert!(TcpStream::connect(&other).await.is_err());
    r.plug(1).await.unwrap();
    assert!(r.plug(1).await.is_err());
    let mut b = TcpStream::connect(&other).await.unwrap();
    until("đầu b mở lại", || r.status()[1].connections.len() == 1).await;
    a.write_all(b"again").await.unwrap();
    within(b.read_exact(&mut buf)).await.unwrap();
    assert_eq!(&buf, b"again");

    drop(r);
    sleep(Duration::from_millis(200)).await;
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "có sẵn", "file có sẵn không được bị xoá");
    let rows: Vec<serde_json::Value> = lines[1..].iter().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(rows[0]["framelabCapture"], 1);
    let got: Vec<_> = rows[1..].iter().map(|r| (r["from"].as_str().unwrap(), r["hex"].as_str().unwrap())).collect();
    assert_eq!(got, [("a", "6C6F7374"), ("a", "68656C6C6F"), ("b", "00FF010203"), ("a", "616761696E")]);
}

/// Hai phần mềm thêm dùng chung thiết bị: nhận đủ, chỉ phần mềm được phép mới gửi được, và phần mềm
/// không chịu đọc không làm chậm phần mềm chính.
#[tokio::test(flavor = "multi_thread")]
async fn several_programs_share_one_device() {
    let device = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let connect = device.local_addr().unwrap().to_string();
    let (sink, rx) = LogSink::new(1);
    std::mem::forget(rx);
    let listen = || Transport::TcpServer { listen: "127.0.0.1:0".into() };
    let extra = |name: &str, view| Extra { name: name.into(), transport: listen(), view };
    let cfg = Bridge {
        name: "chung".into(),
        a: listen(),
        b: Transport::TcpClient { connect, reconnect_ms: 10 },
        extra: vec![extra("hmi", false), extra("nhật ký", true)],
        record: None,
    };
    let r = start_bridge(&cfg, sink).await.unwrap();
    let (mut dev, _) = within(device.accept()).await.unwrap();
    let mut apps = Vec::new();
    for i in [0, 2, 3] {
        apps.push(TcpStream::connect(r.addresses()[i].strip_prefix("tcp://").unwrap()).await.unwrap());
    }
    until("mọi đầu mở", || r.status().iter().all(|s| s.connections.len() == 1)).await;
    assert_eq!(r.end("nhật ký"), Some(3));

    let mut buf = [0; 4];
    dev.write_all(b"data").await.unwrap();
    for app in &mut apps {
        within(app.read_exact(&mut buf)).await.unwrap();
        assert_eq!(&buf, b"data");
    }
    apps[2].write_all(b"nope").await.unwrap();
    until("bỏ dữ liệu của đầu chỉ xem", || r.status()[3].lost == 4).await;
    for i in [1, 0] {
        apps[i].write_all(b"from").await.unwrap();
        within(dev.read_exact(&mut buf)).await.unwrap();
        assert_eq!(&buf, b"from");
    }

    // Phần mềm "hmi" ngừng đọc: phần mềm chính vẫn nhận đủ và kịp.
    let sent: Vec<u8> = (0..20_000_000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
    let mut got = vec![0; sent.len()];
    let start = std::time::Instant::now();
    let (w, _) = within(async { tokio::join!(dev.write_all(&sent), apps[0].read_exact(&mut got)) }).await;
    w.unwrap();
    assert!(got == sent);
    assert!(start.elapsed() < Duration::from_secs(4), "{:?}", start.elapsed());
    let s = r.status();
    assert!(s[2].missed > 0 && s[0].missed == 0 && s[1].lost == 0, "{s:?}");

    // Rút một phần mềm không ảnh hưởng phần mềm khác.
    r.unplug(2).await.unwrap();
    assert!(!r.status()[2].plugged);
    apps[0].write_all(b"last").await.unwrap();
    within(dev.read_exact(&mut buf)).await.unwrap();
    assert_eq!(&buf, b"last");
    r.stop().await;
}
