//! Liệt kê cổng COM đang có, kèm VID/PID và số seri để nhận lại đúng thiết bị.

use framelab_core::tr;
use std::io;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    pub name: String,
    /// Tên dễ nhận ra nhất, để người dùng đọc.
    pub description: String,
    /// Tên Windows đặt theo driver, không có số COM.
    pub driver: String,
    pub usb: Option<UsbId>,
    /// Dùng driver `usbser` có sẵn của Windows (USB CDC).
    pub cdc: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbId {
    pub vid: u16,
    pub pid: u16,
    /// Nhiều bộ chuyển đổi rẻ tiền không có số seri.
    pub serial: Option<String>,
}

impl UsbId {
    /// Cách ghi trong `port` của file project.
    pub fn reference(&self) -> String {
        let serial = self.serial.as_ref().map(|s| format!(":{s}")).unwrap_or_default();
        format!("usb:{:04X}:{:04X}{serial}", self.vid, self.pid)
    }
}

pub fn find_usb(vid: u16, pid: u16, serial: Option<&str>) -> io::Result<String> {
    pick(list()?, vid, pid, serial)
}

fn pick(ports: Vec<Port>, vid: u16, pid: u16, serial: Option<&str>) -> io::Result<String> {
    let want = UsbId { vid, pid, serial: serial.map(Into::into) }.reference();
    let found: Vec<_> = ports
        .into_iter()
        .filter(|p| {
            p.usb.as_ref().is_some_and(|u| {
                (u.vid, u.pid) == (vid, pid)
                    && serial.is_none_or(|s| u.serial.as_ref().is_some_and(|x| x.eq_ignore_ascii_case(s)))
            })
        })
        .collect();
    match &found[..] {
        [] => Err(io::Error::new(io::ErrorKind::NotFound, tr!("{want}: chưa cắm thiết bị này", "{want}: this device is not plugged in", "{want}：该设备未插入"))),
        [one] => Ok(one.name.clone()),
        many => {
            let list: Vec<_> =
                many.iter().map(|p| format!("{} ({})", p.name, p.usb.as_ref().unwrap().reference())).collect();
            Err(io::Error::other(tr!("{want}: có {} thiết bị khớp, cần ghi rõ hơn: {}", "{want}: {} devices match, be more specific: {}", "{want}：有 {} 个设备匹配，请更具体地指定：{}", many.len(), list.join(", "))))
        }
    }
}

/// Đọc VID, PID và số seri từ tên thiết bị của Windows.
fn usb_id(bus: &str, device: &str, instance: &str) -> Option<UsbId> {
    let hex_after = |key: &str| {
        let at = device.find(key)? + key.len();
        u16::from_str_radix(device.get(at..at + 4)?, 16).ok()
    };
    let serial = match bus {
        // VID_0403+PID_6001+A50285BIA
        "FTDIBUS" => device.splitn(3, '+').nth(2).map(Into::into),
        "USB" => Some(instance.to_string()),
        _ => return None,
    };
    // Có '&' nghĩa là Windows tự đặt theo vị trí cắm, thiết bị không có số seri.
    let serial = serial.filter(|s: &String| !s.contains('&'));
    Some(UsbId { vid: hex_after("VID_")?, pid: hex_after("PID_")?, serial })
}

#[cfg(windows)]
pub fn list() -> io::Result<Vec<Port>> {
    use windows_registry::{Key, LOCAL_MACHINE};
    let children = |k: &Key| k.keys().map(|i| i.collect::<Vec<_>>()).unwrap_or_default();
    let mut out: Vec<Port> = Vec::new();
    let root = LOCAL_MACHINE.open(r"SYSTEM\CurrentControlSet\Enum").map_err(io::Error::other)?;
    for bus in children(&root) {
        let Ok(bus_key) = root.open(&bus) else { continue };
        for device in children(&bus_key) {
            let Ok(device_key) = bus_key.open(&device) else { continue };
            for instance in children(&device_key) {
                let Ok(key) = device_key.open(&instance) else { continue };
                let name = key.open("Device Parameters").and_then(|p| p.get_string("PortName"));
                // Máy in LPT cũng có PortName.
                let Some(name) = name.ok().filter(|n| n.starts_with("COM") || n.starts_with("CNC")) else { continue };
                if !present(&format!(r"{bus}\{device}\{instance}")) {
                    continue;
                }
                let mut usb = usb_id(&bus, &device, &instance);
                if let Some(u) = usb.as_mut().filter(|u| u.serial.is_none() && device.contains("&MI_")) {
                    u.serial = parent_serial(&bus_key, &device, &instance);
                }
                let driver = key.get_string("FriendlyName").unwrap_or_default();
                let description = crate::names::of(&format!(r"{bus}\{device}\{instance}"), &driver).label();
                let driver = driver.split(" (COM").next().unwrap_or_default().to_string();
                let cdc = key.get_string("Service").is_ok_and(|s| s.eq_ignore_ascii_case("usbser"));
                out.push(Port { name, description, driver, usb, cdc });
            }
        }
    }
    // Cổng không đi qua Plug and Play.
    if let Ok(k) = LOCAL_MACHINE.open(r"HARDWARE\DEVICEMAP\SERIALCOMM") {
        for (_, v) in k.values().into_iter().flatten() {
            if let Ok(name) = String::try_from(v)
                && !crate::com0com::ours(&name) // đầu của FrameLab, phần mềm khác không cần mở
                && !out.iter().any(|p| p.name == name)
            {
                out.push(Port { name, description: String::new(), driver: String::new(), usb: None, cdc: false });
            }
        }
    }
    out.sort_by_key(|p| (p.name.trim_start_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(u32::MAX), p.name.clone()));
    Ok(out)
}

/// Có thiết bị nào, kể cả đang không cắm, được Windows ghi tên cổng này không.
#[cfg(windows)]
pub(crate) fn recorded(name: &str) -> bool {
    use windows_registry::{Key, LOCAL_MACHINE};
    fn search(k: &Key, depth: u32, name: &str) -> bool {
        if depth == 0 {
            return k.open("Device Parameters").and_then(|p| p.get_string("PortName")).is_ok_and(|n| n == name);
        }
        k.keys().is_ok_and(|mut c| c.any(|c| k.open(c).is_ok_and(|k| search(&k, depth - 1, name))))
    }
    LOCAL_MACHINE.open(r"SYSTEM\CurrentControlSet\Enum").is_ok_and(|k| search(&k, 3, name))
}

/// Thiết bị nhiều giao diện: số seri nằm ở thiết bị cha, nối với con qua ParentIdPrefix.
#[cfg(windows)]
fn parent_serial(bus: &windows_registry::Key, device: &str, instance: &str) -> Option<String> {
    let parent = bus.open(device.split("&MI_").next()?).ok()?;
    parent.keys().ok()?.find(|serial| {
        !serial.contains('&')
            && parent
                .open(serial)
                .and_then(|k| k.get_string("ParentIdPrefix"))
                .is_ok_and(|p| instance.starts_with(&p))
    })
}

#[cfg(windows)]
pub(crate) fn present(instance_id: &str) -> bool {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CR_SUCCESS};
    let id: Vec<u16> = instance_id.encode_utf16().chain([0]).collect();
    let mut node = 0;
    // An toàn: `id` kết thúc bằng 0 và còn sống trong suốt lời gọi.
    unsafe { CM_Locate_DevNodeW(&mut node, id.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS }
}

#[cfg(not(windows))]
pub fn list() -> io::Result<Vec<Port>> {
    let ports = serial2_tokio::SerialPort::available_ports()?;
    Ok(ports.into_iter().map(|p| Port { name: p.display().to_string(), description: String::new(), driver: String::new(), usb: None, cdc: false }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_comes_from_windows_device_names() {
        let id = |b, d, i| usb_id(b, d, i).map(|u| u.reference());
        assert_eq!(id("USB", "VID_1EAB&PID_1D06", "EP050132").unwrap(), "usb:1EAB:1D06:EP050132");
        assert_eq!(id("USB", "VID_1A86&PID_7523", "5&2ab&0&3").unwrap(), "usb:1A86:7523");
        assert_eq!(id("USB", "VID_2341&PID_0043&MI_00", "6&1&0&0000").unwrap(), "usb:2341:0043");
        assert_eq!(id("FTDIBUS", "VID_0403+PID_6001+A50285BIA", "0000").unwrap(), "usb:0403:6001:A50285BIA");
        assert_eq!(id("BTHENUM", "{0001101}_LOCALMFG&0000", "B&1"), None);
        assert_eq!(id("USB", "VID_é", "x"), None);
    }

    #[test]
    fn ambiguous_devices_are_not_guessed() {
        let port = |name: &str, serial: Option<&str>| Port {
            name: name.into(),
            description: String::new(),
            driver: String::new(),
            usb: Some(UsbId { vid: 0x0403, pid: 0x6001, serial: serial.map(Into::into) }),
            cdc: false,
        };
        let all = vec![port("COM7", Some("A1")), port("COM8", Some("B2")), port("COM9", None)];
        assert_eq!(pick(all.clone(), 0x0403, 0x6001, Some("b2")).unwrap(), "COM8");
        let e = pick(all.clone(), 0x0403, 0x6001, None).unwrap_err().to_string();
        assert!(e.contains("3 thiết bị") && e.contains("COM7 (usb:0403:6001:A1)"), "{e}");
        assert!(pick(all, 0x0403, 0x6001, Some("C3")).is_err());
    }
}
