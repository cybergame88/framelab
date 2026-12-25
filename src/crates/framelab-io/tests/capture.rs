//! Ghi lưu lượng của thiết bị rồi phát lại, đóng vai cả hai phía.

use framelab_core::config::Transport;
use framelab_core::load;
use framelab_io::{LogSink, ReplayOptions, learn, read_capture, start, start_replay};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};

fn sink() -> LogSink {
    LogSink::new(1).0
}

async fn ask(address: &str, commands: &[&str]) -> Vec<u8> {
    let mut s = TcpStream::connect(address.strip_prefix("tcp://").unwrap()).await.unwrap();
    let mut out = Vec::new();
    for c in commands {
        s.write_all(&[b"~\x010000", c.as_bytes(), b";\x03"].concat()).await.unwrap();
        while out.last() != Some(&3) || out.iter().filter(|b| **b == 3).count() < 1 {
            let mut b = [0; 256];
            let n = timeout(Duration::from_secs(5), s.read(&mut b)).await.expect("hết giờ").unwrap();
            out.extend(&b[..n]);
        }
        out.push(b'|');
    }
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn recorded_device_can_be_replayed() {
    let file = std::env::temp_dir().join(format!("framelab-replay-{}.jsonl", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let mut v: serde_json::Value =
        serde_json::from_str(include_str!("../../../examples/em27.json")).unwrap();
    v["devices"][0]["transport"]["listen"] = "127.0.0.1:0".into();
    v["devices"][0]["record"] = file.to_str().unwrap().into();
    let r = start(load(&v.to_string()).unwrap().devices.remove(0), sink()).await.unwrap();
    let asked = ["@QRYPDN", "#SCNENA0", "@SCNENA*"];
    let original = ask(&r.address, &asked).await;
    sleep(Duration::from_millis(200)).await;

    let chunks = read_capture(&std::fs::read_to_string(&file).unwrap()).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(chunks.iter().filter(|c| c.side == 1).count(), 3);

    // Đóng vai thiết bị: phần mềm hỏi như cũ thì nhận đúng câu trả lời cũ.
    let listen = Transport::TcpServer { listen: "127.0.0.1:0".into() };
    let play = |side| ReplayOptions { side, speed: 1.0, wait: true };
    let p = start_replay(chunks.clone(), play(1), &listen, sink()).await.unwrap();
    assert_eq!(ask(&p.address, &asked).await, original);
    let s = p.status();
    assert!(s.done && s.sent == 3 && s.first_difference.is_none(), "{s:?}");
    // Kết nối lại thì phát từ đầu; hỏi khác bản ghi thì được chỉ ra.
    ask(&p.address, &["@QRYFWV"]).await;
    assert_eq!(p.status().first_difference, Some(10));
    p.stop().await;

    // Thiết bị tạo từ bản ghi trả lời y như thiết bị gốc, cả khi nối lại.
    let mut copy = learn(&chunks).unwrap().device;
    copy["transport"]["listen"] = "127.0.0.1:0".into();
    let copy = serde_json::json!({ "schemaVersion": 1, "devices": [copy] }).to_string();
    let c = start(load(&copy).unwrap().devices.remove(0), sink()).await.unwrap();
    for _ in 0..2 {
        assert_eq!(ask(&c.address, &asked).await, original);
    }

    // Đóng vai phần mềm: gửi lại các lệnh cũ tới thiết bị và so câu trả lời.
    let connect = r.address.strip_prefix("tcp://").unwrap().to_string();
    let to = Transport::TcpClient { connect, reconnect_ms: 1000 };
    let p = start_replay(chunks, play(0), &to, sink()).await.unwrap();
    for _ in 0..200 {
        if p.status().received as usize == original.len() - 3 {
            break;
        }
        sleep(Duration::from_millis(10)).await;
    }
    let s = p.status();
    assert!(s.done && s.received as usize == original.len() - 3 && s.first_difference.is_none(), "{s:?}");
}

#[test]
fn bad_capture_files_are_explained() {
    let head = "{\"framelabCapture\":1}\n";
    for (text, want) in [
        ("{}", "Dòng 1"),
        ("", "không phải file lưu lượng"),
        ("{\"framelabCapture\":2}", "phiên bản 2"),
        (&format!("{head}{{\"ms\":1,\"from\":\"c\",\"hex\":\"00\"}}"), "Dòng 2: from 'c'"),
        (&format!("{head}{{\"ms\":1,\"from\":\"a\",\"hex\":\"0\"}}"), "Dòng 2"),
    ] {
        let e = read_capture(text).unwrap_err();
        assert!(e.contains(want), "{text}: {e}");
    }
}
