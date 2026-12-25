//! Ngôn ngữ của thông báo lỗi và log. Ba bản đứng cạnh nhau tại chỗ dùng, nên trình biên dịch kiểm tra
//! được cả ba có đủ tham số.

use std::sync::atomic::{AtomicU8, Ordering};

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// "vi", "en" hoặc "zh"; giá trị khác được coi là "vi".
pub fn set(lang: &str) {
    CURRENT.store(["vi", "en", "zh"].iter().position(|l| *l == lang).unwrap_or(0) as u8, Ordering::Relaxed);
}

/// 0: Việt, 1: Anh, 2: Trung.
pub fn current() -> u8 {
    CURRENT.load(Ordering::Relaxed)
}

/// Như `format!`, với ba mẫu câu Việt, Anh, Trung.
#[macro_export]
macro_rules! tr {
    ($vi:literal, $en:literal, $zh:literal $(, $arg:expr)* $(,)?) => {
        match $crate::lang::current() {
            1 => format!($en $(, $arg)*),
            2 => format!($zh $(, $arg)*),
            _ => format!($vi $(, $arg)*),
        }
    };
}

/// Chuỗi không có tham số.
#[macro_export]
macro_rules! ts {
    ($vi:literal, $en:literal, $zh:literal) => {
        match $crate::lang::current() {
            1 => $en,
            2 => $zh,
            _ => $vi,
        }
    };
}
