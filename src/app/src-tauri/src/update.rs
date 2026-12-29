//! Hỏi, tải và cài bản mới; phần việc chính nằm ở `framelab_io::update`.

use crate::about::program_dir;
use crate::{Project, Result};
use framelab_io::update::{self, Release, SOURCE};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use tauri::{AppHandle, Emitter, State};

/// Mở lại ứng dụng sau khi thoát, kèm project đang mở.
#[derive(Default)]
pub struct Reopen(Mutex<Option<Option<PathBuf>>>);

impl Reopen {
    /// Gọi ngay trước khi thoát, sau khi mọi cổng đã được rút.
    pub fn run(&self) {
        if let Some(project) = self.0.lock().unwrap().take() {
            let _ = Command::new(program_dir().join("framelab-app.exe")).args(project).spawn();
        }
    }
}

#[tauri::command]
pub async fn check_update() -> Result<Option<Release>> {
    update::check(SOURCE, env!("CARGO_PKG_VERSION")).await
}

/// Hỏi lại bản mới thay vì tin thông tin từ giao diện. False khi không còn bản nào mới hơn.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<bool> {
    let Some(release) = check_update().await? else { return Ok(false) };
    let (last, total) = (AtomicU64::new(0), release.size.max(1));
    update::install(SOURCE, &release, &program_dir(), |got| {
        let percent = got * 100 / total;
        if last.swap(percent, Ordering::Relaxed) != percent {
            let _ = app.emit("update", percent);
        }
    })
    .await?;
    Ok(true)
}

/// Gọi ngay trước khi giao diện đóng cửa sổ.
#[tauri::command]
pub fn reopen(project: State<Project>, reopen: State<Reopen>) {
    *reopen.0.lock().unwrap() = Some(project.0.lock().unwrap().clone());
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Page {
    /// Dùng khi không tự cài được, ví dụ thư mục chỉ đọc.
    Releases,
    Repository,
    Issues,
    Plugins,
    /// Nơi tải com0com, do tác giả của nó phát hành.
    Com0com,
    /// Nơi tải usbipd-win, do tác giả của nó phát hành.
    Usbipd,
}

/// Chỉ mở các trang cố định của dự án, không nhận địa chỉ từ giao diện.
#[tauri::command]
pub async fn open_page(page: Page) -> Result<()> {
    let repository = env!("CARGO_PKG_REPOSITORY");
    let url = match page {
        Page::Releases => format!("{repository}/releases/latest"),
        Page::Repository => repository.into(),
        Page::Issues => format!("{repository}/issues"),
        Page::Plugins => format!("{repository}/tree/main/plugins"),
        Page::Usbipd => "https://github.com/dorssel/usbipd-win/releases/latest".into(),
        Page::Com0com => "https://sourceforge.net/projects/com0com/files/com0com/3.0.0.0/".into(),
    };
    Command::new("explorer.exe").arg(url).spawn().map(drop).map_err(|e| e.to_string())
}
