//! Chạy các project mẫu với đồng hồ giả.

use framelab_core::preview::{Decoded, decode};
use framelab_core::{ConnId, Engine, Fault, Input, LogEvent, Output, load};
use std::sync::Arc;

struct Sim {
    engine: Engine,
    now: u64,
    sent: Vec<(u64, ConnId, Vec<u8>)>,
    closed: Vec<ConnId>,
    log: String,
}

impl Sim {
    fn new(json: &str) -> Self {
        let device = load(json).unwrap_or_else(|e| panic!("{e:#?}")).devices.remove(0);
        let engine = Engine::new(Arc::new(device));
        Self { engine, now: 0, sent: vec![], closed: vec![], log: String::new() }
    }

    fn input(&mut self, i: Input) {
        for o in self.engine.handle(self.now, i) {
            match o {
                Output::Send(id, b) => self.sent.push((self.now, id, b)),
                Output::Close(id) => self.closed.push(id),
                Output::Log(e) => self.log += &format!("{e}\n"),
            }
        }
    }

    fn connect(&mut self, id: ConnId) {
        self.input(Input::Connected(id, format!("c{id}")));
    }

    fn data(&mut self, id: ConnId, b: &[u8]) {
        self.input(Input::Data(id, b));
    }

    /// Chạy tới thời điểm `t`, dừng ở đúng từng hạn mà engine yêu cầu.
    fn until(&mut self, t: u64) {
        while let Some(d) = self.engine.next_deadline().filter(|d| *d <= t) {
            assert!(d >= self.now, "hạn {d} nằm trong quá khứ, hiện tại {}", self.now);
            self.now = d;
            self.input(Input::Tick);
        }
        self.now = t;
    }

    fn take(&mut self) -> Vec<(u64, ConnId, Vec<u8>)> {
        std::mem::take(&mut self.sent)
    }
}

const EM27: &str = include_str!("../../../examples/em27.json");
const SCALE: &str = include_str!("../../../examples/scale.json");

fn cmd(s: &str) -> Vec<u8> {
    [b"~\x010000", s.as_bytes(), b";\x03"].concat()
}
fn ok(s: &str) -> Vec<u8> {
    [b"\x02\x010000", s.as_bytes(), b"\x06;\x03"].concat()
}

fn em27() -> Sim {
    let mut s = Sim::new(EM27);
    s.connect(1);
    s
}

/// Các cặp lệnh/phản hồi ghi từ EM27 thật (NLS-EM27-01, UJ101.ST.H05.2) ngày 2026-12-25.
#[test]
fn em27_matches_recorded_device() {
    let mut s = em27();
    for (body, want) in [
        ("@QRYPDN", "@QRYPDNProduct Name: NLS-EM27-01\r\n\x06"),
        ("@QRYFWV", "@QRYFWVFirmware Version: UJ101.ST.H05.2\r\n\x06"),
        ("@QRYPDN*", "@QRYPDN\x06"),
        ("@QRYPDN^", "@QRYPDN\x06"),
        ("@SCNENA*", "@SCNENA1\x06"),
        ("@SCNENA&", "@SCNENA1\x06"),
        ("@SCNENA^", "@SCNENA0-1\x06"),
        ("@SCNMOD*", "@SCNMOD2\x06"),
        ("@SCNMOD^", "@SCNMOD0|2-4|7|15\x06"),
        ("@ORTSET*", "@ORTSET10000\x06"),
        ("@ORTSET^", "@ORTSET0-3600000\x06"),
        ("@TSUSET*", "@TSUSET0D\x06"),
        ("@TSUSET^", "@TSUSET00-FF\x06"),
        ("@CPRSET*", "@CPRSET\x06"),
        ("@232BAD^", "@232BAD0-8\x06"),
        ("@XYZABC*", "@XYZABC\x05"),
        ("@SCNENA*,MOD*;TSUENA*", "@SCNENA1\x06,MOD2\x06;TSUENA1\x06"),
        ("@SCN*", "@SCNMOD2\x06,ENA1\x06,TCE0\x06,TCT015404\x06,TCP015004\x06,TQT\x06,TQP\x06"),
        ("@C11*", "@C11DEF\x06,ENA0\x06,MIN4\x06,MAX48\x06,CHK0\x06,TCK0\x06"),
        ("#SCNENA01", "#SCNENA01\x15"),
        ("#SCNENA0", "#SCNENA0\x06"),
        ("#SCNENA*", "#SCNENA0\x06"),
        ("#SCNENA5", "#SCNENA5\x15"),
        ("#XYZABC1", "#XYZABC1\x05"),
        ("#SCNENA0,ENA5", "#SCNENA0\x06,ENA5\x15"),
    ] {
        s.data(1, &cmd(body));
        let want = [b"\x02\x010000", want.as_bytes(), b";\x03"].concat();
        assert_eq!(s.take(), [(0, 1, want)], "{body}");
    }
    // Lệnh trần, không có khung: máy thật không trả lời.
    s.data(1, b"SCNENA1");
    assert_eq!(s.take(), []);
}

#[test]
fn em27_on_reads_once_and_off_cancels() {
    let mut s = em27();
    s.data(1, &cmd("#SCNENA1"));
    s.until(5000);
    assert_eq!(s.take(), [(0, 1, ok("#SCNENA1")), (200, 1, b"QR-0001\r".to_vec())]);

    // Tắt khi đang đọc.
    s.data(1, &cmd("#SCNENA1"));
    s.until(5100);
    s.data(1, &cmd("#SCNENA0"));
    s.input(Input::Button("Quét"));
    s.until(9000);
    assert_eq!(s.take(), [(5000, 1, ok("#SCNENA1")), (5100, 1, ok("#SCNENA0"))]);
    assert!(s.log.contains("Nút bấm không có tác dụng ở trạng thái 'Tắt'"));

    // Bật lại khi đang đọc thì đếm lại từ đầu.
    s.data(1, &cmd("#SCNENA1"));
    s.until(9150);
    s.data(1, &cmd("#SCNENA1"));
    s.until(9999);
    assert_eq!(s.take().last().unwrap().0, 9350);

    // Hai lệnh dính nhau.
    s.data(1, &[cmd("#SCNENA1"), cmd("#SCNENA0")].concat());
    s.until(12000);
    assert_eq!(s.take(), [(9999, 1, ok("#SCNENA1")), (9999, 1, ok("#SCNENA0"))]);
}

#[test]
fn em27_byte_by_byte_and_variable_change() {
    let mut s = em27();
    s.input(Input::SetVariable("barcode", "https://example.com/a?b=1"));
    for b in cmd("#SCNENA1") {
        s.data(1, &[b]);
    }
    s.until(300);
    assert_eq!(s.take(), [(0, 1, ok("#SCNENA1")), (200, 1, b"https://example.com/a?b=1\r".to_vec())]);
}

#[test]
fn em27_output_format_and_restart() {
    let mut s = em27();
    s.data(1, &cmd("@CPRENA1,SET4142;CSUENA1,SET43;TSUSET0D0A"));
    s.data(1, &cmd("#TSUENA0"));
    s.take();
    s.input(Input::Button("Quét"));
    assert_eq!(s.take(), [(0, 1, b"ABQR-0001C".to_vec())]);

    // '#' mất khi tắt nguồn, '@' còn.
    s.data(1, &cmd("@SCNENA0"));
    s.input(Input::Restart);
    s.take();
    assert_eq!(s.engine.states()[0].1, "Tắt");
    s.data(1, &cmd("#SCNENA1"));
    s.until(300);
    assert_eq!(s.take()[1].2, b"ABQR-0001C\r\n");

    s.data(1, &cmd("@FACDEF"));
    s.take();
    s.input(Input::Button("Quét"));
    assert_eq!(s.take()[0].2, b"QR-0001\r");
}

#[test]
fn em27_replies_to_sender_but_reads_go_to_everyone() {
    let mut s = em27();
    s.connect(2);
    s.data(2, &cmd("#SCNENA1"));
    s.until(300);
    let got: Vec<_> = s.take().into_iter().map(|x| (x.0, x.1)).collect();
    assert_eq!(got, [(0, 2), (200, 1), (200, 2)]);
}

fn with_bcc(body: &[u8]) -> Vec<u8> {
    let bcc = body.iter().fold(3, |a, b| a ^ b);
    [&[2], body, &[3, bcc]].concat()
}

#[test]
fn scale_queues_requests_while_delaying() {
    let mut s = Sim::new(SCALE);
    s.connect(1);
    s.input(Input::SetVariable("weight", "-3.456"));
    s.data(1, &[with_bcc(b"R"), with_bcc(b"R")].concat());
    s.until(1000);
    let reply = with_bcc(b"WA   -3.46");
    assert_eq!(s.take(), [(50, 1, reply.clone()), (100, 1, reply)]);
    assert!(s.log.contains("Lần đọc thứ 2: -3.456 kg"), "{}", s.log);
}

#[test]
fn scale_rejects_bad_checksum_and_explains() {
    let mut s = Sim::new(SCALE);
    s.connect(1);
    s.data(1, b"\x02R\x03\x00");
    assert_eq!(s.take(), [(0, 1, vec![0x15])]);
    assert!(s.log.contains("checksum là 00, cần 51"), "{}", s.log);
}

#[test]
fn scale_connections_have_their_own_state() {
    let mut s = Sim::new(SCALE);
    s.connect(1);
    s.connect(2);
    s.data(1, &with_bcc(b"S\x01"));
    s.until(350);
    assert_eq!(s.take().iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), [(100, 1), (200, 1), (300, 1)]);
    // Đồng hồ nhảy xa: không gửi dồn các nhịp đã lỡ.
    s.now = 10_050;
    s.input(Input::Tick);
    assert_eq!(s.take().len(), 1);
    s.data(1, &with_bcc(b"S\x00"));
    s.until(12_000);
    assert_eq!(s.take(), []);
    s.data(2, &with_bcc(b"S\x01"));
    s.input(Input::Disconnected(2));
    assert_eq!(s.engine.next_deadline(), None);
    assert_eq!(s.engine.states().len(), 1);
}

#[test]
fn conditions_actions_and_disconnect() {
    let mut s = Sim::new(
        r#"{"schemaVersion":1,"devices":[{
        "name":"x","transport":{"type":"tcpServer","listen":"x"},
        "framing":{"type":"delimiter","end":"0A"},
        "variables":{"n":0},
        "messages":{"Line":{"fields":[{"type":"string","name":"text"}]},
                    "Out":{"fields":[{"type":"string","name":"v"}]}},
        "flow":{"initial":"a","states":{"a":{"on":[
          {"event":{"connected":true},"do":[{"sendRaw":"3E"}]},
          {"event":{"received":"Line"},"if":[{"left":"$n","op":">=","right":2}],"do":[{"send":"Out","with":{"v":"bye"}},{"disconnect":true}]},
          {"event":{"received":"Line"},"if":[{"left":"$msg.text","op":"!=","right":"skip"}],"do":[{"increment":{"n":1}},{"send":"Out","with":{"v":"$msg.text"}}]}
        ]}}}}]}"#,
    );
    s.connect(1);
    s.data(1, b"a\nskip\nb\nc\n");
    let sent: Vec<_> = s.take().into_iter().map(|x| x.2).collect();
    assert_eq!(sent, [&b">"[..], b"a\n", b"b\n", b"bye\n"]);
    assert_eq!(s.closed, [1]);
}

/// Dữ liệu bất kỳ, ở thời điểm bất kỳ, không được làm engine dừng.
#[test]
fn random_input_never_panics() {
    let mut seed = 42u64;
    let mut next = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let pool = [cmd("#SCNENA1"), cmd("@é*,"), with_bcc(b"R"), with_bcc(b"S\x01"), b"\x02".to_vec()].concat();
    for json in [EM27, SCALE] {
        let mut s = Sim::new(json);
        s.connect(1);
        for _ in 0..3000 {
            let a = next(pool.len() as u64) as usize;
            let mut chunk = pool[a..(a + next(30) as usize).min(pool.len())].to_vec();
            if next(4) == 0 {
                chunk.push(next(256) as u8);
            }
            s.data(1, &chunk);
            let t = s.now + next(80);
            s.until(t);
            s.log.clear();
            s.sent.clear();
        }
    }
}

#[test]
fn faults_change_only_the_requested_sends() {
    let reply = with_bcc(b"WA   12.50");
    let run = |fault, times| {
        let mut s = Sim::new(SCALE);
        s.connect(1);
        s.input(Input::Fault(Some(fault), times));
        s.data(1, &[with_bcc(b"R"), with_bcc(b"R")].concat());
        s.until(1000);
        (s.take().into_iter().map(|x| (x.0, x.2)).collect::<Vec<_>>(), s)
    };
    let normal = |t| (t, reply.clone());
    assert_eq!(run(Fault::NoReply, Some(1)).0, [normal(100)]);
    assert_eq!(run(Fault::NoReply, None).0, []);
    // Phản hồi sau không được vượt phản hồi đang bị giữ lại.
    assert_eq!(run(Fault::Delay { ms: 500 }, Some(1)).0, [normal(550), normal(550)]);
    assert_eq!(run(Fault::Duplicate, Some(1)).0, [normal(50), normal(50), normal(100)]);
    assert_eq!(run(Fault::Truncate, Some(1)).0, [(50, reply[..6].to_vec()), normal(100)]);

    let (sent, s) = run(Fault::BadChecksum, Some(1));
    let mut bad = reply.clone();
    *bad.last_mut().unwrap() ^= 1;
    assert_eq!(sent, [(50, bad), normal(100)]);
    assert!(s.engine.fault().is_none() && s.log.contains("TẠO LỖI sai checksum"));

    let (sent, _) = run(Fault::Fragment { gap_ms: 10 }, Some(1));
    assert_eq!(sent[..13].iter().map(|x| x.0).collect::<Vec<_>>(), (0..13).map(|i| 50 + i * 10).collect::<Vec<_>>());
    assert_eq!(sent[..13].iter().flat_map(|x| x.1.clone()).collect::<Vec<_>>(), reply);
    assert_eq!(sent[13], normal(170));

    let (sent, s) = run(Fault::Drop, Some(1));
    assert_eq!((sent[0].clone(), s.closed.clone()), ((50, reply[..6].to_vec()), vec![1]));

    // Lệnh không có checksum: vẫn phải sai đúng một bit.
    let mut s = em27();
    s.input(Input::Fault(Some(Fault::BadChecksum), None));
    s.data(1, &cmd("#SCNENA0"));
    let got = s.take().remove(0).2;
    assert_eq!(got.iter().zip(ok("#SCNENA0")).map(|(a, b)| (a ^ b).count_ones()).sum::<u32>(), 1);
}

#[test]
fn manual_send_and_fired_transitions() {
    let mut s = Sim::new(SCALE);
    s.connect(1);
    s.connect(2);
    s.input(Input::Send("Weight", &[("value".into(), "7".into())]));
    let want = with_bcc(b"WA    7.00");
    assert_eq!(s.take(), [(0, 1, want.clone()), (0, 2, want)]);
    s.input(Input::SendRaw(&[1, 2]));
    assert_eq!(s.take().len(), 2);
    s.input(Input::Send("Khác", &[]));
    assert!(s.log.contains("không có bản tin 'Khác'"));

    let mut s = em27();
    let out = s.engine.handle(0, Input::Data(1, &cmd("#SCNENA0")));
    let fired = LogEvent::Fired { state: Some("Bật".into()), index: 1 };
    assert!(out.contains(&Output::Log(fired)), "{out:#?}");
}

#[test]
fn preview_decodes_pasted_bytes() {
    let device = |j| load(j).unwrap().devices.remove(0);
    let got = decode(&device(SCALE), &[&b"??"[..], &with_bcc(b"S\x01"), b"\x02R\x03\x00"].concat());
    assert!(matches!(&got[0], Decoded::Junk { bytes, .. } if bytes == b"??"));
    assert!(matches!(&got[1], Decoded::Message { name, fields, .. } if name == "Stream" && fields[0].0 == "on"));
    assert!(matches!(&got[2], Decoded::Unmatched { reasons, .. } if reasons[0].contains("checksum")));
    let got = decode(&device(EM27), &cmd("#SCNENA0"));
    assert!(matches!(&got[0], Decoded::Message { reply: Some(r), .. } if *r == ok("#SCNENA0")));
}

/// Lỗi tạo từ giao diện hay dòng lệnh không đi qua bước kiểm tra project.
#[test]
fn endless_delays_do_not_overflow() {
    let json = r#"{"schemaVersion":1,"devices":[{"name":"x","transport":{"type":"tcpServer","listen":"127.0.0.1:0"},"framing":{"type":"raw"},
        "flow":{"initial":"a","states":{"a":{}}}}]}"#;
    let mut e = Engine::new(std::sync::Arc::new(load(json).unwrap().devices.remove(0)));
    e.handle(5, Input::Connected(1, "pm".into()));
    for fault in [Fault::Delay { ms: u64::MAX }, Fault::Fragment { gap_ms: u64::MAX }] {
        e.handle(5, Input::Fault(Some(fault), None));
        e.handle(5, Input::SendRaw(b"abc"));
    }
    assert!(e.next_deadline().is_none_or(|d| d > 5));
    assert!(e.handle(1000, Input::Tick).is_empty());
}

/// Chữ do máy khác gửi không điều khiển được màn hình dòng lệnh, và không giả được dòng log khác.
#[test]
fn log_lines_carry_no_control_characters() {
    let fields = vec![("a".into(), framelab_core::Value::Text("\u{1b}[2J\r\nLỖI giả\u{9b}".into()))];
    let line = LogEvent::Decoded { message: "m".into(), fields }.to_string();
    assert!(!line.contains(char::is_control), "{line:?}");
    assert!(line.contains("LỖI giả"));
    let note = LogEvent::Note("một\nhai\u{1b}[2J".into()).to_string();
    assert!(note.contains("một\nhai") && !note.contains('\u{1b}'));
}
