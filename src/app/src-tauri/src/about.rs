//! Trang "Thông tin": phiên bản, máy đang chạy và giấy phép của các thành phần.

use crate::Result;
use framelab_core::tr;
use framelab_io::remote::data_dir;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};
use windows_registry::LOCAL_MACHINE;

const NOTICES: &str = "THIRD-PARTY-NOTICES.txt";

#[derive(Serialize)]
pub struct About {
    version: &'static str,
    author: &'static str,
    repository: &'static str,
    windows: String,
    webview: Option<String>,
    /// Đang dùng WebView2 trong gói đầy đủ thay vì bản của Windows.
    bundled: bool,
    /// Bản WebView2 trong gói đã cũ, nên thiếu các bản vá bảo mật. Tự cập nhật chỉ thay FrameLab, không thay nó.
    webview_old: bool,
    /// Chạy từ gói phát hành, nên thay file được khi có bản mới.
    packaged: bool,
    data: PathBuf,
    program: PathBuf,
}

pub fn program_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf())).unwrap_or_default()
}

/// Thư mục chung của ứng dụng, dòng lệnh và agent.
fn data() -> PathBuf {
    let app = data_dir("app");
    app.parent().map(PathBuf::from).unwrap_or(app)
}

/// ProductName trong registry vẫn ghi "Windows 10" trên Windows 11, nên phân biệt bằng số bản dựng.
fn windows() -> String {
    let Ok(key) = LOCAL_MACHINE.open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion") else { return "Windows".into() };
    let text = |name| key.get_string(name).unwrap_or_default();
    let build = text("CurrentBuildNumber");
    let name = match build.parse::<u32>() {
        _ if text("InstallationType").starts_with("Server") => "Windows Server",
        Ok(22000..) => "Windows 11",
        _ => "Windows 10",
    };
    let update = key.get_u32("UBR").map(|n| format!(".{n}")).unwrap_or_default();
    format!("{name} {} ({build}{update})", text("DisplayVersion"))
}

/// Microsoft vá WebView2 mỗi tháng nhiều lần. Sáu tháng là mức đủ hiếm để không làm phiền.
const OLD: Duration = Duration::from_secs(180 * 24 * 3600);

/// Tuổi theo ngày của file do Microsoft ghi; giải nén vẫn giữ ngày này.
fn is_old(runtime: &Path, now: SystemTime) -> bool {
    let made = std::fs::metadata(runtime.join("msedgewebview2.exe")).and_then(|m| m.modified());
    made.is_ok_and(|made| now.duration_since(made).is_ok_and(|age| age > OLD))
}

#[tauri::command]
pub async fn about() -> About {
    let runtime = std::env::var_os("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER").map(PathBuf::from);
    About {
        version: env!("CARGO_PKG_VERSION"),
        author: env!("CARGO_PKG_AUTHORS"),
        repository: env!("CARGO_PKG_REPOSITORY"),
        windows: windows(),
        webview: tauri::webview_version().ok(),
        bundled: runtime.is_some(),
        webview_old: runtime.is_some_and(|r| is_old(&r, SystemTime::now())),
        packaged: program_dir().join(NOTICES).is_file(),
        data: data(),
        program: program_dir(),
    }
}

/// Giấy phép của mọi thành phần; None khi chạy ngoài gói phát hành.
#[tauri::command]
pub async fn notices() -> Option<String> {
    std::fs::read_to_string(program_dir().join(NOTICES)).ok()
}

/// Chỉ mở hai thư mục cố định, không nhận đường dẫn từ giao diện.
#[tauri::command]
pub async fn open_folder(data: bool) -> Result<()> {
    let dir = if data { self::data() } else { program_dir() };
    if !dir.is_dir() {
        return Err(tr!("Chưa có thư mục {}", "The folder {} does not exist yet", "文件夹 {} 尚不存在", dir.display()));
    }
    Command::new(framelab_io::system::windows().join("explorer.exe")).arg(&dir).spawn().map(drop).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notices_an_old_webview() {
        let dir = std::env::temp_dir().join(format!("framelab-webview-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!is_old(&dir, SystemTime::now()), "không có file thì không nhắc");
        let file = std::fs::File::create(dir.join("msedgewebview2.exe")).unwrap();
        let day = |n: u64| SystemTime::now() - Duration::from_secs(n * 24 * 3600);
        for (age, old) in [(0, false), (170, false), (190, true)] {
            file.set_modified(day(age)).unwrap();
            assert_eq!(is_old(&dir, SystemTime::now()), old, "{age} ngày");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
