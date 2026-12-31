//! `framelab`: kiểm tra và chạy project không cần giao diện.

use framelab_core::config::{Bridge, Parity, PortRef, Remote, Rfc2217, Serial, Transport};
use framelab_core::{LogEvent, Project, load, one_line};
use framelab_io::remote::client::{Client, Machine, install};
use framelab_io::remote::{Invite, data_dir, describe};
use framelab_io::{Command, LogSink, Running, RunningBridge, learn, ports, read_capture, start, start_bridge};
use std::io;
use std::io::{BufRead, Write};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

const USAGE: &str = "Cách dùng:
  framelab check <project.json>   kiểm tra file, liệt kê mọi lỗi
  framelab run <project.json>     chạy các thiết bị và cầu nối trong file
  framelab ports                  liệt kê cổng COM
  framelab bridge <đầu a> <đầu b> [file ghi lưu lượng]
      mỗi đầu là một trong:
        virtual                   cổng COM ảo mới (cần usbip-win2)
        COM3  COM3@115200         cổng có sẵn, mặc định 9600 8N1
        usb:1EAB:1D06             cổng có sẵn, tìm theo VID:PID[:số seri]
        listen:127.0.0.1:9000     TCP server
        tcp:192.168.1.5:9000      TCP client
        rfc2217:192.168.1.5:4000[@115200]
                                  cổng COM ở máy khác qua hub4com, ser2net (không mã hoá)
        remote:<máy>/<thiết bị>   thiết bị ở máy khác qua framelab-agent
  framelab learn <bản ghi.jsonl> <project.json>
                                  tạo thiết bị giả lập từ lưu lượng đã ghi
  framelab pair <mã mời>          ghép nối với máy chạy framelab-agent
  framelab machines               các máy đã ghép nối và thiết bị của chúng
  framelab forget <máy>           bỏ một máy đã ghép nối
      thêm --relay-only sau framelab để không đi trực tiếp

Khi đang chạy:
  press <nút>         bấm nút của thiết bị
  set <biến> <giá trị>
  status              trạng thái, kết nối, biến, nút
  device <số>         chọn thiết bị hoặc cầu nối để điều khiển
  unplug [a|b]        rút cáp; với cầu nối thì chọn đầu
  plug [a|b]          cắm lại
  ask a|b, give a|b   xin hoặc giao quyền điều khiển thiết bị ở máy khác
  restart             tắt rồi bật lại thiết bị
  quit";

#[tokio::main]
async fn main() -> ExitCode {
    framelab_io::system::guard();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut args: Vec<&str> = args.iter().map(String::as_str).collect();
    let relay_only = args.first() == Some(&"--relay-only");
    if relay_only {
        args.remove(0);
    }
    let remote = async || {
        let client = Arc::new(Client::open(&data_dir("cli")).map_err(|e| e.to_string())?);
        client.set_relay_only(relay_only).await.map_err(|e| e.to_string())?;
        install(client.clone());
        Ok::<_, String>(client)
    };
    let result = match args[..] {
        ["pair", code] => match remote().await {
            Ok(c) => pair(&c, code).await,
            Err(e) => Err(e),
        },
        ["machines"] => match remote().await {
            Ok(c) => list_machines(&c).await,
            Err(e) => Err(e),
        },
        ["forget", name] => match remote().await {
            Ok(c) => find(&c, name).and_then(|m| c.forget(&m.id).map_err(|e| e.to_string())),
            Err(e) => Err(e),
        },
        ["ports"] => list_ports(),
        ["learn", from, to] => learn_file(from, to),
        ["bridge", a, b, ref file @ ..] if file.len() <= 1 => {
            let client = if [a, b].iter().any(|s| s.starts_with("remote:")) { remote().await.map(Some) } else { Ok(None) };
            match client.and_then(|c| quick_bridge(a, b, file.first(), c.as_deref())) {
                Ok(project) => run(project).await,
                Err(e) => Err(e),
            }
        }
        ["check", path] => read(path).map(|project| {
            for b in &project.bridges {
                println!("OK  cầu nối {}", b.name);
            }
            for d in &project.devices {
                println!(
                    "OK  {}: {} bản tin, {} trạng thái, nút: {}",
                    d.name,
                    d.messages.len(),
                    d.flow.states.len(),
                    list(&d.buttons())
                );
            }
        }),
        ["run", path] => match read(path) {
            Ok(project) => {
                let ends = project.devices.iter().map(|d| &d.transport).chain(project.bridges.iter().flat_map(|b| [&b.a, &b.b]));
                let needs_remote = ends.into_iter().any(|t| matches!(t, Transport::Remote(_)));
                match if needs_remote { remote().await.map(|_| ()) } else { Ok(()) } {
                    Ok(()) => run(project).await,
                    Err(e) => Err(e),
                }
            }
            Err(e) => Err(e),
        },
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn read(path: &str) -> Result<Project, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Không đọc được {path}: {e}"))?;
    load(&text).map_err(|errors| format!("{path} có {} lỗi:\n  {}", errors.len(), errors.join("\n  ")))
}

fn list(items: &[&str]) -> String {
    if items.is_empty() { "không có".into() } else { items.join(", ") }
}

fn list_ports() -> Result<(), String> {
    let ports = ports::list().map_err(|e| format!("Không liệt kê được cổng: {e}"))?;
    if ports.is_empty() {
        println!("Không có cổng COM nào");
    }
    for p in ports {
        let id = p.usb.map(|u| u.reference()).unwrap_or_default();
        println!("{:<7} {:<32} {}", p.name, id, p.description);
    }
    Ok(())
}

fn learn_file(from: &str, to: &str) -> Result<(), String> {
    if std::path::Path::new(to).exists() {
        return Err(format!("{to} đã có, không ghi đè"));
    }
    let text = std::fs::read_to_string(from).map_err(|e| format!("Không đọc được {from}: {e}"))?;
    let learned = learn(&read_capture(&text)?)?;
    let project = format!(r#"{{ "schemaVersion": 1, "devices": [{:#}] }}"#, learned.device);
    std::fs::write(to, project).map_err(|e| format!("Không ghi được {to}: {e}"))?;
    learned.notes.iter().for_each(|n| println!("{n}"));
    println!("Đã tạo {to}");
    Ok(())
}

async fn pair(client: &Client, code: &str) -> Result<(), String> {
    let invite = Invite::decode(code)?;
    println!("Máy {} mời dùng: {}", invite.name, describe(&invite.devices));
    let mut password = String::new();
    if invite.password {
        println!("Mật khẩu do người chia sẻ đặt:");
        std::io::stdin().read_line(&mut password).map_err(|e| e.to_string())?;
    } else {
        println!("Khoá của máy này: {}. Người ở máy kia cần thấy đúng khoá đó trước khi đồng ý.", client.key());
    }
    let m = client.pair(code, Some(&password), || println!("Đang chờ người ở máy kia đồng ý...")).await?;
    client.close().await;
    println!("Đã ghép nối. Dùng làm đầu nối:");
    for d in m.devices.keys() {
        let setup = m.setups.get(d).map(|s| format!("   ({s})")).unwrap_or_default();
        println!("  \"remote:{}/{d}\"{setup}", m.name);
    }
    Ok(())
}

async fn list_machines(client: &Client) -> Result<(), String> {
    for m in client.machines() {
        let (devices, note) = match client.refresh(&m.id).await {
            Ok(m) => (m.devices, "đang bật".into()),
            Err(e) => (m.devices, e),
        };
        println!("{}  ({}…)  {}  [{note}]", m.name, &m.id[..10], describe(&devices));
    }
    client.close().await;
    Ok(())
}

/// Tìm máy theo tên hoặc phần đầu của khoá.
fn find(client: &Client, name: &str) -> Result<Machine, String> {
    let mut found: Vec<_> = client.machines().into_iter().filter(|m| m.name == name || (name.len() >= 6 && m.id.starts_with(name))).collect();
    match found.len() {
        0 => Err(format!("Chưa ghép nối với máy '{name}'")),
        1 => Ok(found.remove(0)),
        n => Err(format!("Có {n} máy tên '{name}', dùng phần đầu của khoá")),
    }
}

fn quick_bridge(a: &str, b: &str, file: Option<&&str>, client: Option<&Client>) -> Result<Project, String> {
    let end = |s: &str| {
        let t = if let Some(listen) = s.strip_prefix("listen:") {
            Transport::TcpServer { listen: listen.into() }
        } else if let Some(connect) = s.strip_prefix("tcp:") {
            Transport::TcpClient { connect: connect.into(), reconnect_ms: 1000 }
        } else if let Some((machine, device)) = s.strip_prefix("remote:").and_then(|r| r.rsplit_once('/')) {
            let machine = find(client.ok_or("chưa mở phần kết nối từ xa")?, machine)?.id;
            Transport::Remote(Remote { machine, device: device.into(), view: false, reconnect_ms: 1000 })
        } else if let Some(rest) = s.strip_prefix("rfc2217:") {
            let (connect, baud) = rest.rsplit_once('@').unwrap_or((rest, "9600"));
            let baud = baud.parse().map_err(|_| format!("{s}: baud '{baud}' không hợp lệ"))?;
            Transport::Rfc2217(Rfc2217 {
                connect: connect.into(),
                baud,
                data_bits: 8,
                parity: Parity::None,
                stop_bits: 1,
                dtr: true,
                rts: true,
                reconnect_ms: 1000,
            })
        } else {
            let (port, baud) = s.rsplit_once('@').unwrap_or((s, "9600"));
            let baud = baud.parse().map_err(|_| format!("{s}: baud '{baud}' không hợp lệ"))?;
            let serial = Serial::new(port, baud);
            if let Ok(PortRef::Name(n)) = serial.port_ref()
                && !n.to_ascii_uppercase().starts_with("COM")
            {
                return Err(format!("Không hiểu đầu nối '{s}'\n\n{USAGE}"));
            }
            Transport::Serial(serial)
        };
        t.validate().map_err(|e| format!("{s}: {e}"))?;
        Ok::<_, String>(t)
    };
    let record = file.map(|f| f.to_string());
    let (mut a, mut b) = (end(a)?, end(b)?);
    // Cổng ảo nối tới thiết bị ở máy khác thì theo cấu hình của máy đó.
    let (far_a, far_b) = (b.clone(), a.clone());
    for (port, far) in [(&mut a, far_a), (&mut b, far_b)] {
        if let (Transport::Serial(s), Transport::Remote(r), Some(c)) = (port, &far, client)
            && s.port_ref() == Ok(PortRef::Virtual)
            && let Some(setup) = c.setup(r)
        {
            setup.apply(s);
        }
    }
    Ok(Project { devices: vec![], bridges: vec![Bridge { name: "Cầu nối".into(), a, b, extra: vec![], record }] })
}

struct Active {
    name: String,
    kind: Kind,
}

enum Kind {
    Device { buttons: Vec<String>, running: Running },
    Bridge(Box<RunningBridge>),
}

async fn run(project: Project) -> Result<(), String> {
    let mut active = Vec::new();
    for d in project.devices {
        let (sink, log) = LogSink::new(1024);
        let (name, buttons) = (d.name.clone(), d.buttons().iter().map(|b| b.to_string()).collect());
        print_log(name.clone(), sink.clone(), log);
        let running = start(d, sink).await.map_err(|e| format!("{name}: {e}"))?;
        println!("[{}] {name}: {}", active.len() + 1, running.address);
        active.push(Active { name, kind: Kind::Device { buttons, running } });
    }
    for b in project.bridges {
        let (sink, log) = LogSink::new(1024);
        print_log(b.name.clone(), sink.clone(), log);
        let running = start_bridge(&b, sink).await.map_err(|e| format!("{}: {e}", b.name))?;
        let ends: Vec<_> = running.status().iter().map(|s| format!("{} {}", s.name, s.address)).collect();
        println!("[{}] {}: {}", active.len() + 1, b.name, ends.join(" <-> "));
        active.push(Active { name: b.name, kind: Kind::Bridge(Box::new(running)) });
    }

    let (tx, mut lines) = mpsc::channel(16);
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if tx.blocking_send(line).is_err() {
                return;
            }
        }
    });
    let mut selected = 0;
    let mut keyboard = true;
    loop {
        let line = tokio::select! {
            line = lines.recv(), if keyboard => line,
            _ = tokio::signal::ctrl_c() => break,
        };
        // Không có bàn phím (chạy nền): tiếp tục phục vụ.
        let Some(line) = line else {
            keyboard = false;
            continue;
        };
        let (cmd, arg) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        let arg = arg.trim();
        match cmd {
            "" => continue,
            "quit" => break,
            "device" => {
                match arg.parse::<usize>() {
                    Ok(n) if (1..=active.len()).contains(&n) => {
                        selected = n - 1;
                        println!("Đang điều khiển {}", active[selected].name);
                    }
                    _ => println!("Chọn từ 1 đến {}", active.len()),
                }
                continue;
            }
            _ => {}
        }
        let device = &mut active[selected];
        let (buttons, running) = match &mut device.kind {
            Kind::Device { buttons, running } => (buttons, running),
            Kind::Bridge(b) => {
                control_bridge(selected, &device.name, b, cmd, arg).await;
                continue;
            }
        };
        let send = |c| running.commands.send(c);
        let sent = match cmd {
            "unplug" | "plug" => {
                let (tx, rx) = oneshot::channel();
                let sent = send(if cmd == "plug" { Command::Plug(tx) } else { Command::Unplug(tx) }).await;
                if let Ok(r) = rx.await {
                    report_plug(cmd, r);
                }
                sent
            }
            "press" => send(Command::Button(arg.into())).await,
            "set" => {
                let (name, value) = arg.split_once(' ').unwrap_or((arg, ""));
                send(Command::SetVariable(name.into(), value.into())).await
            }
            "restart" => send(Command::Restart).await,
            "status" => {
                show_status(selected, &device.name, buttons, running).await;
                continue;
            }
            _ => {
                println!("{USAGE}");
                continue;
            }
        };
        if sent.is_err() {
            return Err(format!("{} đã dừng", device.name));
        }
    }
    for a in active {
        match a.kind {
            Kind::Device { running, .. } => running.stop().await,
            Kind::Bridge(b) => b.stop().await,
        }
    }
    // Luồng đọc bàn phím còn đang chờ, nên không đợi nó.
    std::process::exit(0)
}

fn report_plug(cmd: &str, r: io::Result<()>) {
    match r {
        Ok(()) => println!("{}", if cmd == "plug" { "Đã cắm lại" } else { "Đã rút" }),
        Err(e) => println!("Không thực hiện được: {e}"),
    }
}

async fn control_bridge(index: usize, name: &str, bridge: &mut RunningBridge, cmd: &str, arg: &str) {
    let side = bridge.end(arg);
    match (cmd, side) {
        ("status", _) => {
            println!("[{}] {name}", index + 1);
            for s in bridge.status() {
                let open = if s.connections.is_empty() { "chưa có".into() } else { s.connections.join(", ") };
                println!("    {} {}: kết nối {open}; đã nhận {} byte, bỏ {} byte", s.name, s.address, s.bytes, s.lost + s.missed);
                if let Some(r) = s.remote.filter(|r| r.connected) {
                    let path = match r.direct {
                        Some(true) => "trực tiếp",
                        Some(false) => "qua relay",
                        None => "?",
                    };
                    let role = if r.control { "đang điều khiển" } else { "chỉ xem" };
                    let controller = r.controller.unwrap_or("chưa ai".into());
                    println!("      {}: {path}, {:.1} ms, {role}; điều khiển: {controller}; đang xin: {}", r.machine, r.latency_ms.unwrap_or(0.0), r.asking.join(", "));
                }
            }
        }
        ("unplug", Some(i)) => report_plug(cmd, bridge.unplug(i).await),
        ("plug", Some(i)) => report_plug(cmd, bridge.plug(i).await),
        ("ask" | "give", Some(i)) => {
            if let Err(e) = bridge.remote_control(i, cmd == "ask") {
                println!("Không thực hiện được: {e}");
            }
        }
        _ => println!("Với cầu nối, dùng: status | unplug a|b|<tên> | plug a|b|<tên> | ask a|b | give a|b | device <số> | quit"),
    }
}

async fn show_status(index: usize, name: &str, buttons: &[String], running: &Running) {
    let (tx, rx) = oneshot::channel();
    if running.commands.send(Command::Status(tx)).await.is_err() {
        return;
    }
    let Ok(s) = rx.await else { return };
    println!("[{}] {}: {} kết nối", index + 1, name, s.connections);
    for (who, state) in s.states {
        println!("    trạng thái ({}): {}", one_line(&who), one_line(&state));
    }
    for (name, value) in s.variables {
        println!("    {name} = {}", one_line(&value.to_string()));
    }
    println!("    nút: {}", list(&buttons.iter().map(String::as_str).collect::<Vec<_>>()));
}

/// In log ở luồng riêng, để màn hình chậm không ảnh hưởng tới thiết bị.
fn print_log(
    name: String,
    sink: LogSink,
    mut log: mpsc::Receiver<(Duration, LogEvent)>,
) {
    std::thread::spawn(move || {
        while let Some((at, e)) = log.blocking_recv() {
            // Dòng này dành cho sơ đồ trên giao diện.
            if matches!(e, LogEvent::Fired { .. }) {
                continue;
            }
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{:9.3} [{name}] {e}", at.as_secs_f64());
            let dropped = sink.take_dropped();
            if dropped > 0 {
                let _ = writeln!(out, "          ... bỏ {dropped} dòng log vì in không kịp");
            }
        }
    });
}
