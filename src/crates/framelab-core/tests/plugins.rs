//! Mọi plugin trong kho phải chạy được, ở cả ba ngôn ngữ.

use framelab_core::{Engine, Input, Output, load};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

#[test]
fn every_plugin_loads_in_every_language() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins");
    let index: Value = serde_json::from_str(&std::fs::read_to_string(root.join("index.json")).unwrap()).unwrap();
    let plugins = index["plugins"].as_array().unwrap();
    assert!(!plugins.is_empty());
    for p in plugins {
        let id = p["id"].as_str().unwrap();
        let text = std::fs::read_to_string(root.join(id).join("device.json")).unwrap();
        for lang in ["vi", "en", "zh"] {
            let mut text = text.clone();
            for (from, to) in p["texts"].as_object().into_iter().flatten() {
                if let Some(to) = to.get(lang) {
                    text = text.replace(&Value::from(from.as_str()).to_string(), &to.to_string());
                }
            }
            if let Err(e) = load(&text) {
                panic!("{id} ({lang}): {}", e.join("\n"));
            }
        }
    }
}

/// Một thiết bị trong kho, chạy với đồng hồ giả.
struct Sim {
    engine: Engine,
    now: u64,
    sent: Vec<u8>,
}

impl Sim {
    fn new(id: &str) -> Self {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins").join(id).join("device.json");
        let device = load(&std::fs::read_to_string(path).unwrap()).unwrap().devices.remove(0);
        Self { engine: Engine::new(Arc::new(device)), now: 0, sent: vec![] }
    }

    fn input(&mut self, i: Input) {
        for o in self.engine.handle(self.now, i) {
            match o {
                Output::Send(_, b) => self.sent.extend(b),
                Output::Log(framelab_core::LogEvent::Error(e)) => panic!("{e}"),
                _ => {}
            }
        }
    }

    fn connect(&mut self, id: u64) {
        self.input(Input::Connected(id, format!("c{id}")));
    }

    fn wait(&mut self, ms: u64) {
        let end = self.now + ms;
        while let Some(d) = self.engine.next_deadline().filter(|d| *d <= end) {
            self.now = d;
            self.input(Input::Tick);
        }
        self.now = end;
    }

    fn take(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.sent)
    }

    fn text(&mut self) -> String {
        String::from_utf8(self.take()).unwrap()
    }

    /// Gửi một lệnh chữ và lấy câu trả lời ngay lúc đó.
    fn ask(&mut self, line: &str) -> String {
        self.input(Input::Data(1, line.as_bytes()));
        self.text()
    }

    /// Gửi một lệnh nhị phân, chờ hết khoảng lặng rồi lấy câu trả lời.
    fn hex(&mut self, bytes: &str) -> String {
        let b: Vec<u8> = bytes.split(' ').map(|h| u8::from_str_radix(h, 16).unwrap()).collect();
        self.input(Input::Data(1, &b));
        self.wait(20);
        self.take().iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")
    }
}

/// Câu trả lời so với các ví dụ trong tài liệu MT-SICS.
#[test]
fn mt_sics_follows_the_manual() {
    let mut s = Sim::new("mettler-toledo/mt-sics");
    s.connect(1);
    s.input(Input::SetVariable("weight", "100"));
    assert_eq!(s.ask("S\r\n"), "S S     100.00 g\r\n");
    assert_eq!(s.ask("T\r\n"), "T S     100.00 g\r\n");
    assert_eq!(s.ask("TA\r\n"), "TA A     100.00 g\r\n");
    assert_eq!(s.ask("SI\r\n"), "S S       0.00 g\r\n");
    // Trừ bì lần nữa: bì tính từ lần về 0 trước.
    s.input(Input::SetVariable("weight", "17.57"));
    assert_eq!(s.ask("TI\r\n"), "TI S     117.57 g\r\n");
    assert_eq!(s.ask("TAC\r\n"), "TAC A\r\n");
    assert_eq!(s.ask("SI\r\n"), "S S     117.57 g\r\n");
    assert_eq!(s.ask("Z\r\n"), "Z A\r\n");
    assert_eq!(s.ask("ZI\r\n"), "ZI S\r\n");
    assert_eq!(s.ask("@\r\n"), "I4 A \"0123456789\"\r\n");
    assert_eq!(s.ask("D \"HALLO\"\r\n"), "D A\r\n");
    assert_eq!(s.ask("D \"\"\r\n"), "D A\r\n");
    assert_eq!(s.ask("s\r\n"), "ES\r\n");
    let list = s.ask("I0\r\n");
    assert!(list.starts_with("I0 B 0 \"I0\"\r\n") && list.ends_with("I0 A 1 \"TI\"\r\n"), "{list}");
    // Lệnh nào có trong danh sách thì cũng phải được trả lời.
    for name in list.lines().map(|l| l.split('"').nth(1).unwrap()).filter(|n| *n != "D") {
        let got = s.ask(&format!("{name}\r\n"));
        assert!(!got.is_empty() && !got.starts_with("ES"), "{name}: {got}");
    }

    s.input(Input::SetVariable("weight", "129.07"));
    s.input(Input::Button("Dao động"));
    assert_eq!(s.ask("SI\r\n"), "S D     129.07 g\r\n");
    assert_eq!(s.ask("S\r\n"), "");
    assert_eq!(s.ask("SI\r\n"), "S I\r\n");
    s.wait(3000);
    assert_eq!(s.text(), "S I\r\n", "hết giờ chờ ổn định");
    s.ask("T\r\n");
    s.input(Input::Button("Ổn định"));
    s.wait(100);
    assert_eq!(s.text(), "T S     129.07 g\r\n");
    s.input(Input::Button("Quá tải"));
    assert_eq!(s.ask("S\r\n") + &s.ask("T\r\n") + &s.ask("Z\r\n") + &s.ask("ZI\r\n"), "S +\r\nT +\r\nZ +\r\nZI +\r\n");
    s.input(Input::Button("Dưới tải"));
    assert_eq!(s.ask("SI\r\n"), "S -\r\n");

    // SIR gửi liên tục cho tới khi có lệnh S, SI hoặc @, hoặc ngắt kết nối.
    s.input(Input::Button("Ổn định"));
    s.ask("SIR\r\n");
    s.wait(1000);
    assert_eq!(s.text().lines().count(), 5);
    s.ask("SI\r\n");
    s.wait(1000);
    assert_eq!(s.text(), "");
    s.ask("SIR\r\n");
    s.input(Input::Disconnected(1));
    s.connect(1);
    s.wait(1000);
    assert_eq!(s.text(), "");
}

/// Theo đặc tả PJLink Class 1, bản 1.04.
#[test]
fn pjlink_follows_the_specification() {
    let mut s = Sim::new("jbmia/pjlink");
    s.connect(1);
    assert_eq!(s.text(), "PJLINK 0\r");
    let all = |list: &[(&str, &str)], s: &mut Sim| {
        for (ask, want) in list {
            assert_eq!(s.ask(&format!("%1{ask}\r")), format!("%1{want}\r"), "{ask}");
        }
    };
    all(&[("POWR ?", "POWR=0"), ("INPT ?", "INPT=ERR3"), ("INPT 31", "INPT=ERR3"), ("AVMT 31", "AVMT=ERR3"), ("LAMP ?", "LAMP=1234 0"), ("CLSS ?", "CLSS=1"), ("POWR 5", "POWR=ERR2"), ("POWR 0", "POWR=OK"), ("XXXX ?", "XXXX=ERR1"), ("POWR 1", "POWR=OK"), ("POWR ?", "POWR=3"), ("POWR 0", "POWR=ERR3")], &mut s);
    s.wait(5000);
    all(&[("POWR ?", "POWR=1"), ("LAMP ?", "LAMP=1234 1"), ("INST ?", "INST=11 21 31 32 51"), ("INPT ?", "INPT=31"), ("INPT 32", "INPT=OK"), ("INPT ?", "INPT=32"), ("INPT 99", "INPT=ERR2"), ("INPT ?", "INPT=32")], &mut s);
    all(&[("AVMT ?", "AVMT=30"), ("AVMT 11", "AVMT=OK"), ("AVMT ?", "AVMT=11"), ("AVMT 21", "AVMT=OK"), ("AVMT ?", "AVMT=31"), ("AVMT 10", "AVMT=OK"), ("AVMT ?", "AVMT=21"), ("AVMT 30", "AVMT=OK"), ("AVMT ?", "AVMT=30"), ("AVMT 41", "AVMT=ERR2")], &mut s);
    all(&[("ERST ?", "ERST=000000"), ("NAME ?", "NAME=FrameLab"), ("INF1 ?", "INF1=FrameLab"), ("INF2 ?", "INF2=PJLink test"), ("INFO ?", "INFO=")], &mut s);
    s.input(Input::Button("Lỗi đèn"));
    all(&[("ERST ?", "ERST=020000"), ("POWR 0", "POWR=OK"), ("POWR ?", "POWR=2"), ("POWR 1", "POWR=ERR3")], &mut s);
    s.wait(5000);
    all(&[("POWR ?", "POWR=0")], &mut s);
    s.input(Input::Button("Nút nguồn"));
    all(&[("POWR ?", "POWR=3")], &mut s);
}

/// Câu NMEA so với ví dụ trong tài liệu u-blox M8 và với những gì bộ thu gửi khi chưa định vị.
#[test]
fn gps_sends_valid_nmea() {
    fn check(text: &str) {
        for line in text.split_terminator("\r\n") {
            let (body, sum) = line.strip_prefix('$').unwrap().split_once('*').unwrap();
            assert_eq!(format!("{:02X}", body.bytes().fold(0, |a, b| a ^ b)), sum, "{line}");
            assert!(line.len() <= 80, "{line}");
        }
    }
    let mut s = Sim::new("u-blox/m8");
    s.wait(3000);
    s.connect(1);
    s.wait(1000);
    assert_eq!(s.text(), "$GPRMC,,V,,,,,,,,,,N*53\r\n$GPVTG,,,,,,,,,N*30\r\n$GPGGA,,,,,,0,00,99.99,,,,,,*48\r\n$GPGSA,A,1,,,,,,,,,,,,,99.99,99.99,99.99*30\r\n$GPGSV,1,1,00*79\r\n$GPGLL,,,,,,V,N*64\r\n");
    s.wait(4000);
    s.take();
    s.wait(1000);
    let fix = s.text();
    check(&fix);
    assert_eq!(fix.lines().count(), 7);
    assert!(fix.contains("$GPGGA,092725.00,4717.11399,N,00833.91590,E,1,08,1.01,499.6,M,48.0,M,,*5B\r\n"), "{fix}");
    assert!(fix.contains("$GPRMC,092725.00,A,4717.11399,N,00833.91590,E,0.004,,010126,,,A*"), "{fix}");
    for (k, v) in [("course", "77.52"), ("latitude", "4717.11364"), ("longitude", "833.91565"), ("minute", "23"), ("second", "20")] {
        s.input(Input::SetVariable(k, v));
    }
    s.wait(1000);
    let fix = s.text();
    assert!(fix.contains("$GPVTG,77.52,T,,M,0.004,N,0.008,K,A*06\r\n"), "{fix}");
    assert!(fix.contains("$GPGLL,4717.11364,N,00833.91565,E,092321.00,A,A*60\r\n"), "{fix}");

    s.input(Input::Button("Ngắt tín hiệu"));
    s.wait(1000);
    let lost = s.text();
    check(&lost);
    assert!(lost.contains("$GPRMC,092322.00,V,,,,,,,010126,,,N*") && lost.contains("$GPGLL,,,,,092322.00,V,N*"), "{lost}");
    s.input(Input::Button("Có lại tín hiệu"));
    s.input(Input::Button("Di chuyển"));

    // Qua nửa đêm giờ vẫn hợp lệ; đi 10 phút thì quay đầu và về chỗ cũ.
    for (k, v) in [("hour", "23"), ("minute", "59"), ("second", "58")] {
        s.input(Input::SetVariable(k, v));
    }
    s.wait(3000);
    let moving = s.text();
    check(&moving);
    for t in ["235959.00", "000000.00", "000001.00"] {
        assert!(moving.contains(&format!("$GPRMC,{t},A,")), "{t}: {moving}");
    }
    assert!(moving.contains(",4717.12984,N,") && moving.contains(",19.438,0.00,"), "{moving}");
    s.wait(597_000);
    assert!(s.text().contains(",4720.35364,N,"));
    s.wait(600_000);
    let back = s.text();
    check(&back);
    assert!(back.lines().last().unwrap().starts_with("$GPGLL,4717.11364,N,") && back.contains(",19.438,180.00,"));

    // Hai phần mềm cùng nghe, một bên ngắt thì bên kia vẫn nhận.
    s.connect(2);
    s.input(Input::Disconnected(1));
    s.wait(1000);
    assert!(!s.text().is_empty());
    s.input(Input::Restart);
    s.wait(1000);
    assert!(s.text().starts_with("$GPRMC,"));
    s.input(Input::Disconnected(2));
    s.wait(5000);
    assert_eq!(s.engine.states()[0].1, "Chưa có kết nối");
}

/// Khung Modbus RTU theo tài liệu PZEM-004T v3.0.
#[test]
fn pzem_follows_the_manual() {
    /// Tính CRC theo đúng cách tài liệu ghi (đa thức 0xA001), độc lập với engine.
    fn crc(s: &str) -> String {
        let mut c = 0xFFFFu16;
        for b in s.split(' ').map(|h| u16::from_str_radix(h, 16).unwrap()) {
            c ^= b;
            for _ in 0..8 {
                c = if c & 1 == 1 { c >> 1 ^ 0xA001 } else { c >> 1 };
            }
        }
        format!("{s} {:02X} {:02X}", c & 0xFF, c >> 8)
    }
    let mut s = Sim::new("peacefair/pzem-004t");
    s.connect(1);
    s.input(Input::SetVariable("energy_Wh", "0"));
    let all = |list: &[(&str, &str)], s: &mut Sim| {
        for (ask, want) in list {
            let want = if want.is_empty() { String::new() } else { crc(want) };
            assert_eq!(s.hex(&crc(ask)), want, "{ask}");
        }
    };
    assert_eq!(crc("01 04 00 00 00 0A"), "01 04 00 00 00 0A 70 0D");
    let example = "04 14 08 98 03 E8 00 00 08 98 00 00 00 00 00 00 01 F4 00 64 00 00";
    all(&[
        ("01 04 00 00 00 0A", &format!("01 {example}")),
        ("F8 04 00 00 00 0A", &format!("F8 {example}")),
        ("02 04 00 00 00 0A", ""),
        ("01 04 00 00 00 01", "01 04 02 08 98"),
        ("01 04 00 00 00 03", "01 04 06 08 98 03 E8 00 00"),
        ("01 04 00 01 00 02", "01 04 04 03 E8 00 00"),
        ("01 04 00 07 00 01", "01 04 02 01 F4"),
        ("01 04 00 09 00 01", "01 04 02 00 00"),
        ("01 04 00 00 00 0B", "01 84 02"),
        ("01 04 00 00 00 00", "01 84 03"),
        // Ngưỡng báo động 100 W, đang dùng 220 W.
        ("01 03 00 01 00 02", "01 03 04 05 DC 00 01"),
        ("01 06 00 01 00 64", "01 06 00 01 00 64"),
        ("01 03 00 01 00 01", "01 03 02 00 64"),
        ("01 04 00 09 00 01", "01 04 02 FF FF"),
        ("01 04 00 00 00 0A", "01 04 14 08 98 03 E8 00 00 08 98 00 00 00 00 00 00 01 F4 00 64 FF FF"),
        ("01 06 00 01 00 DC", "01 06 00 01 00 DC"),
        ("01 04 00 09 00 01", "01 04 02 00 00"),
        // Đổi địa chỉ thành 5.
        ("01 06 00 02 00 F8", "01 86 03"),
        ("01 06 00 05 00 01", "01 86 02"),
        ("01 06 00 02 00 05", "01 06 00 02 00 05"),
        ("01 03 00 02 00 01", ""),
        ("05 03 00 02 00 01", "05 03 02 00 05"),
        ("05 10 00 01 00 01 02 00 01", "05 90 01"),
    ], &mut s);
    s.input(Input::SetVariable("energy_Wh", "1234"));
    s.input(Input::SetVariable("energyHigh", "1"));
    all(&[("05 04 00 05 00 02", "05 04 04 04 D2 00 01"), ("05 42", "05 42"), ("05 04 00 05 00 02", "05 04 04 00 00 00 00")], &mut s);
    s.input(Input::Button("Tải 1927 W"));
    all(&[("05 04 00 03 00 02", "05 04 04 4B 48 00 00")], &mut s);
    assert_eq!(s.hex("05 04 00 00 00 0A 00 00"), "", "sai CRC thì không trả lời");
}

/// Ví dụ lấy từ "Programming Command Guide 1.3" cho 203/830A/830B/830C/830i/870.
#[test]
fn rt830c_follows_the_manual() {
    let mut s = Sim::new("rtscan/rt830c");
    let scan = |s: &mut Sim| {
        s.input(Input::Button("Quét"));
        s.text()
    };
    s.connect(1);
    assert_eq!(scan(&mut s), "", "chưa kích thì không gửi mã");
    assert_eq!(s.hex("02 F4 03"), "", "lệnh kích không có câu trả lời");
    assert_eq!(scan(&mut s), "QR-0001");
    assert_eq!(scan(&mut s), "", "mỗi lần kích chỉ một mã");
    s.hex("02 F4 03");
    s.hex("02 F5 03");
    assert_eq!(scan(&mut s), "", "đã dừng");
    // 091A00. và 0D0100.
    assert_eq!(s.hex("02 F0 03 30 39 31 41 30 30 2E"), "30 39 31 41 30 30 06 2E");
    assert_eq!(s.hex("02 F0 03 30 44 30 31 30 30 2E"), "30 44 30 31 30 30 06 2E");
    let ask = |s: &mut Sim, t: &str| {
        let hex: Vec<_> = t.bytes().map(|b| format!("{b:02X}")).collect();
        let got = s.hex(&format!("02 F0 03 {}", hex.join(" ")));
        String::from_utf8(got.split(' ').map(|h| u8::from_str_radix(h, 16).unwrap()).collect()).unwrap()
    };
    assert_eq!(ask(&mut s, "8002001."), "8002001\x06.");
    assert_eq!(ask(&mut s, "8002001!"), "8002001\x06!");
    assert_eq!(ask(&mut s, "060702?"), "0607028\x06?");
    assert_eq!(ask(&mut s, "0607025."), "0607025\x06.");
    assert_eq!(ask(&mut s, "060702?"), "0607025\x06?");
    assert_eq!(ask(&mut s, "060703?"), "0607032\x06?");
    assert_eq!(ask(&mut s, "990D0A."), "990D0A\x06.");
    assert_eq!(ask(&mut s, "090901."), "090901\x06.");
    assert_eq!(scan(&mut s), "QR-0001\r\n");
    assert_eq!(ask(&mut s, "990D!"), "990D\x06!");
    assert_eq!(scan(&mut s), "QR-0001\r");
    ask(&mut s, "0D0100.");
    assert_eq!(ask(&mut s, "060702?"), "0607028\x06?", "về mặc định");
}

/// Ví dụ lấy từ "RT204/RT206/RT207/RT208/209/RT230H Programming Command Manual".
#[test]
fn rt236_follows_the_rt230h_manual() {
    let mut s = Sim::new("rtscan/rt236");
    let ask = |s: &mut Sim, t: &str| {
        let hex: Vec<_> = t.bytes().map(|b| format!("{b:02X}")).collect();
        s.hex(&hex.join(" "))
    };
    let scan = |s: &mut Sim| {
        s.input(Input::Button("Quét"));
        s.text()
    };
    s.connect(1);
    assert_eq!(ask(&mut s, "?"), "21");
    s.input(Input::SetVariable("esn", "SW058383KH-56"));
    assert_eq!(s.hex("7E 00 00 05 33 48 30 32 30 B3"), "02 00 00 12 34 30 32 31 33 53 57 30 35 38 33 38 33 4B 48 2D 35 36 F5");
    assert_eq!(s.hex("7E 00 00 05 33 48 30 32 30 B4"), "15", "sai byte kiểm tra");
    for good in ["NLS0100060;", "nls0006010;", "NLS0313000 = 3000;", "NLS0310000 = 0x0d0a;", "NLS0300000 = \"AUTO-ID\";"] {
        assert_eq!(ask(&mut s, good), "06", "{good}");
    }
    assert_eq!(ask(&mut s, "abc"), "15");
    assert_eq!(scan(&mut s), "");
    assert_eq!(s.hex("1B 31"), "06");
    assert_eq!(scan(&mut s), "QR-0001\r");
    s.hex("1B 31");
    s.wait(3000);
    assert_eq!(scan(&mut s), "", "hết 3 giây chờ đọc");
    s.hex("1B 31");
    assert_eq!(s.hex("1B 30"), "06");
    assert_eq!(scan(&mut s), "");
    assert_eq!(ask(&mut s, "NLS0302010;"), "06");
    assert_eq!(scan(&mut s), "QR-0001\r");
    assert_eq!(ask(&mut s, "nls0302000;"), "06");
    assert_eq!(scan(&mut s), "");
}

/// Lệnh và câu trả lời bắt từ hub EX-1504HMS thật (thư mục logs của dự án pycusb).
#[test]
fn exsys_hubs_follow_captured_traffic() {
    let mut s = Sim::new("exsys/ex-1594hms-pl");
    s.connect(1);
    for (ask, want) in [
        ("?Q\r", "CENTOS000104v04\r\n"),
        ("GP\r", "FFFFFFFF\r\n"),
        ("FPpass    FBFFFFFF\r", "GFBFFFFFF\r\n"),
        ("GP\r", "FBFFFFFF\r\n"),
        ("SPpass    FFFFFFFF\r", "GFFFFFFFF\r\n"),
        ("SPpass    F0FFFFFF\r", "GF0FFFFFF\r\n"),
        ("GP\r", "F0FFFFFF\r\n"),
        ("CPbaby    pass    \r", "E01\r\n"),
        ("CPpass    baby    \r", "Gbaby    \r\n"),
        ("SPpass    FFFFFFFF\r", "E01\r\n"),
        ("GP\r", "F0FFFFFF\r\n"),
        ("SPbaby    FAFFFFFF\r", "GFAFFFFFF\r\n"),
        ("CPbaby    1234    \r", "G1234    \r\n"),
        ("RHpass    \r", "E01\r\n"),
        ("RH1234    \r", ""),
        ("GP\r", "FBFFFFFF\r\n"),
        ("SP1234    F1FFFFFF\r", "GF1FFFFFF\r\n"),
        ("WP1234    \r", "G\r\n"),
        ("SP1234    FFFFFFFF\r", "GFFFFFFFF\r\n"),
    ] {
        assert_eq!(s.ask(ask), want, "{ask}");
    }
    s.input(Input::Button("Nút Reset"));
    assert_eq!(s.ask("GP\r"), "F1FFFFFF\r\n", "bật lại theo trạng thái đã lưu");
    s.input(Input::SetVariable("portsOn", "P1+P3"));
    assert_eq!(s.ask("GP\r"), "F5FFFFFF\r\n");
    assert_eq!(s.ask("RD1234    \r"), "G\r\n");
    assert_eq!(s.ask("SPpass    FEFFFFFF\r"), "GFEFFFFFF\r\n", "mật khẩu về mặc định");

    let mut s = Sim::new("exsys/ex-1596hmvs-pl");
    s.connect(1);
    assert_eq!(s.ask("?Q\r"), "CENTOS000106v04\r\n");
    // Mọi tổ hợp của 6 cổng.
    for v in 0xC0..=0xFF {
        assert_eq!(s.ask(&format!("SPpass    {v:02X}FFFFFF\r")), format!("G{v:02X}FFFFFF\r\n"));
        assert_eq!(s.ask("GP\r"), format!("{v:02X}FFFFFF\r\n"));
    }
}
