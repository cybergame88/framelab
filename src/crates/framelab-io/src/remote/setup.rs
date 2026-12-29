//! Cấu hình kết nối của thiết bị ở máy chia sẻ, gửi kèm mã mời để máy nhận tạo đầu nối giống như vậy.

use crate::link::Line;
use crate::ports;
use framelab_core::config::{Parity, PortRef, Serial, Transport, parse_usb_id};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Mã mời nằm trong mã QR nên chỉ ghi những gì khác mặc định 8N1.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Setup {
    /// Có với cổng COM.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baud: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_bits: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parity: Option<Parity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_bits: Option<u8>,
    /// VID:PID, chỉ khi thiết bị dùng `usbser` như cổng COM ảo. Đặt VID:PID của CH340 hay FTDI lên cổng
    /// ảo thì Windows nạp driver của hãng và cổng không chạy.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usb_id: Option<String>,
    /// Cổng TCP của thiết bị TCP. Địa chỉ IP trong mạng của máy chia sẻ không được gửi đi.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tcp_port: Option<u16>,
    /// Máy chia sẻ gửi kèm phần giả lập, lấy bằng `Client::definition`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub simulated: bool,
    /// Cả thiết bị USB: cắm vào Windows bằng `Client::plug_usb` thay vì tạo đầu nối.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub usb: bool,
}

impl Setup {
    pub(super) fn of(t: &Transport) -> Self {
        match t {
            Transport::Serial(s) => Self {
                baud: Some(s.baud),
                data_bits: Some(s.data_bits).filter(|b| *b != 8),
                parity: Some(s.parity).filter(|p| *p != Parity::None),
                stop_bits: Some(s.stop_bits).filter(|b| *b != 1),
                usb_id: usb_id(s),
                ..Self::default()
            },
            Transport::TcpClient { connect, .. } => Self { tcp_port: connect.rsplit_once(':').and_then(|(_, p)| p.parse().ok()), ..Self::default() },
            _ => Self::default(),
        }
        .checked()
    }

    /// Dữ liệu từ máy khác: bỏ phần không hợp lệ, để cấu hình tạo ra luôn chạy được.
    pub(super) fn checked(mut self) -> Self {
        self.baud = self.baud.filter(|b| *b > 0);
        self.data_bits = self.data_bits.filter(|b| (5..=8).contains(b));
        self.stop_bits = self.stop_bits.filter(|b| (1..=2).contains(b));
        self.usb_id = self.usb_id.filter(|u| parse_usb_id(u).is_some());
        self.tcp_port = self.tcp_port.filter(|p| *p > 0);
        self
    }

    /// Cổng COM ảo giống cổng thật ở máy kia.
    pub fn apply(&self, port: &mut Serial) {
        port.baud = self.baud.unwrap_or(port.baud);
        port.data_bits = self.data_bits.unwrap_or(8);
        port.parity = self.parity.unwrap_or_default();
        port.stop_bits = self.stop_bits.unwrap_or(1);
        port.usb_id.clone_from(&self.usb_id);
    }

    pub(crate) fn line(&self) -> Option<Line> {
        let mut s = Serial::new("virtual", self.baud?);
        self.apply(&mut s);
        Some(Line::of(&s))
    }
}

impl fmt::Display for Setup {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match (self.line(), self.tcp_port) {
            (Some(l), _) => write!(f, "{l}")?,
            (None, Some(p)) => write!(f, "TCP {p}")?,
            _ if self.usb => write!(f, "USB")?,
            _ => {}
        }
        self.usb_id.iter().try_for_each(|u| write!(f, ", USB {u}"))
    }
}

fn usb_id(s: &Serial) -> Option<String> {
    let want = s.port_ref().ok()?;
    let port = ports::list().ok()?.into_iter().find(|p| match (&want, &p.usb) {
        (PortRef::Name(n), _) => p.name.eq_ignore_ascii_case(n),
        (PortRef::Usb { vid, pid, serial }, Some(u)) => (u.vid, u.pid) == (*vid, *pid) && (serial.is_none() || *serial == u.serial),
        _ => false,
    })?;
    port.usb.filter(|_| port.cdc).map(|u| format!("{:04X}:{:04X}", u.vid, u.pid))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carries_only_what_the_other_side_needs() {
        let mut s = Serial::new("COM250", 115_200);
        (s.data_bits, s.parity, s.stop_bits) = (7, Parity::Even, 2);
        let setup = Setup::of(&Transport::Serial(s));
        assert_eq!(serde_json::to_string(&setup).unwrap(), r#"{"baud":115200,"dataBits":7,"parity":"even","stopBits":2}"#);
        assert_eq!(setup.to_string(), "115200 7E2");
        let mut port = Serial::new("virtual", 9600);
        setup.apply(&mut port);
        assert_eq!((port.port.as_str(), port.baud, port.data_bits, port.parity, port.stop_bits), ("virtual", 115_200, 7, Parity::Even, 2));

        let plain = Setup::of(&Transport::Serial(Serial::new("COM250", 9600)));
        assert_eq!(serde_json::to_string(&plain).unwrap(), r#"{"baud":9600}"#);
        // Địa chỉ trong mạng của máy chia sẻ không lộ ra.
        let tcp = Setup::of(&Transport::TcpClient { connect: "192.168.1.5:502".into(), reconnect_ms: 1000 });
        assert_eq!(serde_json::to_string(&tcp).unwrap(), r#"{"tcpPort":502}"#);
    }

    #[test]
    fn drops_nonsense_from_other_machines() {
        let s: Setup = serde_json::from_str(r#"{"baud":0,"dataBits":99,"stopBits":7,"usbId":"x","tcpPort":0,"later":1}"#).unwrap();
        assert_eq!(s.checked(), Setup::default());
    }
}
