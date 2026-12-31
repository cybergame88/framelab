//! `framelab-agent`: chạy ở máy có thiết bị thật, cho máy khác dùng thiết bị đó từ xa.

use framelab_core::{lang, tr, ts};
use framelab_io::remote::agent::{Agent, Config, Trusted, offline_revoke, offline_trusted};
use framelab_io::remote::qr::Qr;
use framelab_io::remote::{Access, Rights, data_dir, describe};
use framelab_io::usbipd::{Usbipd, has_virtualbox};
use framelab_io::{LogSink, ports};
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;
use tokio::sync::mpsc;

fn usage() -> String {
    tr!(
        "Cách dùng: framelab-agent [--lang vi|en|zh] [--config <file>] <lệnh>
  init              tạo file cấu hình mẫu (chưa chia sẻ gì)
  ports             liệt kê cổng COM để điền vào cấu hình
  usb               liệt kê thiết bị USB chia sẻ được qua usbipd-win
  run               bắt đầu chia sẻ
  trusted           các máy đang được tin
  revoke <số>       thu hồi quyền của một máy
File cấu hình mặc định: {}

{}",
        "Usage: framelab-agent [--lang vi|en|zh] [--config <file>] <command>
  init              create a sample configuration file (shares nothing yet)
  ports             list COM ports to put into the configuration
  usb               list USB devices that usbipd-win can share
  run               start sharing
  trusted           machines that are trusted
  revoke <number>   revoke a machine's access
Default configuration file: {}

{}",
        "用法：framelab-agent [--lang vi|en|zh] [--config <文件>] <命令>
  init              创建示例配置文件（尚不共享任何设备）
  ports             列出可填入配置的串口
  usb               列出可通过 usbipd-win 共享的 USB 设备
  run               开始共享
  trusted           受信任的机器
  revoke <编号>     撤销某台机器的权限
默认配置文件：{}

{}",
        config_path(None).display(),
        console_help()
    )
}

fn console_help() -> &'static str {
    ts!(
        "Khi đang chạy:
  invite <thiết bị>[,<thiết bị>…] [control|view] [số phút|always]
                    tạo mã mời dùng một lần, mặc định: control, 10 phút; always: không hết hạn
  cancel            huỷ các mã mời chưa dùng
  yes <số>, no <số> trả lời yêu cầu ghép nối
  status            thiết bị, người đang dùng, relay
  trusted           các máy đang được tin
  revoke <số>       thu hồi quyền, cắt ngay phiên đang mở
  quit",
        "While running:
  invite <device>[,<device>…] [control|view] [minutes|always]
                    create a one-time invite code, default: control, 10 minutes; always: never expires
  cancel            cancel unused invite codes
  yes <no.>, no <no.>  answer a pairing request
  status            devices, current users, relay
  trusted           machines that are trusted
  revoke <number>   revoke access and close open sessions at once
  quit",
        "运行时：
  invite <设备>[,<设备>…] [control|view] [分钟|always]
                    创建一次性邀请码，默认：control，10 分钟；always：永不过期
  cancel            取消未使用的邀请码
  yes <编号>, no <编号>  回复配对请求
  status            设备、当前用户、中继
  trusted           受信任的机器
  revoke <编号>     撤销权限并立即断开会话
  quit"
    )
}

/// Mẫu không chia sẻ gì: thiết bị ví dụ nằm ở khoá mà người dùng phải tự chuyển vào `devices`.
const SAMPLE: &str = r#"{
  "name": "",
  "relay": "public",
  "devices": [],
  "usb": []
}
"#;

const EXAMPLE: &str = r#"  "devices": [
    { "name": "em27", "transport": { "type": "serial", "port": "usb:1EAB:1D06", "baud": 9600 } },
    { "name": "plc", "transport": { "type": "tcpClient", "connect": "192.168.1.5:502" }, "gapMs": 0 }
  ],
  "usb": [
    { "name": "token", "instance": "USB\\VID_096E&PID_0702\\6&1A2B3C&0&4" }
  ]"#;

fn config_path(given: Option<&str>) -> PathBuf {
    given.map(PathBuf::from).unwrap_or_else(|| data_dir("agent").join("agent.json"))
}

#[tokio::main]
async fn main() -> ExitCode {
    framelab_io::system::guard();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut config = None;
    while let [option @ ("--lang" | "--config"), value, ..] = args[..] {
        if option == "--lang" { lang::set(value) } else { config = Some(value) }
        args.drain(..2);
    }
    let path = config_path(config);
    let dir = data_dir("agent");
    let result = match args[..] {
        ["init"] => init(&path),
        ["ports"] => list_ports(),
        ["usb"] => list_usb().await,
        ["run"] => run(&dir, &path).await,
        ["trusted"] => offline_trusted(&dir).map(|t| show_trusted(&t)).map_err(|e| e.to_string()),
        ["revoke", n] => offline_trusted(&dir)
            .map_err(|e| e.to_string())
            .and_then(|t| nth(&t, n).cloned())
            .and_then(|t| offline_revoke(&dir, &t.id).map_err(|e| e.to_string()).map(|()| println!("{}", revoked(&t)))),
        _ => Err(usage()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn init(path: &Path) -> Result<(), String> {
    if path.exists() {
        return Err(tr!("{} đã có, không ghi đè", "{} already exists, not overwritten", "{} 已存在，未覆盖", path.display()));
    }
    let write = || {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(path, SAMPLE)
    };
    write().map_err(|e| format!("{}: {e}", path.display()))?;
    println!("{}", tr!("Đã tạo {}. Thêm thiết bị theo mẫu:", "Created {}. Add devices like this:", "已创建 {}。按以下示例添加设备：", path.display()));
    println!("{EXAMPLE}");
    Ok(())
}

fn list_ports() -> Result<(), String> {
    for p in ports::list().map_err(|e| e.to_string())? {
        let id = p.usb.map(|u| u.reference()).unwrap_or_default();
        println!("{:<7} {:<32} {}", p.name, id, p.description);
    }
    Ok(())
}

async fn list_usb() -> Result<(), String> {
    let devices = Usbipd::default().devices().await.map_err(|e| format!("{e}: https://github.com/dorssel/usbipd-win/releases"))?;
    for d in &devices {
        let state = if d.bound { ts!("chia sẻ được", "can be shared", "可共享") } else { ts!("chưa bind", "not bound", "未绑定") };
        let risk = if d.risk.is_some() { ts!("  CẨN THẬN: bàn phím, chuột, ổ đĩa hoặc mạng", "  CAREFUL: keyboard, mouse, disk or network", "  注意：键盘、鼠标、磁盘或网络") } else { "" };
        let parts = if d.parts.is_empty() { String::new() } else { format!(" ({})", d.parts.join(", ")) };
        println!("{:<6} {}  {}{parts}  [{state}]{risk}\n       \"instance\": {:?}", d.bus, d.id, d.label, d.instance);
    }
    println!("\n{}", ts!(
        "Trước khi chia sẻ, chạy một lần bằng quyền quản trị:
  usbipd bind --busid <busid>
  netsh advfirewall firewall add rule name=\"FrameLab usbipd 3240\" dir=in action=block protocol=TCP localport=3240
Lệnh thứ hai chặn cổng 3240: nếu không, máy khác trong mạng dùng được thiết bị mà không cần ghép nối.",
        "Before sharing, run once as administrator:
  usbipd bind --busid <busid>
  netsh advfirewall firewall add rule name=\"FrameLab usbipd 3240\" dir=in action=block protocol=TCP localport=3240
The second command blocks port 3240: otherwise other computers on the network can use the device without pairing.",
        "共享之前，请以管理员身份运行一次：
  usbipd bind --busid <busid>
  netsh advfirewall firewall add rule name=\"FrameLab usbipd 3240\" dir=in action=block protocol=TCP localport=3240
第二条命令用于阻止 3240 端口：否则网络中的其他电脑无需配对即可使用该设备。"
    ));
    if has_virtualbox() {
        println!("{}", ts!("Máy này có VirtualBox, dùng chung driver với usbipd-win: USB trong máy ảo có thể hỏng.", "VirtualBox is installed here and shares a driver with usbipd-win: USB in virtual machines may stop working.", "此电脑装有 VirtualBox，它与 usbipd-win 共用驱动：虚拟机中的 USB 可能失效。"));
    }
    Ok(())
}

fn nth<'a>(list: &'a [Trusted], n: &str) -> Result<&'a Trusted, String> {
    n.parse::<usize>()
        .ok()
        .and_then(|n| list.get(n.checked_sub(1)?))
        .ok_or_else(|| tr!("Chọn số từ 1 đến {}", "Choose a number from 1 to {}", "请选择 1 到 {} 之间的编号", list.len()))
}

fn revoked(t: &Trusted) -> String {
    tr!("Đã thu hồi quyền của {}", "Access of {} revoked", "已撤销 {} 的权限", t.name)
}

fn show_trusted(list: &[Trusted]) {
    if list.is_empty() {
        println!("{}", ts!("Chưa tin máy nào", "No trusted machines", "没有受信任的机器"));
    }
    for (i, t) in list.iter().enumerate() {
        println!("{:>3}  {}  ({}…)  {}", i + 1, t.name, &t.id[..10], describe(&t.devices));
    }
}

/// Thời hạn None là không giới hạn.
fn parse_invite(arg: &str) -> Result<(Rights, Option<Duration>), String> {
    let mut words: Vec<&str> = arg.split_whitespace().collect();
    let mut valid = Some(Duration::from_secs(600));
    if words.len() > 1 && words.last() == Some(&"always") {
        valid = None;
        words.pop();
    } else if words.len() > 1
        && let Some(m) = words.last().and_then(|w| w.parse::<u64>().ok())
    {
        valid = Some(Duration::from_secs(m.clamp(1, 7 * 24 * 60) * 60));
        words.pop();
    }
    let access = match words.last() {
        Some(&"view") => Access::View,
        _ => Access::Control,
    };
    if matches!(words.last(), Some(&("view" | "control"))) {
        words.pop();
    }
    let names = words.join(" ");
    let devices: Rights = names.split(',').map(str::trim).filter(|d| !d.is_empty()).map(|d| (d.into(), access)).collect();
    if devices.is_empty() { Err(console_help().into()) } else { Ok((devices, valid)) }
}

async fn run(dir: &Path, path: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}\n\n{}", path.display(), usage()))?;
    let config = Config::parse(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {e}", path.display()))?;
    if config.devices.is_empty() && config.usb.is_empty() {
        println!("{}", tr!("Chưa chia sẻ thiết bị nào. Thêm vào {} theo mẫu:\n{EXAMPLE}", "No device is shared yet. Add to {} like this:\n{EXAMPLE}", "尚未共享任何设备。按以下示例添加到 {}：\n{EXAMPLE}", path.display()));
    }
    if !config.usb.is_empty() && config.usbipd.exposed().is_some() {
        eprintln!("{}", ts!("CẨN THẬN: cổng 3240 của usbipd-win chưa được chặn, máy khác trong mạng có thể lấy thiết bị USB mà không cần ghép nối. Chạy `framelab-agent usb` để xem cách chặn, và bật tường lửa của Windows.", "CAREFUL: port 3240 of usbipd-win is not blocked, so other machines on the network may be able to take the USB devices without pairing. Run `framelab-agent usb` to see how to block it, and turn the Windows firewall on.", "注意：usbipd-win 的 3240 端口尚未阻止，网络中的其他机器可能无需配对即可使用 USB 设备。运行 `framelab-agent usb` 查看阻止方法，并开启 Windows 防火墙。"));
    }
    let (sink, log) = LogSink::new(1024);
    print_log(log);
    let agent = Agent::start(dir, config, sink).await.map_err(|e| e.to_string())?;
    show_status(&agent);
    println!("\n{}", console_help());

    let (tx, mut lines) = mpsc::channel(16);
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if tx.blocking_send(line).is_err() {
                return;
            }
        }
    });
    let mut keyboard = true;
    loop {
        let line = tokio::select! {
            line = lines.recv(), if keyboard => line,
            _ = tokio::signal::ctrl_c() => break,
        };
        // Không có bàn phím (chạy nền): các máy đã được tin vẫn dùng được.
        let Some(line) = line else {
            keyboard = false;
            continue;
        };
        let (cmd, arg) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        let arg = arg.trim();
        match cmd {
            "" => {}
            "quit" => break,
            "status" => show_status(&agent),
            "trusted" => show_trusted(&agent.trusted()),
            "cancel" => match agent.cancel_invites() {
                Ok(()) => println!("{}", ts!("Đã huỷ các mã mời chưa dùng", "Unused invite codes cancelled", "已取消未使用的邀请码")),
                Err(e) => println!("{e}"),
            },
            "invite" => match parse_invite(arg) {
                Err(e) => println!("{e}"),
                Ok((devices, valid)) => match agent.invite(devices.clone(), valid).await {
                    Err(e) => println!("{e}"),
                    Ok(code) => {
                        match valid.map(|v| v.as_secs() / 60) {
                            Some(minutes) => println!("{}", tr!("Mã mời cho {}, dùng một lần, hết hạn sau {minutes} phút:", "Invite code for {}, one use, expires in {minutes} minutes:", "{} 的邀请码，仅可使用一次，{minutes} 分钟后过期：", describe(&devices))),
                            None => println!("{}", tr!("Mã mời cho {}, dùng một lần, không hết hạn (huỷ bằng lệnh cancel):", "Invite code for {}, one use, never expires (cancel it with the cancel command):", "{} 的邀请码，仅可使用一次，永不过期（可用 cancel 命令取消）：", describe(&devices))),
                        }
                        println!("\n{code}\n");
                        show_qr(&code);
                    }
                },
            },
            "yes" | "no" => {
                let pending = agent.status().pending;
                // Chỉ có một yêu cầu thì không cần gõ số.
                let no = arg.parse().ok().or(match &pending[..] {
                    [one] if arg.is_empty() => Some(one.no),
                    _ => None,
                });
                if !no.is_some_and(|n| agent.answer(n, cmd == "yes")) {
                    println!("{}", ts!("Không có yêu cầu này", "There is no such request", "没有此请求"));
                }
            }
            "revoke" => {
                let list = agent.trusted();
                match nth(&list, arg) {
                    Err(e) => println!("{e}"),
                    Ok(t) => match agent.revoke(&t.id) {
                        Ok(_) => println!("{}", revoked(t)),
                        Err(e) => println!("{e}"),
                    },
                }
            }
            _ => println!("{}", console_help()),
        }
    }
    agent.stop().await;
    // Luồng đọc bàn phím còn đang chờ, nên không đợi nó.
    std::process::exit(0)
}

/// Mã QR để quét bằng điện thoại hoặc camera của máy kia. Dòng bị gập thì mã hỏng, nên chỉ vẽ khi đủ rộng.
fn show_qr(code: &str) {
    let Some(qr) = Qr::new(code) else { return };
    if !std::io::stdout().is_terminal() {
        return;
    }
    match terminal_size::terminal_size() {
        Some((w, _)) if usize::from(w.0) > qr.size => println!("{}", qr.terminal()),
        _ => println!("{}", tr!("(Muốn hiện mã QR: nới cửa sổ rộng hơn {} cột rồi tạo lại mã.)", "(To show a QR code: make the window wider than {} columns and create the code again.)", "（要显示二维码：请将窗口加宽到 {} 列以上，然后重新创建邀请码。）", qr.size)),
    }
}

fn show_status(agent: &Agent) {
    let s = agent.status();
    println!("{}", tr!("Máy {} (khoá {})", "Machine {} (key {})", "机器 {}（密钥 {}）", s.name, s.key));
    let relay = match s.relay_connected {
        None => ts!("không dùng, chỉ trong mạng LAN", "not used, LAN only", "未使用，仅限局域网"),
        Some(true) => ts!("đã kết nối", "connected", "已连接"),
        Some(false) => ts!("chưa kết nối", "not connected", "未连接"),
    };
    println!("  relay: {relay}");
    for d in s.devices {
        let open = if d.open { ts!("đang mở", "open", "已打开") } else { ts!("đang đóng", "closed", "已关闭") };
        let users = if d.users.is_empty() { "-".into() } else { d.users.join(", ") };
        let controller = d.controller.unwrap_or("-".into());
        println!("  {}: {}", d.name, tr!("{open}; đang dùng: {users}; điều khiển: {controller}", "{open}; users: {users}; in control: {controller}", "{open}；使用者：{users}；控制者：{controller}"));
    }
    for p in s.pending {
        println!("  {}", tr!("Yêu cầu {}: {} (khoá {}) xin {}. Gõ yes {} hoặc no {}", "Request {}: {} (key {}) asks for {}. Type yes {} or no {}", "请求 {}：{}（密钥 {}）请求 {}。输入 yes {} 或 no {}", p.no, p.name, p.key, describe(&p.devices), p.no, p.no));
    }
}

fn print_log(mut log: mpsc::Receiver<(Duration, framelab_core::LogEvent)>) {
    std::thread::spawn(move || {
        while let Some((at, e)) = log.blocking_recv() {
            let _ = writeln!(std::io::stdout().lock(), "{:9.3} {e}", at.as_secs_f64());
        }
    });
}
