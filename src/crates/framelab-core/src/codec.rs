//! Mã hoá và giải mã bản tin theo danh sách trường.

use crate::{tr, ts};
use crate::config::{CrcSpec, Endian, Op};
use crate::frame::read_uint;
use crate::value::{Operand, Value, hex};
use std::ops::Range;

#[derive(Debug, Clone)]
pub struct Field {
    pub name: Option<String>,
    pub kind: Kind,
    pub value: Option<Operand>,
    /// Chỉ dùng khi mã hoá: điều kiện sai thì bỏ trường này.
    pub condition: Option<Condition>,
}

pub type Condition = (Operand, Op, Operand);

#[derive(Debug, Clone)]
pub enum Kind {
    Const(Vec<u8>),
    Int { num: Num, signed: bool },
    Float { size: usize, endian: Endian },
    Bcd { size: usize },
    AsciiNumber { width: usize, decimals: usize, pad: u8 },
    Text { length: Option<usize>, pad: u8 },
    Bytes { length: Option<usize> },
    Bits { size: usize, parts: Vec<BitPart> },
    Enum { num: Num, values: Vec<(String, i64)> },
    /// `over`: các trường được tính.
    Length { num: Num, over: Range<usize>, adjust: i64 },
    Checksum { num: Num, algorithm: Checksum, over: Range<usize>, prefix: Vec<u8>, suffix: Vec<u8> },
}

/// Cách ghi một số nguyên ra byte.
#[derive(Debug, Clone, Copy)]
pub struct Num {
    pub size: usize,
    pub endian: Endian,
    pub ascii_hex: bool,
}

#[derive(Debug, Clone)]
pub struct BitPart {
    pub name: String,
    pub bits: u32,
    pub value: Option<Operand>,
}

impl Num {
    fn width(&self) -> usize {
        if self.ascii_hex { self.size * 2 } else { self.size }
    }

    fn write(&self, v: i128, signed: bool) -> Result<Vec<u8>, String> {
        let bits = self.size as u32 * 8;
        let (lo, hi) =
            if signed { (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1) } else { (0, (1i128 << bits) - 1) };
        if v < lo || v > hi {
            return Err(tr!("{v} ngoài khoảng {lo}..{hi}", "{v} is outside {lo}..{hi}", "{v} 超出范围 {lo}..{hi}"));
        }
        let mut raw = v.to_be_bytes()[16 - self.size..].to_vec();
        if self.endian == Endian::Little {
            raw.reverse();
        }
        Ok(if self.ascii_hex { hex(&raw).replace(' ', "").into_bytes() } else { raw })
    }

    fn read(&self, raw: &[u8]) -> Result<u64, String> {
        if !self.ascii_hex {
            return Ok(read_uint(raw, self.endian));
        }
        let text = std::str::from_utf8(raw).map_err(|_| ts!("không phải chữ số hex", "not hex digits", "不是十六进制字符"))?;
        crate::value::parse_hex(text).map(|b| read_uint(&b, self.endian))
    }
}

impl Kind {
    /// Số byte cố định; None nếu trường nhận phần còn lại của khung.
    pub fn width(&self) -> Option<usize> {
        Some(match self {
            Kind::Const(b) => b.len(),
            Kind::Int { num, .. } | Kind::Enum { num, .. } | Kind::Length { num, .. } => num.width(),
            Kind::Checksum { num, .. } => num.width(),
            Kind::Float { size, .. } | Kind::Bcd { size } | Kind::Bits { size, .. } => *size,
            Kind::AsciiNumber { width, .. } => *width,
            Kind::Text { length, .. } | Kind::Bytes { length } => return *length,
        })
    }
}

fn label(i: usize, f: &Field) -> String {
    f.name.clone().unwrap_or_else(|| tr!("trường {}", "field {}", "字段 {}", i + 1))
}

/// Tra giá trị cho một trường: (tên trường, giá trị khai báo sẵn).
pub type Lookup<'a> = dyn Fn(&str, Option<&Operand>) -> Result<Value, String> + 'a;

pub fn encode(
    fields: &[Field],
    get: &Lookup,
    holds: &dyn Fn(&Condition) -> bool,
) -> Result<Vec<u8>, String> {
    encode_with(fields, get, holds, false)
}

/// `spoil`: cố ý ghi sai checksum.
pub fn encode_with(
    fields: &[Field],
    get: &Lookup,
    holds: &dyn Fn(&Condition) -> bool,
    spoil: bool,
) -> Result<Vec<u8>, String> {
    let kept: Vec<bool> = fields.iter().map(|f| f.condition.as_ref().is_none_or(holds)).collect();
    let mut parts = Vec::with_capacity(fields.len());
    for (i, f) in fields.iter().enumerate() {
        if !kept[i] {
            parts.push(Vec::new());
            continue;
        }
        parts.push(encode_field(f, get).map_err(|e| format!("{}: {e}", label(i, f)))?);
    }
    // Độ dài trước, checksum sau, vì checksum có thể bao cả trường độ dài.
    for (i, f) in fields.iter().enumerate() {
        if let (true, Kind::Length { num, over, adjust }) = (kept[i], &f.kind) {
            let n: usize = parts[over.clone()].iter().map(Vec::len).sum();
            parts[i] =
                num.write(n as i128 + *adjust as i128, false).map_err(|e| format!("{}: {e}", label(i, f)))?;
        }
    }
    for (i, f) in fields.iter().enumerate() {
        if let (true, Kind::Checksum { num, algorithm, over, prefix, suffix }) = (kept[i], &f.kind) {
            let sum = algorithm.compute(&[&prefix[..], &parts[over.clone()].concat(), suffix].concat());
            parts[i] = num.write((sum ^ spoil as u64) as i128, false)?;
        }
    }
    Ok(parts.concat())
}

fn encode_field(f: &Field, get: &Lookup) -> Result<Vec<u8>, String> {
    let value = || get(f.name.as_deref().unwrap_or(""), f.value.as_ref());
    let int = |v: Value| v.as_int().ok_or(tr!("'{v}' không phải số nguyên", "'{v}' is not an integer", "'{v}' 不是整数"));
    let float = |v: Value| v.as_float().ok_or(tr!("'{v}' không phải số", "'{v}' is not a number", "'{v}' 不是数字"));
    Ok(match &f.kind {
        Kind::Const(b) => b.clone(),
        Kind::Length { num, .. } | Kind::Checksum { num, .. } => vec![0; num.width()],
        Kind::Int { num, signed } => num.write(int(value()?)?, *signed)?,
        Kind::Float { size, endian } => {
            let x = float(value()?)?;
            let mut raw =
                if *size == 4 { (x as f32).to_be_bytes().to_vec() } else { x.to_be_bytes().to_vec() };
            if *endian == Endian::Little {
                raw.reverse();
            }
            raw
        }
        Kind::Bcd { size } => {
            let v = int(value()?)?;
            let digits = format!("{v:0width$}", width = size * 2);
            if v < 0 || digits.len() > size * 2 {
                return Err(tr!("{v} không vừa {} chữ số BCD", "{v} does not fit in {} BCD digits", "{v} 超出 {} 位 BCD", size * 2));
            }
            digits.as_bytes().chunks(2).map(|d| (d[0] - b'0') << 4 | (d[1] - b'0')).collect()
        }
        Kind::AsciiNumber { width, decimals, pad } => {
            let x = float(value()?)?;
            let text = if *pad == b'0' {
                format!("{x:0width$.decimals$}")
            } else {
                format!("{x:width$.decimals$}")
            };
            if text.len() > *width {
                return Err(tr!("{} không vừa {width} ký tự", "{} does not fit in {width} characters", "{} 超出 {width} 个字符", text.trim()));
            }
            text.into_bytes()
        }
        Kind::Text { length, pad } => {
            let mut b = match value()? {
                Value::Bytes(b) => b,
                v => v.to_string().into_bytes(),
            };
            if let Some(n) = length {
                if b.len() > *n {
                    return Err(tr!("chuỗi dài {} byte, tối đa {n}", "text is {} bytes long, maximum is {n}", "字符串长 {} 字节，最多 {n}", b.len()));
                }
                b.resize(*n, *pad);
            }
            b
        }
        Kind::Bytes { length } => {
            let b = match value()? {
                Value::Bytes(b) => b,
                Value::Text(s) => crate::value::parse_hex(&s)?,
                v => return Err(tr!("'{v}' không phải chuỗi hex", "'{v}' is not a hex string", "'{v}' 不是十六进制串")),
            };
            match length {
                Some(n) if b.len() != *n => return Err(tr!("có {} byte, cần đúng {n}", "has {} bytes, needs exactly {n}", "有 {} 字节，应为 {n}", b.len())),
                _ => b,
            }
        }
        Kind::Bits { size, parts } => {
            let mut acc: u64 = 0;
            for p in parts {
                let v = int(get(&p.name, p.value.as_ref())?)?;
                if v < 0 || v >= 1i128 << p.bits {
                    return Err(tr!("{}: {v} không vừa {} bit", "{}: {v} does not fit in {} bits", "{}：{v} 超出 {} 位", p.name, p.bits));
                }
                acc = (((acc as u128) << p.bits) | v as u128) as u64;
            }
            acc.to_be_bytes()[8 - size..].to_vec()
        }
        Kind::Enum { num, values } => {
            let v = value()?;
            let n = match values.iter().find(|e| v == Value::Text(e.0.clone())) {
                Some(e) => e.1 as i128,
                None => v.as_int().ok_or(tr!("'{v}' không có trong danh sách", "'{v}' is not in the list", "'{v}' 不在列表中"))?,
            };
            num.write(n, false)?
        }
    })
}

pub fn decode(fields: &[Field], data: &[u8]) -> Result<Vec<(String, Value)>, String> {
    let fixed: usize = fields.iter().filter_map(|f| f.kind.width()).sum();
    let flexible = fields.iter().any(|f| f.kind.width().is_none());
    if data.len() < fixed || (data.len() > fixed && !flexible) {
        let need = if flexible { ts!("ít nhất ", "at least ", "至少 ") } else { "" };
        return Err(tr!("dài {} byte, cần {need}{fixed}", "is {} bytes long, needs {need}{fixed}", "长 {} 字节，需要{need}{fixed}", data.len()));
    }
    let mut spans = Vec::with_capacity(fields.len());
    let mut at = 0;
    for f in fields {
        let n = f.kind.width().unwrap_or(data.len() - fixed);
        spans.push(at..at + n);
        at += n;
    }
    let bytes = |r: &Range<usize>| -> &[u8] {
        if r.is_empty() { &[] } else { &data[spans[r.start].start..spans[r.end - 1].end] }
    };
    let mut out = Vec::new();
    for (i, f) in fields.iter().enumerate() {
        let raw = &data[spans[i].clone()];
        let v = decode_field(f, raw, &bytes, &mut out)
            .map_err(|e| format!("{} (byte {}): {e}", label(i, f), spans[i].start))?;
        if let (Some(name), Some(v)) = (&f.name, v) {
            out.push((name.clone(), v));
        }
    }
    Ok(out)
}

fn decode_field<'a>(
    f: &Field,
    raw: &[u8],
    bytes: &dyn Fn(&Range<usize>) -> &'a [u8],
    out: &mut Vec<(String, Value)>,
) -> Result<Option<Value>, String> {
    let ascii = |raw: &[u8]| String::from_utf8_lossy(raw).trim().to_string();
    Ok(Some(match &f.kind {
        Kind::Const(b) => {
            if raw != b {
                return Err(tr!("là {}, cần {}", "is {}, needs {}", "为 {}，应为 {}", hex(raw), hex(b)));
            }
            return Ok(None);
        }
        Kind::Int { num, signed } => {
            let v = num.read(raw)?;
            let shift = 64 - num.size as u32 * 8;
            Value::Int(if *signed { ((v << shift) as i64 >> shift) as i128 } else { v as i128 })
        }
        Kind::Float { size, endian } => {
            let v = read_uint(raw, *endian);
            Value::Float(if *size == 4 { f32::from_bits(v as u32) as f64 } else { f64::from_bits(v) })
        }
        Kind::Bcd { .. } => {
            let mut v = 0i128;
            for d in raw.iter().flat_map(|b| [b >> 4, b & 15]) {
                if d > 9 {
                    return Err(tr!("{} không phải BCD", "{} is not BCD", "{} 不是 BCD", hex(raw)));
                }
                v = v * 10 + d as i128;
            }
            Value::Int(v)
        }
        Kind::AsciiNumber { decimals, .. } => {
            let text = ascii(raw);
            let v = Value::Text(text.clone());
            let v = if *decimals == 0 { v.as_int().map(Value::Int) } else { v.as_float().map(Value::Float) };
            v.ok_or(tr!("'{text}' không phải số", "'{text}' is not a number", "'{text}' 不是数字"))?
        }
        Kind::Text { length, pad } => {
            let mut raw = raw;
            while length.is_some() && raw.last() == Some(pad) {
                raw = &raw[..raw.len() - 1];
            }
            match std::str::from_utf8(raw) {
                Ok(s) => Value::Text(s.into()),
                Err(_) => Value::Bytes(raw.into()),
            }
        }
        Kind::Bytes { .. } => Value::Bytes(raw.into()),
        Kind::Bits { parts, .. } => {
            let v = read_uint(raw, Endian::Big);
            let mut shift = raw.len() as u32 * 8;
            for p in parts {
                shift -= p.bits;
                let part = (v >> shift) as u128 & ((1u128 << p.bits) - 1);
                out.push((p.name.clone(), Value::Int(part as i128)));
            }
            return Ok(None);
        }
        Kind::Enum { num, values } => {
            let v = num.read(raw)?;
            let e = values.iter().find(|e| e.1 as i128 == v as i128);
            Value::Text(e.ok_or(tr!("giá trị {v} không có trong danh sách", "value {v} is not in the list", "值 {v} 不在列表中"))?.0.clone())
        }
        Kind::Length { num, over, adjust } => {
            let (got, want) = (num.read(raw)? as i128, bytes(over).len() as i128 + *adjust as i128);
            if got != want {
                return Err(tr!("độ dài ghi {got}, thực tế {want}", "length says {got}, actual is {want}", "长度字段为 {got}，实际为 {want}"));
            }
            Value::Int(got)
        }
        Kind::Checksum { num, algorithm, over, prefix, suffix } => {
            let want = algorithm.compute(&[&prefix[..], bytes(over), suffix].concat());
            if num.read(raw)? != want {
                let want = num.write(want as i128, false)?;
                return Err(tr!("checksum là {}, cần {}", "checksum is {}, needs {}", "校验和为 {}，应为 {}", hex(raw), hex(&want)));
            }
            return Ok(None);
        }
    }))
}

#[derive(Debug, Clone, Copy)]
pub enum Checksum {
    /// Tổng các byte, lấy `size` byte thấp.
    Sum(usize),
    Xor,
    /// Bù hai của tổng (LRC kiểu Modbus ASCII).
    Lrc,
    Crc { width: u32, poly: u64, init: u64, reflect: bool, xorout: u64 },
}

impl Checksum {
    pub const NAMES: &str = "sum8, sum16, xor8, lrc8, crc8, crc16Modbus, crc16Ccitt, crc16Xmodem, crc32";

    pub fn by_name(name: &str) -> Option<Self> {
        let crc = |width, poly, init, reflect, xorout| Checksum::Crc { width, poly, init, reflect, xorout };
        Some(match name {
            "sum8" => Checksum::Sum(1),
            "sum16" => Checksum::Sum(2),
            "xor8" => Checksum::Xor,
            "lrc8" => Checksum::Lrc,
            "crc8" => crc(8, 0x07, 0, false, 0),
            "crc16Modbus" => crc(16, 0x8005, 0xFFFF, true, 0),
            "crc16Ccitt" => crc(16, 0x1021, 0xFFFF, false, 0),
            "crc16Xmodem" => crc(16, 0x1021, 0, false, 0),
            "crc32" => crc(32, 0x04C1_1DB7, 0xFFFF_FFFF, true, 0xFFFF_FFFF),
            _ => return None,
        })
    }

    pub fn custom(s: &CrcSpec) -> Result<Self, String> {
        if ![8, 16, 24, 32].contains(&s.width) {
            return Err(ts!("crc.width phải là 8, 16, 24 hoặc 32", "crc.width must be 8, 16, 24 or 32", "crc.width 必须为 8、16、24 或 32").into());
        }
        let num = |t: &str| {
            u64::from_str_radix(t.trim_start_matches("0x"), 16)
                .ok()
                .filter(|v| v >> s.width == 0)
                .ok_or(tr!("crc: '{t}' không phải số hex {} bit", "crc: '{t}' is not a {}-bit hex number", "crc：'{t}' 不是 {} 位十六进制数", s.width))
        };
        Ok(Checksum::Crc {
            width: s.width,
            poly: num(&s.poly)?,
            init: num(&s.init)?,
            reflect: s.reflect,
            xorout: num(s.xorout.as_deref().unwrap_or("0"))?,
        })
    }

    pub fn size(&self) -> usize {
        match self {
            Checksum::Sum(n) => *n,
            Checksum::Crc { width, .. } => *width as usize / 8,
            _ => 1,
        }
    }

    pub fn compute(&self, data: &[u8]) -> u64 {
        let sum = data.iter().fold(0u64, |a, b| a.wrapping_add(*b as u64));
        match *self {
            Checksum::Sum(n) => sum & ((1 << (n * 8)) - 1),
            Checksum::Lrc => sum.wrapping_neg() & 0xFF,
            Checksum::Xor => data.iter().fold(0, |a, b| a ^ *b as u64),
            Checksum::Crc { width, poly, init, reflect, xorout } => {
                let (top, mask) = (1u64 << (width - 1), (1u64 << width) - 1);
                let mut crc = init;
                for &b in data {
                    let b = if reflect { b.reverse_bits() } else { b };
                    crc ^= (b as u64) << (width - 8);
                    for _ in 0..8 {
                        crc = if crc & top != 0 { crc << 1 ^ poly } else { crc << 1 } & mask;
                    }
                }
                if reflect {
                    crc = crc.reverse_bits() >> (64 - width);
                }
                crc ^ xorout
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Giá trị kiểm tra chuẩn của chuỗi "123456789".
    #[test]
    fn checksum_check_values() {
        for (name, want) in [
            ("crc8", 0xF4),
            ("crc16Modbus", 0x4B37),
            ("crc16Ccitt", 0x29B1),
            ("crc16Xmodem", 0x31C3),
            ("crc32", 0xCBF4_3926),
            ("sum8", 0xDD),
            ("sum16", 0x01DD),
            ("xor8", 0x31),
            ("lrc8", 0x23),
        ] {
            assert_eq!(Checksum::by_name(name).unwrap().compute(b"123456789"), want, "{name}");
        }
    }

    fn field(name: &str, kind: Kind) -> Field {
        Field { name: Some(name.into()), kind, value: None, condition: None }
    }

    fn num(size: usize, endian: Endian) -> Num {
        Num { size, endian, ascii_hex: false }
    }

    #[test]
    fn every_kind_round_trips() {
        use Endian::*;
        let part = |n: &str, bits| BitPart { name: n.into(), bits, value: None };
        let fields = [
            field("head", Kind::Const(vec![0xA5])),
            field("len", Kind::Length { num: num(2, Little), over: 2..12, adjust: 0 }),
            field("u", Kind::Int { num: num(8, Big), signed: false }),
            field("i", Kind::Int { num: num(3, Little), signed: true }),
            field("f", Kind::Float { size: 4, endian: Little }),
            field("bcd", Kind::Bcd { size: 2 }),
            field("n", Kind::AsciiNumber { width: 7, decimals: 2, pad: b' ' }),
            field("bits", Kind::Bits { size: 1, parts: vec![part("a", 3), part("b", 5)] }),
            field("e", Kind::Enum { num: num(1, Big), values: vec![("ok".into(), 0), ("err".into(), 9)] }),
            field("fixed", Kind::Text { length: Some(6), pad: b' ' }),
            field("rest", Kind::Bytes { length: None }),
            field("tail", Kind::Text { length: Some(2), pad: 0 }),
            field(
                "crc",
                Kind::Checksum {
                    num: num(2, Little),
                    algorithm: Checksum::by_name("crc16Modbus").unwrap(),
                    over: 0..12,
                    prefix: vec![],
                    suffix: vec![],
                },
            ),
        ];
        let values = [
            ("u", Value::Int(u64::MAX as i128)),
            ("i", Value::Int(-70000)),
            ("f", Value::Float(1.5)),
            ("bcd", Value::Int(1234)),
            ("n", Value::Float(-12.25)),
            ("a", Value::Int(5)),
            ("b", Value::Int(17)),
            ("e", Value::Text("err".into())),
            ("fixed", Value::Text("cân".into())),
            ("rest", Value::Bytes(vec![1, 2, 3])),
            ("tail", Value::Text("z".into())),
        ];
        let get = |name: &str, _: Option<&Operand>| {
            values.iter().find(|v| v.0 == name).map(|v| v.1.clone()).ok_or("thiếu".to_string())
        };
        let mut wire = encode(&fields, &get, &|_| true).unwrap();
        assert_eq!(&wire[..3], [0xA5, 37, 0]);
        let got = decode(&fields, &wire).unwrap();
        for (name, v) in &values {
            assert!(got.contains(&(name.to_string(), v.clone())), "{name}: {got:?}");
        }
        wire[5] ^= 1;
        assert!(decode(&fields, &wire).unwrap_err().contains("checksum"));
        assert!(decode(&fields, &wire[..5]).unwrap_err().contains("ít nhất"));
    }

    #[test]
    fn values_that_do_not_fit_are_rejected() {
        let check = |kind, v: Value| encode(&[field("x", kind)], &|_, _| Ok(v.clone()), &|_| true).unwrap_err();
        check(Kind::Int { num: num(1, Endian::Big), signed: false }, Value::Int(256));
        check(Kind::Int { num: num(1, Endian::Big), signed: true }, Value::Int(-129));
        check(Kind::Bcd { size: 1 }, Value::Int(100));
        check(Kind::AsciiNumber { width: 4, decimals: 2, pad: b'0' }, Value::Float(123.0));
        check(Kind::Text { length: Some(2), pad: 0 }, Value::Text("abc".into()));
    }

    #[test]
    fn ascii_hex_numbers() {
        let n = Num { size: 2, endian: Endian::Big, ascii_hex: true };
        assert_eq!(n.write(0x1F, false).unwrap(), b"001F");
        assert_eq!(n.read(b"001f").unwrap(), 0x1F);
        assert!(n.read(b"00xz").is_err());
        assert!(n.read("é1".as_bytes()).is_err());
    }
}
