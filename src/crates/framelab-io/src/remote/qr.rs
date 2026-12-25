//! Mã mời dưới dạng mã QR. Nội dung là đúng chuỗi mã mời, nên ứng dụng quét QR nào cũng đọc ra được.

use super::INVITE_PREFIX;
use qrcode::{Color, EcLevel, QrCode};

/// Viền trắng tối thiểu theo chuẩn.
const QUIET: usize = 4;

/// Hình vuông gồm cả viền trắng.
pub struct Qr {
    pub size: usize,
    /// Theo hàng, true là ô đen.
    pub dark: Vec<bool>,
}

impl Qr {
    /// None khi chuỗi quá dài cho một mã QR.
    pub fn new(text: &str) -> Option<Self> {
        // Mức L cho ô to nhất: mã hiện trên màn hình hoặc trong ảnh, không bị bẩn hay rách.
        let code = QrCode::with_error_correction_level(text, EcLevel::L).ok()?;
        let (inner, colors) = (code.width(), code.to_colors());
        let size = inner + 2 * QUIET;
        let mut dark = vec![false; size * size];
        for (i, c) in colors.into_iter().enumerate() {
            dark[(i / inner + QUIET) * size + i % inner + QUIET] = c == Color::Dark;
        }
        Some(Self { size, dark })
    }

    /// Vẽ bằng nửa ô chữ, cho cửa sổ dòng lệnh nền tối: ô trắng là chỗ có chữ.
    pub fn terminal(&self) -> String {
        let light = |x: usize, y: usize| y < self.size && !self.dark[y * self.size + x];
        let mut out = String::new();
        for y in (0..self.size).step_by(2) {
            out.extend((0..self.size).map(|x| match (light(x, y), light(x, y + 1)) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            }));
            out.push('\n');
        }
        out
    }
}

/// Đọc mã QR trong ảnh xám. Ảnh có nhiều mã thì ưu tiên mã mời của FrameLab.
pub fn read(width: usize, height: usize, gray: &[u8]) -> Option<String> {
    if width == 0 || height == 0 || width.checked_mul(height) != Some(gray.len()) {
        return None;
    }
    // Cửa sổ dòng lệnh nền sáng cho ra mã bị đảo màu.
    let mut found = None;
    for invert in [0, 255] {
        let mut image = rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| gray[y * width + x] ^ invert);
        for text in image.detect_grids().iter().filter_map(|g| g.decode().ok()).map(|d| d.1) {
            if text.trim_start().starts_with(INVITE_PREFIX) {
                return Some(text);
            }
            found = found.or(Some(text));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(qr: &Qr, scale: usize, invert: bool) -> (usize, Vec<u8>) {
        let w = qr.size * scale;
        (w, (0..w * w).map(|i| if qr.dark[i / w / scale * qr.size + i % w / scale] != invert { 20 } else { 235 }).collect())
    }

    #[test]
    fn reads_back_what_it_draws() {
        for len in [20, 400, 900, 1500] {
            let text: String = INVITE_PREFIX.chars().chain((0..len).map(|i| (b'a' + (i * 7 % 26) as u8) as char)).collect();
            let qr = Qr::new(&text).unwrap();
            for (scale, invert) in [(3, false), (4, true)] {
                let (w, gray) = draw(&qr, scale, invert);
                assert_eq!(read(w, w, &gray).as_deref(), Some(&text[..]), "{len} ký tự, ô {scale}, đảo màu {invert}");
            }
        }
    }

    #[test]
    fn terminal_drawing_holds_the_same_code() {
        let qr = Qr::new("FRAMELAB1-abc").unwrap();
        let rows: Vec<Vec<char>> = qr.terminal().lines().map(|l| l.chars().collect()).collect();
        for y in 0..qr.size {
            assert_eq!(rows[y / 2].len(), qr.size);
            for (x, c) in rows[y / 2].iter().enumerate() {
                let light = matches!((c, y % 2), ('█', _) | ('▀', 0) | ('▄', 1));
                assert_eq!(light, !qr.dark[y * qr.size + x], "ô {x},{y}");
            }
        }
    }

    #[test]
    fn invites_come_first_and_bad_images_are_refused() {
        let (a, b) = (Qr::new("https://example.com/xin-chao").unwrap(), Qr::new("FRAMELAB1-abc").unwrap());
        let ((wa, ga), (wb, gb)) = (draw(&a, 4, false), draw(&b, 4, false));
        let (w, h) = (wa + wb, wa.max(wb));
        let mut both = vec![235; w * h];
        for (at, side, g) in [(0, wa, ga), (wa, wb, gb)] {
            for (y, row) in g.chunks(side).enumerate() {
                both[y * w + at..][..side].copy_from_slice(row);
            }
        }
        assert_eq!(read(w, h, &both).as_deref(), Some("FRAMELAB1-abc"));
        assert_eq!(read(200, 200, &vec![235; 200 * 200]), None);
        assert_eq!(read(200, 200, &[0; 10]), None);
        assert_eq!(read(0, 0, &[]), None);
    }
}
