//! Tên dễ nhận ra nhất của một thiết bị: thiết bị tự khai gì, hãng nào, kho plugin biết model nào.
//!
//! Tên chỉ để hiển thị. Thiết bị khai gì cũng được, nên không dùng tên để nhận dạng hay cấp quyền.

use framelab_core::{tr, ts};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Hãng hay gặp quanh việc nối thiết bị. Không có Apple vì nhiều bàn phím hãng khác mượn mã của họ. Bảng tự viết, không chép từ danh sách nào; thiếu thì dùng hãng ghi trong driver.
const MAKERS: &[(u16, &str)] = &[
    (0x03EB, "Atmel"), (0x03F0, "HP"), (0x0403, "FTDI"), (0x0451, "Texas Instruments"), (0x045E, "Microsoft"),
    (0x046D, "Logitech"), (0x0483, "STMicroelectronics"), (0x04A9, "Canon"), (0x04B8, "Epson"), (0x04D8, "Microchip"),
    (0x04E6, "Identiv"), (0x04E8, "Samsung"), (0x04F9, "Brother"), (0x0519, "Star Micronics"), (0x0529, "SafeNet"),
    (0x0536, "Honeywell"), (0x0557, "ATEN"), (0x05E0, "Zebra"), (0x05E3, "Genesys Logic"),
    (0x05F9, "Datalogic"), (0x065A, "Opticon"), (0x067B, "Prolific"), (0x0699, "Tektronix"), (0x072F, "ACS"),
    (0x076B, "HID Global"), (0x0781, "SanDisk"), (0x08E6, "Gemalto"), (0x0951, "Kingston"), (0x0957, "Keysight"),
    (0x096E, "Feitian"), (0x0A5C, "Broadcom"), (0x0A5F, "Zebra"), (0x0AAD, "Rohde & Schwarz"), (0x0B05, "ASUS"),
    (0x0B95, "ASIX"), (0x0BC2, "Seagate"), (0x0BDA, "Realtek"), (0x0C2E, "Honeywell"), (0x0C45, "Sonix"),
    (0x0D28, "Arm"), (0x0DB0, "MSI"), (0x0E8D, "MediaTek"), (0x1050, "Yubico"), (0x1058, "Western Digital"),
    (0x10C4, "Silicon Labs"), (0x110A, "Moxa"), (0x1199, "Sierra Wireless"), (0x1366, "SEGGER"), (0x154B, "PNY"),
    (0x1546, "u-blox"), (0x174C, "ASMedia"), (0x17EF, "Lenovo"), (0x18D1, "Google"), (0x1A86, "WCH"),
    (0x1AB1, "Rigol"), (0x1EAB, "Newland"), (0x1FC9, "NXP"), (0x2341, "Arduino"), (0x2717, "Xiaomi"),
    (0x2A03, "Arduino"), (0x2A8D, "Keysight"), (0x2C7C, "Quectel"), (0x2E8A, "Raspberry Pi"), (0x303A, "Espressif"),
    (0x3923, "National Instruments"), (0x413C, "Dell"), (0x8087, "Intel"),
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Name {
    pub name: String,
    pub maker: Option<String>,
    /// Thiết bị trong kho plugin có cùng VID:PID. Hãng hay dùng một mã cho nhiều model nên chỉ là gợi ý.
    pub model: Option<String>,
}

impl Name {
    /// Một dòng đủ để nhận ra thiết bị.
    pub fn label(&self) -> String {
        let model = self.model.as_ref().map(|m| tr!("có thể là {m}", "possibly {m}", "可能是 {m}"));
        [Some(self.name.clone()), self.maker.clone(), model].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
    }
}

/// Chữ do thiết bị khai: bỏ ký tự điều khiển và ký tự đảo chiều chữ, không để quá dài.
fn clean(s: &str) -> String {
    let hidden = |c: char| c.is_control() || matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}');
    let s: String = s.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !hidden(*c)).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect::<String>().trim_end().into()
}

/// Tên driver của Windows, bỏ phần " (COM5)" vì số cổng luôn hiện riêng.
fn without_port(s: &str) -> &str {
    s.rfind(" (COM").filter(|_| s.ends_with(')')).map_or(s, |at| &s[..at]).trim()
}

/// Tên chỉ gồm chữ chung chung như "USB2.0-Serial" thì không giúp nhận ra thiết bị.
fn vague(s: &str) -> bool {
    const WORDS: &[&str] = &[
        "usb", "serial", "single", "dual", "quad", "device", "composite", "input", "output", "converter", "controller", "uart", "to", "interface",
        "hid", "mass", "storage", "cdc", "vcp", "virtual", "port", "com", "bridge", "adapter", "generic", "standard", "compliant", "function", "product", "unknown", "acm", "data",
    ];
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).all(|w| w.chars().all(|c| c.is_ascii_digit()) || WORDS.contains(&w) || w.strip_prefix("usb").is_some_and(|r| r.chars().all(|c| c.is_ascii_digit())))
}

fn has(text: &str, part: &str) -> bool {
    text.to_lowercase().contains(&part.to_lowercase())
}

/// Hãng ghi trong driver. Driver có sẵn của Windows ghi tên chung hoặc Microsoft, không phải hãng của thiết bị.
fn driver_maker(mfg: &str) -> Option<String> {
    let mfg = clean(mfg);
    let of_windows = mfg.starts_with('(') || has(&mfg, "microsoft") || has(&mfg, "compatible") || has(&mfg, "generic");
    (!mfg.is_empty() && !of_windows).then_some(mfg)
}

/// `product`: thiết bị tự khai. `driver`: Windows đặt theo driver.
pub(crate) fn usb(vid: u16, pid: u16, product: &str, driver: &str, mfg: &str) -> Name {
    let (product, driver) = (clean(product), clean(without_port(driver)));
    let name = if !vague(&product) || (vague(&driver) && !product.is_empty()) { product } else { driver };
    let name = if name.is_empty() { "USB".into() } else { name };
    let maker = MAKERS.iter().find(|(v, _)| *v == vid).map(|(_, m)| m.to_string()).or_else(|| driver_maker(mfg)).filter(|m| !has(&name, m));
    let model = models().get(&(vid, pid)).filter(|m| !m.model.split(|c: char| !c.is_alphanumeric()).any(|w| w.len() > 2 && w.contains(|c: char| c.is_ascii_digit()) && has(&name, w))).map(|m| if maker.as_ref().is_some_and(|k| has(&m.maker, k)) { m.model.clone() } else { format!("{} {}", m.maker, m.model) });
    Name { name, maker, model }
}

struct Model {
    maker: String,
    model: String,
}

/// Mã USB trong kho plugin lúc build, nên không cần mạng.
fn models() -> &'static HashMap<(u16, u16), Model> {
    #[derive(Deserialize)]
    struct Index {
        plugins: Vec<Plugin>,
    }
    #[derive(Deserialize)]
    struct Plugin {
        manufacturer: String,
        model: Option<String>,
        #[serde(default)]
        usb: Vec<String>,
    }
    static MODELS: OnceLock<HashMap<(u16, u16), Model>> = OnceLock::new();
    MODELS.get_or_init(|| {
        let index: Index = serde_json::from_str(include_str!("../../../../plugins/index.json")).expect("index.json được kiểm tra khi build");
        let mut out = HashMap::new();
        for p in index.plugins {
            let Some(model) = p.model else { continue };
            for id in p.usb.iter().filter_map(|id| framelab_core::config::parse_usb_id(id)) {
                out.insert(id, Model { maker: p.manufacturer.clone(), model: model.clone() });
            }
        }
        out
    })
}

/// Loại thiết bị theo lớp của Windows, viết cho người dùng.
#[cfg_attr(not(windows), allow(dead_code))]
fn kind(class: &str) -> Option<&'static str> {
    Some(match class.to_ascii_lowercase().as_str() {
        "camera" | "image" => ts!("camera", "camera", "摄像头"),
        "media" => ts!("âm thanh", "audio", "音频"),
        "keyboard" => ts!("bàn phím", "keyboard", "键盘"),
        "mouse" => ts!("chuột", "mouse", "鼠标"),
        "diskdrive" | "cdrom" | "scsiadapter" => ts!("ổ đĩa", "storage", "存储"),
        "net" => ts!("mạng", "network", "网络"),
        "bluetooth" => "Bluetooth",
        "printer" | "printqueue" => ts!("máy in", "printer", "打印机"),
        "smartcardreader" => ts!("đầu đọc thẻ", "smart card reader", "读卡器"),
        "biometric" => ts!("sinh trắc học", "biometric", "生物识别"),
        _ => return None,
    })
}

#[cfg(windows)]
mod windows {
    use super::*;
    use windows_registry::LOCAL_MACHINE;
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
    use windows_sys::Win32::Devices::Properties::*;
    use windows_sys::Win32::Foundation::DEVPROPKEY;

    fn node(instance: &str) -> Option<u32> {
        let id: Vec<u16> = instance.encode_utf16().chain([0]).collect();
        let mut node = 0;
        // An toàn: `id` kết thúc bằng 0 và còn sống trong suốt lời gọi. PHANTOM: đọc được cả khi thiết bị đã rút.
        (unsafe { CM_Locate_DevNodeW(&mut node, id.as_ptr(), CM_LOCATE_DEVNODE_PHANTOM) } == CR_SUCCESS).then_some(node)
    }

    fn text(node: u32, key: &DEVPROPKEY) -> Option<String> {
        let mut text = [0u16; 512];
        let (mut kind, mut size) = (0, size_of_val(&text) as u32);
        // An toàn: `size` là đúng cỡ của `text`.
        let r = unsafe { CM_Get_DevNode_PropertyW(node, key, &mut kind, text.as_mut_ptr().cast(), &mut size, 0) };
        (r == CR_SUCCESS && kind == DEVPROP_TYPE_STRING).then(|| String::from_utf16_lossy(&text[..size as usize / 2]).trim_end_matches('\0').to_string())
    }

    fn id(node: u32) -> Option<String> {
        let mut buf = [0u16; MAX_DEVICE_ID_LEN as usize + 1];
        // An toàn: độ dài truyền vào là đúng cỡ của `buf`.
        let r = unsafe { CM_Get_Device_IDW(node, buf.as_mut_ptr(), buf.len() as u32, 0) };
        (r == CR_SUCCESS).then(|| String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())]))
    }

    fn product(node: u32) -> String {
        text(node, &DEVPKEY_Device_BusReportedDeviceDesc).unwrap_or_default()
    }

    /// `VID_xxxx` và `PID_xxxx` trong tên của Windows.
    fn ids(instance: &str) -> Option<(u16, u16)> {
        let part = |key: &str| u16::from_str_radix(instance.split_once(key)?.1.get(..4)?, 16).ok();
        Some((part("VID_")?, part("PID_")?))
    }

    /// Tên của thiết bị USB hoặc cổng COM có tên `instance` trong Windows, kể cả khi đang không cắm.
    pub(crate) fn of(instance: &str, driver: &str) -> Name {
        let Some(at) = node(instance) else {
            return ids(instance).map_or_else(|| other(instance, driver), |(vid, pid)| usb(vid, pid, "", driver, ""));
        };
        let known = |key| text(at, key).filter(|s| !s.is_empty());
        let found = known(&DEVPKEY_Device_FriendlyName).or_else(|| known(&DEVPKEY_Device_DeviceDesc));
        let driver = if driver.is_empty() { found.unwrap_or_default() } else { driver.to_string() };
        let Some((vid, pid)) = ids(instance) else { return other(instance, &driver) };
        let mut own = product(at);
        if crate::manage::ours(instance) {
            return Name { name: format!("FrameLab: {}", clean(&own)), ..Name::default() };
        }
        // Một phần của thiết bị, hoặc cổng do driver FTDI tạo: tên nằm ở thiết bị cha. Cha của thiết bị thường là hub.
        if vague(&own) && (instance.contains("&MI_") || !instance.starts_with(r"USB\")) {
            let mut parent = 0;
            // An toàn: `at` là thiết bị vừa tìm được.
            if unsafe { CM_Get_Parent(&mut parent, at, 0) } == CR_SUCCESS && id(parent).and_then(|i| ids(&i)) == Some((vid, pid)) {
                own = product(parent);
            }
        }
        usb(vid, pid, &own, &driver, &text(at, &DEVPKEY_Device_Manufacturer).unwrap_or_default())
    }

    /// Cổng COM không qua USB.
    fn other(instance: &str, driver: &str) -> Name {
        let name = if instance.starts_with(r"BTHENUM\") { bluetooth(instance) } else { clean(without_port(driver)) };
        Name { name, ..Name::default() }
    }

    fn bluetooth(instance: &str) -> String {
        let Some(address) = super::bluetooth_address(instance) else {
            return ts!("Bluetooth, chờ thiết bị khác nối tới", "Bluetooth, waits for another device to connect", "蓝牙，等待其他设备连接").into();
        };
        let device = LOCAL_MACHINE.open(format!(r"SYSTEM\CurrentControlSet\Services\BTHPORT\Parameters\Devices\{address}"));
        // Tên ở dạng UTF-8, kết thúc bằng 0.
        let name = device.and_then(|k| k.get_value("Name")).map(|v| clean(String::from_utf8_lossy(&v).trim_end_matches('\0'))).unwrap_or_default();
        let service = node(instance).map(|n| clean(&product(n))).filter(|s| !s.is_empty()).map(|s| format!(" ({s})")).unwrap_or_default();
        if name.is_empty() { format!("Bluetooth{service}") } else { format!("Bluetooth: {name}{service}") }
    }

    /// Thiết bị gồm những gì, ví dụ camera, âm thanh, COM5. Rỗng khi không cắm hoặc Windows không nói rõ.
    pub(crate) fn parts(instance: &str) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(n) = node(instance) {
            walk(n, 0, &mut out);
        }
        out
    }

    fn walk(at: u32, depth: u32, out: &mut Vec<String>) {
        let class = text(at, &DEVPKEY_Device_Class).unwrap_or_default();
        let port = || {
            let key = LOCAL_MACHINE.open(format!(r"SYSTEM\CurrentControlSet\Enum\{}\Device Parameters", id(at)?)).ok()?;
            key.get_string("PortName").ok()
        };
        let part = if class.eq_ignore_ascii_case("Ports") { port() } else { kind(&class).map(Into::into) };
        if let Some(p) = part.filter(|p| !out.contains(p)) {
            out.push(p);
        }
        // Dưới bộ Bluetooth và card mạng là thiết bị khác.
        if depth > 6 || ["bluetooth", "net"].iter().any(|c| class.eq_ignore_ascii_case(c)) {
            return;
        }
        let mut child = 0;
        // An toàn: các số thiết bị đều do Windows vừa trả về.
        let mut r = unsafe { CM_Get_Child(&mut child, at, 0) };
        while r == CR_SUCCESS {
            // Sau hub là thiết bị khác, không phải một phần của nó.
            if !id(child).is_some_and(|i| i.starts_with(r"USB\") && !i.contains("&MI_")) {
                walk(child, depth + 1, out);
            }
            let mut next = 0;
            r = unsafe { CM_Get_Sibling(&mut next, child, 0) };
            child = next;
        }
    }
}
#[cfg(windows)]
pub(crate) use windows::{of, parts};

#[cfg(not(windows))]
pub(crate) fn of(_: &str, driver: &str) -> Name {
    Name { name: clean(driver), ..Name::default() }
}
#[cfg(not(windows))]
pub(crate) fn parts(_: &str) -> Vec<String> {
    vec![]
}

/// Địa chỉ của thiết bị Bluetooth đầu kia; cổng chiều đến thì toàn số 0.
#[cfg_attr(not(windows), allow(dead_code))]
fn bluetooth_address(instance: &str) -> Option<String> {
    let address = instance.rsplit(['\\', '&']).next()?.split('_').next()?;
    (address.len() == 12 && address.bytes().all(|b| b.is_ascii_hexdigit()) && address.bytes().any(|b| b != b'0')).then(|| address.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_what_says_most() {
        let label = |vid, pid, product, driver, mfg| usb(vid, pid, product, driver, mfg).label();
        // Số liệu thật đọc từ Windows.
        assert_eq!(label(0x154B, 0x6008, "USB 3.2.1 FD", "USB Mass Storage Device", "Compatible USB storage device"), "USB 3.2.1 FD · PNY");
        assert_eq!(label(0x0C45, 0x6366, "Webcam", "USB Composite Device", "(Standard USB Host Controller)"), "Webcam · Sonix");
        assert_eq!(label(0x1A86, 0x7523, "USB2.0-Serial", "USB-SERIAL CH340 (COM8)", "wch.cn"), "USB-SERIAL CH340 · WCH");
        assert_eq!(label(0x1A86, 0x55D3, "USB Single Serial", "USB-Enhanced-SERIAL CH343 (COM15)", "wch.cn"), "USB-Enhanced-SERIAL CH343 · WCH");
        assert_eq!(label(0x32C2, 0x0027, "2.4G Wireless Receiver", "USB Input Device", "(Standard system devices)"), "2.4G Wireless Receiver");
        assert_eq!(label(0xFFF0, 1, "", "ACME Meter (COM3)", "ACME Corp"), "ACME Meter · ACME Corp");
        // Không có gì tốt hơn thì giữ chữ của thiết bị, rồi tới driver.
        assert_eq!(label(0xFFF0, 1, "USB Serial", "USB Serial Device (COM4)", "Microsoft"), "USB Serial");
        assert_eq!(label(0xFFF0, 1, "", "USB Serial Device (COM4)", "Microsoft"), "USB Serial Device");
        assert_eq!(label(0xFFF0, 1, "", "", ""), "USB");
    }

    #[test]
    fn a_model_from_the_store_is_only_a_hint() {
        assert_eq!(usb(0x1EAB, 0x1D06, "", "USB Serial Device (COM5)", "Microsoft").label(), "USB Serial Device · Newland · có thể là NLS-EM27");
        assert_eq!(usb(0x1EAB, 0x1D06, "Newland EM27", "USB Serial Device (COM5)", "Microsoft").label(), "Newland EM27");
    }

    #[test]
    fn names_from_devices_are_cleaned() {
        assert_eq!(clean("  A\u{1b}[31m\tB\u{202e}C\r\n "), "A[31m BC");
        assert_eq!(clean(&"x".repeat(500)).len(), 60);
        assert_eq!(without_port("Máy (COMPORT) x"), "Máy (COMPORT) x");
    }

    #[test]
    fn knows_the_other_end_of_a_bluetooth_port() {
        let port = |end: &str| bluetooth_address(&format!(r"BTHENUM\{{00001101-0000-1000-8000-00805F9B34FB}}_LOCALMFG&0046\B&1076B237&0&{end}"));
        assert_eq!(port("AABBCC0011FF_C00000000").as_deref(), Some("aabbcc0011ff"));
        assert_eq!(port("000000000000_00000001"), None);
    }
}
