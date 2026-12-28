//! Bảng thanh ghi Modbus, so với ví dụ trong tài liệu Eastron SDM120, PZEM-004T và đặc tả Modbus.

use framelab_core::preview::{Decoded, decode};
use framelab_core::{Engine, Fault, Input, Output, load};
use std::sync::Arc;

struct Sim {
    engine: Engine,
    now: u64,
    log: String,
}

/// Thêm CRC theo cách tính trong đặc tả, độc lập với engine.
fn rtu(s: &str) -> String {
    let mut c = 0xFFFFu16;
    for b in s.split(' ').map(|h| u16::from_str_radix(h, 16).unwrap()) {
        c ^= b;
        for _ in 0..8 {
            c = if c & 1 == 1 { c >> 1 ^ 0xA001 } else { c >> 1 };
        }
    }
    format!("{s} {:02X} {:02X}", c & 0xFF, c >> 8)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")
}

impl Sim {
    fn new(json: &str) -> Self {
        let device = load(json).unwrap_or_else(|e| panic!("{e:#?}")).devices.remove(0);
        let mut s = Self { engine: Engine::new(Arc::new(device)), now: 0, log: String::new() };
        s.input(Input::Connected(1, "c1".into()));
        s
    }

    fn input(&mut self, i: Input) -> Vec<u8> {
        let mut sent = vec![];
        for o in self.engine.handle(self.now, i) {
            match o {
                Output::Send(_, b) => sent.extend(b),
                Output::Log(e) => self.log += &format!("{e}\n"),
                Output::Close(_) => {}
            }
        }
        sent
    }

    fn raw(&mut self, b: &[u8]) -> Vec<u8> {
        let mut out = self.input(Input::Data(1, b));
        self.now += 100;
        out.extend(self.input(Input::Tick));
        out
    }

    /// Gửi lệnh RTU (tự thêm CRC); câu trả lời phải có CRC đúng, trả về phần không có CRC.
    fn ask(&mut self, s: &str) -> String {
        let b: Vec<u8> = rtu(s).split(' ').map(|h| u8::from_str_radix(h, 16).unwrap()).collect();
        let got = hex(&self.raw(&b));
        if got.is_empty() {
            return got;
        }
        let body = got[..got.len() - 6].to_string();
        assert_eq!(got, rtu(&body));
        body
    }

    fn set(&mut self, k: &str, v: &str) {
        self.input(Input::SetVariable(k, v));
    }

    fn var(&self, k: &str) -> String {
        self.engine.variables().iter().find(|v| v.0 == k).unwrap().1.to_string()
    }
}

const METER: &str = include_str!("../../../examples/modbus.json");

fn table(extra: &str, registers: &str, variables: &str) -> String {
    format!(
        r#"{{"schemaVersion":1,"devices":[{{"name":"M","transport":{{"type":"tcpServer","listen":"127.0.0.1:1"}},
        "framing":{{"type":"idle","gapMs":5}},"variables":{variables},
        "messages":{{"T":{{"type":"modbus"{extra},"registers":[{registers}]}}}},"flow":{{"initial":"A","states":{{"A":{{}}}}}}}}]}}"#
    )
}

#[test]
fn meter_answers_like_the_sdm120_manual() {
    let mut s = Sim::new(METER);
    assert_eq!(rtu("01 04 00 00 00 02"), "01 04 00 00 00 02 71 CB");
    // Tài liệu ghi ...33 34; float32 gần 230.2 nhất là ...33 33.
    assert_eq!(s.ask("01 04 00 00 00 02"), "01 04 04 43 66 33 33");
    // Đổi địa chỉ thành 60. CRC in trong tài liệu là của khung ghi vào thanh ghi 2, không phải 20.
    assert_eq!(rtu("01 10 00 02 00 02 04 42 70 00 00"), "01 10 00 02 00 02 04 42 70 00 00 67 D5");
    assert_eq!(s.ask("01 10 00 14 00 02 04 42 70 00 00"), "01 10 00 14 00 02");
    assert_eq!(s.var("address"), "60");
    assert_eq!(s.ask("01 04 00 00 00 02"), "", "địa chỉ cũ không còn trả lời");
    assert!(s.log.contains("Bỏ qua lệnh Modbus cho địa chỉ 1"), "{}", s.log);
    assert_eq!(s.ask("3C 03 00 14 00 02"), "3C 03 04 42 70 00 00");
    // 0 và 248 ngoài khoảng 1..247, NaN cũng bị từ chối.
    for bad in ["00 00 00 00", "43 78 00 00", "7F C0 00 00"] {
        assert_eq!(s.ask(&format!("3C 10 00 14 00 02 04 {bad}")), "3C 90 03");
    }
    assert_eq!(s.var("address"), "60");
    // Ghi nửa sau của số float32: nửa đầu giữ nguyên.
    assert_eq!(s.ask("3C 06 00 15 80 00"), "3C 06 00 15 80 00");
    assert_eq!(s.var("address"), "60.125");
}

#[test]
fn reads_writes_and_exceptions() {
    let mut s = Sim::new(METER);
    assert_eq!(s.ask("01 04 00 01 00 01"), "01 04 02 33 33", "đọc nửa sau của một số");
    assert_eq!(s.ask("01 04 00 00 00 03"), "01 84 02", "khoảng trống");
    assert_eq!(s.ask("01 04 00 00 00 00"), "01 84 03");
    assert_eq!(s.ask("01 04 00 00 00 7E"), "01 84 03");
    assert_eq!(s.ask("01 04 FF FF 00 02"), "01 84 02");
    assert_eq!(s.ask("01 03 FC 00 00 02"), "01 03 04 00 BC 61 4E");
    assert_eq!(s.ask("01 06 FC 00 00 01"), "01 86 02", "chỉ đọc");
    assert_eq!(s.ask("01 2B 0E 01 00"), "01 AB 01");
    assert!(s.log.contains("Trả lỗi Modbus 1: không hỗ trợ lệnh 43"), "{}", s.log);
    assert_eq!(s.ask("01 84 02"), "", "câu trả lời của thiết bị khác không phải lệnh");
    assert!(s.raw(&[1, 4, 0, 0, 0, 2, 0, 0]).is_empty(), "sai CRC");

    // Hệ số 10, và bit phụ thuộc điều kiện giữa hai biến.
    assert_eq!(s.ask("01 03 00 1E 00 01"), "01 03 02 00 64");
    assert_eq!(s.ask("01 02 00 00 00 01"), "01 02 01 00");
    assert_eq!(s.ask("01 06 00 1E 00 14"), "01 06 00 1E 00 14");
    assert_eq!(s.var("limit"), "200");
    assert_eq!(s.ask("01 02 00 00 00 01"), "01 02 01 01");

    // Ghi coil làm luồng đổi trạng thái; ghi lại cùng giá trị cũng là một lần ghi.
    assert_eq!(s.ask("01 05 00 00 FF 00"), "01 05 00 00 FF 00");
    assert_eq!(s.engine.states()[0].1, "On");
    assert_eq!(s.ask("01 01 00 00 00 01"), "01 01 01 01");
    assert_eq!(s.ask("01 05 00 00 12 34"), "01 85 03");
    assert_eq!(s.ask("01 0F 00 00 00 01 01 00"), "01 0F 00 00 00 01");
    assert_eq!(s.engine.states()[0].1, "Off");
    // Địa chỉ 0: mọi thiết bị thực hiện, không ai trả lời.
    assert_eq!(s.ask("00 05 00 00 FF 00"), "");
    assert_eq!((s.var("relay"), s.engine.states()[0].1.clone()), ("1".into(), "On".into()));
    assert_eq!(s.ask("00 01 00 00 00 01"), "");

    // Giá trị không vừa thanh ghi: lỗi 4 kèm lý do.
    s.set("limit", "9999999");
    assert_eq!(s.ask("01 03 00 1E 00 01"), "01 83 04");
    assert!(s.log.contains("holding 30 ($limit): 1000000 ngoài khoảng 0..65535"), "{}", s.log);

    s.input(Input::Fault(Some(Fault::BadChecksum), Some(1)));
    let good = rtu("01 01 00 00 00 01");
    let b: Vec<u8> = good.split(' ').map(|h| u8::from_str_radix(h, 16).unwrap()).collect();
    let got = hex(&s.raw(&b));
    assert!(got.starts_with("01 01 01 01 ") && got != rtu("01 01 01 01"), "{got}");
}

/// Ghi nhiều thanh ghi: có một chỗ sai thì không biến nào đổi.
#[test]
fn a_refused_write_changes_nothing() {
    let r = r#"{"address":0,"value":"$a"},{"address":1,"value":"$b","max":10}"#;
    let mut s = Sim::new(&table("", r, r#"{"a":1,"b":2}"#));
    assert_eq!(s.ask("01 10 00 00 00 02 04 00 07 00 0B"), "01 90 03");
    assert_eq!((s.var("a"), s.var("b")), ("1".into(), "2".into()));
    assert_eq!(s.ask("01 10 00 00 00 03 06 00 07 00 08 00 09"), "01 90 02");
    assert_eq!(s.ask("01 10 00 00 00 02 04 00 07 00"), "01 90 03", "thiếu byte");
    assert_eq!(s.ask("01 10 00 00 00 02 04 00 07 00 08"), "01 10 00 00 00 02");
    assert_eq!((s.var("a"), s.var("b")), ("7".into(), "8".into()));
}

#[test]
fn every_type_and_order_round_trips() {
    let words = [("uint16", 1, "65535"), ("int16", 1, "-2"), ("uint32", 2, "305419896"), ("int32", 2, "-305419896"), ("uint64", 4, "18446744073709551615"), ("int64", 4, "-9007199254740993"), ("float32", 2, "0.1"), ("float64", 4, "-0.1")];
    for (kind, n, value) in words {
        for order in ["ABCD", "CDAB", "BADC", "DCBA"] {
            let r = format!(r#"{{"address":0,"type":"{kind}","order":"{order}","value":"$from"}},{{"address":10,"type":"{kind}","order":"{order}","value":"$to"}}"#);
            let mut s = Sim::new(&table("", &r, &format!(r#"{{"from":{value},"to":0}}"#)));
            let got = s.ask(&format!("01 03 00 00 00 {n:02X}"));
            let data = &got[9..];
            assert_eq!(s.ask(&format!("01 10 00 0A 00 {n:02X} {:02X} {data}", n * 2)), format!("01 10 00 0A 00 {n:02X}"));
            assert_eq!(s.var("to"), value, "{kind} {order}");
            if kind == "uint32" {
                let want = match order { "ABCD" => "12 34 56 78", "CDAB" => "56 78 12 34", "BADC" => "34 12 78 56", _ => "78 56 34 12" };
                assert_eq!(data, want, "{order}");
            }
        }
    }
    let r = r#"{"address":0,"type":"string","length":3,"value":"$name"},{"address":3,"scale":0.1,"type":"int16","value":"$t"}"#;
    let mut s = Sim::new(&table("", r, r#"{"name":"AB1","t":-22.3}"#));
    assert_eq!(s.ask("01 03 00 00 00 04"), "01 03 08 41 42 31 00 00 00 FF 21");
    assert_eq!(s.ask("01 10 00 00 00 04 08 48 69 00 00 00 00 08 9B"), "01 10 00 00 00 04");
    assert_eq!((s.var("name"), s.var("t")), ("Hi".into(), "220.3".into()));
}

/// Ví dụ đọc 10 thanh ghi trong tài liệu PZEM-004T, kèm lệnh riêng 42 khai báo bằng bản tin thường.
#[test]
fn pzem_with_its_own_function() {
    let mut p: serde_json::Value = serde_json::from_str(&table(
        r#","unit":1,"alsoUnits":[248]"#,
        r#"{"table":"input","address":0,"scale":0.1,"value":"$voltage"},
        {"table":"input","address":1,"type":"uint32","order":"CDAB","scale":0.001,"value":"$current"},
        {"table":"input","address":3,"type":"uint32","order":"CDAB","scale":0.1,"value":"$power"},
        {"table":"input","address":5,"type":"uint32","order":"CDAB","value":"$energy"},
        {"table":"input","address":7,"scale":0.1,"value":50},{"table":"input","address":8,"scale":0.01,"value":1},
        {"table":"input","address":9,"value":65535,"if":{"left":"$power","op":">","right":"$alarm"}},{"table":"input","address":9,"value":0},
        {"address":1,"value":"$alarm"}"#,
        r#"{"voltage":220,"current":1,"power":220,"energy":0,"alarm":1500}"#,
    ))
    .unwrap();
    let d = &mut p["devices"][0];
    d["messages"]["Reset"] = serde_json::json!({"fields":[{"type":"uint","size":1,"name":"addr"},{"const":"42"},{"type":"checksum","algorithm":"crc16Modbus","endian":"little"}]});
    d["messages"]["Echo"] = serde_json::json!({"fields":[{"type":"bytes","name":"frame","value":"$msg.raw"}]});
    d["flow"]["any"] = serde_json::json!([{"event":{"received":"Reset"},"do":[{"assign":{"energy":0}},{"send":"Echo"}]}]);
    let mut s = Sim::new(&p.to_string());
    assert_eq!(s.ask("01 04 00 00 00 0A"), "01 04 14 08 98 03 E8 00 00 08 98 00 00 00 00 00 00 01 F4 00 64 00 00");
    assert_eq!(s.ask("F8 04 00 01 00 03"), "F8 04 06 03 E8 00 00 08 98");
    s.set("energy", "70000");
    s.set("power", "2300.5");
    assert_eq!(s.ask("01 04 00 05 00 05"), "01 04 0A 11 70 00 01 01 F4 00 64 FF FF");
    assert_eq!(s.ask("01 42"), "01 42");
    assert_eq!(s.var("energy"), "0");
}

#[test]
fn tcp_and_ascii() {
    let json = table(r#","mode":"tcp","unit":5"#, r#"{"address":0,"value":"$a"}"#, r#"{"a":291}"#)
        .replace(r#"{"type":"idle","gapMs":5}"#, r#"{"type":"lengthField","offset":4,"size":2,"adjust":6}"#);
    let mut s = Sim::new(&json);
    for unit in ["05", "FF", "00"] {
        let ask: Vec<u8> = format!("12 34 00 00 00 06 {unit} 03 00 00 00 01").split(' ').map(|h| u8::from_str_radix(h, 16).unwrap()).collect();
        // Hai lệnh dính liền trong một gói TCP.
        let got = hex(&s.raw(&[&ask[..], &ask[..]].concat()));
        let one = format!("12 34 00 00 00 05 {unit} 03 02 01 23");
        assert_eq!(got, format!("{one} {one}"));
    }
    assert!(s.raw(&[0, 1, 0, 0, 0, 6, 9, 3, 0, 0, 0, 1]).is_empty());

    let json = table(r#","mode":"ascii","unit":17"#, r#"{"address":107,"value":555},{"address":108,"value":0},{"address":109,"value":100}"#, "{}")
        .replace(r#"{"type":"idle","gapMs":5}"#, r#"{"type":"startEnd","start":"3A","end":"0D 0A"}"#);
    let mut s = Sim::new(&json);
    // LRC của 11 03 00 6B 00 03 là 7E.
    assert_eq!(String::from_utf8(s.raw(b":1103006B00037E\r\n")).unwrap(), ":110306022B00000064 55\r\n".replace(' ', ""));
    assert!(s.raw(b":1103006B00037F\r\n").is_empty());
    assert!(s.raw(b":11zz\r\n").is_empty());
}

#[test]
fn gaps_can_read_as_zero() {
    let mut s = Sim::new(&table(r#","fillGaps":true"#, r#"{"address":2,"value":"$a"},{"table":"coil","address":9,"value":"$a"}"#, r#"{"a":7}"#));
    assert_eq!(s.ask("01 03 00 00 00 04"), "01 03 08 00 00 00 00 00 07 00 00");
    assert_eq!(s.ask("01 01 00 00 00 0A"), "01 01 02 00 02");
    assert_eq!(s.ask("01 06 00 00 00 04"), "01 86 02");
}

#[test]
fn mistakes_are_reported() {
    let errors = |extra: &str, r: &str| load(&table(extra, r, r#"{"a":1}"#)).unwrap_err().join("\n");
    for (extra, r, want) in [
        ("", r#"{"address":0,"type":"uint32","value":1},{"address":1,"value":1}"#, "trùng địa chỉ với holding 0"),
        ("", r#"{"address":0,"value":1},{"address":0,"value":2,"if":{"left":"$a","op":"==","right":1}}"#, "trùng địa chỉ"),
        ("", r#"{"address":0,"value":"$b"}"#, "messages.T.registers[0]: không có biến '$b'"),
        ("", r#"{"address":0,"value":1,"if":{"left":"$c","op":"==","right":1}}"#, "registers[0].if: không có biến '$c'"),
        ("", r#"{"table":"coil","address":0,"type":"uint16","value":1}"#, "chỉ là bit"),
        ("", r#"{"address":65535,"type":"uint32","value":1}"#, "vượt quá thanh ghi 65535"),
        ("", r#"{"address":0,"type":"string","value":"a"}"#, "chuỗi cần length"),
        ("", r#"{"address":0,"scale":0,"value":1}"#, "scale phải khác 0"),
        (r#","unit":300"#, "", "từ 0 đến 255"),
        (r#","unit":"$x""#, "", "messages.T.unit: không có biến '$x'"),
        (r#","fields":[]"#, "", "modbus chỉ dùng"),
    ] {
        let got = errors(extra, r);
        assert!(got.contains(want), "{want}\n{got}");
        assert_eq!(got.lines().count(), 1, "{got}");
    }
    let set = |name: &str| load(&METER.replace(r#""set": "relay", "to": "1""#, &format!(r#""set": "{name}""#))).map_err(|e| e.join("\n"));
    assert!(set("limit").is_ok());
    assert!(set("serial").unwrap_err().contains("không có tham số 'serial'"), "chỉ đọc nên không bao giờ được ghi");
}

#[test]
fn preview_uses_initial_values() {
    let d = load(METER).unwrap().devices.remove(0);
    let ask: Vec<u8> = rtu("01 04 00 00 00 02").split(' ').map(|h| u8::from_str_radix(h, 16).unwrap()).collect();
    let got = decode(&d, &ask);
    let Decoded::Message { reply: Some(r), fields, .. } = &got[0] else { panic!("{got:?}") };
    assert_eq!(hex(r), rtu("01 04 04 43 66 33 33"));
    assert_eq!(fields.len(), 4);
}

/// Dữ liệu bất kỳ, kể cả có CRC đúng, không làm engine dừng.
#[test]
fn random_commands_never_panic() {
    let mut s = Sim::new(METER);
    let mut x = 88172645463325252u64;
    for _ in 0..20_000 {
        let mut b = vec![1u8];
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        b.push([1, 2, 3, 4, 5, 6, 15, 16, 43, 0x83][(x % 10) as usize]);
        let n = (x >> 8) as usize % 12;
        b.extend((0..n).map(|i| if (x >> (i + 20)) & 1 == 0 { 0 } else { (x >> (i * 3)) as u8 }));
        let sum = rtu(&hex(&b));
        let b: Vec<u8> = sum.split(' ').map(|h| u8::from_str_radix(h, 16).unwrap()).collect();
        let reply = s.raw(&b);
        assert!(reply.len() <= 256);
        s.log.clear();
        s.set("address", "1");
    }
    assert_eq!(s.engine.connection_count(), 1);
}
