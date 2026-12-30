//! Cổng COM ảo bằng com0com, chỉ dùng khi Windows quá cũ cho usbip-win2.
//!
//! com0com là chương trình riêng (GPL-2.0), có bộ cài kèm trong gói; FrameLab chỉ gọi `setupc.exe`
//! của nó. Mỗi cổng là một cặp nối chéo: FrameLab mở đầu mang tên `FL…`, phần mềm mở đầu mang số COM.
//! Tên `FL…` tính từ tên thiết bị, nên nhận ra được cặp nào của thiết bị nào mà không cần ghi lại.

use crate::link::Hub;
use crate::manage::{self, Refusal};
use crate::{serial, vport};
use framelab_core::config::{FlowControl, Parity, PortRef, Serial};
use framelab_core::{tr, ts};
use serde::Serialize;
use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tokio::task::JoinHandle;
use windows_registry::{Key, LOCAL_MACHINE};

const SETTINGS: &str = r"SYSTEM\CurrentControlSet\Services\com0com\Parameters";
const PORTS: &str = r"SYSTEM\CurrentControlSet\Enum\COM0COM\PORT";
/// Mỗi cặp là một thiết bị ở nhóm đầu, hai cổng của nó ở nhóm sau.
const DEVICES: [&str; 2] = [r"ROOT\COM0COM", r"COM0COM\PORT"];
/// Trình cài đặt của com0com là 32-bit, nên có thể ghi ở nhánh thứ hai.
const SOFTWARE: [&str; 2] = ["SOFTWARE", r"SOFTWARE\WOW6432Node"];
const INSTANCE: &str = r"COM0COM\";
/// Baud ở đầu của FrameLab. com0com giữ nhịp theo bên gửi, và hai đầu không cần cùng baud.
const FAST: u32 = 115_200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub installed: bool,
    pub version: Option<String>,
    /// Đã cài nhưng chưa dùng được, và phải làm gì.
    pub problem: Option<String>,
    /// None khi máy khởi động kiểu BIOS cũ, không có Secure Boot.
    pub secure_boot: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pair {
    number: u32,
    /// Tên của đầu do FrameLab mở.
    side: String,
    pub com: String,
}

/// Máy này dùng com0com cho cổng ảo: usbip-win2 không chạy được và com0com đã cài. Driver usbip-win cũ, nếu có,
/// chỉ lo thiết bị USB; nó chỉ làm thay khi Windows chặn hẳn com0com.
pub fn chosen() -> bool {
    !vport::usbip_win2().is_file()
        && vport::unsupported().is_some()
        && setup_program().is_some()
        && !(vport::old_driver_installed() && failure() == Some(manage::NOT_SIGNED))
}

/// Lý do chưa tạo được cổng COM ảo trên Windows cũ, khi máy không có driver nào.
pub(crate) fn missing() -> Option<io::Error> {
    (vport::unsupported().is_some() && !vport::exe().is_file()).then(|| io::Error::new(io::ErrorKind::NotFound, ts!(
        "Windows của máy này cần com0com để có cổng COM ảo. Mở trang “Cổng ảo” của FrameLab để cài",
        "Windows on this computer needs com0com for virtual COM ports. Open the “Virtual ports” page in FrameLab to install it",
        "此电脑的 Windows 需要 com0com 才能使用虚拟串口。请在 FrameLab 的“虚拟串口”页面安装"
    )))
}

/// Đưa driver của com0com vừa cài vào Windows. Không dùng `--silent`: khi đó Windows không hỏi người dùng mà
/// từ chối luôn driver của nhà phát hành chưa được tin. Không được thì gỡ com0com ra, để lần sau cài lại từ đầu.
/// Cần quyền quản trị.
pub fn load_driver() -> bool {
    use std::os::windows::process::CommandExt;
    let Some(exe) = setup_program() else { return false };
    let Some(dir) = exe.parent() else { return false };
    let run = |c: &mut Command| c.current_dir(dir).creation_flags(0x0800_0000).status().is_ok_and(|s| s.success());
    if run(Command::new(&exe).arg("preinstall")) {
        return true;
    }
    let remove = dir.join("uninstall.exe");
    // `_?=` để trình gỡ chạy tại chỗ nên chờ được nó. NSIS cần đường dẫn này ở cuối và không có dấu ngoặc.
    run(Command::new(&remove).raw_arg(format!("/S _?={}", dir.display())));
    let _ = std::fs::remove_file(remove);
    let _ = std::fs::remove_dir(dir);
    false
}

fn setup_program() -> Option<PathBuf> {
    // Chỉ tin chỗ cần quyền quản trị mới ghi được, vì chương trình này được chạy với quyền đó.
    let dirs = SOFTWARE.iter().filter_map(|s| LOCAL_MACHINE.open(format!(r"{s}\com0com")).ok()?.get_string("Install_Dir").ok());
    dirs.map(|d| PathBuf::from(d).join("setupc.exe")).find(|p| p.is_absolute() && p.is_file())
}

fn version() -> Option<String> {
    let uninstall = r"Microsoft\Windows\CurrentVersion\Uninstall\com0com";
    SOFTWARE.iter().find_map(|s| LOCAL_MACHINE.open(format!(r"{s}\{uninstall}")).ok()?.get_string("DisplayVersion").ok())
}

/// Bản trước 3.0 không đưa được cổng vào nhóm Ports, nên nhiều phần mềm không thấy cổng.
fn outdated(version: &str) -> bool {
    version.split('.').next().and_then(|n| n.trim().parse::<u32>().ok()).is_some_and(|n| n < 3)
}

fn secure_boot() -> Option<bool> {
    let key = LOCAL_MACHINE.open(r"SYSTEM\CurrentControlSet\Control\SecureBoot\State").ok()?;
    key.get_u32("UEFISecureBootEnabled").ok().map(|v| v != 0)
}

/// Mã lỗi của Windows với driver com0com. Chỉ biết được sau khi đã có ít nhất một cặp cổng.
fn failure() -> Option<u32> {
    DEVICES.iter().flat_map(|d| manage::devices(d)).find_map(|d| manage::problem_code(&d).filter(|c| *c != 0))
}

fn problem(code: u32) -> String {
    match code {
        manage::NOT_SIGNED => ts!(
            "Windows chặn driver com0com vì không chấp nhận chữ ký của nó (Code 52). Thường là do Secure Boot đang bật. Xem phần lưu ý bên dưới trước khi thay đổi gì.",
            "Windows blocks the com0com driver because it does not accept its signature (Code 52). This is usually because Secure Boot is on. Read the notes below before changing anything.",
            "Windows 不接受 com0com 驱动的签名，已将其阻止（代码 52）。通常是因为启用了安全启动。更改任何设置之前，请先阅读下面的注意事项。"
        ).into(),
        manage::NEEDS_RESTART => ts!(
            "Cần khởi động lại Windows để driver com0com bắt đầu chạy.",
            "Restart Windows for the com0com driver to start.",
            "需要重新启动 Windows，com0com 驱动才能运行。"
        ).into(),
        code => tr!(
            "Windows báo lỗi {code} với driver com0com. Thử khởi động lại Windows, rồi cài lại com0com.",
            "Windows reports error {code} for the com0com driver. Try restarting Windows, then installing com0com again.",
            "Windows 报告 com0com 驱动错误 {code}。请尝试重新启动 Windows，然后重新安装 com0com。"
        ),
    }
}

pub(crate) fn state() -> State {
    let installed = setup_program().is_some();
    let version = version().filter(|_| installed);
    let old = version.as_deref().filter(|v| outdated(v)).map(|v| tr!(
        "com0com {v} quá cũ. Gỡ ra rồi cài bản 3.0.0.0.",
        "com0com {v} is too old. Remove it and install version 3.0.0.0.",
        "com0com {v} 版本过旧。请卸载后安装 3.0.0.0 版。"
    ));
    let problem = if installed { old.or_else(|| failure().map(problem)) } else { None };
    State { installed, version, problem, secure_boot: secure_boot() }
}

/// Tên do FrameLab đặt: FL và 10 chữ số hex, vừa đúng 12 ký tự mà com0com cho phép.
pub(crate) fn ours(side: &str) -> bool {
    side.strip_prefix("FL").is_some_and(|h| h.len() == 10 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub(crate) fn instance_of(owner: &str) -> String {
    format!("{INSTANCE}{}", vport::serial_of(owner))
}

/// Đầu của FrameLab trong tên mà giao diện dùng.
pub(crate) fn side_of(instance: &str) -> Option<&str> {
    instance.strip_prefix(INSTANCE).filter(|s| ours(s))
}

/// Các cặp do FrameLab tạo. com0com giữ lại thiết đặt của cặp đã xoá, nên phải có cả thiết bị.
fn pairs_in(root: &Key, settings: &str, ports: &str) -> Vec<Pair> {
    let Ok(settings) = root.open(settings) else { return Vec::new() };
    let names: Vec<String> = settings.keys().map(|k| k.collect()).unwrap_or_default();
    let pairs = names.iter().filter_map(|name| {
        let number = name.strip_prefix("CNCA")?.parse().ok()?;
        let side = settings.open(name).ok()?.get_string("PortName").ok().filter(|s| ours(s))?;
        let port = root.open(format!(r"{ports}\CNCB{number}\Device Parameters")).ok()?;
        Some(Pair { number, side, com: port.get_string("PortName").ok()? })
    });
    pairs.collect()
}

pub(crate) fn pairs() -> Vec<Pair> {
    pairs_in(LOCAL_MACHINE, SETTINGS, PORTS)
}

fn find(side: &str) -> Option<Pair> {
    pairs().into_iter().find(|p| p.side == side)
}

pub(crate) fn known() -> Vec<manage::Known> {
    let open = open().clone();
    let known = |p: Pair| manage::Known { instance: format!("{INSTANCE}{}", p.side), com: p.com, owner: String::new(), present: open.contains(&p.side) };
    pairs().into_iter().map(known).collect()
}

/// Những đầu mà tiến trình này đang giữ.
static OPEN: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

fn open() -> std::sync::MutexGuard<'static, BTreeSet<String>> {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Held(String);

impl Held {
    fn new(side: String) -> Self {
        open().insert(side.clone());
        Self(side)
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        open().remove(&self.0);
    }
}

/// Đầu của FrameLab không cần đúng thông số của phần mềm: com0com chuyển nguyên byte.
fn own_end(cfg: &Serial) -> Serial {
    let baud = if cfg.simulate_baud { cfg.baud } else { FAST };
    Serial { baud, data_bits: 8, parity: Parity::None, stop_bits: 1, flow_control: FlowControl::None, ..cfg.clone() }
}

/// Mở cặp cổng của `owner`. Trả về số COM mà phần mềm phải mở.
pub(crate) async fn start(owner: &str, cfg: &Serial, hub: Hub) -> io::Result<(String, JoinHandle<()>)> {
    let side = vport::serial_of(owner);
    let wanted = side.clone();
    let pair = tokio::task::spawn_blocking(move || find(&wanted)).await.map_err(io::Error::other)?;
    let Some(pair) = pair else {
        return Err(io::Error::new(io::ErrorKind::NotFound, tr!(
            "chưa có cổng com0com cho “{owner}”. Mở trang “Cổng ảo” và bấm “Tạo cổng”",
            "there is no com0com port for “{owner}” yet. Open the “Virtual ports” page and click “Create port”",
            "“{owner}”还没有 com0com 端口。请打开“虚拟串口”页并点击“创建端口”"
        )));
    };
    let (cfg, com) = (own_end(cfg), pair.com.clone());
    let task = tokio::spawn(async move {
        let _held = Held::new(side.clone());
        serial::run(PortRef::Name(side), Some(pair.com), cfg, hub).await;
    });
    Ok((com, task))
}

/// Chạy `setupc.exe`. Mã trả về của nó không đủ tin, nên bên gọi luôn kiểm tra lại kết quả.
fn setup(args: &[&str]) -> Result<(), Refusal> {
    use std::os::windows::process::CommandExt;
    let exe = setup_program().ok_or(Refusal::NoCom0com)?;
    let dir = exe.parent().ok_or(Refusal::NoCom0com)?;
    // Nó tìm các file .inf ở thư mục hiện tại.
    let run = Command::new(&exe).current_dir(dir).args(["--silent", "--wait", "30"]).args(args).creation_flags(0x0800_0000).status();
    run.map(drop).map_err(|_| Refusal::Failed)
}

fn wait<T>(mut f: impl FnMut() -> Option<T>) -> Option<T> {
    (0..50).find_map(|i| {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(200));
        }
        f()
    })
}

/// Hai bên đều bỏ dữ liệu khi bên kia không đọc, như dây thật; nếu không, phần mềm sẽ treo khi gửi
/// lúc thiết bị giả lập chưa chạy.
fn install_args(side: &str) -> [String; 3] {
    const WIRE: &str = "EmuBR=yes,EmuOverrun=yes";
    ["install".into(), format!("PortName={side},{WIRE}"), format!("PortName=COM#,{WIRE}")]
}

/// Tạo cặp cổng; Windows chọn số COM. Cần quyền quản trị.
pub(crate) fn create(side: &str) -> Result<(), Refusal> {
    if !ours(side) {
        return Err(Refusal::NotOurs);
    }
    if !chosen() {
        return Err(Refusal::NoCom0com);
    }
    let ready = || match failure() {
        Some(_) => Err(Refusal::Blocked),
        None => Ok(()),
    };
    // Driver đang bị chặn thì tạo thêm chỉ để lại cặp cổng thừa.
    ready()?;
    if find(side).is_some() {
        return Ok(());
    }
    let args = install_args(side);
    setup(&args.each_ref().map(String::as_str))?;
    let made = wait(|| find(side)).ok_or(Refusal::Failed);
    ready().and(made.map(drop))
}

/// Có chương trình nào đang mở một trong hai đầu không.
fn in_use(pair: &Pair) -> bool {
    [&pair.side, &pair.com].iter().any(|name| {
        let opened = std::fs::File::options().read(true).write(true).open(format!(r"\\.\{name}"));
        opened.is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied)
    })
}

fn idle(side: &str) -> Result<Pair, Refusal> {
    let pair = find(side).ok_or(Refusal::NotOurs)?;
    if in_use(&pair) { Err(Refusal::InUse) } else { Ok(pair) }
}

/// Số `to` đã được bên gọi kiểm tra là hợp lệ. Cần quyền quản trị.
pub(crate) fn renumber(side: &str, to: u16) -> Result<(), Refusal> {
    let pair = idle(side)?;
    let com = format!("COM{to}");
    if pair.com == com {
        return Ok(());
    }
    if manage::taken().map_err(|_| Refusal::Failed)?.contains_key(&to) {
        return Err(Refusal::Taken);
    }
    setup(&["change", &format!("CNCB{}", pair.number), &format!("RealPortName={com}")])?;
    wait(|| find(side).filter(|p| p.com == com)).map(drop).ok_or(Refusal::Failed)
}

/// Cần quyền quản trị.
pub(crate) fn forget(side: &str) -> Result<(), Refusal> {
    let pair = idle(side)?;
    setup(&["remove", &pair.number.to_string()])?;
    wait(|| find(side).is_none().then_some(())).ok_or(Refusal::Failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_registry::CURRENT_USER;

    #[test]
    fn names_fit_com0com_and_belong_to_framelab() {
        let side = vport::serial_of("Newland EM27");
        assert!(ours(&side) && side.len() == 12);
        assert_eq!(side_of(&instance_of("Newland EM27")), Some(&side[..]));
        for other in ["CNCA0", "COM5", "FL", "FL0DFDEFBC1", "FL0DFDEFBC1G", "FL0DFDEFBC11,X", ""] {
            assert!(!ours(other), "{other}");
            assert_eq!(side_of(&format!("{INSTANCE}{other}")), None);
            assert_eq!(create(other), Err(Refusal::NotOurs));
        }
        assert_eq!(side_of(r"USB\VID_1209&PID_0001\FL0DFDEFBC11"), None);
        assert_eq!(forget("FL0000000000"), Err(Refusal::NotOurs));
        assert_eq!(renumber("FL0000000000", 200), Err(Refusal::NotOurs));
    }

    #[test]
    fn finds_only_live_pairs_made_by_framelab() {
        let path = format!(r"Software\FrameLabTest{}", std::process::id());
        let root = CURRENT_USER.options().read().write().create().volatile().open(&path).unwrap();
        let put = |key: &str, value: &str| {
            root.options().read().write().create().volatile().open(key).unwrap().set_string("PortName", value).unwrap();
        };
        put(r"P\CNCA0", "CNCA0"); // cặp của người dùng
        put(r"P\CNCB0", "COM#");
        put(r"E\CNCB0\Device Parameters", "COM7");
        put(r"P\CNCA3", "FL0DFDEFBC11");
        put(r"P\CNCB3", "COM#");
        put(r"E\CNCB3\Device Parameters", "COM20");
        put(r"P\CNCA4", "FL0DFDEFBC12"); // đã xoá, chỉ còn thiết đặt
        let found = pairs_in(&root, "P", "E");
        let none = pairs_in(&root, "KHONG-CO", "E");
        CURRENT_USER.remove_tree(&path).unwrap();
        assert_eq!(found, [Pair { number: 3, side: "FL0DFDEFBC11".into(), com: "COM20".into() }]);
        assert_eq!(none, []);
    }

    #[test]
    fn command_line_has_no_spaces_or_quotes() {
        // setupc tự cắt dòng lệnh theo dấu cách.
        let args = install_args("FL0DFDEFBC11");
        assert_eq!(args[1], "PortName=FL0DFDEFBC11,EmuBR=yes,EmuOverrun=yes");
        assert_eq!(args[2], "PortName=COM#,EmuBR=yes,EmuOverrun=yes");
        assert!(args.iter().all(|a| !a.contains([' ', '"']) && a.len() < 200));
    }

    #[test]
    fn explains_versions_and_failures() {
        assert!(outdated("2.2.2.0") && !outdated("3.0.0.0") && !outdated("?"));
        assert!(problem(52).contains("Secure Boot") && problem(10).contains("10"));
    }

    #[test]
    fn own_end_is_fast_unless_slow_transfer_is_wanted() {
        let mut cfg = Serial::new("virtual", 9600);
        assert_eq!(own_end(&cfg).baud, FAST);
        cfg.simulate_baud = true;
        cfg.data_bits = 7;
        assert_eq!((own_end(&cfg).baud, own_end(&cfg).data_bits), (9600, 8));
    }

    #[test]
    fn a_held_side_is_shown_as_plugged_in_until_released() {
        let held = Held::new("FL00000000AA".into());
        assert!(open().contains("FL00000000AA"));
        drop(held);
        assert!(!open().contains("FL00000000AA"));
    }
}
