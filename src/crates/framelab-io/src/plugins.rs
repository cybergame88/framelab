//! Kho thiết bị: danh mục và cấu hình thiết bị trong thư mục `plugins` của dự án.
//!
//! Plugin chỉ là dữ liệu cấu hình, không có mã chạy. Lấy từ GitHub; không có mạng thì dùng bản kèm trong gói.
//! Biến môi trường FRAMELAB_PLUGINS thay kho bằng một thư mục hoặc địa chỉ khác, để thử plugin hay dùng kho nội bộ.

use crate::update::{client, small};
use framelab_core::{tr, ts};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

const ONLINE: &str = "https://raw.githubusercontent.com/cybergame88/framelab/main/plugins";
const FORMAT: u32 = 1;
const MAX: usize = 1 << 20;

type Text = BTreeMap<String, String>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plugin {
    /// `hãng/thiết-bị`, cũng là thư mục của nó.
    pub id: String,
    pub name: Text,
    pub manufacturer: String,
    pub model: Option<String>,
    pub version: String,
    pub author: String,
    pub kind: Text,
    pub description: Text,
    /// Đường nối của thiết bị thật, ví dụ "RS-232, 9600 8N1".
    pub connection: Option<String>,
    /// Phiên bản FrameLab cũ nhất dùng được.
    pub needs: Option<String>,
    /// Bản dịch những chữ có trong thiết bị: chữ gốc → ngôn ngữ → chữ thay.
    #[serde(default)]
    pub texts: BTreeMap<String, Text>,
    pub size: usize,
    pub sha256: String,
}

#[derive(Deserialize)]
struct Index {
    format: u32,
    plugins: Vec<Plugin>,
}

#[derive(Debug, Serialize)]
pub struct Catalog {
    /// Vì sao phải dùng bản kèm trong gói. None khi lấy được từ kho.
    pub offline: Option<String>,
    pub plugins: Vec<Plugin>,
}

enum Place {
    Web(String),
    Folder(PathBuf),
}

impl Place {
    fn chosen() -> Place {
        match std::env::var("FRAMELAB_PLUGINS") {
            Ok(p) if p.starts_with("https://") || p.starts_with("http://") => Place::Web(p.trim_end_matches('/').into()),
            Ok(p) if !p.is_empty() => Place::Folder(p.into()),
            _ => Place::Web(ONLINE.into()),
        }
    }

    async fn read(&self, file: &str) -> Result<Vec<u8>, String> {
        match self {
            Place::Web(base) => {
                let get = async { small(&client().map_err(|e| e.to_string())?, format!("{base}/{file}"), MAX).await };
                tokio::time::timeout(Duration::from_secs(15), get).await.map_err(|_| ts!("hết thời gian chờ", "timed out", "超时").to_string())?
            }
            // Bỏ CR để mã kiểm tra không phụ thuộc cách Git chép file ra máy này.
            Place::Folder(dir) => {
                let path = dir.join(file);
                let mut bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                bytes.retain(|b| *b != b'\r');
                Ok(bytes)
            }
        }
    }

    async fn index(&self) -> Result<Vec<Plugin>, String> {
        let index: Index = serde_json::from_slice(&self.read("index.json").await?).map_err(|e| e.to_string())?;
        if index.format != FORMAT {
            return Err(ts!("kho dùng định dạng mới hơn, hãy cập nhật FrameLab", "the store uses a newer format, please update FrameLab", "设备库使用了更新的格式，请更新 FrameLab").into());
        }
        Ok(index.plugins.into_iter().filter(|p| safe(&p.id)).collect())
    }
}

/// Đúng hai phần `a/b`, nên không bao giờ chỉ ra ngoài kho.
fn safe(id: &str) -> bool {
    let part = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    id.split_once('/').is_some_and(|(a, b)| part(a) && part(b))
}

async fn open(first: Place, bundled: &Path) -> Result<(Place, Catalog), String> {
    let why = match first.index().await {
        Ok(plugins) => return Ok((first, Catalog { offline: None, plugins })),
        Err(e) => e,
    };
    let fallback = Place::Folder(bundled.into());
    match fallback.index().await {
        Ok(plugins) => Ok((fallback, Catalog { offline: Some(why), plugins })),
        Err(_) => Err(tr!("Không mở được kho plugin: {why}", "Could not open the plugin store: {why}", "无法打开插件库：{why}")),
    }
}

async fn device(first: Place, bundled: &Path, id: &str) -> Result<String, String> {
    let (place, catalog) = open(first, bundled).await?;
    let fail = |e: &dyn std::fmt::Display| tr!("Không lấy được {id}: {e}", "Could not get {id}: {e}", "无法获取 {id}：{e}");
    let p = catalog.plugins.iter().find(|p| p.id == id).ok_or_else(|| fail(&ts!("không có trong kho", "it is not in the store", "插件库中没有")))?;
    let bytes = place.read(&format!("{id}/device.json")).await.map_err(|e| fail(&e))?;
    let sum: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if bytes.len() != p.size || sum != p.sha256 {
        return Err(fail(&ts!("nội dung không khớp với danh mục. Kho có thể vừa được cập nhật, hãy thử lại sau vài phút", "the content does not match the list. The store may have just been updated, try again in a few minutes", "内容与目录不符。插件库可能刚刚更新，请几分钟后重试")));
    }
    let text = String::from_utf8(bytes).map_err(|e| fail(&e))?;
    framelab_core::load(&text).map_err(|e| fail(&e.join("; ")))?;
    let mut project: serde_json::Value = serde_json::from_str(&text).map_err(|e| fail(&e))?;
    let mut device = project["devices"][0].take();
    // Plugin không được chọn chỗ ghi file trên máy người dùng.
    device.as_object_mut().ok_or_else(|| fail(&"devices"))?.shift_remove("record");
    Ok(device.to_string())
}

/// Danh mục của kho. `bundled` là thư mục plugin kèm trong gói.
pub async fn catalog(bundled: &Path) -> Result<Catalog, String> {
    open(Place::chosen(), bundled).await.map(|(_, c)| c)
}

/// Thiết bị trong plugin `id`, dạng JSON, sau khi đã kiểm tra.
pub async fn load(bundled: &Path, id: &str) -> Result<String, String> {
    device(Place::chosen(), bundled, id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins")
    }

    #[tokio::test]
    async fn every_listed_device_can_be_added() {
        let (_, c) = open(Place::Folder(repo()), Path::new("")).await.unwrap();
        assert!(c.offline.is_none() && c.plugins.len() >= 2);
        for p in &c.plugins {
            device(Place::Folder(repo()), Path::new(""), &p.id).await.unwrap();
        }
    }

    #[tokio::test]
    async fn falls_back_to_the_bundled_copy() {
        // Cổng 9 trên máy này không có ai nghe.
        let gone = || Place::Web("http://127.0.0.1:9".into());
        let (_, c) = open(gone(), &repo()).await.unwrap();
        assert!(c.offline.is_some() && !c.plugins.is_empty());
        device(gone(), &repo(), "newland/em27").await.unwrap();
        assert!(open(gone(), Path::new("khong-co")).await.is_err());
    }

    #[tokio::test]
    async fn changed_files_and_foreign_paths_are_refused() {
        let dir = std::env::temp_dir().join(format!("framelab-plugins-{}", std::process::id()));
        let to = dir.join("framelab/scale");
        std::fs::create_dir_all(&to).unwrap();
        std::fs::copy(repo().join("index.json"), dir.join("index.json")).unwrap();
        let text = std::fs::read_to_string(repo().join("framelab/scale/device.json")).unwrap();
        std::fs::write(to.join("device.json"), text.replace("12.5", "12.6")).unwrap();
        let place = || Place::Folder(dir.clone());
        assert!(device(place(), Path::new(""), "framelab/scale").await.is_err());
        std::fs::write(to.join("device.json"), text.replace('\n', "\r\n")).unwrap();
        assert!(device(place(), Path::new(""), "framelab/scale").await.is_ok());
        assert!(device(place(), Path::new(""), "../framelab").await.is_err());
        for bad in ["", "a", "a/", "../a", "a/b/c", "a/..", "A/b", "a\\b/c"] {
            assert!(!safe(bad), "{bad}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
