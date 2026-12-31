//! File sai phải được báo rõ sai ở đâu, và báo hết trong một lần.

use framelab_core::load;

const SCALE: &str = include_str!("../../../examples/scale.json");

fn errors(from: &str, to: &str) -> String {
    assert!(SCALE.contains(from), "mẫu thử không còn chứa: {from}");
    load(&SCALE.replacen(from, to, 1)).expect_err(to).join("\n")
}

#[test]
fn each_mistake_is_located() {
    for (from, to, want) in [
        (r#""schemaVersion": 1"#, r#""schemaVersion": 9"#, "schemaVersion 9"),
        (r#""initial": "Chờ""#, r#""initial": "Cho""#, "flow.initial: không có trạng thái 'Cho'"),
        (r#""goto": "Gửi liên tục""#, r#""goto": "X""#, "flow.states.Chờ.on[0].goto"),
        (r#""value": "$weight""#, r#""value": "$wait""#, "bản tin 'Weight': không có biến '$wait'"),
        (r#""value": "$weight" "#, r#""pad": " " "#, "trường 'value' chưa có giá trị"),
        (r#""algorithm": "xor8""#, r#""algorithm": "xor9""#, "messages.Read.fields[1]: không có thuật toán 'xor9'"),
        (r#""bits": 7"#, r#""bits": 6"#, "tổng số bit"),
        (r#""size": 1, "name": "on""#, r#""size": 9, "name": "on""#, "messages.Stream.fields[1]: size"),
        (r#""size": 1, "name": "on""#, r#""size": 1, "width": 2, "name": "on""#, "không dùng 'width'"),
        (r#""everyMs": 100"#, r#""everyMs": 0"#, "phải lớn hơn 0"),
        (r#""unmatched": true"#, r#""unmatched": true, "start": true"#, "đúng một loại sự kiện"),
        (r#""delayMs": 50"#, r#""delayMs": 50, "log": "x""#, "do[1]: mỗi hành động"),
        (r#""end": "03""#, r#""end": "3""#, "framing: end: '3' không phải chuỗi hex"),
        (r#""trailer""#, r#""trailler""#, "Dòng 6"),
        (r#""received": "Read""#, r#""received": "Nak""#, "framed = false"),
    ] {
        let got = errors(from, to);
        assert!(got.contains(want), "{to}\n  cần: {want}\n  có:  {got}");
    }
}

/// Một chỗ sai chỉ báo một lần, không kèm lỗi 'không có bản tin' ở mọi nơi dùng nó.
#[test]
fn consequences_are_not_reported() {
    let bad = SCALE.replacen("xor8", "xor9", 1);
    assert_eq!(load(&bad).unwrap_err().len(), 1);

    let em27 = include_str!("../../../examples/em27.json");
    let from = r#""SCNENA": { "default": "1""#;
    assert!(em27.contains(from));
    let bad = em27.replacen(from, r#""SCNENA": { "default": "7""#, 1);
    let errors = load(&bad).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:#?}");
}

#[test]
fn all_mistakes_are_reported_together() {
    let bad = SCALE.replacen(r#""initial": "Chờ""#, r#""initial": "Y""#, 1).replacen("xor8", "xor9", 1);
    assert!(load(&bad).unwrap_err().len() >= 2);
}

#[test]
fn serial_transport_is_checked() {
    let tcp = r#"{ "type": "tcpServer", "listen": "127.0.0.1:9028" }"#;
    for (serial, want) in [
        (r#""port": "virtual:COM5""#, "chọn số COM ở trang Cổng ảo"),
        (r#""port": "usb:1EAB""#, "transport: port: cần dạng"),
        (r#""port": "COM3", "simulateBaud": true"#, "chỉ dùng với"),
        (r#""port": "virtual", "usbId": "12""#, "usbId '12'"),
        (r#""port": "COM3", "dataBits": 9"#, "dataBits"),
        (r#""port": "COM3", "bauds": 9"#, "bauds"),
    ] {
        let got = errors(tcp, &format!(r#"{{ "type": "serial", {serial} }}"#));
        assert!(got.contains(want), "{serial}\n  có: {got}");
    }
    let ok = r#"{"schemaVersion":1,"bridges":[{"name":"x",
        "a":{"type":"serial","port":"usb:1EAB:1D06:EP0:1","parity":"even"},
        "b":{"type":"tcpServer","listen":"127.0.0.1:0"}}]}"#;
    assert_eq!(load(ok).unwrap().bridges.len(), 1);
    assert!(load(&ok.replace("1D06", "XX")).unwrap_err()[0].starts_with("x > a: port"));

    let shared = |extra: &str| load(&ok.replace("}}]}", &format!(r#"}},"extra":[{extra}]}}]}}"#)));
    let tcp = r#""transport":{"type":"tcpServer","listen":"127.0.0.1:0"}"#;
    assert!(shared(&format!(r#"{{"name":"log",{tcp},"view":true}},{{"name":"hmi",{tcp}}}"#)).unwrap().bridges[0].extra[0].view);
    for name in ["", "a", "b"] {
        assert!(shared(&format!(r#"{{"name":"{name}",{tcp}}}"#)).unwrap_err()[0].starts_with("x > extra[0]: "));
    }
    let far = r#"{"name":"far","transport":{"type":"rfc2217","connect":"h:1"}}"#;
    assert!(shared(far).unwrap_err()[0].starts_with("x > extra[0]: "));
}

/// Cấu hình của người khác không được làm treo hay hết bộ nhớ: thời gian và độ dài đều có mức trần.
#[test]
fn huge_times_and_lengths_are_refused() {
    let project = |transport: &str, framing: &str, fields: &str, on: &str| {
        let json = format!(
            r#"{{"schemaVersion":1,"devices":[{{"name":"x","transport":{{"type":"tcpClient","connect":"a:1"{transport}}},
            "framing":{framing},"messages":{{"m":{{"fields":[{fields}]}}}},"flow":{{"initial":"a","states":{{"a":{{"on":[{on}]}}}}}}}}]}}"#
        );
        load(&json).map(drop).map_err(|e| e.join("\n"))
    };
    let (raw, one) = (r#"{"type":"raw"}"#, r#"{"const":"01"}"#);
    assert_eq!(project("", raw, one, ""), Ok(()));
    let max = u64::MAX;
    let mib = r#"{"name":"NAME","type":"string","length":1048576,"value":"x"}"#;
    assert_eq!(project("", raw, &mib.replace("NAME", "a"), ""), Ok(()));
    for (got, want) in [
        (project(&format!(r#","reconnectMs":{max}"#), raw, one, ""), "reconnectMs"),
        (project("", &format!(r#"{{"type":"idle","gapMs":{max}}}"#), one, ""), "gapMs"),
        (project("", &format!(r#"{{"type":"delimiter","end":"0A","timeoutMs":{max}}}"#), one, ""), "timeoutMs"),
        (project("", &format!(r#"{{"type":"delimiter","end":"0A","maxLength":{max}}}"#), one, ""), "maxLength"),
        (project("", &format!(r#"{{"type":"fixed","length":{max}}}"#), one, ""), "length"),
        (project("", &format!(r#"{{"type":"startEnd","start":"02","end":"03","trailer":{max}}}"#), one, ""), "trailer"),
        (project("", raw, &mib.replace("1048576", "1048577"), ""), "length"),
        (project("", raw, &mib.replace("string", "bytes").replace("1048576", "1048577"), ""), "length"),
        (project("", raw, &format!("{},{}", mib.replace("NAME", "a"), mib.replace("NAME", "b")), ""), "messages.m"),
        (project("", raw, r#"{"name":"n","type":"asciiNumber","width":8,"decimals":70000,"value":1}"#, ""), "decimals"),
        (project("", raw, one, &format!(r#"{{"event":{{"afterMs":{max}}},"goto":"a"}}"#)), "afterMs"),
        (project("", raw, one, &format!(r#"{{"event":{{"everyMs":{max}}}}}"#)), "everyMs"),
        (project("", raw, one, &format!(r#"{{"event":{{"start":true}},"do":[{{"delayMs":{max}}}]}}"#)), "delayMs"),
    ] {
        let got = got.expect_err(want);
        assert!(got.contains(want), "{want}\n  có: {got}");
    }
}

/// Mở một đường dẫn mạng là gửi tên và mã băm mật khẩu Windows cho máy chủ đó.
#[test]
fn network_paths_are_refused() {
    let device = |port: &str, record: &str| {
        let device = serde_json::json!({"name":"x","transport":{"type":"serial","port":port},"record":record,"framing":{"type":"raw"},"flow":{"initial":"a","states":{"a":{"on":[]}}}});
        load(&serde_json::json!({"schemaVersion":1,"devices":[device]}).to_string()).map(drop).map_err(|e| e.join("\n"))
    };
    let bridge = |record: &str| {
        let end = serde_json::json!({"type":"tcpClient","connect":"a:1"});
        load(&serde_json::json!({"schemaVersion":1,"bridges":[{"name":"x","a":end,"b":end,"record":record}]}).to_string()).map(drop).map_err(|e| e.join("\n"))
    };
    for good in ["a.jsonl", r"ghi\a.jsonl", r"C:\ghi\a.jsonl", r"..\a.jsonl", "/tmp/a.jsonl"] {
        assert_eq!((device("COM3", good), bridge(good)), (Ok(()), Ok(())), "{good}");
    }
    for bad in [r"\\may\chung\a", "//may/chung/a", r"\/may\chung\a", r" \\may\a", r"\\?\UNC\may\chung\a", r"\\.\pipe\a", r"\??\UNC\may\chung\a"] {
        assert!(device("COM3", bad).unwrap_err().contains("record"), "{bad}");
        assert!(bridge(bad).unwrap_err().contains("record"), "{bad}");
    }
    for good in ["COM3", r"\\.\COM12", "CNCA0", "/dev/ttyUSB0"] {
        assert_eq!(device(good, "a"), Ok(()), "{good}");
    }
    for bad in [r"UNC\may\chung", "UNC/may/chung", r"\\may\chung", r"\\.\UNC\may\chung", "/dev/../UNC/may/chung"] {
        assert!(device(bad, "a").unwrap_err().contains("transport"), "{bad}");
    }
}
