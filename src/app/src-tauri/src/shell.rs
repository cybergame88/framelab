//! Phần gắn với Windows: khay hệ thống, chạy cùng Windows, và chỉ mở một FrameLab cho mỗi người dùng.

use crate::runtime::Runtime;
use framelab_core::ts;
use framelab_io::remote::data_dir;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};
use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

/// Mở ẩn trong khay và chạy ngay mọi thứ trong project.
pub const TRAY_FLAG: &str = "--tray";
const TRAY: &str = "main";

pub fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let item = |id, text| MenuItem::with_id(app, id, text, true, None::<&str>);
    Menu::with_items(
        app,
        &[
            &item("open", ts!("Mở FrameLab", "Open FrameLab", "打开 FrameLab"))?,
            &item("stop", ts!("Dừng tất cả", "Stop all", "全部停止"))?,
            &PredefinedMenuItem::separator(app)?,
            &item("quit", ts!("Thoát", "Quit", "退出"))?,
        ],
    )
}

/// Bật hoặc tắt biểu tượng ở khay. Gọi lại để đổi ngôn ngữ của menu.
pub fn set_tray(app: &AppHandle, on: bool) -> tauri::Result<()> {
    if !on {
        app.remove_tray_by_id(TRAY);
        return Ok(());
    }
    if let Some(t) = app.tray_by_id(TRAY) {
        return t.set_menu(Some(menu(app)?));
    }
    let mut tray = TrayIconBuilder::with_id(TRAY).tooltip("FrameLab").menu(&menu(app)?).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.on_menu_event(|app, e| match e.id().as_ref() {
        "open" => show(app),
        "stop" => {
            let runtime = app.state::<Arc<Runtime>>().inner().clone();
            tauri::async_runtime::spawn(async move { runtime.stop_all().await });
        }
        // Giao diện hỏi lưu nếu cần, rồi mới đóng.
        "quit" => _ = app.emit("quit", ()),
        _ => {}
    })
    .on_tray_icon_event(|tray, e| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            show(tray.app_handle());
        }
    })
    .build(app)?;
    Ok(())
}

/// Khác nhau theo thư mục dữ liệu, tức là theo người dùng.
fn identity() -> String {
    let mut h = DefaultHasher::new();
    data_dir("app").hash(&mut h);
    format!("FrameLab-{:016x}", h.finish())
}

/// Giành quyền là FrameLab duy nhất. None khi đã có một FrameLab khác: `project` được chuyển cho nó mở.
pub async fn alone(project: Option<&Path>) -> Option<Option<NamedPipeServer>> {
    let name = format!(r"\\.\pipe\{}", identity());
    for _ in 0..20 {
        match ServerOptions::new().first_pipe_instance(true).create(&name) {
            Ok(s) => return Some(Some(s)),
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {}
            // Không tạo được vì lý do khác thì vẫn phải mở được ứng dụng.
            Err(_) => return Some(None),
        }
        if let Ok(mut c) = ClientOptions::new().open(&name) {
            // SAFETY: không có con trỏ. Cho FrameLab kia được đưa cửa sổ của nó lên trên.
            unsafe { AllowSetForegroundWindow(ASFW_ANY) };
            let path = project.map(|p| p.display().to_string()).unwrap_or_default();
            if c.write_all(path.as_bytes()).await.is_ok() && c.shutdown().await.is_ok() {
                return None;
            }
        }
        // Nó đang bận hoặc đang thoát.
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Some(None)
}

/// Nghe các lần mở sau.
pub async fn serve(app: AppHandle, mut pipe: NamedPipeServer) {
    loop {
        let mut path = Vec::new();
        if pipe.connect().await.is_ok() {
            let _ = tokio::time::timeout(Duration::from_secs(2), (&mut pipe).take(64 * 1024).read_to_end(&mut path)).await;
        }
        let _ = pipe.disconnect();
        show(&app);
        if let Ok(path) = String::from_utf8(path)
            && !path.is_empty()
        {
            let _ = app.emit("open", path);
        }
    }
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Bài test dùng thư mục dữ liệu riêng, nên cũng không đụng tới mục của người dùng.
fn run_name() -> String {
    if std::env::var_os("FRAMELAB_DATA").is_some() { identity() } else { "FrameLab".into() }
}

fn run_line(project: Option<&str>) -> io::Result<String> {
    let project = project.map(|p| format!(" \"{p}\"")).unwrap_or_default();
    Ok(format!("\"{}\" {TRAY_FLAG}{project}", std::env::current_exe()?.display()))
}

#[derive(serde::Serialize)]
pub struct Autostart {
    /// Project được chạy luôn; None là chỉ mở FrameLab.
    project: Option<String>,
}

/// None là không mở khi đăng nhập Windows.
pub fn autostart() -> Option<Autostart> {
    let line = windows_registry::CURRENT_USER.open(RUN).ok()?.get_string(run_name()).ok()?;
    let (_, project) = line.split_once(TRAY_FLAG)?;
    let project = Some(project.trim().trim_matches('"').to_string()).filter(|p| !p.is_empty());
    // Ứng dụng đã bị chuyển chỗ thì mục cũ không còn tác dụng.
    (line == run_line(project.as_deref()).ok()?).then_some(Autostart { project })
}

pub fn set_autostart(on: bool, project: Option<&str>) -> Result<(), String> {
    let key = windows_registry::CURRENT_USER.create(RUN).map_err(|e| e.to_string())?;
    if on {
        return key.set_string(run_name(), run_line(project).map_err(|e| e.to_string())?).map_err(|e| e.to_string());
    }
    match key.remove_value(run_name()) {
        Err(e) if autostart().is_some() => Err(e.to_string()),
        _ => Ok(()),
    }
}
