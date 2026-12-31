//! Giao diện cần WebView2 của Microsoft. Windows 11 có sẵn, Windows 10 và bản Windows rút gọn thì chưa chắc:
//! khi thiếu thì dùng bản nằm sẵn trong gói đầy đủ, hoặc đề nghị chạy bộ cài trong gói nhẹ.

use framelab_core::{lang, tr, ts};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONERROR, MB_ICONQUESTION, MB_SETFOREGROUND, MB_YESNO, MessageBoxW};

const PAGE: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

fn present() -> bool {
    tauri::webview_version().is_ok()
}

/// Dùng bản WebView2 đặt cạnh ứng dụng, không cần cài.
fn use_bundled(dir: &Path) -> bool {
    if !dir.join("msedgewebview2.exe").is_file() {
        return false;
    }
    // Windows 10 cần quyền đọc này để tiến trình trong sandbox của WebView2 chạy được:
    // https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution
    let grants = ["/grant", "*S-1-15-2-1:(OI)(CI)(RX)", "/grant", "*S-1-15-2-2:(OI)(CI)(RX)"];
    let _ = Command::new(framelab_io::system::system32().join("icacls.exe")).arg(dir).args(grants).creation_flags(CREATE_NO_WINDOW).output();
    // SAFETY: gọi ở đầu `main`, chưa có luồng nào khác.
    unsafe { std::env::set_var("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", dir) };
    present()
}

fn show(text: &str, kind: u32) -> i32 {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("FrameLab"));
    // SAFETY: hai chuỗi kết thúc bằng 0 và sống tới khi hàm trả về.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), kind | MB_SETFOREGROUND) }
}

/// Trả về false khi không mở được giao diện.
pub fn ready() -> bool {
    if present() {
        return true;
    }
    let beside = std::env::current_exe().ok().map(|e| e.with_file_name("webview2"));
    if beside.as_ref().is_some_and(|d| use_bundled(&d.join("runtime"))) {
        return true;
    }
    // Giao diện chưa chạy nên chưa biết ngôn ngữ người dùng chọn: theo Windows.
    // SAFETY: không có tham số.
    lang::set(match unsafe { GetUserDefaultUILanguage() } & 0x3ff {
        0x2a => "vi",
        0x04 => "zh",
        _ => "en",
    });
    let setup = beside.map(|d| d.join("MicrosoftEdgeWebview2Setup.exe")).filter(|s| s.is_file());
    if let Some(setup) = setup {
        let ask = ts!(
            "Máy này chưa có WebView2 của Microsoft, phần FrameLab dùng để hiện giao diện.\n\nCài ngay bây giờ? Cần Internet, thường mất vài phút. FrameLab sẽ mở khi cài xong.",
            "This computer does not have Microsoft WebView2, which FrameLab uses to show its interface.\n\nInstall it now? This needs the Internet and usually takes a few minutes. FrameLab opens when it is done.",
            "此电脑缺少 Microsoft WebView2，FrameLab 需要它来显示界面。\n\n现在安装吗？需要联网，通常需要几分钟。安装完成后 FrameLab 会自动打开。"
        );
        if show(ask, MB_YESNO | MB_ICONQUESTION) != IDYES {
            return false;
        }
        let result = Command::new(&setup).arg("/install").status();
        if present() {
            return true;
        }
        let why = match result {
            Ok(s) => s.to_string(),
            Err(e) => e.to_string(),
        };
        show(&tr!("Chưa cài được WebView2 ({why}).\n\nKiểm tra Internet rồi mở lại FrameLab, hoặc tải bản cài không cần mạng (Evergreen Standalone Installer, x64) tại:\n{PAGE}", "WebView2 could not be installed ({why}).\n\nCheck the Internet connection and open FrameLab again, or download the offline installer (Evergreen Standalone Installer, x64) from:\n{PAGE}", "无法安装 WebView2（{why}）。\n\n请检查网络后重新打开 FrameLab，或从以下网址下载离线安装包（Evergreen Standalone Installer，x64）：\n{PAGE}"), MB_ICONERROR);
        return false;
    }
    show(&tr!("Máy này chưa có WebView2 của Microsoft, phần FrameLab dùng để hiện giao diện.\n\nTải và cài tại địa chỉ sau, rồi mở lại FrameLab:\n{PAGE}", "This computer does not have Microsoft WebView2, which FrameLab uses to show its interface.\n\nDownload and install it from here, then open FrameLab again:\n{PAGE}", "此电脑缺少 Microsoft WebView2，FrameLab 需要它来显示界面。\n\n请从以下网址下载并安装，然后重新打开 FrameLab：\n{PAGE}"), MB_ICONERROR);
    false
}
