//! Cắt dòng byte thành khung, và gói bản tin thành khung.

use crate::ts;
use crate::config::Endian;

const DEFAULT_MAX: usize = 64 * 1024;

#[derive(Debug, Clone)]
pub struct Framing {
    pub kind: Kind,
    pub max_length: usize,
    /// Khung dở dang quá lâu thì bỏ.
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone)]
pub enum Kind {
    Delimiter { end: Vec<u8> },
    Fixed { length: usize },
    LengthField { start: Vec<u8>, offset: usize, size: usize, endian: Endian, adjust: i64 },
    StartEnd {
        start: Vec<u8>,
        end: Vec<u8>,
        send_start: Vec<u8>,
        send_end: Vec<u8>,
        escape: Option<(u8, u8)>,
        trailer: usize,
    },
    Idle { gap_ms: u64 },
    Raw,
}

impl Framing {
    pub fn new(kind: Kind, max_length: Option<usize>, timeout_ms: Option<u64>) -> Self {
        Self { kind, max_length: max_length.unwrap_or(DEFAULT_MAX), timeout_ms }
    }

    pub fn encode(&self, payload: &[u8]) -> Vec<u8> {
        match &self.kind {
            Kind::Delimiter { end } => [payload, end].concat(),
            Kind::StartEnd { send_start, send_end, escape, trailer, .. } => {
                let (body, tail) = payload.split_at(payload.len().saturating_sub(*trailer));
                let mut out = send_start.clone();
                for &b in body {
                    match escape {
                        Some((esc, xor)) if b == *esc || send_start.contains(&b) || send_end.contains(&b) => {
                            out.extend([*esc, b ^ xor])
                        }
                        _ => out.push(b),
                    }
                }
                out.extend(send_end);
                out.extend(tail);
                out
            }
            _ => payload.to_vec(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// Nội dung khung. Không gồm ký tự kết thúc, hay phần đầu/cuối của kiểu StartEnd.
    Frame(Vec<u8>),
    Junk(Vec<u8>, &'static str),
}

/// Trạng thái tách khung của một kết nối.
pub struct Decoder {
    framing: Framing,
    buf: Vec<u8>,
    /// Phần đầu của `buf` đã dò mà chưa thấy hết khung, để byte tới sau không phải dò lại từ đầu.
    seen: usize,
    /// Nội dung khung đã bỏ ký tự thoát, ứng với `seen`. Chỉ dùng cho StartEnd.
    body: Vec<u8>,
    last_rx: u64,
}

enum Step {
    Frame { consumed: usize, payload: Vec<u8> },
    Junk(usize, &'static str),
    NeedMore,
}

impl Decoder {
    pub fn new(framing: Framing) -> Self {
        Self { framing, buf: Vec::new(), seen: 0, body: Vec::new(), last_rx: 0 }
    }

    pub fn feed(&mut self, now: u64, data: &[u8]) -> Vec<Item> {
        let mut out = self.poll(now);
        self.last_rx = now;
        if matches!(self.framing.kind, Kind::Raw) {
            out.push(Item::Frame(data.to_vec()));
            return out;
        }
        self.buf.extend_from_slice(data);
        while !self.buf.is_empty() {
            match self.step() {
                Step::Frame { consumed, payload } => {
                    self.take(consumed);
                    out.push(Item::Frame(payload));
                }
                Step::Junk(n, why) => out.push(Item::Junk(self.take(n), why)),
                Step::NeedMore if self.buf.len() > self.framing.max_length => {
                    out.push(Item::Junk(self.take(self.buf.len()), ts!("khung dài quá giới hạn", "the frame exceeds the length limit", "帧超过长度限制")))
                }
                Step::NeedMore => break,
            }
        }
        out
    }

    /// Lấy `n` byte đầu ra, và dò lại từ đầu với phần còn lại.
    fn take(&mut self, n: usize) -> Vec<u8> {
        self.seen = 0;
        self.body.clear();
        self.buf.drain(..n).collect()
    }

    /// Thời điểm cần gọi `poll` dù không có dữ liệu mới.
    pub fn deadline(&self) -> Option<u64> {
        if self.buf.is_empty() {
            return None;
        }
        let wait = match self.framing.kind {
            Kind::Idle { gap_ms } => gap_ms,
            _ => self.framing.timeout_ms?,
        };
        Some(self.last_rx.saturating_add(wait))
    }

    pub fn poll(&mut self, now: u64) -> Vec<Item> {
        if self.deadline().is_none_or(|d| now < d) {
            return Vec::new();
        }
        let data = self.take(self.buf.len());
        vec![match self.framing.kind {
            Kind::Idle { .. } => Item::Frame(data),
            _ => Item::Junk(data, ts!("khung dở dang, quá thời gian chờ", "incomplete frame, timed out", "帧不完整，等待超时")),
        }]
    }

    fn step(&mut self) -> Step {
        let buf = &self.buf[..];
        match &self.framing.kind {
            Kind::Raw | Kind::Idle { .. } => Step::NeedMore,
            Kind::Delimiter { end } => match find(&buf[self.seen..], end) {
                Some(i) => {
                    let i = self.seen + i;
                    Step::Frame { consumed: i + end.len(), payload: buf[..i].to_vec() }
                }
                None => {
                    // Phần cuối có thể là phần đầu của ký tự kết thúc.
                    self.seen = self.seen.max((buf.len() + 1).saturating_sub(end.len()));
                    Step::NeedMore
                }
            },
            Kind::Fixed { length } => match buf.get(..*length) {
                Some(f) => Step::Frame { consumed: *length, payload: f.to_vec() },
                None => Step::NeedMore,
            },
            Kind::LengthField { start, offset, size, endian, adjust } => {
                if let Some(junk) = sync(buf, start) {
                    return junk;
                }
                let Some(raw) = buf.get(*offset..offset + size) else { return Step::NeedMore };
                let total = read_uint(raw, *endian) as i128 + *adjust as i128;
                if total < (offset + size) as i128 || total > self.framing.max_length as i128 {
                    return Step::Junk(1, ts!("trường độ dài không hợp lệ", "invalid length field", "长度字段无效"));
                }
                match buf.get(..total as usize) {
                    Some(f) => Step::Frame { consumed: total as usize, payload: f.to_vec() },
                    None => Step::NeedMore,
                }
            }
            Kind::StartEnd { start, end, escape, trailer, .. } => {
                if let Some(junk) = sync(buf, start) {
                    return junk;
                }
                let mut i = self.seen.max(start.len());
                while i < buf.len() {
                    self.seen = i;
                    if let Some((esc, xor)) = escape
                        && buf[i] == *esc
                    {
                        let Some(b) = buf.get(i + 1) else { return Step::NeedMore };
                        self.body.push(b ^ xor);
                        i += 2;
                    } else if buf[i..].starts_with(end) {
                        i += end.len();
                        let Some(tail) = buf.get(i..i + trailer) else { return Step::NeedMore };
                        let payload = [&self.body, tail].concat();
                        return Step::Frame { consumed: i + trailer, payload };
                    } else if end.starts_with(&buf[i..]) {
                        return Step::NeedMore; // có thể là phần đầu của `end`
                    } else {
                        self.body.push(buf[i]);
                        i += 1;
                    }
                }
                self.seen = i;
                Step::NeedMore
            }
        }
    }
}

fn find(buf: &[u8], pat: &[u8]) -> Option<usize> {
    buf.windows(pat.len()).position(|w| w == pat)
}

/// Bỏ byte trước `start`. Giữ lại phần cuối nếu nó có thể là phần đầu của `start`.
fn sync(buf: &[u8], start: &[u8]) -> Option<Step> {
    let at = (0..buf.len()).find(|&i| buf[i..].iter().zip(start).all(|(a, b)| a == b)).unwrap_or(buf.len());
    if at > 0 {
        return Some(Step::Junk(at, ts!("ngoài khung", "outside a frame", "位于帧之外")));
    }
    (buf.len() < start.len()).then_some(Step::NeedMore)
}

pub fn read_uint(raw: &[u8], endian: Endian) -> u64 {
    let fold = |acc: u64, b: &u8| acc << 8 | *b as u64;
    match endian {
        Endian::Big => raw.iter().fold(0, fold),
        Endian::Little => raw.iter().rev().fold(0, fold),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Bộ sinh số giả ngẫu nhiên, cố định để test lặp lại được.
    pub(crate) struct Rng(pub u64);
    impl Rng {
        pub fn next(&mut self, below: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % below as u64) as usize
        }
    }

    fn start_end(escape: Option<(u8, u8)>, trailer: usize) -> Framing {
        let (start, end) = (vec![2], vec![3]);
        let kind =
            Kind::StartEnd { send_start: start.clone(), send_end: end.clone(), start, end, escape, trailer };
        Framing::new(kind, Some(200), None)
    }

    fn length_field() -> Framing {
        let kind = Kind::LengthField {
            start: vec![0xAA, 0x55],
            offset: 2,
            size: 2,
            endian: Endian::Little,
            adjust: 5,
        };
        Framing::new(kind, Some(200), None)
    }

    fn frames(items: Vec<Item>) -> Vec<Vec<u8>> {
        items.into_iter().filter_map(|i| if let Item::Frame(f) = i { Some(f) } else { None }).collect()
    }

    /// Cắt cùng một dòng byte ở vị trí ngẫu nhiên phải cho cùng danh sách khung.
    #[test]
    fn random_splits_give_same_frames() {
        let mut lf_stream = vec![0xAA, 0x00];
        for body in [&b"hello"[..], b"", b"\xAA\x55\xAA"] {
            lf_stream.extend([0xAA, 0x55, body.len() as u8, 0]);
            lf_stream.extend(body);
            lf_stream.push(0xEE);
        }
        let esc = start_end(Some((0x10, 0x20)), 1);
        let mut esc_stream = b"junk".to_vec();
        for body in [&b"\x02\x03\x10abc!"[..], b"x"] {
            esc_stream.extend(esc.encode(body));
        }
        let delimiter = Framing::new(Kind::Delimiter { end: b"\r\n".into() }, None, None);
        for (framing, stream, count) in [
            (length_field(), lf_stream, 3),
            (esc, esc_stream, 2),
            (delimiter, b"a\r\nb\r\r\n\r\n".to_vec(), 3),
            (Framing::new(Kind::Fixed { length: 4 }, None, None), b"123456789012".to_vec(), 3),
        ] {
            let want = frames(Decoder::new(framing.clone()).feed(0, &stream));
            assert_eq!(want.len(), count, "{framing:?}");
            let mut rng = Rng(99);
            for _ in 0..200 {
                let (mut d, mut got, mut rest) = (Decoder::new(framing.clone()), vec![], &stream[..]);
                while !rest.is_empty() {
                    let (a, b) = rest.split_at(1 + rng.next(rest.len()));
                    got.extend(frames(d.feed(0, a)));
                    rest = b;
                }
                assert_eq!(got, want);
            }
        }
    }

    /// Một khung dài tới từng byte một không được dò lại từ đầu mỗi lần.
    #[test]
    fn long_frames_arriving_byte_by_byte_stay_cheap() {
        let delimiter = Framing::new(Kind::Delimiter { end: b"\r\n".into() }, None, None);
        let mut both = start_end(Some((0x10, 0x20)), 2);
        both.max_length = DEFAULT_MAX;
        for (framing, end) in [(delimiter, &b"\r\n"[..]), (both, &b"\x03zz"[..])] {
            let started = std::time::Instant::now();
            let mut d = Decoder::new(framing);
            d.feed(0, &[2]);
            for _ in 0..60_000 {
                assert_eq!(d.feed(0, b"a"), []);
            }
            let got = end.iter().flat_map(|b| d.feed(0, &[*b])).collect::<Vec<_>>();
            assert!(matches!(&got[..], [Item::Frame(f)] if f.len() > 60_000));
            assert!(started.elapsed() < std::time::Duration::from_secs(2), "mất {:?}", started.elapsed());
        }
    }

    /// Phần cuối khung nhiều byte, bị cắt ở mọi chỗ, có cả ký tự thoát ngay trước nó.
    #[test]
    fn resumes_inside_a_long_end_mark() {
        let (start, end) = (vec![0x10, 2], vec![0x7E, 0x7E, 3]);
        let kind = Kind::StartEnd { send_start: start.clone(), send_end: end.clone(), start, end, escape: Some((0x1B, 0x20)), trailer: 2 };
        let framing = Framing::new(kind, Some(200), None);
        let stream = b"xx\x10\x02a\x7E\x7E\x7E\x03cc\x10\x02\x1B\x5E\x7E\x7Eb\x7E\x7E\x03dd";
        let want = [b"a\x7Ecc".to_vec(), b"\x7E\x7E\x7Ebdd".to_vec()];
        for a in 0..stream.len() {
            for b in a..stream.len() {
                let mut d = Decoder::new(framing.clone());
                let parts = [&stream[..a], &stream[a..b], &stream[b..]];
                assert_eq!(frames(parts.iter().flat_map(|p| d.feed(0, p)).collect()), want, "cắt ở {a} và {b}");
            }
        }
        let mut d = Decoder::new(framing);
        assert_eq!(frames(stream.iter().flat_map(|b| d.feed(0, &[*b])).collect()), want);
    }

    #[test]
    fn raw_passes_each_chunk_through() {
        let mut d = Decoder::new(Framing::new(Kind::Raw, None, None));
        assert_eq!(d.feed(0, b"ab"), [Item::Frame(b"ab".into())]);
        assert_eq!(d.feed(1, b"\x00"), [Item::Frame(b"\x00".into())]);
        assert_eq!(d.deadline(), None);
    }

    #[test]
    fn escape_and_trailer_round_trip() {
        let f = start_end(Some((0x10, 0x20)), 1);
        // Byte cuối là trailer nên không bị thoát, kể cả khi trùng ETX.
        let wire = f.encode(&[0x02, 0x41, 0x03]);
        assert_eq!(wire, [0x02, 0x10, 0x22, 0x41, 0x03, 0x03]);
        assert_eq!(Decoder::new(f).feed(0, &wire), [Item::Frame(vec![0x02, 0x41, 0x03])]);
    }

    #[test]
    fn idle_gap_and_partial_timeout() {
        let mut d = Decoder::new(Framing::new(Kind::Idle { gap_ms: 5 }, None, None));
        assert_eq!(d.feed(0, b"ab"), []);
        assert_eq!(d.feed(4, b"c"), []);
        assert_eq!(d.deadline(), Some(9));
        assert_eq!(d.poll(8), []);
        assert_eq!(d.poll(9), [Item::Frame(b"abc".into())]);

        let mut f = start_end(None, 0);
        f.timeout_ms = Some(100);
        let mut d = Decoder::new(f);
        d.feed(0, b"\x02half");
        let got = d.feed(150, b"\x02ok\x03");
        assert!(matches!(got[..], [Item::Junk(..), Item::Frame(_)]), "{got:?}");
    }

    #[test]
    fn garbage_never_panics_and_stays_bounded() {
        let mut rng = Rng(7);
        for framing in [length_field(), start_end(None, 2), start_end(Some((0x10, 0)), 0)] {
            let mut d = Decoder::new(framing);
            for t in 0..5000 {
                // Dùng ít giá trị để hay trùng byte đặc biệt.
                let chunk: Vec<u8> =
                    (0..rng.next(20)).map(|_| [0xAA, 0x55, 0, 1, 2, 3, 0x10, 0xFF][rng.next(8)]).collect();
                d.feed(t, &chunk);
                assert!(d.buf.len() <= 200);
            }
        }
    }
}
