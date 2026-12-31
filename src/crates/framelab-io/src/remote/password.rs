//! Mật khẩu của mã cố định. Mật khẩu chỉ đi trong kết nối đã mã hoá tới đúng khoá của máy chia sẻ, và ở
//! máy đó chỉ lưu bản băm.

use super::*;
use argon2::Argon2;
use std::time::Instant;

const MIN: usize = 10;
const MAX: usize = 128;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Hash {
    salt: String,
    hash: String,
}

fn derive(password: &str, salt: &[u8]) -> Option<[u8; 32]> {
    let mut out = [0; 32];
    Argon2::default().hash_password_into(password.as_bytes(), salt, &mut out).ok()?;
    Some(out)
}

impl Hash {
    pub fn new(password: &str) -> Result<Self, String> {
        let password = password.trim();
        check(password)?;
        let salt = &SecretKey::generate().to_bytes()[..16];
        let hash = derive(password, salt).ok_or("argon2")?;
        Ok(Self { salt: BASE64URL_NOPAD.encode(salt), hash: BASE64URL_NOPAD.encode(&hash) })
    }

    /// Tốn chừng 20 MB và vài chục ms, nên chỉ gọi sau khi `Tries` cho phép.
    pub fn matches(&self, password: &str) -> bool {
        let password = password.trim();
        let decode = |s: &String| BASE64URL_NOPAD.decode(s.as_bytes()).ok();
        let (Some(salt), Some(want)) = (decode(&self.salt), decode(&self.hash)) else { return false };
        // So hết mọi byte, để thời gian trả lời không lộ gì.
        password.len() <= MAX * 4 && want.len() == 32 && derive(password, &salt).is_some_and(|got| got.iter().zip(&want).fold(0, |d, (a, b)| d | (a ^ b)) == 0)
    }
}

/// Mã cố định dùng được mãi, nên mật khẩu dễ đoán bị từ chối ngay khi đặt.
fn check(password: &str) -> Result<(), String> {
    let n = password.chars().count();
    if !(MIN..=MAX).contains(&n) {
        return Err(tr!("Mật khẩu cần từ {MIN} đến {MAX} ký tự", "The password needs {MIN} to {MAX} characters", "密码长度须为 {MIN} 到 {MAX} 个字符"));
    }
    let different: std::collections::HashSet<_> = password.chars().collect();
    if different.len() < 5 || password.chars().all(|c| c.is_numeric()) {
        return Err(ts!("Mật khẩu dễ đoán quá: đừng chỉ dùng chữ số hoặc vài ký tự lặp lại", "The password is too easy to guess: do not use only digits or a few repeated characters", "密码太容易被猜到：请勿只使用数字或少数重复字符").into());
    }
    Ok(())
}

/// Số lần thử còn lại, chung cho mọi máy: kẻ dò tạo khoá mới được bất cứ lúc nào, nên đếm theo máy là vô ích.
/// Máy đã ghép nối không cần mật khẩu, nên không bị ảnh hưởng khi hết lượt.
pub(super) struct Tries {
    left: u32,
    since: Instant,
}

impl Tries {
    const MOST: u32 = 5;
    const EVERY: Duration = Duration::from_secs(60);

    pub fn new(now: Instant) -> Self {
        Self { left: Self::MOST, since: now }
    }

    /// Lấy một lượt thử; false khi đã hết.
    pub fn take(&mut self, now: Instant) -> bool {
        let earned = (now.duration_since(self.since).as_secs() / Self::EVERY.as_secs()) as u32;
        self.since += Self::EVERY * earned;
        self.left = self.left.saturating_add(earned).min(Self::MOST);
        let ok = self.left > 0;
        self.left = self.left.saturating_sub(1);
        ok
    }

    /// Mật khẩu đúng thì không tính.
    pub fn give_back(&mut self) {
        self.left = (self.left + 1).min(Self::MOST);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weak_passwords_are_refused_and_only_a_hash_is_kept() {
        for weak in ["", "ngan", "123456789012", "aaaaaaaaaaaaab", "         a         ", &"x1y2z".repeat(30)] {
            assert!(Hash::new(weak).is_err(), "{weak}");
        }
        let h = Hash::new(" cổng số 5 nhà A ").unwrap();
        assert!(!serde_json::to_string(&h).unwrap().contains("nhà"));
        assert!(h.matches("cổng số 5 nhà A") && !h.matches("cổng số 5 nhà B") && !h.matches(""));
        assert!(h != Hash::new("cổng số 5 nhà A").unwrap(), "muối phải khác nhau");
    }

    #[test]
    fn guessing_is_limited() {
        let start = Instant::now();
        let mut t = Tries::new(start);
        assert_eq!((0..100).filter(|_| t.take(start)).count(), 5);
        assert!(!t.take(start + Duration::from_secs(59)));
        // Một ngày dò liên tục, mỗi giây một lần.
        let day = (60..86_400).filter(|s| t.take(start + Duration::from_secs(*s))).count();
        assert!((1430..=1440).contains(&day), "{day}");
        // Nghỉ lâu cũng không tích được nhiều hơn mức đầu.
        assert_eq!((0..100).filter(|_| t.take(start + Duration::from_secs(900_000))).count(), 5);
    }
}
