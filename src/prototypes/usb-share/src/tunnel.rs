//! Đường hầm: mỗi kết nối TCP của driver USB/IP là một luồng QUIC.

use crate::say;
use data_encoding::BASE64URL_NOPAD;
use iroh::endpoint::{Connection, QuicTransportConfig, RecvStream, SendStream, presets};
use iroh::{Endpoint, EndpointAddr, RelayMode, SecretKey};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::process::Command;
use tokio::time::{sleep, timeout};

const ALPN: &[u8] = b"framelab/usb-share/0";
/// Như phần chia sẻ COM của FrameLab.
const LOST_AFTER: Duration = Duration::from_secs(5);
const SECRET: usize = 32;
/// Đầu lệnh OP_REQ_IMPORT: phiên bản 1.1.1, mã 0x8003, trạng thái 0; theo sau là 32 byte busid.
const IMPORT: [u8; 8] = [0x01, 0x11, 0x80, 0x03, 0, 0, 0, 0];

#[derive(Serialize, Deserialize)]
struct Ticket {
    addr: EndpointAddr,
    relay: bool,
    secret: [u8; SECRET],
    bus: String,
}

async fn endpoint(relay: bool, relay_only: bool) -> io::Result<Endpoint> {
    let quic = QuicTransportConfig::builder()
        .max_idle_timeout(Some(LOST_AFTER.try_into().expect("nằm trong giới hạn")))
        .keep_alive_interval(Duration::from_secs(1))
        .default_path_max_idle_timeout(LOST_AFTER)
        .default_path_keep_alive_interval(Duration::from_secs(1))
        .build();
    let b = if relay { Endpoint::builder(presets::N0) } else { Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled) };
    let b = b.alpns(vec![ALPN.to_vec()]).transport_config(quic);
    let b = if relay_only { b.clear_ip_transports() } else { b };
    b.bind().await.map_err(io::Error::other)
}

fn bus_field(bus: &str) -> io::Result<[u8; 32]> {
    let ok = !bus.is_empty() && bus.len() < 32 && bus.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b));
    if !ok {
        return Err(io::Error::other(format!("busid '{bus}' không hợp lệ, ví dụ đúng: 1-4")));
    }
    let mut f = [0; 32];
    f[..bus.len()].copy_from_slice(bus.as_bytes());
    Ok(f)
}

pub async fn share(bus: String, server: String, relay: bool) -> io::Result<()> {
    let field = bus_field(&bus)?;
    let endpoint = endpoint(relay, false).await?;
    if relay && timeout(Duration::from_secs(10), endpoint.online()).await.is_err() {
        say("chưa nối được relay, chỉ dùng được trong mạng nội bộ");
    }
    let secret = SecretKey::generate().to_bytes();
    let ticket = Ticket { addr: endpoint.addr(), relay, secret, bus: bus.clone() };
    // Ai có mã này thì dùng được thiết bị. Bản thật sẽ đi qua ghép nối và phân quyền của FrameLab.
    println!("MÃ {}", BASE64URL_NOPAD.encode(&serde_json::to_vec(&ticket)?));
    say(format!("chia sẻ {bus} từ {server}"));
    let serve = async {
        while let Some(incoming) = endpoint.accept().await {
            let server = server.clone();
            tokio::spawn(async move {
                let Ok(conn) = incoming.await else { return };
                while let Ok((tx, rx)) = conn.accept_bi().await {
                    let server = server.clone();
                    tokio::spawn(async move {
                        if let Err(e) = serve(tx, rx, &server, &secret, &field).await {
                            say(format!("phiên kết thúc: {e}"));
                        }
                    });
                }
            });
        }
    };
    tokio::select! {
        _ = serve => {}
        _ = tokio::signal::ctrl_c() => {}
    }
    endpoint.close().await;
    Ok(())
}

async fn serve(mut tx: SendStream, mut rx: RecvStream, server: &str, secret: &[u8; SECRET], field: &[u8; 32]) -> io::Result<()> {
    let mut hello = [0; SECRET + 40];
    timeout(Duration::from_secs(10), rx.read_exact(&mut hello)).await?.map_err(io::Error::other)?;
    // Gộp mọi khác biệt rồi mới xét, để thời gian so không lộ phần đúng.
    let differ = hello[..SECRET].iter().zip(secret).fold(0, |d, (a, b)| d | (a ^ b));
    if differ != 0 {
        return Err(io::Error::other("sai mã"));
    }
    // Chỉ cho lấy đúng thiết bị được chia sẻ; máy chủ có thể đang đưa ra thiết bị khác.
    if hello[SECRET..SECRET + 8] != IMPORT || hello[SECRET + 8..] != *field {
        return Err(io::Error::other("xin thiết bị không được chia sẻ"));
    }
    let mut usb = TcpStream::connect(server).await?;
    usb.set_nodelay(true)?;
    usb.write_all(&hello[SECRET..]).await?;
    say("máy kia đang dùng thiết bị");
    let why = splice(&mut usb, &mut tx, &mut rx).await;
    let _ = tx.finish();
    say(format!("máy kia thôi dùng thiết bị ({why})"));
    Ok(())
}

/// Chuyển tiếp tới khi một phía đóng.
async fn splice(tcp: &mut TcpStream, tx: &mut SendStream, rx: &mut RecvStream) -> String {
    let (mut r, mut w) = tcp.split();
    let end = |side: &str, r: io::Result<u64>| r.map_or_else(|e| format!("{side}: {e}"), |n| format!("{side} đóng sau {n} byte"));
    tokio::select! {
        r = tokio::io::copy(&mut r, tx) => end("phía USB/IP", r),
        r = tokio::io::copy(rx, &mut w) => end("phía mạng", r),
    }
}

async fn usbip(args: &[&str]) -> io::Result<String> {
    let programs = std::env::var_os("ProgramFiles").unwrap_or(r"C:\Program Files".into());
    let out = Command::new(PathBuf::from(programs).join(r"USBip\usbip.exe")).args(args).kill_on_drop(true).output().await?;
    let text = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).trim().to_string();
    if out.status.success() { Ok(text) } else { Err(io::Error::other(format!("usbip-win2: {text}"))) }
}

pub async fn attach(code: String, relay_only: bool, low_latency: bool) -> io::Result<()> {
    let raw = BASE64URL_NOPAD.decode(code.trim().as_bytes()).map_err(|_| io::Error::other("mã không đúng"))?;
    let ticket: Ticket = serde_json::from_slice(&raw)?;
    bus_field(&ticket.bus)?;
    let endpoint = endpoint(ticket.relay, relay_only).await?;
    let port = Arc::new(std::sync::Mutex::new(None));
    let run = async {
        let mut last = String::new();
        loop {
            if let Err(e) = session(&endpoint, &ticket, low_latency, &port).await
                && last != e.to_string()
            {
                last = e.to_string();
                say(format!("chưa dùng được, sẽ thử lại: {last}"));
            }
            sleep(Duration::from_millis(500)).await;
        }
    };
    tokio::select! {
        _ = run => {}
        _ = tokio::signal::ctrl_c() => {}
    }
    let left = port.lock().unwrap().take();
    if let Some(n) = left {
        let _ = usbip(&["detach", "-p", &n]).await;
    }
    endpoint.close().await;
    Ok(())
}

type HubPort = Arc<std::sync::Mutex<Option<String>>>;

async fn session(endpoint: &Endpoint, t: &Ticket, low_latency: bool, port: &HubPort) -> io::Result<()> {
    let conn = timeout(Duration::from_secs(20), endpoint.connect(t.addr.clone(), ALPN))
        .await
        .map_err(|_| io::Error::other("máy kia không trả lời"))?
        .map_err(io::Error::other)?;
    let result = plugged(&conn, t, low_latency, port).await;
    conn.close(0u32.into(), b"");
    result
}

async fn plugged(conn: &Connection, t: &Ticket, low_latency: bool, port: &HubPort) -> io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let local = listener.local_addr()?.port().to_string();
    let bus = t.bus.clone();
    let hub = port.clone();
    let mut driver = tokio::spawn(async move {
        let mode = if low_latency { "low-latency" } else { "zero-copy" };
        let n = usbip(&["-t", &local, "attach", "--terse", "-r", "127.0.0.1", "-b", &bus, "--once", "--receive-mode", mode]).await?;
        *hub.lock().unwrap() = Some(n);
        Ok::<_, io::Error>(())
    });
    let mut tcp = tokio::select! {
        c = listener.accept() => c?.0,
        r = &mut driver => return Err(r.map_err(io::Error::other)?.err().unwrap_or_else(|| io::Error::other("driver không nối tới"))),
        _ = sleep(Duration::from_secs(20)) => return Err(io::Error::other("driver không nối tới")),
    };
    drop(listener);
    tcp.set_nodelay(true)?;
    let (mut tx, mut rx) = conn.open_bi().await.map_err(io::Error::other)?;
    tx.write_all(&t.secret).await.map_err(io::Error::other)?;
    let path = async {
        let mut old = None;
        loop {
            if let Some(p) = conn.paths().iter().find(|p| p.is_selected())
                && old != Some(p.is_relay())
            {
                old = Some(p.is_relay());
                say(format!("đường đi: {}, rtt {:.1} ms", if p.is_relay() { "relay" } else { "trực tiếp" }, p.rtt().as_secs_f64() * 1000.0));
            }
            sleep(Duration::from_millis(500)).await;
        }
    };
    say("đã nối, đang cắm vào Windows");
    let why = tokio::select! {
        w = splice(&mut tcp, &mut tx, &mut rx) => w,
        _ = path => unreachable!(),
    };
    drop(tcp);
    // Driver tự rút thiết bị khi TCP đóng; chờ lệnh cắm xong để không chồng lên lần sau.
    let attached = timeout(Duration::from_secs(20), driver).await;
    port.lock().unwrap().take();
    match attached {
        Ok(Ok(Err(e))) => Err(e),
        _ => {
            say(format!("mất thiết bị ({why})"));
            Ok(())
        }
    }
}
