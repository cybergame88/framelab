//! Những việc cần quyền quản trị: cài driver, tạo cặp cổng com0com, đổi số và xoá cổng COM ảo.
//!
//! Ứng dụng chạy lại chính nó với quyền đó (Windows hỏi người dùng), chỉ để làm một việc rồi thoát.
//! Kết quả trả về qua exit code. Bản có quyền tự kiểm tra lại mọi thứ được yêu cầu.

use framelab_core::{tr, ts};
use framelab_io::manage::{self, Refusal};
use framelab_io::{firewall, system, usbipd};
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::fs::File;
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, GetLastError};
use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize};
use windows_sys::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};

pub const FLAG: &str = "--admin";
const INSTALLER: &str = "USBip-0.9.8.1-x64.exe";
const INSTALLER_SHA256: &str = "38cad6d4432b52d5bb9409d9ad03b72fdffc4ada4cd3a48fbeca1a2752a8518a";

/// Driver usbip-win 0.3.6 do Microsoft ký, trong thư mục `driver-old`.
const OLD_DRIVER: [(&str, &str); 7] = [
    ("usbip_vhci.sys", "f6b1f4cff23ebc291bc305717dfaaa855e57900cca2f77b79601ceb0112cdb00"),
    ("usbip_vhci_ude.sys", "c04ae09e411870ba4f515b8099aaa05c7ae46eb889ccae0bacb90b089c266b76"),
    ("usbip_vhci.inf", "89be752deb643a161f40c856067586b752cdef98f3ca1859a8d23ca4e4187b7a"),
    ("usbip_vhci_ude.inf", "869c237cd2a3d6fb5e98adb59f0f415d696614e99502896a856dd0362093b8b2"),
    ("usbip_root.inf", "c68239ca7eac9b953f9c3bede1b2051935be22e4588c8072e03bbf3f518e901d"),
    ("usbip_vhci.cat", "3ad367853a525727b7a58136d45b98ec0775408c50e6092527c02164080d9918"),
    ("usbip_vhci_ude.cat", "a0d905c5faa1849052d79e421e058108ffa074f5acbf4a467ce7716dcbc0accc"),
];

/// Bộ cài com0com 3.0.0.0 bản có chữ ký, trong thư mục `driver-com0com`.
const COM0COM: &str = "Setup_com0com_v3.0.0.0_W7_x64_signed.exe";
const COM0COM_SHA256: &str = "26486b28604b49a9008c54feb11b9ece0008a8287ee5caf0bcf2a62f4317128f";

const NO_USBIPD: i32 = 40;
const NO_FIREWALL: i32 = 41;
const NOT_BOUND: i32 = 42;
const NOT_LOADED: i32 = 43;
const NO_INSTALLER: i32 = 30;
const BAD_INSTALLER: i32 = 31;
/// Exit code mà bộ cài được yêu cầu dùng khi cần khởi động lại Windows.
const RESTART: i32 = 3010;
/// Exit code của bộ cài được cộng thêm số này, để không lẫn với mã ở trên.
const SETUP: i32 = 100;

fn installer() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name("driver").join(INSTALLER)).filter(|p| p.is_file())
}

/// Bộ cài driver có nằm trong gói không.
pub fn can_install() -> bool {
    installer().is_some()
}

/// Chỉ dành cho Windows quá cũ cho usbip-win2.
fn com0com_installer() -> Option<PathBuf> {
    manage::unsupported()?;
    Some(std::env::current_exe().ok()?.with_file_name("driver-com0com").join(COM0COM)).filter(|p| p.is_file())
}

pub fn can_install_com0com() -> bool {
    com0com_installer().is_some()
}

/// Mở file và kiểm tra mã. Giữ file mở và cấm ghi tới khi dùng xong, để không ai thay được nó sau khi đã kiểm tra.
fn original(path: &Path, sha256: &str) -> Result<File, i32> {
    let mut file = File::options().read(true).share_mode(FILE_SHARE_READ).open(path).map_err(|_| NO_INSTALLER)?;
    let mut bytes = Vec::new();
    let same = file.read_to_end(&mut bytes).is_ok() && hex(&Sha256::digest(&bytes)) == sha256;
    if same { Ok(file) } else { Err(BAD_INSTALLER) }
}

/// Phần chạy với quyền quản trị.
pub fn run(args: impl Iterator<Item = String>) -> i32 {
    // Thư mục của ứng dụng thường ai cũng ghi được, nên không nạp thêm DLL nào từ đó. DLL nạp lúc khởi động
    // thì do cờ liên kết trong build.rs lo.
    // SAFETY: không có tham số con trỏ.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
    let args: Vec<String> = args.collect();
    match args.first().map(String::as_str) {
        Some("install") => install(),
        Some("install-old") => old_driver(true),
        Some("uninstall-old") => old_driver(false),
        Some("install-com0com") => com0com(),
        Some("pair") => args.get(1).map_or(Refusal::NotOurs as i32, |i| manage::create_pair(i).err().map_or(0, |r| r as i32)),
        Some("ports") => ports(&args[1..]).err().map_or(0, |r| r as i32),
        Some("usb-bind") => usb("bind", &args[1..]),
        Some("usb-unbind") => usb("unbind", &args[1..]),
        Some("usb-close") => if close_port() { 0 } else { NO_FIREWALL },
        _ => Refusal::Failed as i32,
    }
}

/// Đưa ra hoặc trả lại thiết bị USB. Chỉ chạy usbipd-win ở chỗ cài của nó, không theo biến môi trường.
fn usb(verb: &str, buses: &[String]) -> i32 {
    let exe = usbipd::installed_exe();
    if buses.is_empty() || !buses.iter().all(|b| usbipd::is_bus(b)) {
        return Refusal::Failed as i32;
    }
    if !exe.is_file() {
        return NO_USBIPD;
    }
    // Đóng cổng với mạng trước, vì usbipd-win không hỏi ai được dùng thiết bị.
    if verb == "bind" && !close_port() {
        return NO_FIREWALL;
    }
    let done = buses.iter().all(|b| hidden(&exe).args([verb, "--busid", b]).status().is_ok_and(|s| s.success()));
    // Không còn gì được chia sẻ thì bỏ quy tắc chặn. Không hỏi được thì cứ để chặn.
    let state = || hidden(&exe).arg("state").output().ok().filter(|o| o.status.success());
    if verb == "unbind" && done && state().is_some_and(|o| usbipd::any_bound(&o.stdout).is_ok_and(|any| !any)) {
        netsh(&["delete", "rule", &format!("name={}", firewall::RULE)]);
    }
    if done { 0 } else { NOT_BOUND }
}

fn hidden(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    c
}

fn netsh(args: &[&str]) -> bool {
    hidden(&system::system32().join("netsh.exe")).args(["advfirewall", "firewall"]).args(args).stdout(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Chặn cổng 3240 với mạng. Quy tắc `usbipd` cho cả mạng nội bộ nối vào, nên cũng tắt; nhưng cập nhật usbipd-win
/// có thể bật nó lại, vì vậy cần thêm quy tắc chặn của riêng FrameLab.
fn close_port() -> bool {
    let opened = !netsh(&["show", "rule", "name=usbipd"]) || netsh(&["set", "rule", "name=usbipd", "new", "enable=no"]);
    if firewall::exposed() != Some(firewall::Exposed::Rule) {
        return opened;
    }
    let name = format!("name={}", firewall::RULE);
    // Bỏ bản cũ đã bị tắt hoặc sửa, để không chồng thêm.
    netsh(&["delete", "rule", &name]);
    opened && netsh(&["add", "rule", &name, "dir=in", "action=block", "protocol=TCP", "localport=3240", "profile=any"])
}

fn install() -> i32 {
    let Some(path) = installer() else { return NO_INSTALLER };
    let _held = match original(&path, INSTALLER_SHA256) {
        Ok(f) => f,
        Err(code) => return code,
    };
    let args = ["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-", "/RESTARTEXITCODE=3010"];
    match Command::new(&path).args(args).status().ok().and_then(|s| s.code()) {
        Some(0) => 0,
        Some(RESTART) => RESTART,
        Some(c) => SETUP + c,
        None => Refusal::Failed as i32,
    }
}

/// Cài hoặc gỡ driver usbip-win dành cho Windows cũ, bằng chương trình của chính nó.
fn old_driver(install: bool) -> i32 {
    // Trên Windows mới thì không bao giờ cài bản này.
    let Some(tool) = manage::old_tool() else { return NO_INSTALLER };
    let mut held = Vec::new();
    for (name, sha256) in OLD_DRIVER {
        match original(&tool.with_file_name(name), sha256) {
            Ok(f) => held.push(f),
            Err(code) => return code,
        }
    }
    // Loại UDE là loại được tác giả ưu tiên, nhưng cần phần này của Windows.
    let kind = if system::system32().join(r"drivers\udecx.sys").is_file() { "-u" } else { "-w" };
    let args: &[&str] = if install { &["install", kind] } else { &["uninstall"] };
    match hidden(&tool).args(args).status().ok().and_then(|s| s.code()) {
        Some(0) => 0,
        // Đã cài từ trước, hoặc đã gỡ rồi.
        Some(_) if manage::old_driver_installed() == install => 0,
        Some(c) => SETUP + c,
        None => Refusal::Failed as i32,
    }
}

/// Chép com0com vào máy mà không tạo sẵn cặp cổng nào, rồi mới đưa driver vào để Windows hỏi được người dùng.
fn com0com() -> i32 {
    let Some(path) = com0com_installer() else { return NO_INSTALLER };
    if manage::com0com().is_some_and(|c| c.installed) {
        return 0;
    }
    let _held = match original(&path, COM0COM_SHA256) {
        Ok(f) => f,
        Err(code) => return code,
    };
    let choices = [("SKIP_SETUP_PREINSTALL", "Y"), ("CNCA0_CNCB0_PORTS", "N"), ("COMX_COMX_PORTS", "N")];
    let status = Command::new(&path).arg("/S").envs(choices.map(|(k, v)| (format!("CNC_INSTALL_{k}"), v))).status();
    match status.ok().and_then(|s| s.code()) {
        Some(0) if manage::load_com0com() => 0,
        Some(0) => NOT_LOADED,
        Some(c) => SETUP + c,
        None => Refusal::Failed as i32,
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `TÊN=SỐ` để đổi số, `TÊN` để xoá. Xoá trước, để số vừa trống dùng lại được ngay.
fn ports(args: &[String]) -> Result<(), Refusal> {
    let (changes, gone): (Vec<_>, Vec<_>) = args.iter().partition(|a| a.contains('='));
    for g in gone {
        manage::forget(g)?;
    }
    for c in changes {
        let (instance, to) = c.split_once('=').ok_or(Refusal::Failed)?;
        manage::renumber(instance, to.parse().map_err(|_| Refusal::BadNumber)?)?;
    }
    Ok(())
}

/// Chạy lại ứng dụng với quyền quản trị và chờ nó xong. Err(None) là người dùng không đồng ý.
fn elevate(window: isize, args: &[String]) -> Result<i32, Option<String>> {
    let wide = |s: OsString| {
        use std::os::windows::ffi::OsStrExt;
        s.encode_wide().chain([0]).collect::<Vec<u16>>()
    };
    let exe = wide(std::env::current_exe().map_err(|e| Some(e.to_string()))?.into());
    let line = [FLAG.to_string()].iter().chain(args).map(|a| format!("\"{a}\"")).collect::<Vec<_>>().join(" ");
    let (verb, line) = (wide("runas".into()), wide(line.into()));
    // SAFETY: mọi chuỗi kết thúc bằng 0 và sống tới khi hàm trả về; tiến trình được đóng sau khi chờ xong.
    unsafe {
        let com = CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32);
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        info.hwnd = window as _;
        info.lpVerb = verb.as_ptr();
        info.lpFile = exe.as_ptr();
        info.lpParameters = line.as_ptr();
        let started = ShellExecuteExW(&mut info) != 0;
        let error = GetLastError();
        if com >= 0 {
            CoUninitialize();
        }
        if !started {
            return Err((error != ERROR_CANCELLED).then(|| std::io::Error::from_raw_os_error(error as i32).to_string()));
        }
        let mut code = 0;
        WaitForSingleObject(info.hProcess, INFINITE);
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        Ok(code as i32)
    }
}

async fn ask(window: isize, args: Vec<String>) -> Result<i32, String> {
    let done = tokio::task::spawn_blocking(move || elevate(window, &args)).await.map_err(|e| e.to_string())?;
    done.map_err(|e| e.unwrap_or_else(|| ts!("Bạn chưa đồng ý ở hộp thoại của Windows, nên chưa có gì thay đổi", "You did not agree in the Windows dialog, so nothing was changed", "您未在 Windows 对话框中同意，因此未作任何更改").into()))
}

/// Trả về true khi cần khởi động lại Windows.
pub async fn install_driver(window: isize) -> Result<bool, String> {
    if let Some(why) = manage::unsupported() {
        return Err(why);
    }
    match ask(window, vec!["install".into()]).await? {
        0 => Ok(false),
        RESTART => Ok(true),
        NO_INSTALLER => Err(tr!("Không thấy driver\\{INSTALLER} cạnh ứng dụng. Giải nén lại cả gói FrameLab", "driver\\{INSTALLER} is not next to the application. Extract the whole FrameLab package again", "应用程序旁没有 driver\\{INSTALLER}。请重新解压整个 FrameLab 包")),
        BAD_INSTALLER => Err(tr!("driver\\{INSTALLER} không đúng bản gốc nên không được chạy. Giải nén lại gói FrameLab", "driver\\{INSTALLER} is not the original file, so it was not run. Extract the FrameLab package again", "driver\\{INSTALLER} 不是原始文件，因此未运行。请重新解压 FrameLab 包")),
        c => Err(tr!("Bộ cài driver dừng với mã {}", "The driver installer stopped with code {}", "驱动安装程序以代码 {} 停止", c - SETUP)),
    }
}

pub async fn change_old_driver(window: isize, install: bool) -> Result<(), String> {
    match ask(window, vec![if install { "install-old" } else { "uninstall-old" }.into()]).await? {
        0 => Ok(()),
        NO_INSTALLER | BAD_INSTALLER => Err(ts!("Thư mục driver-old thiếu file hoặc có file không đúng bản gốc. Giải nén lại cả gói FrameLab", "The driver-old folder has missing or changed files. Extract the whole FrameLab package again", "driver-old 文件夹中有文件缺失或被更改。请重新解压整个 FrameLab 包").into()),
        c if install => Err(tr!("Chưa cài được driver cũ (mã {}). Khởi động lại Windows rồi thử lại", "Could not install the older driver (code {}). Restart Windows and try again", "无法安装旧版驱动（代码 {}）。请重新启动 Windows 后重试", c - SETUP)),
        c => Err(tr!("Chưa gỡ được driver cũ (mã {}). Rút các thiết bị đang cắm, khởi động lại Windows rồi thử lại", "Could not remove the older driver (code {}). Unplug the devices, restart Windows and try again", "无法卸载旧版驱动（代码 {}）。请拔出设备，重新启动 Windows 后重试", c - SETUP)),
    }
}

pub async fn install_com0com(window: isize) -> Result<(), String> {
    match ask(window, vec!["install-com0com".into()]).await? {
        0 => Ok(()),
        NO_INSTALLER | BAD_INSTALLER => Err(ts!("Thư mục driver-com0com thiếu file hoặc có file không đúng bản gốc. Giải nén lại cả gói FrameLab", "The driver-com0com folder has a missing or changed file. Extract the whole FrameLab package again", "driver-com0com 文件夹中有文件缺失或被更改。请重新解压整个 FrameLab 包").into()),
        NOT_LOADED => Err(ts!("Windows không nhận driver com0com, nên com0com đã được gỡ ra. Cài lại và chọn “Install” khi Windows hỏi", "Windows did not accept the com0com driver, so com0com was removed again. Install it again and choose “Install” when Windows asks", "Windows 未接受 com0com 驱动，因此已将 com0com 移除。请重新安装，并在 Windows 询问时选择“安装”").into()),
        c => Err(tr!("Bộ cài com0com dừng với mã {}", "The com0com installer stopped with code {}", "com0com 安装程序以代码 {} 停止", c - SETUP)),
    }
}

/// Tạo cặp cổng com0com cho thiết bị `owner` và trả về số COM của nó.
pub async fn create_pair(window: isize, owner: &str) -> Result<String, String> {
    let instance = manage::instance_of(owner, None);
    match ask(window, vec!["pair".into(), instance.clone()]).await? {
        0 => {}
        c => return Err(Refusal::from_code(c).unwrap_or(Refusal::Failed).to_string()),
    }
    let known = manage::known().map_err(|e| e.to_string())?;
    known.into_iter().find(|k| k.instance == instance).map(|k| k.com).ok_or_else(|| Refusal::Failed.to_string())
}

pub async fn change_ports(window: isize, renumber: Vec<(String, u16)>, forget: Vec<String>) -> Result<(), String> {
    let mut args = vec!["ports".to_string()];
    args.extend(forget);
    args.extend(renumber.into_iter().map(|(i, n)| format!("{i}={n}")));
    if args.iter().any(|a| a.contains(['"', ' '])) {
        return Err(Refusal::NotOurs.to_string());
    }
    match ask(window, args).await? {
        0 => Ok(()),
        c => Err(Refusal::from_code(c).unwrap_or(Refusal::Failed).to_string()),
    }
}

/// Cho phép chia sẻ, hoặc trả hẳn thiết bị về Windows. `bind` mà không có thiết bị nào thì chỉ chặn cổng 3240.
pub async fn usb_ports(window: isize, bind: bool, buses: Vec<String>) -> Result<(), String> {
    if !buses.iter().all(|b| usbipd::is_bus(b)) {
        return Err(Refusal::Failed.to_string());
    }
    let job = if !bind { "usb-unbind" } else if buses.is_empty() { "usb-close" } else { "usb-bind" };
    let mut args = vec![job.to_string()];
    args.extend(buses);
    match ask(window, args).await? {
        0 => Ok(()),
        NO_USBIPD => Err(ts!("Máy này chưa cài usbipd-win", "usbipd-win is not installed on this computer", "此电脑尚未安装 usbipd-win").into()),
        NO_FIREWALL => Err(ts!("Không chặn được cổng 3240 trên tường lửa, nên chưa chia sẻ thiết bị nào", "Could not block port 3240 in the firewall, so no device was shared", "无法在防火墙中关闭 3240 端口，因此未共享任何设备").into()),
        _ => Err(ts!("usbipd-win không thực hiện được. Thử rút thiết bị, cắm lại rồi làm lại", "usbipd-win could not do it. Unplug the device, plug it in again and retry", "usbipd-win 无法执行。请拔下设备重新插入后重试").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_foreign_ports_and_unknown_jobs() {
        let run = |a: &[&str]| run(a.iter().map(|s| s.to_string()));
        assert_ne!(run(&[]), 0);
        assert_ne!(run(&["format"]), 0);
        assert_eq!(run(&["ports", r"USB\VID_1EAB&PID_1D06\EP050132"]), Refusal::NotOurs as i32);
        assert_eq!(run(&["ports", r"USB\VID_1EAB&PID_1D06\EP050132=9"]), Refusal::NotOurs as i32);
        assert_eq!(run(&["ports", "x=70000"]), Refusal::BadNumber as i32);
        assert_eq!(run(&["pair"]), Refusal::NotOurs as i32);
        assert_eq!(run(&["pair", r"COM0COM\CNCA0"]), Refusal::NotOurs as i32);
        assert_eq!(run(&["install"]), NO_INSTALLER);
        assert_eq!(["install-old", "uninstall-old", "install-com0com"].map(|a| run(&[a])), [NO_INSTALLER; 3]);
        assert_eq!(run(&["usb-bind"]), Refusal::Failed as i32);
        assert_eq!(run(&["usb-bind", "--all"]), Refusal::Failed as i32);
    }
}
