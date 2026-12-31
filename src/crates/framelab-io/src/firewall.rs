//! Cổng 3240 của usbipd-win có đang đóng với mạng không. Chỉ đọc registry, không cần quyền quản trị.
//!
//! usbipd-win nghe trên mọi địa chỉ và không hỏi ai được dùng thiết bị, nên chỉ tường lửa giữ nó lại.

use serde::Serialize;

/// Tên quy tắc chặn do FrameLab tạo. Quy tắc chặn thắng mọi quy tắc cho phép, kể cả cái bật lại sau này.
pub const RULE: &str = "FrameLab usbipd 3240";
#[cfg_attr(not(windows), allow(dead_code))]
const POLICY: &str = r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy";

/// Vì sao máy khác trong mạng có thể nối thẳng tới usbipd-win.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Exposed {
    /// Chưa có quy tắc chặn; thêm được bằng quyền quản trị.
    Rule,
    /// Tường lửa của Windows đang tắt ở một loại mạng, nên quy tắc không có tác dụng.
    Firewall,
}

#[cfg(windows)]
pub fn exposed() -> Option<Exposed> {
    use windows_registry::LOCAL_MACHINE;
    let off = |place: &str, profile: &str| LOCAL_MACHINE.open(format!(r"{place}\{profile}")).ok()?.get_u32("EnableFirewall").ok().map(|on| on == 0);
    // Chính sách của tổ chức thắng cài đặt trong máy.
    let is_off = |p: &str| off(r"SOFTWARE\Policies\Microsoft\WindowsFirewall", p).or_else(|| off(POLICY, p)).unwrap_or(false);
    if ["DomainProfile", "StandardProfile", "PublicProfile"].into_iter().any(is_off) {
        return Some(Exposed::Firewall);
    }
    let blocked = || {
        let rules = LOCAL_MACHINE.open(format!(r"{POLICY}\FirewallRules")).ok()?;
        let found = rules.values().ok()?.any(|(_, v)| String::try_from(v).is_ok_and(|v| blocks(&v)));
        Some(found)
    };
    (!blocked().unwrap_or(false)).then_some(Exposed::Rule)
}

#[cfg(not(windows))]
pub fn exposed() -> Option<Exposed> {
    None
}

/// Quy tắc này chặn cổng 3240 với mọi máy, mọi loại mạng và mọi chương trình.
#[cfg_attr(not(windows), allow(dead_code))]
fn blocks(rule: &str) -> bool {
    let fields: Vec<_> = rule.split('|').filter_map(|f| f.split_once('=')).collect();
    let is = |key: &str, value: &str| fields.iter().any(|(k, v)| *k == key && v.eq_ignore_ascii_case(value));
    let plain = ["Action", "Active", "Dir", "Protocol", "LPort", "Name", "Desc", "EmbedCtxt"];
    is("Action", "Block") && is("Active", "TRUE") && is("Dir", "In") && is("Protocol", "6") && is("LPort", "3240")
        // Mọi trường khác đều thu hẹp quy tắc.
        && fields.iter().all(|(k, _)| plain.contains(k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_rule_for_everyone_counts() {
        let ours = format!("v2.33|Action=Block|Active=TRUE|Dir=In|Protocol=6|LPort=3240|Name={RULE}|");
        assert!(blocks(&ours));
        // Quy tắc mà bộ cài usbipd-win tạo.
        assert!(!blocks(r"v2.33|Action=Allow|Active=FALSE|Dir=In|Protocol=6|LPort=3240|RA4=LocalSubnet|RA6=LocalSubnet|App=C:\Program Files\usbipd-win\usbipd.exe|Name=usbipd|"));
        for (from, to) in [("TRUE", "FALSE"), ("Block", "Allow"), ("Dir=In", "Dir=Out"), ("=6|", "=17|"), ("3240|N", "3241|N"), ("|Name", "|Profile=Public|Name"), ("|Name", "|RA4=10.0.0.1|Name")] {
            assert!(!blocks(&ours.replace(from, to)), "{to}");
        }
    }
}
