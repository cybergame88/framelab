//! Tạo thiết bị giả lập từ lưu lượng đã ghi: mỗi lệnh của phần mềm thành một bản tin, và thiết bị
//! trả lời như trong bản ghi. Kết quả là một thiết bị bình thường, sửa tiếp được.

use crate::Chunk;
use framelab_core::value::hex;
use framelab_core::{tr, ts};
use serde_json::{Map, Value as Json, json};
use std::collections::HashMap;

/// Khoảng lặng chia các lượt gửi, cũng là cách tách khung khi lệnh không có byte kết thúc chung.
const GAP_MS: f64 = 20.0;
/// Quá thời gian này sau lệnh, dữ liệu mới của thiết bị không còn được coi là câu trả lời…
const REPLY_MS: f64 = 1000.0;
/// …trừ khi thiết bị chưa trả lời lệnh đó gì cả.
const SLOW_REPLY_MS: f64 = 5000.0;
const QUIET_MS: f64 = 300.0;

const MAX_REQUESTS: usize = 300;
const MAX_VARIANTS: usize = 32;
const MAX_PARTS: usize = 50;
const MAX_BUTTONS: usize = 20;

#[derive(Debug)]
pub struct Learned {
    /// Một mục của `devices` trong file project.
    pub device: Json,
    /// Những điều người dùng cần biết về kết quả.
    pub notes: Vec<String>,
}

/// Các đoạn dữ liệu và thời gian chờ trước mỗi đoạn.
type Reply = Vec<(f64, Vec<u8>)>;

struct Request {
    payload: Vec<u8>,
    /// Câu trả lời của từng lần hỏi, theo thứ tự.
    replies: Vec<Reply>,
}

fn bytes(r: &Reply) -> Vec<u8> {
    r.iter().flat_map(|p| p.1.clone()).collect()
}

/// Byte kết thúc chung của mọi lượt gửi, chỉ xét với giao thức dạng chữ.
fn terminator(bursts: &[Vec<u8>]) -> Option<&'static [u8]> {
    let text = |b: &u8| (0x20..=0x7E).contains(b) || matches!(b, 1..=6 | 0x0A | 0x0D | 0x15);
    if !bursts.iter().flatten().all(text) {
        return None;
    }
    let known: [&[u8]; 6] = [b"\r\n", b";\x03", b"\r", b"\n", b"\x03", b"\x04"];
    known.into_iter().find(|t| bursts.iter().all(|b| b.ends_with(t)))
}

/// Thêm vào đoạn cuối nếu liền nhau, ngược lại mở đoạn mới.
fn extend(parts: &mut Reply, wait: f64, data: &[u8]) {
    match parts.last_mut() {
        Some(last) if wait < GAP_MS => last.1.extend(data),
        _ => parts.push((wait, data.to_vec())),
    }
}

pub fn learn(chunks: &[Chunk]) -> Result<Learned, String> {
    let mut bursts: Vec<Vec<u8>> = Vec::new();
    let mut last: Option<&Chunk> = None;
    for c in chunks {
        if c.side == 0 {
            match (last, bursts.last_mut()) {
                (Some(l), Some(b)) if l.side == 0 && c.ms - l.ms < GAP_MS => b.extend(&c.bytes),
                _ => bursts.push(c.bytes.clone()),
            }
        }
        last = Some(c);
    }
    let end = terminator(&bursts);

    // Chia bản ghi thành các lệnh, câu trả lời của chúng, và dữ liệu thiết bị tự gửi.
    let mut requests: Vec<Request> = Vec::new();
    let mut index: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut own: Vec<Reply> = Vec::new();
    let mut pending = Vec::new();
    let mut current: Option<(usize, f64)> = None;
    let mut to_own = false;
    let mut spoke = f64::NEG_INFINITY; // lần cuối thiết bị gửi
    let mut wrote = f64::NEG_INFINITY; // lần cuối phần mềm gửi
    let mut too_many = false;
    let mut ask = |payload: Vec<u8>, requests: &mut Vec<Request>| {
        let i = *index.entry(payload.clone()).or_insert(requests.len());
        if i == requests.len() {
            if requests.len() == MAX_REQUESTS {
                too_many = true;
                index.remove(&payload);
                return None;
            }
            requests.push(Request { payload, replies: vec![] });
        }
        requests[i].replies.push(vec![]);
        Some(i)
    };
    for (n, c) in chunks.iter().enumerate() {
        if c.side == 0 {
            pending.extend(&c.bytes);
            wrote = c.ms;
            let mut found = Vec::new();
            match end {
                Some(end) => {
                    while let Some(at) = pending.windows(end.len()).position(|w| w == end) {
                        let rest = pending.split_off(at + end.len());
                        pending.truncate(at);
                        found.push(std::mem::replace(&mut pending, rest));
                    }
                }
                None => {
                    let more = chunks.get(n + 1).is_some_and(|x| x.side == 0 && x.ms - c.ms < GAP_MS);
                    if !more {
                        found.push(std::mem::take(&mut pending));
                    }
                }
            }
            for payload in found {
                current = ask(payload, &mut requests).map(|i| (i, c.ms));
                to_own = false;
            }
            continue;
        }
        let quiet = c.ms - spoke > QUIET_MS;
        if quiet || spoke < wrote {
            let answered = current.is_some_and(|(i, _)| requests[i].replies.last().is_some_and(|r| !r.is_empty()));
            let limit = if answered { REPLY_MS } else { SLOW_REPLY_MS };
            to_own = current.is_none_or(|(_, asked)| c.ms - asked > limit);
        }
        if to_own {
            if quiet || own.is_empty() {
                own.push(vec![]);
            }
            extend(own.last_mut().expect("vừa thêm"), c.ms - spoke.max(if quiet { c.ms } else { spoke }), &c.bytes);
        } else if let Some((i, asked)) = current {
            let r = requests[i].replies.last_mut().expect("vừa hỏi");
            let wait = c.ms - if r.is_empty() { asked } else { spoke };
            // Đoạn đầu luôn đứng riêng, vì có thời gian chờ của nó.
            if r.is_empty() { r.push((wait, c.bytes.clone())) } else { extend(r, wait, &c.bytes) }
        }
        spoke = c.ms;
    }
    if requests.is_empty() && own.is_empty() {
        return Err(ts!("Bản ghi không có dữ liệu", "The recording has no data", "录制中没有数据").into());
    }

    let mut notes = Vec::new();
    let mut names: HashMap<String, usize> = HashMap::new();
    let mut unique = |base: String| {
        let n = names.entry(base.clone()).or_default();
        *n += 1;
        if *n == 1 { base } else { format!("{base}_{n}") }
    };
    let mut messages = Map::new();
    let mut variables = Map::new();
    let mut on = Vec::new();
    let mut replies = Vec::new();
    let (mut silent, mut varying, mut cut) = (0, 0, false);
    // Khung theo khoảng lặng tự nó đã chờ chừng này.
    let waited = if end.is_some() { 0.0 } else { GAP_MS };
    for r in &mut requests {
        let name = unique(readable(&r.payload));
        messages.insert(name.clone(), json!({ "fields": constant(&r.payload) }));
        silent += r.replies.iter().filter(|p| p.is_empty()).count();
        let first = bytes(&r.replies[0]);
        let same = r.replies.iter().all(|p| bytes(p) == first);
        r.replies.truncate(if same { 1 } else { MAX_VARIANTS });
        varying += !same as usize;
        let counter = format!("n{}", on.len() + 1);
        if !same {
            variables.insert(counter.clone(), json!(0));
        }
        let mut sent: Vec<(Vec<u8>, String)> = Vec::new();
        let n = r.replies.len();
        for (i, reply) in r.replies.iter().enumerate() {
            let mut actions = Vec::new();
            cut |= reply.len() > MAX_PARTS;
            for (k, (wait, data)) in reply.iter().take(MAX_PARTS).enumerate() {
                let wait = (wait - if k == 0 { waited } else { 0.0 }).round();
                if wait >= 5.0 {
                    actions.push(json!({ "delayMs": wait as u64 }));
                }
                let known = sent.iter().find(|s| s.0 == *data).map(|s| s.1.clone());
                let message = known.unwrap_or_else(|| {
                    let m = unique(format!("{name}_{}", ts!("tra_loi", "reply", "回复")));
                    replies.push((m.clone(), data.clone()));
                    sent.push((data.clone(), m.clone()));
                    m
                });
                actions.push(json!({ "send": message }));
            }
            let mut t = json!({ "event": { "received": name } });
            if !same {
                t["if"] = json!([{ "left": format!("${counter}"), "op": "==", "right": i }]);
                actions.insert(0, json!({ "assign": { counter.clone(): (i + 1) % n } }));
            }
            t["do"] = json!(actions);
            on.push(t);
        }
    }
    for (name, data) in replies {
        messages.insert(name, json!({ "framed": false, "fields": constant(&data) }));
    }
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for o in &own {
        let data = bytes(o);
        if seen.contains(&data) || seen.len() == MAX_BUTTONS {
            continue;
        }
        let button = tr!("Gửi dữ liệu {}", "Send data {}", "发送数据 {}", seen.len() + 1);
        let name = unique(readable(&data));
        messages.insert(name.clone(), json!({ "framed": false, "fields": constant(&data) }));
        on.push(json!({ "event": { "button": button }, "do": [{ "send": name, "toAll": true }] }));
        seen.push(data);
    }
    on.push(json!({ "event": { "unmatched": true }, "do": [{ "log": ts!("Lệnh này không có trong bản ghi", "This command is not in the recording", "录制中没有此命令") }] }));

    notes.push(tr!("Nhận ra {} lệnh khác nhau", "Found {} different commands", "识别出 {} 种不同命令", requests.len()));
    if end.is_none() && !requests.is_empty() {
        notes.push(tr!("Các lệnh không có byte kết thúc chung, nên khung được tách theo khoảng lặng {} ms", "The commands share no end bytes, so frames are split by {} ms of silence", "命令没有共同的结束字节，因此按 {} ms 静默间隔分帧", GAP_MS));
    }
    if varying > 0 {
        notes.push(tr!("{varying} lệnh có câu trả lời thay đổi giữa các lần hỏi: thiết bị trả lời lần lượt theo bản ghi, hết thì quay lại từ đầu", "{varying} commands were answered differently over time: the device goes through the recorded answers in order, then starts over", "{varying} 种命令的回复会变化：设备按录制顺序依次回复，结束后从头开始"));
    }
    if silent > 0 {
        notes.push(tr!("{silent} lần hỏi không có câu trả lời trong bản ghi", "{silent} commands got no answer in the recording", "录制中有 {silent} 次询问没有回复"));
    }
    if !seen.is_empty() {
        notes.push(tr!("{} dữ liệu do thiết bị tự gửi trở thành nút bấm", "{} pieces of data the device sent on its own became buttons", "设备主动发送的 {} 条数据已变为按钮", seen.len()));
    }
    if too_many || cut || requests.iter().any(|r| r.replies.len() == MAX_VARIANTS) || seen.len() == MAX_BUTTONS {
        notes.push(ts!("Bản ghi quá dài nên chỉ lấy phần đầu", "The recording is too long, only the first part was used", "录制过长，仅使用了前面部分").into());
    }
    let framing = match end {
        Some(end) => json!({ "type": "delimiter", "end": hex(end) }),
        None => json!({ "type": "idle", "gapMs": GAP_MS as u64 }),
    };
    let state = ts!("Sẵn sàng", "Ready", "就绪");
    let device = json!({
        "name": ts!("Thiết bị từ bản ghi", "Device from recording", "来自录制的设备"),
        "transport": { "type": "tcpServer", "listen": "127.0.0.1:9100" },
        "framing": framing,
        "sessionVariables": variables,
        "messages": messages,
        "flow": { "initial": state, "states": { state: { "on": on } } },
    });
    Ok(Learned { device, notes })
}

fn constant(b: &[u8]) -> Json {
    json!([{ "const": hex(b) }])
}

/// Tên dễ đọc từ nội dung: phần chữ nếu có, không thì hex.
fn readable(b: &[u8]) -> String {
    let text: String = b.iter().map(|&c| if c.is_ascii_alphanumeric() { c as char } else { ' ' }).collect();
    let words = text.split_whitespace().collect::<Vec<_>>().join("_");
    // Dữ liệu nhị phân thường cũng lẫn vài chữ cái.
    let printable = b.iter().filter(|c| (0x20..0x7F).contains(*c)).count() * 2 > b.len();
    let name = if printable && words.len() >= 2 { words } else { format!("x{}", hex(b).replace(' ', "")) };
    name.chars().take(24).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use framelab_core::load;

    fn device(chunks: &[(f64, usize, &[u8])]) -> (Json, Vec<String>) {
        let chunks: Vec<_> = chunks.iter().map(|(ms, side, b)| Chunk { ms: *ms, side: *side, bytes: b.to_vec() }).collect();
        let l = learn(&chunks).unwrap();
        load(&json!({ "schemaVersion": 1, "devices": [l.device.clone()] }).to_string()).unwrap();
        (l.device, l.notes)
    }

    #[test]
    fn text_commands_slow_replies_and_own_data() {
        let (d, notes) = device(&[
            (0.0, 0, b"READ\r\n"),
            (40.0, 1, b"1.5"),
            (45.0, 1, b" kg\r\n"),
            (500.0, 0, b"ZERO\r\nREAD\r"), // hai lệnh liền nhau, lệnh sau bị cắt đôi
            (503.0, 0, b"\n"),
            (510.0, 1, b"0.0 kg\r\n"),
            (9000.0, 1, b"ALARM\r\n"),
        ]);
        assert_eq!(d["framing"], json!({ "type": "delimiter", "end": "0D 0A" }));
        let on = d["flow"]["states"].as_object().unwrap().values().next().unwrap()["on"].as_array().unwrap().clone();
        // READ hai câu trả lời, ZERO, nút, lệnh lạ
        assert_eq!(on.len(), 5, "{on:#?}");
        assert_eq!(on[0]["do"][1], json!({ "delayMs": 40 }));
        assert!(on[3]["event"]["button"].is_string());
        assert_eq!(notes.len(), 4, "{notes:?}");
    }

    #[test]
    fn binary_commands_use_silence() {
        let (d, _) = device(&[
            (0.0, 0, &[1, 3, 0, 0]),
            (2.0, 0, &[0, 1, 0x84, 0x0A]),
            (30.0, 1, &[1, 3, 2, 0, 7, 0xF9, 0x86]),
            (100.0, 0, &[1, 3, 0, 1, 0, 1, 0xD5, 0xCA]),
            (130.0, 1, &[1, 3, 2, 0, 8, 0xB9, 0x82]),
        ]);
        assert_eq!(d["framing"]["type"], "idle");
        assert_eq!(d["messages"].as_object().unwrap().len(), 4);
    }

    #[test]
    fn empty_command_and_listening_only() {
        device(&[(0.0, 0, b"\r"), (5.0, 1, b"\r\n>"), (50.0, 0, b"help\r"), (55.0, 1, b"?\r\n>")]);
        device(&[(0.0, 1, b"QR-1\r"), (2000.0, 1, b"QR-2\r")]);
        assert!(learn(&[]).is_err());
    }
}
