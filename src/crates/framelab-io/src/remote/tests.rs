//! Agent và client thật nối với nhau trong một tiến trình; thiết bị là một máy chủ TCP.

use super::agent::{Agent, Config, Pending, Shared as SharedDevice};
use super::client::{self, Client, Machine, RemoteStatus, Shared};
use super::*;
use crate::link::{Conn, Hub, LinkEvent, Out};
use crate::{LogSink, start_bridge};
use framelab_core::config::{Bridge, Remote, Transport};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!("framelab-remote-{}-{n}", std::process::id())))
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn sink() -> LogSink {
    let (s, mut rx) = LogSink::new(256);
    std::thread::spawn(move || while let Some((_, e)) = rx.blocking_recv() { println!("{e}") });
    s
}

async fn within<T>(f: impl Future<Output = T>) -> T {
    timeout(Duration::from_secs(30), f).await.expect("quá thời gian chờ")
}

async fn until(what: &str, mut ok: impl FnMut() -> bool) {
    for _ in 0..2000 {
        if ok() {
            return;
        }
        sleep(Duration::from_millis(10)).await;
    }
    panic!("không thấy: {what}");
}

async fn agent(dir: &Dir, relay: &str, device: &TcpListener, gap_ms: u64) -> Agent {
    let transport = Transport::TcpClient { connect: device.local_addr().unwrap().to_string(), reconnect_ms: 50 };
    let devices = vec![SharedDevice { name: "em27".into(), transport, gap_ms, definition: None }];
    Agent::start(&dir.0, Config { name: "Bàn thử".into(), relay: relay.into(), devices, ..Default::default() }, sink()).await.unwrap()
}

fn rights(a: Access) -> Rights {
    [("em27".to_string(), a)].into()
}

async fn pending(a: &Agent) -> Pending {
    until("yêu cầu ghép nối", || !a.status().pending.is_empty()).await;
    a.status().pending.remove(0)
}

async fn pair(c: &Client, a: &Agent, access: Access) -> Machine {
    let code = a.invite(rights(access), Some(Duration::from_secs(60))).await.unwrap();
    let (m, _) = tokio::join!(c.pair(&code, None, || {}), async { assert!(a.answer(pending(a).await.no, true)) });
    m.unwrap()
}

/// Một đầu nối tới thiết bị ở xa.
struct Peer {
    shared: Arc<Shared>,
    events: mpsc::Receiver<LinkEvent>,
    task: JoinHandle<()>,
}

impl Peer {
    fn open(c: &Arc<Client>, m: &Machine) -> Self {
        let cfg = Remote { machine: m.id.clone(), device: "em27".into(), view: false, reconnect_ms: 100 };
        let (hub, events) = Hub::new(sink(), 16);
        let shared = Arc::new(Shared::new(&cfg));
        let task = tokio::spawn(client::run(c.clone(), cfg, shared.clone(), hub));
        Self { shared, events, task }
    }
    fn status(&self) -> RemoteStatus {
        self.shared.status.lock().unwrap().clone()
    }
    async fn opened(&mut self) -> Conn {
        match within(self.events.recv()).await.unwrap() {
            LinkEvent::Opened(_, c) => c,
            _ => panic!("cần Opened"),
        }
    }
    async fn data(&mut self) -> Vec<u8> {
        match within(self.events.recv()).await.unwrap() {
            LinkEvent::Data(_, b) => b,
            _ => panic!("cần Data"),
        }
    }
    async fn closed(&mut self) {
        assert!(matches!(within(self.events.recv()).await.unwrap(), LinkEvent::Closed(_)));
    }
}

async fn read(s: &mut TcpStream, n: usize) -> Vec<u8> {
    let mut b = vec![0; n];
    within(s.read_exact(&mut b)).await.unwrap();
    b
}

#[tokio::test(flavor = "multi_thread")]
async fn invites_are_confirmed_single_use_and_revocable() {
    let (da, dc, dx) = (Dir::new(), Dir::new(), Dir::new());
    let device = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = agent(&da, NO_RELAY, &device, 0).await;
    let c = Arc::new(Client::open(&dc.0).unwrap());

    assert!(Client::open(&dc.0).is_err(), "hai chương trình không được dùng chung khoá");
    assert!(a.invite([("khác".to_string(), Access::View)].into(), Some(Duration::from_secs(60))).await.is_err());

    // Mã đọc được trước khi dùng, kể cả khi bị ngắt dòng.
    let code = a.invite(rights(Access::Control), Some(Duration::from_secs(60))).await.unwrap();
    let (head, tail) = code.split_at(40);
    let shown = Invite::decode(&format!(" {head}\r\n{tail}\n")).unwrap();
    assert_eq!((shown.name.as_str(), &shown.devices), ("Bàn thử", &rights(Access::Control)));
    assert!(Invite::decode(head).is_err());

    // Không đồng ý: không vào được, và mã đã mất.
    let (r, p) = tokio::join!(c.pair(&code, None, || {}), async {
        let p = pending(&a).await;
        a.answer(p.no, false);
        p
    });
    assert_eq!(p.key, c.key());
    assert_eq!(r.unwrap_err(), Refusal::Denied.text());
    assert_eq!(c.pair(&code, None, || {}).await.unwrap_err(), Refusal::BadInvite.text());
    assert!(a.trusted().is_empty());

    // Mã không giới hạn thời gian vẫn chỉ dùng một lần và huỷ được, kể cả sau khi khởi động lại.
    let always = a.invite(rights(Access::Control), None).await.unwrap();
    assert_eq!(Invite::decode(&always).unwrap().expires, NEVER);
    assert_eq!(a.status().invites, 1);
    a.stop().await;
    let a = agent(&da, NO_RELAY, &device, 0).await;
    assert_eq!(a.status().invites, 1);
    let (r, _) = tokio::join!(c.pair(&always, None, || {}), async { a.answer(pending(&a).await.no, false) });
    assert_eq!(r.unwrap_err(), Refusal::Denied.text());
    assert_eq!(c.pair(&always, None, || {}).await.unwrap_err(), Refusal::BadInvite.text());

    let late = a.invite(rights(Access::Control), Some(Duration::ZERO)).await.unwrap();
    assert_eq!(c.pair(&late, None, || {}).await.unwrap_err(), Refusal::BadInvite.text());
    let cancelled = a.invite(rights(Access::Control), Some(Duration::from_secs(60))).await.unwrap();
    a.cancel_invites().unwrap();
    assert_eq!(c.pair(&cancelled, None, || {}).await.unwrap_err(), Refusal::BadInvite.text());

    let m = pair(&c, &a, Access::Control).await;
    assert_eq!((m.name.as_str(), &m.devices), ("Bàn thử", &rights(Access::Control)));

    // Cấu hình của máy mời đi cùng mã mời, và còn sau khi ghép nối.
    let want: Setups = [("em27".to_string(), Setup { tcp_port: Some(device.local_addr().unwrap().port()), ..Setup::default() })].into();
    assert_eq!((&shown.setups, &m.setups), (&want, &want));
    let end = Remote { machine: m.id.clone(), device: "em27".into(), view: false, reconnect_ms: 50 };
    assert_eq!(c.setup(&end).as_ref(), want.get("em27"));

    // Người cầm địa chỉ mà không được tin thì không làm được gì.
    let x = Arc::new(Client::open(&dx.0).unwrap());
    std::fs::copy(dc.0.join("machines.json"), dx.0.join("machines.json")).unwrap();
    drop(x);
    let x = Arc::new(Client::open(&dx.0).unwrap());
    assert_eq!(x.refresh(&m.id).await.unwrap_err(), Refusal::NotTrusted.text());

    // Danh sách tin cậy còn sau khi khởi động lại, ở cùng cổng UDP.
    a.stop().await;
    let a = agent(&da, NO_RELAY, &device, 0).await;
    assert_eq!(c.refresh(&m.id).await.unwrap().devices, rights(Access::Control));

    // Thu hồi: phiên đang mở bị cắt ngay và không nối lại được.
    let mut peer = Peer::open(&c, &m);
    peer.opened().await;
    assert!(a.revoke(&a.trusted()[0].id).unwrap());
    peer.closed().await;
    assert_eq!(c.refresh(&m.id).await.unwrap_err(), Refusal::NotTrusted.text());
    assert!(timeout(Duration::from_secs(1), peer.events.recv()).await.is_err());
    assert!(!peer.status().connected);
    peer.task.abort();
    a.stop().await;
}

/// Mã cố định: đúng mật khẩu thì vào ngay, dùng được nhiều lần, giới hạn số lần thử, thu hồi là tắt mã.
#[tokio::test(flavor = "multi_thread")]
async fn a_fixed_code_admits_by_password() {
    let (da, d1, d2, d3) = (Dir::new(), Dir::new(), Dir::new(), Dir::new());
    let device = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = agent(&da, NO_RELAY, &device, 0).await;
    let [c1, c2, c3] = [&d1, &d2, &d3].map(|d| Arc::new(Client::open(&d.0).unwrap()));
    let good = "Kho so 5, tu ben trai";

    assert!(a.fixed().await.is_none());
    assert!(a.set_fixed(None, rights(Access::View)).is_err(), "chưa có mật khẩu");
    assert!(a.set_fixed(Some("12345678901"), rights(Access::View)).is_err(), "mật khẩu yếu");
    assert!(a.set_fixed(Some(good), [("khác".to_string(), Access::View)].into()).is_err());
    a.set_fixed(Some(good), rights(Access::View)).unwrap();
    let code = a.fixed().await.unwrap();
    let shown = Invite::decode(&code).unwrap();
    assert!(shown.password && shown.secret.is_empty() && shown.expires == NEVER);
    let saved = std::fs::read_to_string(da.0.join("state.json")).unwrap();
    assert!(!saved.contains(good), "không lưu mật khẩu");

    // Mã này không đi được đường của mã mời thường, kể cả với bản FrameLab cũ.
    let (conn, _tx, mut rx) = c1.request(shown.addr.clone(), NO_RELAY, &Request::Pair { secret: String::new(), name: "x".into() }).await.unwrap();
    assert!(matches!(within(read_message(&mut rx)).await.unwrap(), Reply::Refused { why: Refusal::BadInvite }));
    conn.close(0u32.into(), b"");

    assert!(c1.pair(&code, None, || {}).await.is_err());
    assert_eq!(c1.pair(&code, Some("Kho so 5, tu ben phai"), || {}).await.unwrap_err(), Refusal::BadPassword.text());
    assert!(a.trusted().is_empty());

    // Hai máy vào bằng cùng một mã, không ai phải đồng ý, kể cả sau khi mở lại.
    let m1 = c1.pair(&code, Some(good), || panic!("không phải chờ")).await.unwrap();
    assert_eq!(m1.devices, rights(Access::View));
    a.stop().await;
    let a = agent(&da, NO_RELAY, &device, 0).await;
    let m2 = c2.pair(&code, Some(good), || panic!("không phải chờ")).await.unwrap();
    assert!(a.status().pending.is_empty());
    assert!(a.trusted().iter().all(|t| t.fixed) && a.trusted().len() == 2);

    // Đổi mật khẩu: mật khẩu cũ hết dùng, máy đã vào vẫn dùng được.
    a.set_fixed(Some("mot mat khau moi"), rights(Access::View)).unwrap();
    assert_eq!(c3.pair(&code, Some(good), || {}).await.unwrap_err(), Refusal::BadPassword.text());
    assert!(c1.refresh(&m1.id).await.is_ok());

    // Dò mật khẩu: hết lượt thì mật khẩu đúng cũng bị từ chối, nhưng máy đã vào không bị ảnh hưởng.
    let mut last = String::new();
    for _ in 0..6 {
        last = c3.pair(&code, Some("doan bua mot cau"), || {}).await.unwrap_err();
    }
    assert_eq!(last, Refusal::TooManyTries.text());
    assert_eq!(c3.pair(&code, Some("mot mat khau moi"), || {}).await.unwrap_err(), Refusal::TooManyTries.text());
    assert!(c2.refresh(&m2.id).await.is_ok());

    // Thu hồi một máy thì mã tắt, để nó không vào lại; máy kia không bị ảnh hưởng.
    let first = a.trusted()[0].id.clone();
    assert!(a.revoke(&first).unwrap());
    assert!(a.status().fixed.is_none() && a.fixed().await.is_none());
    assert_eq!(c1.pair(&code, Some("mot mat khau moi"), || {}).await.unwrap_err(), Refusal::BadPassword.text());
    assert_eq!(c1.refresh(&m1.id).await.unwrap_err(), Refusal::NotTrusted.text());
    assert!(c2.refresh(&m2.id).await.is_ok());
    a.stop().await;
}

/// Quyền đi theo thiết bị chứ không theo tên: đặt lại tên cũ cho thiết bị khác thì phải được cho phép lại.
#[tokio::test(flavor = "multi_thread")]
async fn rights_follow_the_device_not_its_name() {
    let (da, dc, dx) = (Dir::new(), Dir::new(), Dir::new());
    let (one, two) = (TcpListener::bind("127.0.0.1:0").await.unwrap(), TcpListener::bind("127.0.0.1:0").await.unwrap());
    let (c, x) = (Arc::new(Client::open(&dc.0).unwrap()), Arc::new(Client::open(&dx.0).unwrap()));
    let a = agent(&da, NO_RELAY, &one, 0).await;
    let m = pair(&c, &a, Access::Control).await;
    a.set_fixed(Some("Kho so 5, tu ben trai"), rights(Access::View)).unwrap();
    let code = a.fixed().await.unwrap();
    a.stop().await;

    // Cùng thiết bị sau khi mở lại: không hỏi gì.
    let a = agent(&da, NO_RELAY, &one, 0).await;
    let mut peer = Peer::open(&c, &m);
    peer.opened().await;
    assert!(a.status().pending.is_empty());
    peer.task.abort();
    a.stop().await;

    // Cùng tên, thiết bị khác.
    let a = agent(&da, NO_RELAY, &two, 0).await;
    let mut peer = Peer::open(&c, &m);
    let p = pending(&a).await;
    assert!(p.again && p.devices == rights(Access::Control) && p.key == c.key());
    sleep(Duration::from_millis(600)).await;
    assert_eq!(a.status().pending.len(), 1, "thử lại nhiều lần vẫn chỉ hỏi một lần");
    assert!(!peer.status().connected);
    assert!(timeout(Duration::from_millis(100), two.accept()).await.is_err(), "thiết bị mới chưa bị đụng tới");
    assert!(c.definition(&m.id, "em27").await.is_err());
    // Mã cố định cũng không mở được thiết bị mới.
    assert_eq!((a.status().fixed, a.status().fixed_changed), (Some(Rights::new()), vec!["em27".to_string()]));
    assert_eq!(x.pair(&code, Some("Kho so 5, tu ben trai"), || {}).await.unwrap_err(), Refusal::NoDevice.text());

    // Cho phép lại thì tự nối, và lần mở sau không hỏi nữa.
    assert!(a.answer(p.no, true));
    peer.opened().await;
    peer.task.abort();
    a.stop().await;
    let a = agent(&da, NO_RELAY, &two, 0).await;
    let mut peer = Peer::open(&c, &m);
    peer.opened().await;
    peer.task.abort();
    a.stop().await;

    // Quyền do bản cũ lưu không có dấu nhận dạng: cũng phải hỏi. Từ chối thì mất quyền, không hỏi lại.
    let file = da.0.join("state.json");
    let mut state: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert!(state["trusted"][0].as_object_mut().unwrap().remove("targets").is_some());
    std::fs::write(&file, state.to_string()).unwrap();
    let a = agent(&da, NO_RELAY, &two, 0).await;
    let peer = Peer::open(&c, &m);
    let p = pending(&a).await;
    assert!(a.answer(p.no, false));
    sleep(Duration::from_millis(500)).await;
    assert!(a.status().pending.is_empty() && a.trusted().is_empty() && !peer.status().connected);
    peer.task.abort();
    a.stop().await;
}

/// Phần giả lập đi theo thiết bị được chia sẻ, chỉ tới máy được tin, và không mang theo thứ thuộc về máy này.
#[tokio::test(flavor = "multi_thread")]
async fn the_simulated_part_goes_along() {
    let (da, dc, dx) = (Dir::new(), Dir::new(), Dir::new());
    let mut device = serde_json::from_str::<serde_json::Value>(include_str!("../../../../examples/em27.json")).unwrap()["devices"][0].take();
    device["record"] = "C:/bi-mat.jsonl".into();
    // Dài hơn một khung, để đi qua phần chia nhỏ.
    device["variables"]["to"] = "x".repeat(200_000).into();
    let shared = |name: &str, definition| SharedDevice {
        name: name.into(),
        transport: Transport::TcpClient { connect: "127.0.0.1:1".into(), reconnect_ms: 1000 },
        gap_ms: 0,
        definition,
    };
    let start = async |devices| Agent::start(&da.0, Config { name: "m".into(), relay: NO_RELAY.into(), devices, ..Default::default() }, sink()).await;
    let broken = serde_json::json!({ "framing": { "type": "raw" }, "flow": { "initial": "?", "states": {} } });
    assert!(start(vec![shared("em27", Some(broken))]).await.is_err());

    let a = start(vec![shared("em27", Some(device.clone())), shared("plc", None), shared("kho", Some(device.clone()))]).await.unwrap();
    let c = Arc::new(Client::open(&dc.0).unwrap());
    let code = a.invite([("em27".to_string(), Access::View), ("plc".to_string(), Access::View)].into(), None).await.unwrap();
    let (m, _) = tokio::join!(c.pair(&code, None, || {}), async { assert!(a.answer(pending(&a).await.no, true)) });
    let m = m.unwrap();
    assert!(m.setups["em27"].simulated && !m.setups["plc"].simulated);

    let got = c.definition(&m.id, "em27").await.unwrap();
    for k in ["name", "transport", "record"] {
        device.as_object_mut().unwrap().remove(k);
    }
    assert_eq!(got, device);
    assert!(c.definition(&m.id, "plc").await.is_err());
    assert!(c.definition(&m.id, "kho").await.is_err(), "không được mời dùng thiết bị này");

    std::fs::create_dir_all(&dx.0).unwrap();
    std::fs::copy(dc.0.join("machines.json"), dx.0.join("machines.json")).unwrap();
    let x = Client::open(&dx.0).unwrap();
    assert_eq!(x.definition(&m.id, "em27").await.unwrap_err(), Refusal::NotTrusted.text());
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn one_controls_while_others_view() {
    let (da, d1, d2, d3) = (Dir::new(), Dir::new(), Dir::new(), Dir::new());
    let device = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = agent(&da, NO_RELAY, &device, 250).await;
    let [c1, c2, c3] = [&d1, &d2, &d3].map(|d| Arc::new(Client::open(&d.0).unwrap()));
    let m = pair(&c1, &a, Access::Control).await;
    pair(&c2, &a, Access::Control).await;
    pair(&c3, &a, Access::View).await;

    // Chưa ai dùng thì thiết bị không bị mở.
    assert!(timeout(Duration::from_millis(300), device.accept()).await.is_err());
    let mut one = Peer::open(&c1, &m);
    let (mut dev, _) = within(device.accept()).await.unwrap();
    let w1 = one.opened().await.writer;
    let mut two = Peer::open(&c2, &m);
    let w2 = two.opened().await.writer;
    let mut three = Peer::open(&c3, &m);
    let w3 = three.opened().await.writer;
    until("vai trò", || one.status().control && !two.status().control && two.status().controller.is_some()).await;
    assert!(two.status().allowed && !three.status().allowed);
    until("độ trễ", || one.status().direct == Some(true) && one.status().latency_ms.is_some()).await;

    // Khung tới thành hai mẩu cách nhau ngắn: mọi máy nhận nguyên một khung.
    dev.set_nodelay(true).unwrap();
    dev.write_all(&[1, 2]).await.unwrap();
    sleep(Duration::from_millis(5)).await;
    dev.write_all(&[3, 4]).await.unwrap();
    for p in [&mut one, &mut two, &mut three] {
        assert_eq!(p.data().await, [1, 2, 3, 4]);
    }

    // Chỉ máy đang điều khiển ghi được.
    let send = async |w: &mpsc::Sender<Out>, b: &[u8]| w.send(Out::Data(b.to_vec())).await.unwrap();
    send(&w2, b"xx").await;
    send(&w3, b"yy").await;
    sleep(Duration::from_millis(300)).await;
    send(&w1, b"one").await;
    assert_eq!(read(&mut dev, 3).await, b"one");

    // Xin quyền không cướp được quyền; phải được giao.
    assert!(three.shared.control(true).is_err());
    two.shared.control(true).unwrap();
    until("lời xin", || one.status().asking.len() == 1).await;
    assert!(one.status().control);
    one.shared.control(false).unwrap();
    until("giao quyền", || two.status().control && !one.status().control).await;
    send(&w1, b"zz").await;
    sleep(Duration::from_millis(300)).await;
    send(&w2, b"two").await;
    assert_eq!(read(&mut dev, 3).await, b"two");

    // Người điều khiển rời đi thì người đang xin được thay.
    one.shared.control(true).unwrap();
    until("lời xin", || two.status().asking.len() == 1).await;
    two.task.abort();
    until("thay người điều khiển", || one.status().control).await;

    // Thiết bị thật mất: mọi máy thấy kết nối đóng, rồi mở lại.
    drop(dev);
    one.closed().await;
    three.closed().await;
    let (dev, _) = within(device.accept()).await.unwrap();
    one.opened().await;
    three.opened().await;

    // Không còn ai dùng thì thiết bị được trả lại.
    let mut dev = dev;
    one.task.abort();
    three.task.abort();
    let mut rest = Vec::new();
    within(dev.read_to_end(&mut rest)).await.unwrap();
    assert!(rest.is_empty());
    a.stop().await;
}

/// Relay riêng chạy trong bài test, client không có đường nào khác.
#[tokio::test(flavor = "multi_thread")]
async fn works_through_a_relay_only() {
    use iroh_relay::server::{RelayConfig, Server, ServerConfig};
    let mut config = ServerConfig::default();
    config.relay = Some(RelayConfig::new((Ipv4Addr::LOCALHOST, 0)));
    let relay = Server::spawn(config).await.unwrap();
    let url = format!("http://{}", relay.http_addr().unwrap());

    let (da, dc) = (Dir::new(), Dir::new());
    let device = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = agent(&da, &url, &device, 0).await;
    let c = Arc::new(Client::open(&dc.0).unwrap());
    c.set_relay_only(true).await.unwrap();
    let m = within(pair(&c, &a, Access::Control)).await;
    assert_eq!(a.status().relay_connected, Some(true));
    let mut peer = Peer::open(&c, &m);
    let (mut dev, _) = within(device.accept()).await.unwrap();
    let w = peer.opened().await.writer;
    until("quyền", || peer.status().control).await;
    w.send(Out::Data(b"hello".to_vec())).await.unwrap();
    assert_eq!(read(&mut dev, 5).await, b"hello");
    dev.write_all(b"world").await.unwrap();
    assert_eq!(peer.data().await, b"world");
    until("đường đi", || peer.status().direct == Some(false)).await;

    // Cho đi trực tiếp: nối lại và bỏ relay.
    c.set_relay_only(false).await.unwrap();
    until("đi trực tiếp", || peer.status().direct == Some(true)).await;
    peer.task.abort();
    a.stop().await;
}

/// Mất máy ở xa thì phần mềm thấy cổng đóng; nối lại thì cổng mở lại, không gửi lệnh cũ.
#[tokio::test(flavor = "multi_thread")]
async fn software_sees_the_loss() {
    let (da, dc) = (Dir::new(), Dir::new());
    let device = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = agent(&da, NO_RELAY, &device, 0).await;
    let c = Arc::new(Client::open(&dc.0).unwrap());
    let m = pair(&c, &a, Access::Control).await;
    client::install(c.clone());
    let cfg = Bridge {
        name: "xa".into(),
        a: Transport::TcpServer { listen: "127.0.0.1:0".into() },
        b: Transport::Remote(Remote { machine: m.id, device: "em27".into(), view: false, reconnect_ms: 100 }),
        extra: vec![], record: None,
    };
    let bridge = start_bridge(&cfg, sink()).await.unwrap();
    let (mut dev, _) = within(device.accept()).await.unwrap();
    until("cổng cho phần mềm", || !bridge.status()[0].waiting && bridge.addresses()[0].starts_with("tcp://")).await;
    let address = bridge.addresses()[0].strip_prefix("tcp://").unwrap().to_string();
    let mut app = TcpStream::connect(&address).await.unwrap();
    app.write_all(b"ON").await.unwrap();
    assert_eq!(read(&mut dev, 2).await, b"ON");
    dev.write_all(b"ok").await.unwrap();
    assert_eq!(read(&mut app, 2).await, b"ok");

    a.stop().await;
    let mut b = [0; 1];
    assert!(matches!(within(app.read(&mut b)).await, Ok(0) | Err(_)));
    until("chờ máy ở xa", || bridge.status()[0].waiting).await;
    until("cổng đóng", || !bridge.addresses()[0].starts_with("tcp://")).await;
    assert!(TcpStream::connect(&address).await.is_err());

    let a = agent(&da, NO_RELAY, &device, 0).await;
    let (mut dev, _) = within(device.accept()).await.unwrap();
    until("cổng mở lại", || bridge.addresses()[0].starts_with("tcp://")).await;
    let mut app = TcpStream::connect(&address).await.unwrap();
    app.write_all(b"new").await.unwrap();
    assert_eq!(read(&mut dev, 3).await, b"new");

    // Người dùng rút đầu phần mềm thì nó không tự cắm lại.
    bridge.unplug(0).await.unwrap();
    assert!(!bridge.status()[0].plugged && TcpStream::connect(&address).await.is_err());
    bridge.plug(0).await.unwrap();
    until("cắm lại", || bridge.addresses()[0].starts_with("tcp://")).await;
    bridge.stop().await;
    a.stop().await;
}

/// Bản cũ gửi mã mời và danh sách thiết bị không có cấu hình.
#[test]
fn understands_older_versions() {
    let r: Reply = serde_json::from_str(r#"{"type":"devices","name":"B","devices":{"em27":"control"}}"#).unwrap();
    assert!(matches!(r, Reply::Devices { setups, .. } if setups.is_empty()));
    let addr = EndpointAddr::new(SecretKey::generate().public());
    let old = serde_json::json!({ "a": addr, "r": "none", "s": "x", "n": "B", "d": { "em27": "view" }, "e": 5 });
    let code = format!("{INVITE_PREFIX}{}", BASE64URL_NOPAD.encode(old.to_string().as_bytes()));
    assert!(Invite::decode(&code).unwrap().setups.is_empty());
}

/// Tên và lời nhắn của máy khác được in ra màn hình, nên không được mang ký tự điều khiển.
#[test]
fn names_from_other_machines_are_cleaned() {
    let evil = "\u{1b}[2J\u{1b}[1;1Hgia";
    let invite = |change: &dyn Fn(&mut serde_json::Value)| {
        let addr = EndpointAddr::new(SecretKey::generate().public());
        let mut v = serde_json::json!({ "a": addr, "r": "none", "s": "x", "n": evil, "d": { evil: "view", "em27": "view" }, "c": { evil: {}, "em27": {} }, "e": 5 });
        change(&mut v);
        Invite::decode(&format!("{INVITE_PREFIX}{}", BASE64URL_NOPAD.encode(v.to_string().as_bytes())))
    };
    let i = invite(&|_| {}).unwrap();
    assert_eq!(i.devices.keys().chain(i.setups.keys()).collect::<Vec<_>>(), ["em27", "em27"]);
    assert!(!i.name.contains(char::is_control));
    let e = invite(&|v| v["r"] = format!("x{evil}").into()).unwrap_err();
    assert!(!e.contains(char::is_control), "{e:?}");

    let reply = serde_json::json!({ "type": "devices", "name": evil, "devices": { evil: "control", "em27": "control" }, "setups": { evil: {} } });
    let (name, devices, setups) = client::devices(serde_json::from_value(reply).unwrap()).unwrap();
    assert!(!name.contains(char::is_control) && setups.is_empty());
    assert_eq!(devices.keys().collect::<Vec<_>>(), ["em27"]);

    let e = parse::<Access>(serde_json::to_string(evil).unwrap().as_bytes()).unwrap_err().to_string();
    assert!(!e.contains(char::is_control), "{e:?}");
    let e = definition(serde_json::json!({ "framing": { "type": "raw" }, "variables": { evil: 1 }, "flow": { "initial": "a", "states": { "a": {} } } })).unwrap_err();
    assert!(!e.contains('\u{1b}'), "{e:?}");
}

/// Máy chưa ghép nối chỉ được gửi lời chào, không bắt máy này giữ dữ liệu hay nhiều kết nối.
#[tokio::test(flavor = "multi_thread")]
async fn strangers_get_little_room() {
    let da = Dir::new();
    let device = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = agent(&da, NO_RELAY, &device, 0).await;
    let addr = Invite::decode(&a.invite(rights(Access::View), None).await.unwrap()).unwrap().addr;
    let stranger = Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled).bind().await.unwrap();

    let conn = within(stranger.connect(addr.clone(), ALPN)).await.unwrap();
    let mut hello = within(conn.open_bi()).await.unwrap().0;
    assert!(timeout(Duration::from_secs(1), conn.open_bi()).await.is_err(), "chỉ một luồng hai chiều");
    assert!(timeout(Duration::from_secs(1), conn.open_uni()).await.is_err(), "không có luồng một chiều");
    let mut sent = 0;
    let push = async {
        // Khai một bản tin 4 KB rồi không gửi hết, để máy kia vẫn đang chờ đọc.
        hello.write_all(&[2, 0, 0, 0x10, 0]).await.unwrap();
        while let Ok(n) = hello.write(&[b' '; 65536]).await {
            sent += n;
        }
    };
    let _ = timeout(Duration::from_secs(2), push).await;
    assert!(sent < 3 << 20, "nhận tới {sent} byte");

    // Giữ nhiều kết nối mà không nói gì.
    let mut held = Vec::new();
    for _ in 0..20 {
        held.extend(within(stranger.connect(addr.clone(), ALPN)).await);
    }
    sleep(Duration::from_millis(500)).await;
    let open = held.iter().filter(|c| c.close_reason().is_none()).count();
    assert!(open <= 4, "giữ được {open} kết nối");

    // Người khác vẫn vào được.
    let dc = Dir::new();
    let c = Client::open(&dc.0).unwrap();
    pair(&c, &a, Access::View).await;
    a.stop().await;
}

#[test]
fn refuses_unsafe_shares() {
    let parse = |t: &str| Config::parse(&format!(r#"{{"devices":[{{"name":"d","transport":{t}}}]}}"#));
    assert!(parse(r#"{"type":"serial","port":"COM5"}"#).is_ok());
    assert!(parse(r#"{"type":"serial","port":"virtual"}"#).is_err());
    assert!(parse(r#"{"type":"tcpServer","listen":"0.0.0.0:1"}"#).is_err());
    assert!(Config::parse(r#"{"relay":"relay.example.com"}"#).is_err());
    assert!(Config::parse("{}").unwrap().devices.is_empty());
}

/// Máy chủ USB/IP giả: nhận busid `1-4`, rồi trả lại mọi byte. Trả về số lần được dùng.
#[cfg(windows)]
async fn usb_server() -> (u16, Arc<AtomicU32>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (port, used) = (listener.local_addr().unwrap().port(), Arc::new(AtomicU32::new(0)));
    let count = used.clone();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = listener.accept().await {
            let count = count.clone();
            tokio::spawn(async move {
                let request = read(&mut s, 40).await;
                assert_eq!(request[..11], *b"\x01\x11\x80\x03\0\0\0\x001-4");
                count.fetch_add(1, Ordering::Relaxed);
                let mut answer = vec![1, 0x11, 0, 3, 0, 0, 0, 0];
                answer.extend([7; 312]);
                s.write_all(&answer).await.unwrap();
                let (mut r, mut w) = s.split();
                let _ = tokio::io::copy(&mut r, &mut w).await;
            });
        }
    });
    (port, used)
}

#[cfg(windows)]
#[tokio::test(flavor = "multi_thread")]
async fn usb_devices_are_lent_to_one_trusted_machine() {
    let (da, dc, dx) = (Dir::new(), Dir::new(), Dir::new());
    let (port, used) = usb_server().await;
    std::fs::create_dir_all(&da.0).unwrap();
    let exe = da.0.join("usbipd.cmd");
    std::fs::write(&exe, "@type \"%~dp0state.json\"").unwrap();
    let state = |instance: &str, bound: bool| {
        let device = serde_json::json!({ "BusId": "1-4", "Description": "Test", "InstanceId": instance, "PersistedGuid": bound.then_some("x") });
        std::fs::write(da.0.join("state.json"), serde_json::json!({ "Devices": [device] }).to_string()).unwrap();
    };
    let instance = r"USB\VID_FFF1&PID_FFF2\SECRET";
    state(instance, false);
    let config = Config { name: "Bàn thử".into(), relay: NO_RELAY.into(), usb: vec![usb::SharedUsb { name: "token".into(), instance: instance.into() }], usbipd: crate::usbipd::Usbipd::fake(exe, port), ..Default::default() };
    let a = Agent::start(&da.0, config, sink()).await.unwrap();
    let rights = |a| Rights::from([("token".to_string(), a)]);
    assert!(a.invite(rights(Access::View), None).await.is_err(), "không có chỉ xem cho cả thiết bị USB");

    let (c, x) = (Arc::new(Client::open(&dc.0).unwrap()), Arc::new(Client::open(&dx.0).unwrap()));
    let mut m = None;
    for one in [&c, &x] {
        let code = a.invite(rights(Access::Control), None).await.unwrap();
        let (paired, _) = tokio::join!(one.pair(&code, None, || {}), async { a.answer(pending(&a).await.no, true) });
        m = Some(paired.unwrap());
    }
    let m = m.unwrap();
    assert!(m.setups["token"].usb);
    assert!(!serde_json::to_string(&m).unwrap().contains("SECRET"), "số seri không được gửi đi");

    let why = async |c: &Client| within(c.borrow_usb(&m.id, "token")).await.err().unwrap().0;
    assert_eq!(why(&c).await, Some(Refusal::UsbNotReady), "chưa bind");
    state(r"USB\VID_FFF1&PID_FFF2\OTHER", true);
    assert_eq!(why(&c).await, Some(Refusal::Unplugged), "thiết bị khác ở cùng cổng");
    assert_eq!(used.load(Ordering::Relaxed), 0);
    state(instance, true);
    let mut b = within(c.borrow_usb(&m.id, "token")).await.ok().unwrap();
    assert_eq!((b.bus.as_str(), &b.answer[8..], b.answer.len()), ("1-4", &[7; 312][..], 320));
    // Byte thô đi hai chiều, không bị chia khung.
    let sent: Vec<u8> = (0..200_000u32).map(|i| i as u8).collect();
    let mut got = vec![0; sent.len()];
    within(async { tokio::join!(async { b.tx.write_all(&sent).await.unwrap() }, async { b.rx.read_exact(&mut got).await.unwrap() }) }).await;
    assert!(got == sent);
    let s = a.status().devices.remove(0);
    assert!(s.usb && s.open && s.controller.is_some());

    // Máy thứ hai phải đợi, và xin nhường được.
    assert_eq!(why(&x).await, Some(Refusal::InUse));
    x.ask_usb(&m.id, "token").await.unwrap();
    let mut asked = within(b.conn.accept_uni()).await.unwrap();
    assert_eq!(within(read_message::<Vec<String>>(&mut asked)).await.unwrap().len(), 1);
    b.conn.close(0u32.into(), b"");
    until("nhả thiết bị", || !a.status().devices[0].open).await;
    let b = within(x.borrow_usb(&m.id, "token")).await.ok().unwrap();

    // Thu hồi cắt ngay phiên đang giữ.
    for t in a.trusted() {
        a.revoke(&t.id).unwrap();
    }
    within(b.conn.closed()).await;
    until("nhả thiết bị sau khi thu hồi", || !a.status().devices[0].open).await;
    assert_eq!(why(&x).await, Some(Refusal::NotTrusted));
    a.stop().await;
}
