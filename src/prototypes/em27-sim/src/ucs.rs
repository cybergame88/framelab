//! Newland Unified Commands Set: tách khung, xử lý lệnh, cấu hình. Không gọi I/O.
//!
//! Lệnh:     7E 01 "0000" ('@' | '#') Tag SubTag Data [, SubTag Data] [; Tag ...] ; 03
//! Phản hồi: 02 01 "0000" + lệnh gốc, có byte trạng thái trước mỗi ',' và ';'

use std::collections::BTreeMap;

const ACK: char = '\x06';
const NAK: char = '\x15';
const ENQ: char = '\x05';
const MAX_FRAME: usize = 4096;

enum Kind {
    /// Khoảng giá trị theo cú pháp của tài liệu, ví dụ "0|2-4|7".
    Range(&'static str),
    /// Chuỗi hex, tối đa n byte.
    Hex(usize),
    /// Chỉ đọc; trả về văn bản.
    Info,
}
use Kind::*;

/// (tên, giá trị mặc định, giá trị hợp lệ), theo đúng thứ tự máy trả về khi hỏi cả nhóm.
/// Đọc từ EM27 thật (NLS-EM27-01, firmware UJ101.ST.H05.2), trừ các mục ghi "giả định".
const SETTINGS: &[(&str, &str, Kind)] = &[
    ("SCNMOD", "2", Range("0|2-4|7|15")),
    ("SCNENA", "1", Range("0-1")),
    ("SCNTCE", "0", Range("0-1")),
    ("SCNTCT", "015404", Hex(10)), // độ dài tối đa: giả định
    ("SCNTCP", "015004", Hex(10)), // độ dài tối đa: giả định
    ("SCNTQT", "", Hex(10)), // ý nghĩa không có trong tài liệu
    ("SCNTQP", "", Hex(10)), // ý nghĩa không có trong tài liệu
    ("SCNTRG", "0", Range("0-1")),
    ("ORTSET", "10000", Range("0-3600000")),
    ("CPRENA", "0", Range("0-1")),
    ("CPRSET", "", Hex(10)), // độ dài tối đa: giả định
    ("CSUENA", "0", Range("0-1")),
    ("CSUSET", "", Hex(10)), // độ dài tối đa: giả định
    ("TSUENA", "1", Range("0-1")),
    ("TSUSET", "0D", Hex(7)), // độ dài tối đa: giả định
    ("GRBENA", "1", Range("0-1")),
    ("232BAD", "3", Range("0-8")),
    ("C11DEF", "", Info), // chỉ liệt kê, chưa khôi phục mặc định cho riêng Code 11
    ("C11ENA", "0", Range("0-1")),
    ("C11MIN", "4", Range("1-127")),
    ("C11MAX", "48", Range("1-127")),
    ("C11CHK", "0", Range("0-5")),
    ("C11TCK", "0", Range("0-1")),
    ("QRYFWV", "Firmware Version: UJ101.ST.H05.2\r\n", Info),
    ("QRYPDN", "Product Name: NLS-EM27-01\r\n", Info),
];

fn lookup(name: &str) -> Option<&'static (&'static str, &'static str, Kind)> {
    SETTINGS.iter().find(|s| s.0 == name)
}

impl Kind {
    fn accepts(&self, v: &str) -> bool {
        match self {
            // Máy thật từ chối số có 0 ở đầu, ví dụ "01".
            Range(_) if v.len() > 1 && v.starts_with('0') => false,
            Range(spec) => {
                let Some(n) = parse(v) else { return false };
                spec.split('|').any(|part| {
                    let (lo, hi) = part.split_once('-').unwrap_or((part, part));
                    parse(lo) <= Some(n) && Some(n) <= parse(hi)
                })
            }
            Hex(max) => {
                v.len() % 2 == 0 && v.len() / 2 <= *max && v.bytes().all(|b| b.is_ascii_hexdigit())
            }
            Info => false,
        }
    }
    fn range(&self) -> &'static str {
        match self {
            Range(spec) => spec,
            Hex(_) => "00-FF",
            Info => "",
        }
    }
}

fn parse(v: &str) -> Option<u32> {
    v.bytes().all(|b| b.is_ascii_digit()).then(|| v.parse().ok()).flatten()
}

#[derive(Debug, PartialEq)]
pub enum Item {
    /// Phần thân lệnh, không gồm tiền tố và byte ETX.
    Command(String),
    /// Byte nằm ngoài khung lệnh.
    Junk(Vec<u8>),
}

/// Tách khung; mỗi kết nối dùng một bộ riêng.
#[derive(Default)]
pub struct Decoder(Vec<u8>);

impl Decoder {
    pub fn feed(&mut self, data: &[u8]) -> Vec<Item> {
        const PREFIX: &[u8] = b"~\x010000";
        self.0.extend_from_slice(data);
        let mut out = Vec::new();
        while !self.0.is_empty() {
            // Vị trí đầu tiên khớp tiền tố, kể cả khi tiền tố mới đến một phần.
            let start = (0..self.0.len())
                .find(|&i| self.0[i..].iter().zip(PREFIX).all(|(a, b)| a == b))
                .unwrap_or(self.0.len());
            if start > 0 {
                out.push(Item::Junk(self.0.drain(..start).collect()));
                continue;
            }
            match self.0.windows(2).position(|w| w == b";\x03") {
                Some(end) if end >= PREFIX.len() => {
                    let frame: Vec<u8> = self.0.drain(..end + 2).collect();
                    let body = &frame[PREFIX.len()..end + 1];
                    out.push(Item::Command(body.iter().map(|&b| b as char).collect()));
                }
                _ if self.0.len() > MAX_FRAME => out.push(Item::Junk(std::mem::take(&mut self.0))),
                _ => break,
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    StartReading,
    StopReading,
}

pub struct Scanner {
    current: BTreeMap<&'static str, String>,
    saved: BTreeMap<&'static str, String>,
}

impl Scanner {
    pub fn new() -> Self {
        let d: BTreeMap<_, _> = SETTINGS.iter().map(|s| (s.0, s.1.to_string())).collect();
        Self { current: d.clone(), saved: d }
    }

    pub fn get(&self, name: &str) -> &str {
        &self.current[name]
    }

    pub fn enabled(&self) -> bool {
        self.get("SCNENA") == "1"
    }

    /// Mất nguồn: các thiết lập tạm thời ('#') bị huỷ.
    pub fn restart(&mut self) {
        self.current = self.saved.clone();
    }

    pub fn execute(&mut self, body: &str) -> (Vec<u8>, Vec<Action>) {
        let mut reply = String::from("\x02\x010000");
        let mut actions = Vec::new();
        let permanent = match body.chars().next() {
            Some(c @ ('@' | '#')) => {
                reply.push(c);
                c == '@'
            }
            _ => {
                reply.push_str(&format!("{}{ENQ};\x03", body.trim_end_matches(';')));
                return (to_bytes(&reply), actions);
            }
        };
        for group in body[1..].trim_end_matches(';').split(';') {
            let mut tag = "";
            for (i, item) in group.split(',').enumerate() {
                let rest = if i == 0 {
                    let (t, r) = item.split_at_checked(3).unwrap_or((item, ""));
                    tag = t;
                    reply.push_str(t);
                    r
                } else {
                    reply.push(',');
                    item
                };
                reply.push_str(&self.item(tag, rest, permanent, &mut actions));
            }
            reply.push(';');
        }
        reply.push('\x03');
        (to_bytes(&reply), actions)
    }

    fn item(&mut self, tag: &str, rest: &str, permanent: bool, actions: &mut Vec<Action>) -> String {
        if tag == "FAC" && rest == "DEF" {
            *self = Self::new();
            actions.push(Action::StopReading);
            return format!("{rest}{ACK}");
        }
        if matches!(rest, "*" | "&" | "^") {
            let all: Vec<_> = SETTINGS
                .iter()
                // Máy thật không liệt kê SCNTRG khi hỏi SCN*.
                .filter(|s| s.0.starts_with(tag) && s.0 != "SCNTRG")
                .map(|s| format!("{}{}{ACK}", &s.0[3..], self.query(s, rest)))
                .collect();
            return if all.is_empty() { ENQ.to_string() } else { all.join(",") };
        }
        let Some((sub, data)) = rest.split_at_checked(3) else {
            return format!("{rest}{ENQ}");
        };
        let Some(setting) = lookup(&format!("{tag}{sub}")) else {
            // Máy thật bỏ ký tự hỏi ('*', '&', '^') khi báo lệnh lạ.
            return format!("{}{ENQ}", rest.trim_end_matches(['*', '&', '^']));
        };
        if matches!(setting.2, Info) && data.is_empty() {
            return format!("{sub}{}{ACK}", setting.1);
        }
        if matches!(data, "*" | "&" | "^") {
            return format!("{sub}{}{ACK}", self.query(setting, data));
        }
        if !setting.2.accepts(data) {
            return format!("{rest}{NAK}");
        }
        self.current.insert(setting.0, data.to_string());
        if permanent {
            self.saved.insert(setting.0, data.to_string());
        }
        match (setting.0, data) {
            ("SCNENA", "1") => actions.push(Action::StartReading),
            ("SCNTRG", "1") if self.enabled() => actions.push(Action::StartReading),
            ("SCNENA" | "SCNTRG", "0") => actions.push(Action::StopReading),
            _ => {}
        }
        format!("{rest}{ACK}")
    }

    fn query(&self, s: &(&'static str, &'static str, Kind), q: &str) -> String {
        match q {
            _ if matches!(s.2, Info) => String::new(), // như máy thật
            "*" => self.get(s.0).to_string(),
            "&" => s.1.to_string(),
            _ => s.2.range().to_string(),
        }
    }

    /// Byte máy quét gửi ra khi đọc được mã.
    pub fn output(&self, code: &str) -> Vec<u8> {
        let mut out = Vec::new();
        let part = |ena: &str, set: &str| match self.get(ena) {
            "1" => unhex(self.get(set)),
            _ => Vec::new(),
        };
        out.extend(part("CPRENA", "CPRSET"));
        out.extend_from_slice(code.as_bytes());
        out.extend(part("CSUENA", "CSUSET"));
        out.extend(part("TSUENA", "TSUSET"));
        out
    }
}

fn to_bytes(s: &str) -> Vec<u8> {
    s.chars().map(|c| c as u8).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).filter_map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut Scanner, hex: &str) -> (String, Vec<Action>) {
        let items = Decoder::default().feed(&unhex(&hex.replace(' ', "")));
        let [Item::Command(body)] = &items[..] else { panic!("{items:?}") };
        let (r, a) = s.execute(body);
        (r.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "), a)
    }

    /// Chuỗi HEX chép từ ví dụ 1, 4, 5, 6 của tài liệu.
    #[test]
    fn examples_from_guide() {
        for (tx, rx) in [
            ("7E 01 30 30 30 30 40 43 31 31 45 4E 41 31 2C 4D 49 4E 31 32 2C 4D 41 58 32 32 3B 03",
             "02 01 30 30 30 30 40 43 31 31 45 4E 41 31 06 2C 4D 49 4E 31 32 06 2C 4D 41 58 32 32 06 3B 03"),
            ("7E 01 30 30 30 30 40 4F 52 54 53 45 54 35 30 30 30 3B 03",
             "02 01 30 30 30 30 40 4F 52 54 53 45 54 35 30 30 30 06 3B 03"),
            ("7E 01 30 30 30 30 40 43 50 52 53 45 54 34 31 34 32 3B 03",
             "02 01 30 30 30 30 40 43 50 52 53 45 54 34 31 34 32 06 3B 03"),
            ("7E 01 30 30 30 30 40 53 43 4E 4D 4F 44 30 3B 03",
             "02 01 30 30 30 30 40 53 43 4E 4D 4F 44 30 06 3B 03"),
            ("7E 01 30 30 30 30 23 53 43 4E 54 52 47 31 3B 03",
             "02 01 30 30 30 30 23 53 43 4E 54 52 47 31 06 3B 03"),
        ] {
            assert_eq!(run(&mut Scanner::new(), tx).0, rx);
        }
    }

    fn exec(s: &mut Scanner, body: &str) -> (String, Vec<Action>) {
        let (r, a) = s.execute(body);
        (String::from_utf8(r).unwrap(), a)
    }

    /// Phản hồi ghi từ EM27 thật qua USB CDC, ngày 2026-12-25.
    #[test]
    fn matches_real_device() {
        let mut s = Scanner::new();
        for (body, want) in [
            ("@QRYPDN;", "@QRYPDNProduct Name: NLS-EM27-01\r\n\x06;"),
            ("@SCNENA&;", "@SCNENA1\x06;"),
            ("@SCNENA^;", "@SCNENA0-1\x06;"),
            ("@SCN*;", "@SCNMOD2\x06,ENA1\x06,TCE0\x06,TCT015404\x06,TCP015004\x06,TQT\x06,TQP\x06;"),
            ("@C11*;", "@C11DEF\x06,ENA0\x06,MIN4\x06,MAX48\x06,CHK0\x06,TCK0\x06;"),
            ("@C11^;", "@C11DEF\x06,ENA0-1\x06,MIN1-127\x06,MAX1-127\x06,CHK0-5\x06,TCK0-1\x06;"),
            ("@SCNMOD^;", "@SCNMOD0|2-4|7|15\x06;"),
            ("@ORTSET^;", "@ORTSET0-3600000\x06;"),
            ("@TSUSET^;", "@TSUSET00-FF\x06;"),
            ("@CPRSET*;", "@CPRSET\x06;"),
            ("@XYZABC*;", "@XYZABC\x05;"),
            ("@SCNENA*,MOD*;TSUENA*;", "@SCNENA1\x06,MOD2\x06;TSUENA1\x06;"),
            ("#SCNENA0;", "#SCNENA0\x06;"),
            ("#SCNENA*;", "#SCNENA0\x06;"),
            ("#SCNENA5;", "#SCNENA5\x15;"),
            ("#XYZABC1;", "#XYZABC1\x05;"),
            ("#SCNENA0,ENA5;", "#SCNENA0\x06,ENA5\x15;"),
        ] {
            assert_eq!(exec(&mut s, body).0, format!("\x02\x010000{want}\x03"), "{body}");
        }
    }

    #[test]
    fn on_off() {
        let mut s = Scanner::new();
        exec(&mut s, "#SCNENA0;");
        // SCNTRG1 khi đang tắt đọc: nhận lệnh nhưng không đọc.
        assert_eq!(exec(&mut s, "#SCNTRG1;").1, []);
        let (r, a) = exec(&mut s, "#SCNENA1;");
        assert_eq!((r.as_str(), &a[..]), ("\x02\x010000#SCNENA1\x06;\x03", &[Action::StartReading][..]));
        assert!(s.enabled());
        assert_eq!(exec(&mut s, "#SCNENA*;").0, "\x02\x010000#SCNENA1\x06;\x03");
        assert_eq!(exec(&mut s, "#SCNENA0;").1, [Action::StopReading]);
        assert!(!s.enabled());
    }

    #[test]
    fn errors_and_mixed_groups() {
        let mut s = Scanner::new();
        assert_eq!(exec(&mut s, "@SCNENA5;").0, "\x02\x010000@SCNENA5\x15;\x03");
        assert_eq!(exec(&mut s, "@XYZABC1;").0, "\x02\x010000@XYZABC1\x05;\x03");
        assert_eq!(exec(&mut s, "@SC;").0, "\x02\x010000@SC\x05;\x03");
        assert_eq!(
            exec(&mut s, "@SCNMOD0,ENA9;TSUENA1;").0,
            "\x02\x010000@SCNMOD0\x06,ENA9\x15;TSUENA1\x06;\x03"
        );
    }

    #[test]
    fn temporary_settings_are_lost_on_restart() {
        let mut s = Scanner::new();
        exec(&mut s, "@TSUSET0D0A;");
        exec(&mut s, "#SCNENA0;");
        s.restart();
        assert!(s.enabled());
        assert_eq!(s.output("ABC"), b"ABC\r\n");
    }

    #[test]
    fn decoder_handles_splits_joins_and_junk() {
        let stream = b"xx~\x010000#SCNENA1;\x03~\x010000#SCNENA0;\x03";
        let mut d = Decoder::default();
        let got: Vec<_> = stream.iter().flat_map(|b| d.feed(&[*b])).collect();
        let commands = |v: Vec<Item>| -> Vec<Item> {
            v.into_iter().filter(|i| matches!(i, Item::Command(_))).collect()
        };
        let want = vec![Item::Command("#SCNENA1;".into()), Item::Command("#SCNENA0;".into())];
        assert_eq!(commands(got), want);
        assert_eq!(commands(Decoder::default().feed(stream)), want);
    }
}
