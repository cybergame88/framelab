//! Quản lý cổng COM ảo mà Windows đã ghi nhớ: tình trạng driver, số COM còn trống, đổi số, xoá.
//!
//! Đọc thì ai cũng làm được. `renumber` và `forget` cần quyền quản trị, và chỉ đụng tới cổng do
//! FrameLab tạo ra.

pub use crate::com0com::{chosen as uses_com0com, load_driver as load_com0com};
pub use crate::com0com::State as Com0com;
pub use crate::vport::{old_driver_installed, old_tool, unsupported};

use crate::link::{Hub, Link};
use crate::{LogSink, com0com, names, ports, vport};
use framelab_core::config::{Serial, Transport};
use framelab_core::{tr, ts};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt;
use std::io;
use windows_registry::{Key, LOCAL_MACHINE};
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Devices::Properties::{DEVPKEY_Device_BusReportedDeviceDesc, DEVPROP_TYPE_STRING};
use windows_sys::Win32::Devices::SerialCommunication::*;

const ENUM: &str = r"SYSTEM\CurrentControlSet\Enum";
/// Windows cho tới COM256 trong Device Manager; nhiều phần mềm cũng chỉ hiểu tới đó.
pub const LAST: u16 = 256;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Driver {
    Ready { version: String },
    Missing,
    /// Windows quá cũ, cài cũng không được.
    Unsupported { why: String },
    /// Đã cài nhưng không chạy; `why` nói cho người dùng phải làm gì.
    Broken { why: String },
}

/// Cổng ảo do FrameLab tạo mà Windows còn nhớ, kể cả khi không cắm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Known {
    /// Tên của thiết bị trong Windows, dùng để đổi số và xoá.
    pub instance: String,
    pub com: String,
    /// Thiết bị hoặc đầu cầu nối đã tạo ra cổng.
    pub owner: String,
    pub present: bool,
}

fn children(k: &Key) -> Vec<String> {
    k.keys().map(|i| i.collect()).unwrap_or_default()
}

/// Tên của mọi thiết bị nằm ngay dưới `class`, ví dụ `ROOT\COM0COM`.
pub(crate) fn devices(class: &str) -> Vec<String> {
    let instances = LOCAL_MACHINE.open(format!(r"{ENUM}\{class}")).map(|k| children(&k)).unwrap_or_default();
    instances.into_iter().map(|i| format!(r"{class}\{i}")).collect()
}

fn number(com: &str) -> Option<u16> {
    com.strip_prefix("COM")?.parse().ok().filter(|n| *n > 0)
}

/// Thiết bị mang số seri do `vport` đặt, hoặc của bản thử nghiệm đầu tiên.
pub(crate) fn ours(instance: &str) -> bool {
    let parts: Vec<_> = instance.split('\\').collect();
    let ["USB", id, serial] = parts[..] else { return false };
    let hex = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit());
    let id_ok = id.strip_prefix("VID_").and_then(|r| r.split_once("&PID_")).is_some_and(|(v, p)| hex(v, 4) && hex(p, 4));
    id_ok && (serial.strip_prefix("FL").is_some_and(|h| hex(h, 10)) || (id == "VID_1209&PID_0001" && serial == "FRAMELAB0001"))
}

/// Tên của cổng mà `owner` sẽ có trong Windows.
pub fn instance_of(owner: &str, usb_id: Option<&str>) -> String {
    if uses_com0com() { com0com::instance_of(owner) } else { vport::instance_of(owner, usb_id) }
}

fn node(instance: &str) -> Option<u32> {
    let id: Vec<u16> = instance.encode_utf16().chain([0]).collect();
    let mut node = 0;
    // An toàn: `id` kết thúc bằng 0 và còn sống trong suốt lời gọi.
    (unsafe { CM_Locate_DevNodeW(&mut node, id.as_ptr(), CM_LOCATE_DEVNODE_PHANTOM) } == CR_SUCCESS).then_some(node)
}

/// Tên mà thiết bị tự báo khi cắm, ở cổng của FrameLab chính là tên chủ của nó.
fn reported_name(node: u32) -> Option<String> {
    let mut text = [0u16; 256];
    let (mut kind, mut size) = (0, size_of_val(&text) as u32);
    // An toàn: `size` là đúng cỡ của `text`.
    let r = unsafe { CM_Get_DevNode_PropertyW(node, &DEVPKEY_Device_BusReportedDeviceDesc, &mut kind, text.as_mut_ptr().cast(), &mut size, 0) };
    (r == CR_SUCCESS && kind == DEVPROP_TYPE_STRING).then(|| String::from_utf16_lossy(&text[..size as usize / 2]).trim_end_matches('\0').to_string())
}

pub fn known() -> io::Result<Vec<Known>> {
    let mut known = known_in(&format!(r"{ENUM}\USB"))?;
    if uses_com0com() {
        known.extend(com0com::known());
    }
    known.sort_by_key(|k| number(&k.com));
    Ok(known)
}

fn known_in(path: &str) -> io::Result<Vec<Known>> {
    let root = match LOCAL_MACHINE.open(path) {
        Ok(k) => k,
        // Máy chưa từng cắm thiết bị USB nào, thường là máy ảo.
        Err(e) if e.code().0 as u32 == 0x8007_0002 => return Ok(Vec::new()),
        Err(e) => return Err(io::Error::other(e)),
    };
    let mut out = Vec::new();
    for device in children(&root) {
        let Ok(key) = root.open(&device) else { continue };
        for serial in children(&key) {
            let instance = format!(r"USB\{device}\{serial}");
            if !ours(&instance) {
                continue;
            }
            let Ok(com) = key.open(format!(r"{serial}\Device Parameters")).and_then(|p| p.get_string("PortName")) else { continue };
            let owner = node(&instance).and_then(reported_name).unwrap_or_default();
            out.push(Known { present: ports::present(&instance), instance, com, owner });
        }
    }
    Ok(out)
}

/// Số COM đang có chủ, và chủ đó là ai. Gồm cả thiết bị hiện không cắm, vì Windows giữ số cho nó.
pub fn taken() -> io::Result<BTreeMap<u16, String>> {
    let mut out = BTreeMap::new();
    let root = LOCAL_MACHINE.open(ENUM).map_err(io::Error::other)?;
    for bus in children(&root) {
        let Ok(bus_key) = root.open(&bus) else { continue };
        for device_id in children(&bus_key) {
            let Ok(device) = bus_key.open(&device_id) else { continue };
            for instance in children(&device) {
                let Ok(key) = device.open(&instance) else { continue };
                let com = key.open("Device Parameters").and_then(|p| p.get_string("PortName"));
                let Some(n) = com.ok().and_then(|c| number(&c)) else { continue };
                out.entry(n).or_insert_with(|| {
                    let name = names::of(&format!(r"{bus}\{device_id}\{instance}"), &key.get_string("FriendlyName").unwrap_or_default()).label();
                    if name.is_empty() { ts!("thiết bị khác", "another device", "其他设备").into() } else { name }
                });
            }
        }
    }
    for p in ports::list()? {
        if let Some(n) = number(&p.name) {
            out.entry(n).or_insert(p.description);
        }
    }
    // Windows đánh dấu cả những số mà thiết bị của nó đã bị gỡ.
    let marks = LOCAL_MACHINE.open(r"SYSTEM\CurrentControlSet\Control\COM Name Arbiter").and_then(|k| k.get_value("ComDB"));
    for (i, b) in marks.map(|v| v.to_vec()).unwrap_or_default().into_iter().enumerate() {
        for bit in (0..8).filter(|bit| b & (1 << bit) != 0) {
            out.entry((i * 8 + bit + 1) as u16).or_insert_with(|| ts!("Windows giữ chỗ", "reserved by Windows", "由 Windows 保留").into());
        }
    }
    out.retain(|n, _| *n <= LAST);
    Ok(out)
}

/// Lý do driver không chạy, theo mã lỗi của Windows; None khi driver chạy tốt.
fn problem(code: u32) -> Option<String> {
    Some(match code {
        0 => return None,
        CM_PROB_NEED_RESTART => ts!("Cần khởi động lại Windows để driver bắt đầu chạy.", "Restart Windows for the driver to start.", "需要重新启动 Windows，驱动才能运行。").into(),
        CM_PROB_DISABLED => ts!("Driver đang bị tắt. Mở Device Manager, tìm “USBip 3.X Emulated Host Controller”, chọn Enable device.", "The driver is disabled. Open Device Manager, find “USBip 3.X Emulated Host Controller” and choose Enable device.", "驱动已被禁用。请打开设备管理器，找到“USBip 3.X Emulated Host Controller”并选择启用设备。").into(),
        CM_PROB_UNSIGNED_DRIVER => ts!("Windows chặn driver vì không chấp nhận chữ ký của nó. Máy do công ty quản lý thì cần nhờ quản trị viên cho phép driver usbip-win2.", "Windows blocks the driver because it does not accept its signature. On a company-managed computer, ask the administrator to allow the usbip-win2 driver.", "Windows 不接受该驱动的签名，已将其阻止。如果电脑由公司管理，请联系管理员允许 usbip-win2 驱动。").into(),
        CM_PROB_DRIVER_FAILED_LOAD | CM_PROB_DRIVER_BLOCKED => ts!("Windows không nạp được driver. Thường do Core isolation (Memory integrity) hoặc phần mềm bảo mật chặn; xem Windows Security, mục Device security.", "Windows could not load the driver. Usually Core isolation (Memory integrity) or security software blocks it; see Windows Security, Device security.", "Windows 无法加载驱动。通常是被内核隔离（内存完整性）或安全软件阻止；请查看 Windows 安全中心的“设备安全性”。").into(),
        CM_PROB_FAILED_INSTALL => ts!("Driver chưa được cài xong. Cài lại, rồi khởi động lại Windows.", "The driver installation did not finish. Install it again, then restart Windows.", "驱动未安装完成。请重新安装，然后重新启动 Windows。").into(),
        code => tr!("Windows báo lỗi {code} với driver. Thử khởi động lại Windows, rồi cài lại driver.", "Windows reports error {code} for the driver. Try restarting Windows, then installing the driver again.", "Windows 报告驱动错误 {code}。请尝试重新启动 Windows，然后重新安装驱动。"),
    })
}

pub(crate) const NOT_SIGNED: u32 = CM_PROB_UNSIGNED_DRIVER;
pub(crate) const NEEDS_RESTART: u32 = CM_PROB_NEED_RESTART;

/// Mã lỗi mà Device Manager ghi cho thiết bị, 0 khi chạy tốt; None khi không có thiết bị.
pub(crate) fn problem_code(instance: &str) -> Option<u32> {
    let node = node(instance)?;
    let (mut status, mut code) = (0, 0);
    // An toàn: hai tham số đầu trỏ tới biến còn sống.
    let ok = unsafe { CM_Get_DevNode_Status(&mut status, &mut code, node, 0) } == CR_SUCCESS;
    ok.then_some(if status & DN_HAS_PROBLEM == 0 { 0 } else { code })
}

/// Bộ điều khiển USB ảo mà driver tạo ra: None khi không có.
fn controller(old: bool) -> Option<Option<String>> {
    let wanted: &[&str] = if old { &[r"ROOT\VHCI_UDE", r"USBIPWIN\ROOT"] } else { &["USBIP_WIN2"] };
    let root = LOCAL_MACHINE.open(format!(r"{ENUM}\ROOT")).ok()?;
    for class in children(&root) {
        let Ok(key) = root.open(&class) else { continue };
        for instance in children(&key) {
            let ids = key.open(&instance).and_then(|k| k.get_multi_string("HardwareID")).unwrap_or_default();
            if !ids.iter().any(|i| wanted.iter().any(|w| i.to_ascii_uppercase().contains(w))) {
                continue;
            }
            let Some(code) = problem_code(&format!(r"ROOT\{class}\{instance}")) else { continue };
            return Some(problem(code));
        }
    }
    None
}

/// Tình trạng com0com, chỉ có ở Windows quá cũ cho usbip-win2.
pub fn com0com() -> Option<com0com::State> {
    vport::unsupported().map(|_| com0com::state())
}

pub async fn driver() -> Driver {
    let exe = vport::exe();
    if !exe.is_file() {
        return vport::unsupported().map_or(Driver::Missing, |why| Driver::Unsupported { why });
    }
    let restart = || problem(CM_PROB_NEED_RESTART).unwrap_or_default();
    let old = vport::is_old(&exe);
    match tokio::task::spawn_blocking(move || controller(old)).await.unwrap_or_default() {
        None => return Driver::Broken { why: restart() },
        Some(Some(why)) => return Driver::Broken { why },
        Some(None) => {}
    }
    match (vport::usbip(&["port"]).await, vport::usbip(&[if old { "version" } else { "--version" }]).await) {
        (Ok(_), Ok(version)) => Driver::Ready { version },
        (Err(e), _) | (_, Err(e)) => Driver::Broken { why: format!("{e}. {}", restart()) },
    }
}

/// Cắm cổng một lần rồi rút, để Windows cấp số COM trước khi thiết bị chạy lần đầu.
pub async fn reserve(owner: &str, usb_id: Option<String>) -> io::Result<String> {
    let cfg = Serial { usb_id, ..Serial::new("virtual", 9600) };
    let hub = Hub::new(LogSink::new(16).0, 1).0;
    let link = Link::start(owner, &Transport::Serial(cfg), hub).await?;
    let com = link.address.clone();
    link.unplug().await;
    Ok(com)
}

/// Lý do không đổi hoặc xoá được. Là mã số để đi qua được exit code của tiến trình có quyền quản trị.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Refusal {
    NotOurs = 10,
    InUse = 11,
    Taken = 12,
    BadNumber = 13,
    NoPermission = 14,
    Failed = 15,
    NoCom0com = 16,
    /// Đã tạo cặp cổng nhưng Windows không cho driver chạy.
    Blocked = 17,
}

impl Refusal {
    pub fn from_code(code: i32) -> Option<Self> {
        use Refusal::*;
        [NotOurs, InUse, Taken, BadNumber, NoPermission, Failed, NoCom0com, Blocked].into_iter().find(|r| *r as i32 == code)
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Refusal::NotOurs => ts!("đây không phải cổng do FrameLab tạo", "this port was not created by FrameLab", "此端口不是由 FrameLab 创建的"),
            Refusal::InUse => ts!("cổng đang cắm, dừng thiết bị trước", "the port is plugged in, stop the device first", "端口正在使用，请先停止设备"),
            Refusal::Taken => ts!("số COM này đã có thiết bị khác dùng", "this COM number is already used by another device", "此串口号已被其他设备使用"),
            Refusal::BadNumber => ts!("số COM phải từ 1 đến 256", "the COM number must be from 1 to 256", "串口号必须在 1 到 256 之间"),
            Refusal::NoPermission => ts!("cần quyền quản trị", "administrator rights are needed", "需要管理员权限"),
            Refusal::Failed => ts!("Windows không thực hiện được", "Windows could not do it", "Windows 无法执行"),
            Refusal::NoCom0com => ts!("máy này chưa cài com0com", "com0com is not installed on this computer", "此电脑尚未安装 com0com"),
            Refusal::Blocked => ts!("Windows không cho driver com0com chạy. Xem lý do ở mục Driver của trang Cổng ảo", "Windows does not let the com0com driver run. See the reason under Driver on the Virtual ports page", "Windows 不允许 com0com 驱动运行。请在“虚拟串口”页的“驱动”部分查看原因"),
        })
    }
}

/// Bảng số COM của Windows.
struct Numbers(HCOMDB);

impl Numbers {
    fn open() -> Result<Self, Refusal> {
        let mut db = std::ptr::null_mut();
        // An toàn: `db` nhận tay cầm, được đóng khi `Numbers` bị huỷ.
        if unsafe { ComDBOpen(&mut db) } == 0 { Ok(Self(db)) } else { Err(Refusal::NoPermission) }
    }
    fn claim(&self, n: u16) -> bool {
        let mut forced = 0;
        // An toàn: tay cầm còn mở, `forced` còn sống. Không ép lấy số đang có chủ.
        unsafe { ComDBClaimPort(self.0, n as u32, 0, &mut forced) == 0 }
    }
    fn release(&self, n: u16) {
        // An toàn: tay cầm còn mở.
        unsafe { ComDBReleasePort(self.0, n as u32) };
    }
}

impl Drop for Numbers {
    fn drop(&mut self) {
        // An toàn: tay cầm còn mở và không dùng lại.
        unsafe { ComDBClose(self.0) };
    }
}

fn idle(instance: &str) -> Result<Known, Refusal> {
    if !ours(instance) {
        return Err(Refusal::NotOurs);
    }
    let known = known().map_err(|_| Refusal::Failed)?.into_iter().find(|k| k.instance == instance).ok_or(Refusal::NotOurs)?;
    if known.present { Err(Refusal::InUse) } else { Ok(known) }
}

/// Đổi số COM. Có hiệu lực từ lần cắm sau. Cần quyền quản trị.
pub fn renumber(instance: &str, to: u16) -> Result<(), Refusal> {
    let valid = (1..=LAST).contains(&to);
    if let Some(side) = com0com::side_of(instance) {
        return if valid { com0com::renumber(side, to) } else { Err(Refusal::BadNumber) };
    }
    let port = idle(instance)?;
    if !valid {
        return Err(Refusal::BadNumber);
    }
    let old = number(&port.com);
    if old == Some(to) {
        return Ok(());
    }
    if taken().map_err(|_| Refusal::Failed)?.contains_key(&to) {
        return Err(Refusal::Taken);
    }
    let numbers = Numbers::open()?;
    if !numbers.claim(to) {
        return Err(Refusal::Taken);
    }
    let name = format!("COM{to}");
    let written = LOCAL_MACHINE
        .options()
        .read()
        .write()
        .open(format!(r"{ENUM}\{instance}\Device Parameters"))
        .and_then(|k| k.set_string("PortName", &name));
    if written.is_err() {
        numbers.release(to);
        return Err(Refusal::NoPermission);
    }
    if let Some(n) = old.filter(|n| !still_used(*n)) {
        numbers.release(n);
    }
    // Tên hiện trong Device Manager; sai cũng không ảnh hưởng tới cổng.
    if let Some(node) = node(instance) {
        let text: Vec<u16> = format!("USB Serial Device ({name})").encode_utf16().chain([0]).collect();
        // An toàn: độ dài tính theo byte và gồm cả ký tự 0 cuối.
        unsafe { CM_Set_DevNode_Registry_PropertyW(node, CM_DRP_FRIENDLYNAME, text.as_ptr().cast(), text.len() as u32 * 2, 0) };
    }
    Ok(())
}

/// Tạo cặp cổng com0com cho tên lấy từ `instance_of`. Cần quyền quản trị.
pub fn create_pair(instance: &str) -> Result<(), Refusal> {
    com0com::create(com0com::side_of(instance).ok_or(Refusal::NotOurs)?)
}

/// Còn thiết bị nào khác mang số này không, theo tên cổng đã ghi chứ không theo bảng đánh dấu.
fn still_used(n: u16) -> bool {
    let name = format!("COM{n}");
    let ports = ports::list().is_ok_and(|p| p.iter().any(|p| p.name == name));
    ports || ports::recorded(&name)
}

/// Xoá cổng khỏi Windows và trả lại số COM của nó. Cần quyền quản trị.
pub fn forget(instance: &str) -> Result<(), Refusal> {
    if let Some(side) = com0com::side_of(instance) {
        return com0com::forget(side);
    }
    let port = idle(instance)?;
    let numbers = Numbers::open()?;
    let node = node(instance).ok_or(Refusal::Failed)?;
    // An toàn: chỉ nhận số nguyên.
    match unsafe { CM_Uninstall_DevNode(node, 0) } {
        CR_SUCCESS => {}
        CR_ACCESS_DENIED => return Err(Refusal::NoPermission),
        _ => return Err(Refusal::Failed),
    }
    if let Some(n) = number(&port.com).filter(|n| !still_used(*n)) {
        numbers.release(n);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touches_only_ports_made_by_framelab() {
        assert!(ours(&instance_of("Newland EM27", None)));
        assert!(ours(&instance_of("x", Some("1EAB:1D06"))));
        assert!(ours(r"USB\VID_1209&PID_0001\FRAMELAB0001"));
        for other in [
            r"USB\VID_1EAB&PID_1D06\EP050132",
            r"USB\VID_1A86&PID_7523\8&20d45359&0&10",
            r"USB\VID_1EAB&PID_1D06\FRAMELAB0001",
            r"USB\VID_1209&PID_0001\FL0DFDEFBC1",
            r"USB\VID_1209&PID_0001\FL0DFDEFBC1G",
            r"USB\VID_1209&PID_0001\..\FL0DFDEFBC11",
            r"USB\VID_1209&PID_0001&MI_00\FL0DFDEFBC11",
            r"FTDIBUS\VID_1209&PID_0001\FL0DFDEFBC11",
            "",
        ] {
            assert!(!ours(other), "{other}");
            assert_eq!(renumber(other, 200), Err(Refusal::NotOurs));
            assert_eq!(forget(other), Err(Refusal::NotOurs));
        }
        assert_eq!(forget(&instance_of("chưa từng có", None)), Err(Refusal::NotOurs));
    }

    #[test]
    fn a_machine_without_usb_has_no_ports() {
        assert_eq!(known_in(&format!(r"{ENUM}\KHONG-CO")).unwrap(), []);
    }

    #[test]
    fn numbers_in_use_have_an_owner() {
        let taken = taken().unwrap();
        for p in ports::list().unwrap() {
            if let Some(n) = number(&p.name) {
                assert!(taken.contains_key(&n), "{}", p.name);
            }
        }
        for k in known().unwrap() {
            assert!(taken.contains_key(&number(&k.com).unwrap()), "{k:?}");
        }
        assert!(taken.keys().all(|n| (1..=LAST).contains(n)));
    }

    #[test]
    fn refusals_survive_the_exit_code() {
        for r in [Refusal::NotOurs, Refusal::InUse, Refusal::Taken, Refusal::BadNumber, Refusal::NoPermission, Refusal::Failed, Refusal::NoCom0com, Refusal::Blocked] {
            assert_eq!(Refusal::from_code(r as i32), Some(r));
        }
        assert_eq!(Refusal::from_code(0), None);
        assert!(problem(0).is_none() && problem(CM_PROB_UNSIGNED_DRIVER).is_some());
    }
}
