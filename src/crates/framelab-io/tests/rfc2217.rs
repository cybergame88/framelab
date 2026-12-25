//! RFC 2217 với một máy chủ tối giản; đối chiếu với pyserial nằm trong docs/CHECKLIST.md.

use framelab_core::config::{Bridge, Parity, Rfc2217, Transport};
use framelab_io::{LogSink, RunningBridge, start_bridge};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{sleep, timeout};

async fn within<T>(f: impl Future<Output = T>) -> T {
    timeout(Duration::from_secs(20), f).await.expect("quá thời gian chờ")
}

async fn bridge(server: &TcpListener) -> RunningBridge {
    let b = Transport::Rfc2217(Rfc2217 {
        connect: server.local_addr().unwrap().to_string(),
        baud: 115200,
        data_bits: 7,
        parity: Parity::Even,
        stop_bits: 2,
        dtr: true,
        rts: false,
        reconnect_ms: 50,
    });
    let a = Transport::TcpServer { listen: "127.0.0.1:0".into() };
    let (sink, rx) = LogSink::new(1);
    std::mem::forget(rx);
    start_bridge(&Bridge { name: "rfc".into(), a, b, extra: vec![], record: None }, sink).await.unwrap()
}

async fn software(r: &RunningBridge) -> TcpStream {
    for _ in 0..1000 {
        if let Some(a) = r.addresses()[0].strip_prefix("tcp://") {
            return TcpStream::connect(a).await.unwrap();
        }
        sleep(Duration::from_millis(10)).await;
    }
    panic!("cổng cho phần mềm không mở");
}

/// Đọc cho tới khi đủ `want` xuất hiện trong dòng byte.
async fn expect(s: &mut TcpStream, seen: &mut Vec<u8>, want: &[u8]) {
    within(async {
        while !seen.windows(want.len()).any(|w| w == want) {
            let mut b = [0; 256];
            let n = s.read(&mut b).await.unwrap();
            assert!(n > 0, "kết nối đóng, đã nhận {seen:02X?}");
            seen.extend(&b[..n]);
        }
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn negotiates_then_passes_every_byte() {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let r = bridge(&server).await;
    let (mut s, _) = within(server.accept()).await.unwrap();
    let mut seen = Vec::new();
    expect(&mut s, &mut seen, &[255, 251, 44]).await;
    // Chưa thương lượng xong thì phần mềm chưa thấy cổng.
    sleep(Duration::from_millis(200)).await;
    assert!(r.status()[0].waiting);
    s.write_all(&[255, 253, 44, 255, 253, 0, 255, 251, 0, 255, 253, 24]).await.unwrap();
    for want in [
        &[255, 250, 44, 1, 0, 1, 0xC2, 0, 255, 240][..], // 115200
        &[255, 250, 44, 2, 7, 255, 240],
        &[255, 250, 44, 3, 3, 255, 240], // even
        &[255, 250, 44, 4, 2, 255, 240],
        &[255, 250, 44, 5, 8, 255, 240],  // DTR bật
        &[255, 250, 44, 5, 12, 255, 240], // RTS tắt
        &[255, 252, 24],                  // từ chối mục lạ
    ] {
        expect(&mut s, &mut seen, want).await;
    }
    let mut app = software(&r).await;
    let all: Vec<u8> = (0..=255).collect();
    app.write_all(&all).await.unwrap();
    let mut wire = all.clone();
    wire.push(255); // 0xFF đi thành hai byte
    seen.clear();
    expect(&mut s, &mut seen, &wire).await;
    // Xác nhận thông số chen giữa dữ liệu không lọt sang phần mềm.
    let mut back = vec![255, 250, 44, 101, 0, 1, 0xC2, 0, 255, 240];
    back.extend(&wire);
    s.write_all(&back).await.unwrap();
    let mut got = vec![0; 256];
    within(app.read_exact(&mut got)).await.unwrap();
    assert_eq!(got, all);

    drop(s);
    assert!(matches!(within(app.read(&mut got)).await, Ok(0) | Err(_)), "mất máy chủ thì phần mềm phải thấy cổng đóng");
}

/// Máy chủ không biết RFC 2217 vẫn truyền được dữ liệu.
#[tokio::test(flavor = "multi_thread")]
async fn plain_server_still_carries_data() {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let r = bridge(&server).await;
    let (mut s, _) = within(server.accept()).await.unwrap();
    let mut app = software(&r).await;
    app.write_all(b"hi").await.unwrap();
    expect(&mut s, &mut Vec::new(), b"hi").await;
    s.write_all(b"yo").await.unwrap();
    let mut got = [0; 2];
    within(app.read_exact(&mut got)).await.unwrap();
    assert_eq!(&got, b"yo");
}
