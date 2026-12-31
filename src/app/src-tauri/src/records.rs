//! File ghi lưu lượng nằm ngoài thư mục project. Project có thể do người khác gửi, nên phải hỏi trước lần đầu.

use framelab_io::remote::data_dir;
use std::io;
use std::path::{Path, PathBuf};

fn lower(path: &Path) -> PathBuf {
    path.to_string_lossy().to_lowercase().into()
}

/// Chỗ thật trên đĩa, khi thư mục chứa file có sẵn.
fn real(path: &Path) -> Option<PathBuf> {
    Some(lower(&path.parent()?.canonicalize().ok()?.join(path.file_name()?)))
}

/// Đường dẫn đầy đủ khi `record` không nằm trong `folder`.
pub fn outside(folder: &Path, record: &str) -> Option<PathBuf> {
    if record.trim().is_empty() {
        return None;
    }
    let path = std::path::absolute(folder.join(record)).unwrap_or_else(|_| record.into());
    let inside = match (real(&path), folder.canonicalize()) {
        (Some(file), Ok(folder)) => file.starts_with(lower(&folder)),
        // Thư mục chưa có thì cũng không ghi được, chỉ cần so chữ.
        _ => std::path::absolute(folder).is_ok_and(|f| lower(&path).starts_with(lower(&f))),
    };
    (!inside).then_some(path)
}

fn list() -> PathBuf {
    data_dir("app").join("records.json")
}

fn read() -> Vec<String> {
    std::fs::read(list()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn key(path: &Path) -> String {
    real(path).unwrap_or_else(|| lower(path)).to_string_lossy().into_owned()
}

pub fn allowed(path: &Path) -> bool {
    read().contains(&key(path))
}

pub fn allow(path: &Path) -> io::Result<()> {
    let (mut all, key) = (read(), key(path));
    if all.contains(&key) {
        return Ok(());
    }
    all.push(key);
    std::fs::create_dir_all(data_dir("app"))?;
    std::fs::write(list(), serde_json::to_vec_pretty(&all)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_records_outside_the_project() {
        let base = std::env::temp_dir().join(format!("framelab-records-{}", std::process::id()));
        let folder = base.join("Project");
        std::fs::create_dir_all(folder.join("ghi")).unwrap();
        let outside = |r: &str| outside(&folder, r);
        let own = folder.join("A.jsonl").to_string_lossy().to_uppercase();
        for inside in ["", "a.jsonl", r"ghi\a.jsonl", r"chua-co\a.jsonl", r"ghi\..\a.jsonl", "ghi/a.jsonl", &own] {
            assert_eq!(outside(inside), None, "{inside}");
        }
        for out in [r"..\a.jsonl", r"ghi\..\..\a.jsonl", r"C:\Windows\a.jsonl", r"\a.jsonl", r"..\Project2\a.jsonl"] {
            assert!(outside(out).is_some(), "{out}");
        }
        std::fs::remove_dir_all(base).unwrap();
    }
}
