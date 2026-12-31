#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Cầu nối giữa giao diện và engine. Giao diện giữ file project dưới dạng JSON; phía này kiểm tra,
//! chạy và báo lại log cùng trạng thái.

mod about;
mod admin;
mod records;
mod remote;
mod runtime;
mod shell;
mod update;
mod webview;

use framelab_core::{tr, ts};
use framelab_core::preview::{self, Decoded};
use framelab_core::value::{hex, parse_hex};
use framelab_core::{Engine, Fault, load};
use framelab_io::remote::Access;
use framelab_io::remote::client::Machine;
use framelab_io::remote::qr::{self, Qr};
use framelab_io::firewall::Exposed;
use framelab_io::usbipd::{UsbDevice, Usbipd, has_virtualbox};
use framelab_io::{Command, manage, ports};
use remote::Remote;
use runtime::{Item, Runtime};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, RunEvent, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::oneshot;

type Result<T> = std::result::Result<T, String>;

#[derive(Default)]
struct Project(Mutex<Option<PathBuf>>);

#[derive(Serialize)]
struct Opened {
    path: String,
    text: String,
    /// Chạy ngay mọi thứ trong project.
    run: bool,
}

/// Đường dẫn tương đối trong project (file ghi lưu lượng) tính từ thư mục chứa nó.
fn use_path(project: &Project, window: &WebviewWindow, path: &Path) {
    if let Some(dir) = path.parent().filter(|d| d.is_dir()) {
        let _ = std::env::set_current_dir(dir);
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let _ = window.set_title(&format!("{name} - FrameLab"));
    *project.0.lock().unwrap() = Some(path.into());
}

fn read(path: &Path) -> Result<Opened> {
    let text = std::fs::read_to_string(path).map_err(|e| tr!("Không đọc được {}: {e}", "Could not read {}: {e}", "无法读取 {}：{e}", path.display()))?;
    Ok(Opened { path: path.display().to_string(), text: text.trim_start_matches('\u{feff}').into(), run: false })
}

/// Hộp thoại chọn file; None khi người dùng bỏ qua.
async fn pick(window: &WebviewWindow, save_as: Option<&str>, kind: (&str, &str)) -> Option<PathBuf> {
    let (tx, rx) = oneshot::channel();
    let dialog = window.dialog().file().set_parent(window).add_filter(kind.0, &[kind.1]);
    match save_as {
        Some(name) => dialog.set_file_name(name).save_file(move |p| _ = tx.send(p)),
        None => dialog.pick_file(move |p| _ = tx.send(p)),
    }
    rx.await.ok().flatten()?.into_path().ok()
}

/// Ngôn ngữ của lỗi, log và hộp thoại từ đây về sau.
#[tauri::command]
fn set_language(app: AppHandle, tray: State<Tray>, lang: String) {
    framelab_core::lang::set(&lang);
    if tray.0.load(Ordering::Relaxed) {
        let _ = shell::set_tray(&app, true);
    }
}

/// Biểu tượng ở khay có đang bật không.
#[derive(Default)]
struct Tray(AtomicBool);

#[tauri::command]
fn set_tray(app: AppHandle, tray: State<Tray>, on: bool) -> Result<()> {
    shell::set_tray(&app, on).map_err(|e| e.to_string())?;
    tray.0.store(on, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
fn hide_window(window: WebviewWindow) -> Result<()> {
    window.hide().map_err(|e| e.to_string())
}

#[tauri::command]
fn show_window(app: AppHandle) {
    shell::show(&app);
}

#[tauri::command]
fn autostart() -> Option<shell::Autostart> {
    shell::autostart()
}

/// Mở FrameLab khi đăng nhập Windows, và chạy luôn `project` nếu có.
#[tauri::command]
fn set_autostart(on: bool, project: Option<String>) -> Result<()> {
    shell::set_autostart(on, project.as_deref())
}

/// Đang nghe các lần mở sau.
struct Listening(tauri::async_runtime::JoinHandle<()>);

struct Start {
    project: Option<PathBuf>,
    /// Tự mở khi đăng nhập Windows; giao diện chỉ được chạy project một lần.
    run: AtomicBool,
}

/// Project truyền qua dòng lệnh, nếu có.
#[tauri::command]
fn startup(start: State<Start>, project: State<Project>, window: WebviewWindow) -> Result<Option<Opened>> {
    let Some(path) = &start.project else { return Ok(None) };
    let opened = read(path)?;
    use_path(&project, &window, path);
    Ok(Some(Opened { run: start.run.swap(false, Ordering::Relaxed), ..opened }))
}

/// Mở file mà một lần chạy FrameLab khác chuyển tới.
#[tauri::command]
fn open_path(project: State<Project>, window: WebviewWindow, path: PathBuf) -> Result<Opened> {
    let opened = read(&path)?;
    use_path(&project, &window, &path);
    Ok(opened)
}

#[tauri::command]
fn new_project(project: State<Project>, window: WebviewWindow) {
    *project.0.lock().unwrap() = None;
    let _ = window.set_title("FrameLab");
}

#[tauri::command]
async fn open_project(project: State<'_, Project>, window: WebviewWindow) -> Result<Option<Opened>> {
    let Some(path) = pick(&window, None, (ts!("Project FrameLab", "FrameLab project", "FrameLab 项目"), "json")).await else { return Ok(None) };
    let opened = read(&path)?;
    use_path(&project, &window, &path);
    Ok(Some(opened))
}

/// Trả về đường dẫn đã lưu; None khi người dùng bỏ qua.
#[tauri::command]
async fn save_project(
    project: State<'_, Project>,
    window: WebviewWindow,
    text: String,
    save_as: bool,
) -> Result<Option<String>> {
    let current = project.0.lock().unwrap().clone().filter(|_| !save_as);
    let path = match current {
        Some(p) => p,
        None => match pick(&window, Some("project.json"), (ts!("Project FrameLab", "FrameLab project", "FrameLab 项目"), "json")).await {
            Some(p) => p,
            None => return Ok(None),
        },
    };
    // Ghi ra file tạm rồi đổi tên, để mất điện giữa chừng không hỏng project.
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, text)
        .and_then(|()| std::fs::rename(&temp, &path))
        .map_err(|e| tr!("Không lưu được {}: {e}", "Could not save {}: {e}", "无法保存 {}：{e}", path.display()))?;
    use_path(&project, &window, &path);
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
async fn export_text(window: WebviewWindow, name: String, text: String) -> Result<bool> {
    let extension = name.rsplit('.').next().unwrap_or("txt").to_string();
    let Some(path) = pick(&window, Some(&name), ("File", &extension)).await else { return Ok(false) };
    std::fs::write(&path, text).map_err(|e| tr!("Không ghi được {}: {e}", "Could not write {}: {e}", "无法写入 {}：{e}", path.display()))?;
    Ok(true)
}

#[tauri::command]
async fn pick_capture(window: WebviewWindow) -> Option<String> {
    pick(&window, None, (ts!("Bản ghi lưu lượng", "Recording", "录制文件"), "jsonl")).await.map(|p| p.display().to_string())
}

/// Kho thiết bị. Bản kèm trong gói dùng khi không có mạng.
#[tauri::command]
async fn plugins() -> Result<framelab_io::plugins::Catalog> {
    framelab_io::plugins::catalog(&about::program_dir().join("plugins")).await
}

#[tauri::command]
async fn plugin(id: String) -> Result<String> {
    framelab_io::plugins::load(&about::program_dir().join("plugins"), &id).await
}

/// Danh sách lỗi; rỗng nghĩa là chạy được.
#[tauri::command]
fn check(text: String) -> Vec<String> {
    load(&text).err().unwrap_or_default()
}

#[derive(Serialize)]
struct PortInfo {
    name: String,
    description: String,
    driver: String,
    reference: Option<String>,
}

#[tauri::command]
async fn list_ports() -> Result<Vec<PortInfo>> {
    let list = tokio::task::spawn_blocking(ports::list).await.map_err(|e| e.to_string())?;
    Ok(list
        .map_err(|e| tr!("Không liệt kê được cổng COM: {e}", "Could not list COM ports: {e}", "无法列出串口：{e}"))?
        .into_iter()
        .map(|p| PortInfo { name: p.name, description: p.description, driver: p.driver, reference: p.usb.map(|u| u.reference()) })
        .collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VirtualPorts {
    ports: Vec<manage::Known>,
    /// Tên trong Windows của từng chủ được hỏi, theo thứ tự.
    instances: Vec<String>,
    /// Số COM đã có chủ.
    taken: BTreeMap<u16, String>,
    /// Cổng là cặp com0com: có mặt cả khi thiết bị không chạy, và tạo thì cần quyền quản trị.
    pairs: bool,
}

/// `owners`: tên và VID:PID của các cổng ảo trong project.
#[tauri::command]
async fn virtual_ports(owners: Vec<(String, Option<String>)>) -> Result<VirtualPorts> {
    let read = move || {
        let instances = owners.iter().map(|(o, id)| manage::instance_of(o, id.as_deref())).collect();
        Ok(VirtualPorts { ports: manage::known()?, instances, taken: manage::taken()?, pairs: manage::uses_com0com() })
    };
    let r: std::io::Result<_> = tokio::task::spawn_blocking(read).await.map_err(|e| e.to_string())?;
    r.map_err(|e| tr!("Không liệt kê được cổng COM: {e}", "Could not list COM ports: {e}", "无法列出串口：{e}"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DriverInfo {
    #[serde(flatten)]
    driver: manage::Driver,
    can_install: bool,
    /// Gói có driver dành cho Windows cũ và máy này cần nó: đã cài hay chưa.
    old: Option<bool>,
    /// Chỉ có ở Windows cũ, nơi cổng COM ảo dùng com0com.
    com0com: Option<manage::Com0com>,
    can_install_com0com: bool,
}

#[tauri::command]
async fn driver() -> DriverInfo {
    DriverInfo {
        driver: manage::driver().await,
        can_install: admin::can_install(),
        old: manage::old_tool().map(|_| manage::old_driver_installed()),
        com0com: manage::com0com(),
        can_install_com0com: admin::can_install_com0com(),
    }
}

fn handle(window: &WebviewWindow) -> isize {
    window.hwnd().map_or(0, |h| h.0 as isize)
}

/// Trả về true khi cần khởi động lại Windows.
#[tauri::command]
async fn install_driver(window: WebviewWindow) -> Result<bool> {
    admin::install_driver(handle(&window)).await
}

#[tauri::command]
async fn change_old_driver(window: WebviewWindow, install: bool) -> Result<()> {
    admin::change_old_driver(handle(&window), install).await
}

#[tauri::command]
async fn install_com0com(window: WebviewWindow) -> Result<()> {
    admin::install_com0com(handle(&window)).await
}

#[tauri::command]
async fn create_port(window: WebviewWindow, owner: String, usb_id: Option<String>) -> Result<String> {
    if manage::uses_com0com() {
        return admin::create_pair(handle(&window), &owner).await;
    }
    manage::reserve(&owner, usb_id).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn change_ports(window: WebviewWindow, renumber: Vec<(String, u16)>, forget: Vec<String>) -> Result<()> {
    admin::change_ports(handle(&window), renumber, forget).await
}

/// Đường dẫn đầy đủ của file ghi khi nó nằm ngoài thư mục project và người dùng chưa đồng ý.
#[tauri::command]
fn record_outside(project: State<Project>, record: String) -> Option<PathBuf> {
    let folder = project.0.lock().unwrap().as_ref()?.parent()?.to_path_buf();
    records::outside(&folder, &record).filter(|p| !records::allowed(p))
}

#[tauri::command]
fn allow_record(path: PathBuf) -> Result<()> {
    records::allow(&path).map_err(|e| e.to_string())
}

/// `item` là JSON của riêng một thiết bị hoặc cầu nối, nên lỗi ở mục khác không cản trở.
#[tauri::command]
async fn start_item(runtime: State<'_, Arc<Runtime>>, project: State<'_, Project>, kind: String, item: Json) -> Result<()> {
    if let Some(path) = item["record"].as_str().and_then(|r| record_outside(project, r.into())) {
        return Err(tr!("Chưa được phép ghi ra ngoài thư mục project: {}", "Recording outside the project folder has not been allowed: {}", "尚未允许录制到项目文件夹之外：{}", path.display()));
    }
    let mut project = json!({ "schemaVersion": 1 });
    project[if kind == "bridge" { "bridges" } else { "devices" }] = json!([item]);
    let mut project = load(&project.to_string()).map_err(|e| e.join("\n"))?;
    let item = match project.devices.pop() {
        Some(d) => Item::Device(Box::new(d)),
        None => Item::Bridge(Box::new(project.bridges.remove(0))),
    };
    runtime.start(item).await
}

#[tauri::command]
async fn stop_item(runtime: State<'_, Arc<Runtime>>, name: String) -> Result<()> {
    runtime.stop(&name).await;
    Ok(())
}

#[tauri::command]
async fn stop_all(runtime: State<'_, Arc<Runtime>>) -> Result<()> {
    runtime.stop_all().await;
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Control {
    Press { button: String },
    Set { variable: String, value: String },
    Send { message: String, with: Vec<(String, String)> },
    SendRaw { hex: String },
    Fault { fault: Option<Fault>, times: Option<u32> },
    Restart,
}

#[tauri::command]
async fn control(runtime: State<'_, Arc<Runtime>>, name: String, action: Control) -> Result<()> {
    let command = match action {
        Control::Press { button } => Command::Button(button),
        Control::Set { variable, value } => Command::SetVariable(variable, value),
        Control::Send { message, with } => Command::Send(message, with),
        Control::SendRaw { hex } => Command::SendRaw(parse_hex(&hex)?),
        Control::Fault { fault, times } => Command::Fault(fault, times),
        Control::Restart => Command::Restart,
    };
    runtime.command(&name, command).await
}

/// `side` chỉ dùng cho cầu nối: 0 là a, 1 là b.
#[tauri::command]
async fn set_plugged(runtime: State<'_, Arc<Runtime>>, name: String, side: usize, plugged: bool) -> Result<()> {
    runtime.set_plugged(&name, side, plugged).await
}

fn only_device(device: Json) -> Result<framelab_core::Device> {
    let project = json!({ "schemaVersion": 1, "devices": [device] });
    Ok(load(&project.to_string()).map_err(|e| e.join("\n"))?.devices.remove(0))
}

/// Byte của một bản tin. Thiết bị đang chạy thì dùng biến và thiết lập hiện tại của nó.
#[tauri::command]
async fn preview_encode(device: Json, message: String, with: Vec<(String, String)>) -> Result<String> {
    let bytes = Engine::new(Arc::new(only_device(device)?)).preview(&message, &with)?;
    Ok(hex(&bytes))
}

#[tauri::command]
fn preview_decode(device: Json, text: String) -> Result<Vec<Json>> {
    let bytes = parse_hex(&text)?;
    let row = |d| match d {
        Decoded::Message { name, frame, fields, reply } => json!({
            "kind": "message", "name": name, "hex": hex(&frame),
            "fields": fields.into_iter().map(|(k, v)| (k, v.to_string())).collect::<Vec<_>>(),
            "reply": reply.map(|r| hex(&r)),
        }),
        Decoded::Unmatched { frame, reasons } => json!({ "kind": "unmatched", "hex": hex(&frame), "reasons": reasons }),
        Decoded::Junk { bytes, reason } => json!({ "kind": "junk", "hex": hex(&bytes), "reasons": [reason] }),
    };
    Ok(preview::decode(&only_device(device)?, &bytes).into_iter().map(row).collect())
}

#[tauri::command]
async fn start_replay(
    runtime: State<'_, Arc<Runtime>>,
    path: String,
    side: usize,
    speed: f64,
    wait: bool,
    transport: framelab_core::config::Transport,
) -> Result<()> {
    transport.validate()?;
    if matches!(transport, framelab_core::config::Transport::Remote(_)) {
        runtime.remote.client().await?;
    }
    let text = std::fs::read_to_string(&path).map_err(|e| tr!("Không đọc được {path}: {e}", "Could not read {path}: {e}", "无法读取 {path}：{e}"))?;
    let options = framelab_io::ReplayOptions { side, speed, wait };
    runtime.start_replay(framelab_io::read_capture(&text)?, options, &transport).await
}

#[tauri::command]
async fn stop_replay(runtime: State<'_, Arc<Runtime>>) -> Result<()> {
    runtime.stop_replay().await;
    Ok(())
}

#[derive(Serialize)]
struct Learned {
    device: Json,
    notes: Vec<String>,
}

/// Tạo thiết bị giả lập từ file lưu lượng.
#[tauri::command]
async fn learn(path: String) -> Result<Learned> {
    let text = std::fs::read_to_string(&path).map_err(|e| tr!("Không đọc được {path}: {e}", "Could not read {path}: {e}", "无法读取 {path}：{e}"))?;
    let l = framelab_io::learn(&framelab_io::read_capture(&text)?)?;
    Ok(Learned { device: l.device, notes: l.notes })
}

// --- Kết nối từ xa ---

type Rt<'a> = State<'a, Arc<Runtime>>;

#[tauri::command]
async fn remote_info(runtime: Rt<'_>) -> Result<remote::Info> {
    runtime.remote.info().await
}

#[tauri::command]
fn read_invite(code: String) -> Result<remote::InvitePreview> {
    Remote::preview(&code)
}

/// Mỗi hàng là một chuỗi, '1' là ô đen; gồm cả viền trắng.
#[tauri::command]
fn draw_qr(code: String) -> Option<Vec<String>> {
    let qr = Qr::new(&code)?;
    Some(qr.dark.chunks(qr.size).map(|r| r.iter().map(|d| if *d { '1' } else { '0' }).collect()).collect())
}

/// Nội dung là ảnh xám, mỗi điểm một byte; bề rộng nằm ở header `width`.
#[tauri::command]
async fn read_qr(request: tauri::ipc::Request<'_>) -> Result<Option<String>> {
    let width = request.headers().get("width").and_then(|w| w.to_str().ok()?.parse::<usize>().ok()).filter(|w| *w > 0);
    let (Some(width), tauri::ipc::InvokeBody::Raw(gray)) = (width, request.body()) else { return Ok(None) };
    Ok(qr::read(width, gray.len() / width, gray))
}

/// Phần giả lập mà máy kia gửi kèm thiết bị.
#[tauri::command]
async fn fetch_definition(runtime: Rt<'_>, machine: String, device: String) -> Result<Json> {
    runtime.remote.client().await?.definition(&machine, &device).await
}

/// Chờ tới khi người ở máy kia trả lời.
#[tauri::command]
async fn pair(runtime: Rt<'_>, code: String, password: Option<String>) -> Result<Machine> {
    runtime.remote.client().await?.pair(&code, password.as_deref(), || {}).await
}

#[tauri::command]
async fn refresh_machine(runtime: Rt<'_>, id: String) -> Result<Machine> {
    runtime.remote.client().await?.refresh(&id).await
}

#[tauri::command]
async fn forget_machine(runtime: Rt<'_>, id: String) -> Result<()> {
    let client = runtime.remote.client().await?;
    for u in client.usb_status().into_iter().filter(|u| u.machine == id) {
        client.unplug_usb(&u.machine, &u.device).await.map_err(|e| e.to_string())?;
    }
    client.forget(&id).map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_relay_only(runtime: Rt<'_>, on: bool) -> Result<()> {
    runtime.remote.client().await?.set_relay_only(on).await.map_err(|e| e.to_string())
}

/// `side` là đầu của cầu nối; `ask` là xin, ngược lại là giao quyền điều khiển.
#[tauri::command]
async fn remote_control(runtime: Rt<'_>, name: String, side: usize, ask: bool) -> Result<()> {
    runtime.remote_control(&name, side, ask).await
}

#[tauri::command]
async fn start_share(runtime: Rt<'_>, config: String) -> Result<()> {
    let log = runtime.sink(ts!("Chia sẻ", "Sharing", "共享"));
    runtime.remote.start_share(&config, log).await
}

#[tauri::command]
async fn stop_share(runtime: Rt<'_>) -> Result<()> {
    runtime.remote.stop_share().await;
    Ok(())
}

#[tauri::command]
async fn create_invite(runtime: Rt<'_>, devices: Vec<String>, access: Access, minutes: Option<u64>) -> Result<String> {
    runtime.remote.invite(devices, access, minutes).await
}

#[tauri::command]
async fn cancel_invites(runtime: Rt<'_>) -> Result<()> {
    runtime.remote.with_agent(async |a| a.cancel_invites().map_err(|e| e.to_string())).await
}

/// `password` là None thì giữ mật khẩu đang dùng.
#[tauri::command]
async fn set_fixed_code(runtime: Rt<'_>, password: Option<String>, devices: Vec<String>, access: Access) -> Result<()> {
    let rights = devices.into_iter().map(|d| (d, access)).collect();
    runtime.remote.with_agent(async |a| a.set_fixed(password.as_deref(), rights)).await
}

/// Chuỗi mã cố định, không có mật khẩu bên trong. None khi đang tắt.
#[tauri::command]
async fn fixed_code(runtime: Rt<'_>) -> Result<Option<String>> {
    runtime.remote.with_agent(async |a| Ok(a.fixed().await)).await
}

#[tauri::command]
async fn clear_fixed_code(runtime: Rt<'_>) -> Result<()> {
    runtime.remote.with_agent(async |a| a.clear_fixed().map_err(|e| e.to_string())).await
}

/// Tự chia sẻ lại mỗi khi mở FrameLab.
#[tauri::command]
fn set_auto_share(on: bool) -> Result<()> {
    remote::set_auto(on).map_err(|e| e.to_string())
}

/// Giao diện gọi khi mở xong, để log và thông báo ra đúng ngôn ngữ.
#[tauri::command]
async fn resume_share(runtime: Rt<'_>) -> Result<()> {
    runtime.remote.resume_share(runtime.sink(ts!("Chia sẻ", "Sharing", "共享"))).await
}

#[tauri::command]
async fn answer_request(runtime: Rt<'_>, no: u64, yes: bool) -> Result<bool> {
    runtime.remote.with_agent(async |a| Ok(a.answer(no, yes))).await
}

#[tauri::command]
async fn revoke_machine(runtime: Rt<'_>, id: String) -> Result<bool> {
    runtime.remote.with_agent(async |a| a.revoke(&id).map_err(|e| e.to_string())).await
}

#[derive(Serialize)]
struct UsbInfo {
    installed: bool,
    virtualbox: bool,
    devices: Vec<UsbDevice>,
    problem: Option<String>,
    /// Máy khác trong mạng lấy được thiết bị mà không qua FrameLab.
    exposed: Option<Exposed>,
}

/// Thiết bị USB của máy này, để chọn cái chia sẻ.
#[tauri::command]
async fn usb_devices() -> UsbInfo {
    let usbipd = Usbipd::default();
    let installed = usbipd.installed();
    let found = if installed { usbipd.devices().await } else { Ok(vec![]) };
    let (devices, problem) = found.map_or_else(|e| (vec![], Some(e.to_string())), |d| (d, None));
    UsbInfo { installed, virtualbox: has_virtualbox(), devices, problem, exposed: installed.then(|| usbipd.exposed()).flatten() }
}

/// Cho phép chia sẻ những thiết bị này và chặn cổng 3240. Chỉ hỏi quyền quản trị khi có việc cần làm.
#[tauri::command]
async fn allow_usb(window: WebviewWindow, instances: Vec<String>) -> Result<()> {
    let usbipd = Usbipd::default();
    let devices = usbipd.devices().await.map_err(|e| e.to_string())?;
    let buses: Vec<_> = devices.into_iter().filter(|d| !d.bound && instances.contains(&d.instance)).map(|d| d.bus).collect();
    if buses.is_empty() && usbipd.exposed() != Some(Exposed::Rule) { Ok(()) } else { admin::usb_ports(handle(&window), true, buses).await }
}

#[tauri::command]
async fn release_usb(window: WebviewWindow, instance: String) -> Result<()> {
    let devices = Usbipd::default().devices().await.map_err(|e| e.to_string())?;
    match devices.into_iter().find(|d| d.bound && d.instance == instance) {
        Some(d) => admin::usb_ports(handle(&window), false, vec![d.bus]).await,
        None => Ok(()),
    }
}

#[tauri::command]
async fn plug_usb(runtime: Rt<'_>, machine: String, device: String) -> Result<()> {
    runtime.remote.client().await?.plug_usb(&machine, &device, runtime.sink("USB")).map_err(|e| e.to_string())
}

#[tauri::command]
async fn unplug_usb(runtime: Rt<'_>, machine: String, device: String) -> Result<()> {
    runtime.remote.client().await?.unplug_usb(&machine, &device).await.map_err(|e| e.to_string())
}

/// Đồng ý cho thiết bị đang chờ vì là bàn phím, chuột, ổ đĩa hoặc mạng.
#[tauri::command]
async fn agree_to_usb(runtime: Rt<'_>, machine: String, device: String) -> Result<()> {
    runtime.remote.client().await?.agree_to_usb(&machine, &device).map_err(|e| e.to_string())
}

/// Xin máy đang giữ thiết bị nhường.
#[tauri::command]
async fn ask_usb(runtime: Rt<'_>, machine: String, device: String) -> Result<()> {
    runtime.remote.client().await?.ask_usb(&machine, &device).await
}

/// Project truyền qua dòng lệnh, và có phải mở ẩn trong khay không.
fn arguments() -> (Option<PathBuf>, bool) {
    let mut args = std::env::args_os().skip(1).peekable();
    let tray = args.next_if(|a| a == shell::TRAY_FLAG).is_some();
    (args.next().and_then(|p| std::path::absolute(PathBuf::from(p)).ok()), tray)
}

fn main() {
    framelab_io::system::guard();
    let mut args = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned());
    if args.next().is_some_and(|a| a == admin::FLAG) {
        std::process::exit(admin::run(args));
    }
    let (project, tray) = arguments();
    let Some(pipe) = tauri::async_runtime::block_on(shell::alone(project.as_deref())) else { return };
    // Chỉ còn một FrameLab, nên file của lần cập nhật trước không còn ai dùng.
    std::thread::spawn(|| framelab_io::update::clean(&about::program_dir()));
    if !webview::ready() {
        return;
    }
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Project::default())
        .manage(Tray::default())
        .manage(update::Reopen::default())
        .manage(Start { project, run: tray.into() })
        .setup(move |app| {
            if tray {
                app.state::<Tray>().0.store(true, Ordering::Relaxed);
                // Giao diện bật lại khay theo thiết lập của nó, nhưng khi mở ẩn thì phải có ngay.
                shell::set_tray(app.handle(), true)?;
            }
            // Tạo cửa sổ đúng trạng thái ngay từ đầu: tạo ẩn rồi gọi hiện trong lúc WebView2 đang khởi động
            // thì thỉnh thoảng WebView2 treo, cửa sổ trắng.
            let config = app.config().app.windows[0].clone();
            tauri::WebviewWindowBuilder::from_config(app.handle(), &config)?.visible(!tray).build()?;
            if let Some(pipe) = pipe {
                let task = tauri::async_runtime::spawn(shell::serve(app.handle().clone(), pipe));
                app.manage(Listening(task));
            }
            let runtime = Arc::new(Runtime::default());
            app.manage(runtime.clone());
            let usb = runtime.clone();
            tauri::async_runtime::spawn(async move { usb.remote.restore_usb(usb.sink("USB")).await });
            runtime::publish(app.handle().clone(), runtime);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            about::about,
            about::notices,
            about::open_folder,
            update::check_update,
            update::install_update,
            update::open_page,
            update::reopen,
            startup,
            open_path,
            set_tray,
            hide_window,
            show_window,
            autostart,
            set_autostart,
            driver,
            install_driver,
            change_old_driver,
            install_com0com,
            virtual_ports,
            create_port,
            change_ports,
            fetch_definition,
            set_language,
            new_project,
            open_project,
            save_project,
            export_text,
            pick_capture,
            check,
            plugins,
            plugin,
            list_ports,
            start_item,
            stop_item,
            stop_all,
            control,
            set_plugged,
            preview_encode,
            preview_decode,
            start_replay,
            stop_replay,
            learn,
            remote_info,
            read_invite,
            draw_qr,
            read_qr,
            pair,
            refresh_machine,
            forget_machine,
            set_relay_only,
            remote_control,
            start_share,
            stop_share,
            create_invite,
            cancel_invites,
            set_fixed_code,
            fixed_code,
            clear_fixed_code,
            set_auto_share,
            resume_share,
            answer_request,
            revoke_machine,
            usb_devices,
            allow_usb,
            release_usb,
            plug_usb,
            unplug_usb,
            ask_usb,
            agree_to_usb,
            record_outside,
            allow_record
        ])
        .build(tauri::generate_context!())
        .expect("không mở được cửa sổ FrameLab");
    app.run(|app, event| {
        // Rút cổng ảo xong mới thoát; `code` chỉ có khi chính đoạn dưới đây gọi exit.
        if let RunEvent::ExitRequested { api, code: None, .. } = event {
            api.prevent_exit();
            // Mở lại trong lúc đang thoát thì phải ra một FrameLab mới.
            if let Some(l) = app.try_state::<Listening>() {
                l.0.abort();
            }
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let runtime = app.state::<Arc<Runtime>>();
                runtime.stop_all().await;
                runtime.remote.close().await;
                app.state::<update::Reopen>().run();
                app.exit(0);
            });
        }
    });
}
