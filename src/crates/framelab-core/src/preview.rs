//! Thử mã hoá và giải mã mà không cần chạy thiết bị.

use crate::tr;
use crate::codec;
use crate::command::Store;
use crate::frame::{Decoder, Item};
use crate::model::{Body, Device};
use crate::value::Value;

#[derive(Debug, PartialEq)]
pub enum Decoded {
    Message { name: String, frame: Vec<u8>, fields: Vec<(String, Value)>, reply: Option<Vec<u8>> },
    Unmatched { frame: Vec<u8>, reasons: Vec<String> },
    Junk { bytes: Vec<u8>, reason: String },
}

/// Cắt khung rồi thử lần lượt mọi bản tin nhận được, theo thứ tự khai báo.
pub fn decode(device: &Device, bytes: &[u8]) -> Vec<Decoded> {
    let mut decoder = Decoder::new(device.framing.clone());
    let mut items = decoder.feed(0, bytes);
    // Khung kết thúc bằng khoảng lặng, và phần dở dang.
    items.extend(decoder.poll(u64::MAX / 2));
    items.into_iter().map(|item| match item {
        Item::Frame(f) => decode_frame(device, f),
        Item::Junk(bytes, reason) => Decoded::Junk { bytes, reason: reason.into() },
    }).collect()
}

fn decode_frame(device: &Device, frame: Vec<u8>) -> Decoded {
    let mut reasons = Vec::new();
    for (name, m) in device.messages.iter().filter(|(_, m)| m.framed) {
        match &m.body {
            Body::Fields(f) => match codec::decode(f, &frame) {
                Ok(fields) => return Decoded::Message { name: name.clone(), frame, fields, reply: None },
                Err(e) => reasons.push(format!("{name}: {e}")),
            },
            Body::Commands(set) => match set.execute(&mut Store::new(set), &frame) {
                Some((reply, changes)) => {
                    let fields = changes.into_iter().map(|(k, v)| (k, Value::Text(v))).collect();
                    let reply = Some(device.framing.encode(&reply));
                    return Decoded::Message { name: name.clone(), frame, fields, reply };
                }
                None => reasons.push(tr!("{name}: thiếu ký tự đầu lệnh", "{name}: missing the command prefix", "{name}：缺少命令起始字符")),
            },
        }
    }
    Decoded::Unmatched { frame, reasons }
}
