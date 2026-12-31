//! Chạy project mẫu qua socket thật trên loopback.

use framelab_core::{Device, load};
use framelab_io::{Command, LogSink, Running, start};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{sleep, timeout};

const EM27: &str = include_str!("../../../examples/em27.json");
const SCALE: &str = include_str!("../../../examples/scale.json");

fn device(json: &str, transport: &str) -> Device {
    let mut v: serde_json::Value = serde_json::from_str(json).unwrap();
    v["devices"][0]["transport"] = serde_json::from_str(transport).unwrap();
    load(&v.to_string()).unwrap().devices.remove(0)
}

/// Log không ai đọc và chỉ chứa được một dòng: thiết bị vẫn phải chạy bình thường.
async fn serve(json: &str) -> (Running, String) {
    let (sink, rx) = LogSink::new(1);
    std::mem::forget(rx);
    let r = start(device(json, r#"{"type":"tcpServer","listen":"127.0.0.1:0"}"#), sink).await.unwrap();
    let addr = r.address.strip_prefix("tcp://").unwrap().to_string();
    (r, addr)
}

async fn expect(s: &mut TcpStream, want: &[u8]) {
    let mut got = vec![0; want.len()];
    timeout(Duration::from_secs(5), s.read_exact(&mut got)).await.expect("quá thời gian chờ").unwrap();
    assert_eq!(got, want);
}

async fn expect_silence(s: &mut TcpStream) {
    let mut b = [0; 64];
    if let Ok(r) = timeout(Duration::from_millis(300), s.read(&mut b)).await {
        panic!("không mong đợi dữ liệu: {r:?} {b:?}");
    }
}

fn cmd(s: &str) -> Vec<u8> {
    [b"~\x010000", s.as_bytes(), b";\x03"].concat()
}
fn ok(s: &str) -> Vec<u8> {
    [b"\x02\x010000", s.as_bytes(), b"\x06;\x03"].concat()
}

#[tokio::test(flavor = "multi_thread")]
async fn em27_over_tcp() {
    let (r, addr) = serve(EM27).await;
    let mut c = TcpStream::connect(&addr).await.unwrap();
    c.set_nodelay(true).unwrap();

    // Từng byte một.
    for b in cmd("#SCNENA1") {
        c.write_all(&[b]).await.unwrap();
        sleep(Duration::from_millis(1)).await;
    }
    expect(&mut c, &[ok("#SCNENA1"), b"QR-0001\r".to_vec()].concat()).await;

    // Hai lệnh dính nhau.
    c.write_all(&[cmd("#SCNENA1"), cmd("#SCNENA0")].concat()).await.unwrap();
    expect(&mut c, &[ok("#SCNENA1"), ok("#SCNENA0")].concat()).await;
    expect_silence(&mut c).await;

    // Trạng thái thuộc thiết bị nên còn nguyên khi kết nối lại.
    drop(c);
    let mut c = TcpStream::connect(&addr).await.unwrap();
    c.write_all(&cmd("#SCNENA*")).await.unwrap();
    expect(&mut c, &ok("#SCNENA0")).await;
    c.write_all(&cmd("#SCNENA1")).await.unwrap();
    expect(&mut c, &[ok("#SCNENA1"), b"QR-0001\r".to_vec()].concat()).await;
    r.commands.send(Command::SetVariable("barcode".into(), "xin chào".into())).await.unwrap();
    r.commands.send(Command::Button("Quét".into())).await.unwrap();
    expect(&mut c, "xin chào\r".as_bytes()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn ten_clients_at_once() {
    let (_r, addr) = serve(EM27).await;
    let mut clients = Vec::new();
    for n in 0..10 {
        let addr = addr.clone();
        clients.push(tokio::spawn(async move {
            let mut c = TcpStream::connect(addr).await.unwrap();
            for i in 0..100 {
                // Mỗi client dùng giá trị sai khác nhau, nên lẫn phản hồi là lộ ngay.
                let body = format!("@SCNMOD{}", 100_000 + n * 1000 + i);
                c.write_all(&cmd(&body)).await.unwrap();
                expect(&mut c, &[b"\x02\x010000", body.as_bytes(), b"\x15;\x03"].concat()).await;
            }
        }));
    }
    for c in clients {
        c.await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn tcp_client_reconnects() {
    let host = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let transport =
        format!(r#"{{"type":"tcpClient","connect":"{}","reconnectMs":20}}"#, host.local_addr().unwrap());
    let (sink, _log) = LogSink::new(100);
    let _r = start(device(SCALE, &transport), sink).await.unwrap();
    for _ in 0..3 {
        let (mut c, _) = timeout(Duration::from_secs(5), host.accept()).await.unwrap().unwrap();
        c.write_all(b"\x02R\x03\x51").await.unwrap();
        expect(&mut c, b"\x02WA   12.50\x03").await;
    }
}

#[tokio::test]
async fn busy_port_is_reported() {
    let used = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = used.local_addr().unwrap();
    let d = device(EM27, &format!(r#"{{"type":"tcpServer","listen":"{addr}"}}"#));
    let e = start(d, LogSink::new(1).0).await.err().expect("phải báo lỗi").to_string();
    assert!(e.contains(&addr.to_string()), "{e}");
}

/// Một lần đọc chứa hàng trăm lệnh: vẫn trả lời đủ, không bị coi là đầu nhận đọc chậm.
#[tokio::test(flavor = "multi_thread")]
async fn burst_of_commands_is_answered() {
    let (r, addr) = serve(EM27).await;
    let mut c = TcpStream::connect(&addr).await.unwrap();
    c.write_all(&cmd("@SCNENA*").repeat(5000)).await.unwrap();
    expect(&mut c, &ok("@SCNENA1").repeat(5000)).await;
    r.stop().await;
}

/// Một phần mềm hỏng hoặc phá không chiếm hết được thiết bị.
#[tokio::test(flavor = "multi_thread")]
async fn too_many_connections_are_refused() {
    let (r, addr) = serve(EM27).await;
    let mut all = Vec::new();
    for _ in 0..80 {
        all.push(TcpStream::connect(&addr).await.unwrap());
    }
    let status = async || {
        let (tx, rx) = tokio::sync::oneshot::channel();
        r.commands.send(Command::Status(tx)).await.unwrap();
        rx.await.unwrap().connections
    };
    for _ in 0..200 {
        if status().await == 64 {
            break;
        }
        sleep(Duration::from_millis(10)).await;
    }
    sleep(Duration::from_millis(200)).await;
    assert_eq!(status().await, 64);
    // Có chỗ trống thì nhận tiếp.
    drop(all);
    for _ in 0..200 {
        if status().await == 0 {
            break;
        }
        sleep(Duration::from_millis(10)).await;
    }
    let mut c = TcpStream::connect(&addr).await.unwrap();
    c.write_all(&cmd("#SCNENA0")).await.unwrap();
    expect(&mut c, &ok("#SCNENA0")).await;
}
