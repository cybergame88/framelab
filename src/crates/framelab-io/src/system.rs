//! Thư mục của Windows, hỏi thẳng Windows. Biến môi trường như `ProgramFiles` thì phần mềm của người dùng
//! sửa được, nên không dùng để tìm chương trình sẽ chạy với quyền quản trị.

use std::path::PathBuf;

/// Gọi ở đầu `main`. advapi32 chuyển hàm sinh số ngẫu nhiên sang cryptbase.dll, và Windows tìm file đó ở thư mục
/// của chương trình trước. Nạp sẵn bản thật thì lúc cần Windows dùng luôn bản này. Build.rs của các chương trình
/// cho advapi32 nạp trễ, nếu không việc tìm đã xong trước khi vào `main`.
#[cfg(windows)]
pub fn guard() {
    use windows_sys::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    let name: Vec<u16> = "cryptbase.dll\0".encode_utf16().collect();
    // SAFETY: `name` kết thúc bằng 0; thư viện được giữ tới khi thoát.
    unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
}

#[cfg(not(windows))]
pub fn guard() {}

/// `C:\Program Files`
#[cfg(windows)]
pub fn programs() -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath};
    let mut text = std::ptr::null_mut();
    // SAFETY: khi thành công, `text` là chuỗi kết thúc bằng 0 do Windows cấp; dù sao cũng phải trả lại nó.
    let found = unsafe {
        let ok = SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, std::ptr::null_mut(), &mut text) == 0;
        let found = (ok && !text.is_null()).then(|| {
            let n = (0..).take_while(|&i| *text.add(i) != 0).count();
            std::ffi::OsString::from_wide(std::slice::from_raw_parts(text, n)).into()
        });
        CoTaskMemFree(text.cast());
        found
    };
    found.unwrap_or_else(|| r"C:\Program Files".into())
}

#[cfg(not(windows))]
pub fn programs() -> PathBuf {
    r"C:\Program Files".into()
}

/// `C:\Windows\System32`
#[cfg(windows)]
pub fn system32() -> PathBuf {
    directory(windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW).unwrap_or_else(|| r"C:\Windows\System32".into())
}

/// `C:\Windows`
#[cfg(windows)]
pub fn windows() -> PathBuf {
    directory(windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW).unwrap_or_else(|| r"C:\Windows".into())
}

#[cfg(windows)]
fn directory(ask: unsafe extern "system" fn(*mut u16, u32) -> u32) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut text = [0u16; 1024];
    // SAFETY: Windows ghi tối đa số ký tự đã báo; trả về độ dài, hoặc số lớn hơn khi không đủ chỗ.
    let n = unsafe { ask(text.as_mut_ptr(), text.len() as u32) } as usize;
    (n > 0 && n < text.len()).then(|| std::ffi::OsString::from_wide(&text[..n]).into())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Chạy lại chính bài này với biến môi trường giả, như khi phần mềm khác đã sửa chúng.
    #[test]
    fn ignores_the_environment() {
        assert!(system32().join("netsh.exe").is_file() && windows().join("explorer.exe").is_file() && programs().is_dir());
        if std::env::var_os("FRAMELAB_FAKE_FOLDERS").is_some() {
            for p in [system32(), windows(), programs(), crate::usbipd::installed_exe()] {
                assert!(!p.starts_with(r"C:\fake"), "{}", p.display());
            }
            return;
        }
        let mut again = std::process::Command::new(std::env::current_exe().unwrap());
        again.args(["ignores_the_environment", "--test-threads=1"]).env("FRAMELAB_FAKE_FOLDERS", "1");
        for k in ["ProgramFiles", "ProgramW6432", "windir", "SystemRoot"] {
            again.env(k, r"C:\fake");
        }
        let out = again.output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    }
}
