//! Nhận ra đường mạng quá chậm, để báo trước khi phần mềm báo hết thời gian chờ.

use super::*;
use framelab_core::LogEvent;
use iroh::endpoint::Connection;
use std::time::Instant;

/// Một lượt hỏi đáp qua cổng COM hay TCP.
pub(super) const SERIAL_MS: f64 = 150.0;
/// Mỗi thao tác USB cần vài lượt đi về.
pub(super) const USB_MS: f64 = 50.0;

pub(super) struct Pace {
    limit: f64,
    slow: bool,
    /// Từ lúc nào số đo khác với kết luận hiện tại.
    since: Option<Instant>,
}

pub(super) struct Measured {
    pub direct: bool,
    pub ms: f64,
    pub slow: bool,
}

impl Pace {
    pub fn new(limit: f64) -> Self {
        // Bài test đặt mức thấp, vì mạng trong một máy không bao giờ chậm.
        let forced = std::env::var("FRAMELAB_SLOW_MS").ok().and_then(|v| v.parse().ok());
        Self { limit: forced.unwrap_or(limit), slow: false, since: None }
    }

    /// Chỉ đổi kết luận khi kéo dài, để một lần trễ đột ngột không làm phiền. Some khi vừa đổi.
    fn feed(&mut self, ms: f64, now: Instant) -> Option<bool> {
        let (limit, hold) = if self.slow { (self.limit * 0.8, 10) } else { (self.limit, 5) };
        if (ms > limit) == self.slow {
            self.since = None;
            return None;
        }
        if now.duration_since(*self.since.get_or_insert(now)) < Duration::from_secs(hold) {
            return None;
        }
        self.since = None;
        self.slow = !self.slow;
        Some(self.slow)
    }

    /// Đo đường đang dùng, và báo vào log khi nó vừa thành chậm hoặc hết chậm.
    pub fn measure(&mut self, conn: &Connection, place: &str, log: &crate::LogSink) -> Option<Measured> {
        let (direct, ms) = conn.paths().iter().find(|p| p.is_selected()).map(|p| (!p.is_relay(), p.rtt().as_secs_f64() * 1000.0))?;
        match self.feed(ms, Instant::now()) {
            Some(true) => {
                let way = if direct { ts!("trực tiếp", "direct", "直连") } else { ts!("qua relay", "via relay", "经中继") };
                log.send(LogEvent::Error(tr!("Đường mạng tới {place} quá chậm: trễ {ms:.0} ms, {way}", "The network to {place} is too slow: {ms:.0} ms delay, {way}", "到 {place} 的网络太慢：延迟 {ms:.0} ms，{way}")));
            }
            Some(false) => log.send(LogEvent::Note(tr!("Đường mạng tới {place} đã nhanh lại: trễ {ms:.0} ms", "The network to {place} is fast again: {ms:.0} ms delay", "到 {place} 的网络已恢复：延迟 {ms:.0} ms"))),
            None => {}
        }
        Some(Measured { direct, ms, slow: self.slow })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_lasting_delay_counts() {
        let start = Instant::now();
        let mut p = Pace { limit: 100.0, slow: false, since: None };
        let mut at = 0;
        // Nửa giây một lần, như khi chạy thật.
        let mut run = |p: &mut Pace, ms: f64, n: u64| {
            (0..n).filter_map(|_| { at += 500; p.feed(ms, start + Duration::from_millis(at)) }).collect::<Vec<_>>()
        };
        assert!(run(&mut p, 20.0, 20).is_empty());
        assert!(run(&mut p, 900.0, 8).is_empty(), "chậm 4 giây thì chưa báo");
        assert!(run(&mut p, 20.0, 1).is_empty());
        assert!(run(&mut p, 900.0, 8).is_empty(), "phải tính lại từ đầu");
        assert_eq!(run(&mut p, 900.0, 60), [true], "chỉ báo một lần");
        assert!(run(&mut p, 90.0, 60).is_empty(), "lấp lửng quanh mức thì không báo đi báo lại");
        assert_eq!(run(&mut p, 20.0, 60), [false]);
    }
}
