//! Tạo lỗi có chủ đích ở dữ liệu thiết bị gửi đi, để thử cách phần mềm xử lý.

use crate::{tr, ts};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Fault {
    /// Không gửi gì.
    NoReply,
    Delay { ms: u64 },
    /// Đổi một bit ở giữa bản tin.
    Corrupt,
    /// Ghi sai checksum; bản tin không có checksum thì đổi một bit.
    BadChecksum,
    /// Chỉ gửi nửa đầu.
    Truncate,
    /// Gửi từng byte, cách nhau `gap_ms`.
    Fragment { gap_ms: u64 },
    Duplicate,
    /// Gửi nửa đầu rồi ngắt kết nối.
    Drop,
}

/// Một phần dữ liệu sẽ gửi: chờ bao lâu kể từ phần trước, và nội dung.
pub(crate) type Piece = (u64, Vec<u8>);

impl Fault {
    /// `spoiled`: checksum đã được làm sai lúc mã hoá.
    pub(crate) fn apply(self, mut bytes: Vec<u8>, spoiled: bool) -> Vec<Piece> {
        let half = bytes.len() / 2;
        match self {
            Fault::NoReply => vec![],
            Fault::Delay { ms } => vec![(ms, bytes)],
            Fault::Truncate | Fault::Drop => {
                bytes.truncate(half);
                vec![(0, bytes)]
            }
            Fault::Fragment { gap_ms } => {
                bytes.iter().enumerate().map(|(i, b)| (if i == 0 { 0 } else { gap_ms }, vec![*b])).collect()
            }
            Fault::Duplicate => vec![(0, bytes.clone()), (0, bytes)],
            Fault::Corrupt | Fault::BadChecksum => {
                if let Some(b) = bytes.get_mut(half).filter(|_| !spoiled) {
                    *b ^= 1;
                }
                vec![(0, bytes)]
            }
        }
    }

    pub fn describe(self) -> String {
        match self {
            Fault::NoReply => ts!("không gửi", "send nothing", "不发送").into(),
            Fault::Delay { ms } => tr!("gửi chậm {ms} ms", "send {ms} ms late", "延迟 {ms} ms 发送"),
            Fault::Corrupt => ts!("đổi một bit", "flip one bit", "翻转一个位").into(),
            Fault::BadChecksum => ts!("sai checksum", "break the checksum", "破坏校验和").into(),
            Fault::Truncate => ts!("gửi thiếu nửa sau", "leave out the second half", "缺少后半部分").into(),
            Fault::Fragment { gap_ms } => tr!("gửi từng byte, cách {gap_ms} ms", "send byte by byte, {gap_ms} ms apart", "逐字节发送，间隔 {gap_ms} ms"),
            Fault::Duplicate => ts!("gửi hai lần", "send twice", "发送两次").into(),
            Fault::Drop => ts!("ngắt kết nối giữa chừng", "disconnect midway", "中途断开连接").into(),
        }
    }
}
