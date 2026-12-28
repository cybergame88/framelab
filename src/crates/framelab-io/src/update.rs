//! Cập nhật ứng dụng từ GitHub Releases.
//!
//! Mỗi bản phát hành có `update.json` mô tả gói và `update.json.sig` là chữ ký ed25519 của nó. Khoá công khai
//! nằm trong ứng dụng, nên người chiếm được chỗ chứa file cũng không đưa được bản giả vào máy người dùng.

use framelab_core::{tr, ts};
use iroh::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const REPOSITORY: &str = "https://github.com/cybergame88/framelab/releases";
const KEY: &str = "f92468d9473f661967ffbb407f857ed085aa1ba0b9ca63a44775fd77d46dc421";

/// Nơi lấy bản mới và khoá để kiểm tra. Hai biến môi trường chỉ có tác dụng lúc biên dịch bản dùng cho bài kiểm tra.
pub const SOURCE: Source = Source {
    base: match option_env!("FRAMELAB_TEST_UPDATE_BASE") { Some(b) => b, None => REPOSITORY },
    key: match option_env!("FRAMELAB_TEST_UPDATE_KEY") { Some(k) => k, None => KEY },
};

/// Thư mục làm việc, nằm cạnh ứng dụng để đổi file chỉ là đổi tên trong cùng ổ đĩa.
const WORK: &str = ".update";
const MAX_MANIFEST: usize = 64 * 1024;
const MAX_PACKAGE: u64 = 1 << 30;

#[derive(Clone, Copy)]
pub struct Source {
    pub base: &'static str,
    pub key: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub file: String,
    pub size: u64,
    pub sha256: String,
    /// Những điểm mới, theo ngôn ngữ.
    #[serde(default)]
    pub notes: BTreeMap<String, Vec<String>>,
}

fn number(version: &str) -> Option<[u32; 3]> {
    let parts: Vec<u32> = version.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    parts.try_into().ok()
}

fn bytes<const N: usize>(hex: &str) -> Option<[u8; N]> {
    framelab_core::value::parse_hex(hex).ok()?.try_into().ok()
}

/// Kiểm tra chữ ký trước khi đọc nội dung. None khi không có bản nào mới hơn `current`.
fn open(manifest: &[u8], signature: &str, key: &str, current: &str) -> Result<Option<Release>, String> {
    let bad = || ts!("Thông tin bản cập nhật có chữ ký không đúng, nên đã bị bỏ qua.", "The update information has a wrong signature and was ignored.", "更新信息的签名不正确，已忽略。").to_string();
    let key = bytes(key).and_then(|k| PublicKey::from_bytes(&k).ok()).ok_or_else(bad)?;
    let signature = bytes::<{ Signature::LENGTH }>(signature.trim()).ok_or_else(bad)?;
    key.verify(manifest, &Signature::from_bytes(&signature)).map_err(|_| bad())?;
    let r: Release = serde_json::from_slice(manifest).map_err(|e| e.to_string())?;
    let name_ok = r.file.ends_with(".zip") && r.file.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    let (Some(new), Some(now)) = (number(&r.version), number(current)) else { return Err(bad()) };
    if !name_ok || r.size > MAX_PACKAGE {
        return Err(bad());
    }
    Ok((new > now).then_some(r))
}

fn offline(e: impl std::fmt::Display) -> String {
    tr!("Không hỏi được bản mới: {e}", "Could not check for updates: {e}", "无法检查更新：{e}")
}

pub(crate) fn client() -> reqwest::Result<reqwest::Client> {
    // Cùng bộ mã hoá với iroh, để không phải kèm thêm bộ thứ hai. Đã có người đặt rồi thì dùng luôn.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder().user_agent("FrameLab").connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(30)).build()
}

/// Tải một file nhỏ, bỏ ngang khi dài hơn `max`.
pub(crate) async fn small(client: &reqwest::Client, url: String, max: usize) -> Result<Vec<u8>, String> {
    let mut answer = client.get(url).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    while let Some(part) = answer.chunk().await.map_err(|e| e.to_string())? {
        out.extend_from_slice(&part);
        if out.len() > max {
            return Err(format!("> {} KiB", max / 1024));
        }
    }
    Ok(out)
}

/// Bản phát hành mới nhất, nếu mới hơn `current`.
pub async fn check(source: Source, current: &str) -> Result<Option<Release>, String> {
    let client = client().map_err(offline)?;
    let latest = format!("{}/latest/download", source.base);
    let manifest = small(&client, format!("{latest}/update.json"), MAX_MANIFEST).await.map_err(offline)?;
    let signature = small(&client, format!("{latest}/update.json.sig"), MAX_MANIFEST).await.map_err(offline)?;
    open(&manifest, &String::from_utf8_lossy(&signature), source.key, current)
}

/// Tải và kiểm tra gói, rồi thay file trong `program`. `progress` nhận số byte đã tải.
pub async fn install(source: Source, release: &Release, program: &Path, progress: impl Fn(u64)) -> Result<(), String> {
    clean(program);
    // Tên riêng cho mỗi lần: file của lần trước có thể còn đang được framelab-agent dùng nên chưa xoá được.
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let work = program.join(WORK).join(stamp.to_string());
    std::fs::create_dir_all(&work).map_err(|e| {
        tr!("Không ghi được vào {}: {e}. Hãy tải bản mới và giải nén bằng tay, hoặc chuyển FrameLab sang thư mục khác.", "Could not write to {}: {e}. Download the new version and unpack it by hand, or move FrameLab to another folder.", "无法写入 {}：{e}。请手动下载并解压新版本，或将 FrameLab 移到其他文件夹。", program.display())
    })?;
    let result = async {
        let zip = work.join("package.zip");
        download(source, release, &zip, progress).await?;
        let (work, program) = (work.clone(), program.to_path_buf());
        tokio::task::spawn_blocking(move || {
            let staged = unpack(&zip, &work.join("new"))?;
            swap(&staged, &program, &work.join("old"))
                .map_err(|e| tr!("Không thay được file, bản cũ vẫn dùng được: {e}", "Could not replace the files, the old version still works: {e}", "无法替换文件，旧版本仍可使用：{e}"))
        })
        .await
        .map_err(|e| e.to_string())?
    }
    .await;
    if result.is_err() {
        clean(program);
    }
    result
}

async fn download(source: Source, release: &Release, to: &Path, progress: impl Fn(u64)) -> Result<(), String> {
    let fail = |e: &dyn std::fmt::Display| tr!("Không tải được bản mới: {e}", "Could not download the new version: {e}", "无法下载新版本：{e}");
    let url = format!("{}/download/v{}/{}", source.base, release.version, release.file);
    let mut answer = client().map_err(|e| fail(&e))?.get(url).send().await.and_then(|r| r.error_for_status()).map_err(|e| fail(&e))?;
    let mut file = io::BufWriter::new(std::fs::File::create(to).map_err(|e| fail(&e))?);
    let (mut hash, mut got) = (Sha256::new(), 0u64);
    while let Some(part) = answer.chunk().await.map_err(|e| fail(&e))? {
        got += part.len() as u64;
        if got > release.size {
            break;
        }
        hash.update(&part);
        file.write_all(&part).map_err(|e| fail(&e))?;
        progress(got);
    }
    file.flush().map_err(|e| fail(&e))?;
    if got != release.size || bytes::<32>(&release.sha256) != Some(hash.finalize().into()) {
        return Err(fail(&ts!("gói không khớp với mã kiểm tra", "the package does not match its checksum", "安装包与校验值不符")));
    }
    Ok(())
}

/// Tự giải nén, vì tar.exe chỉ có từ Windows 10 1803. Trả về thư mục chứa ứng dụng.
fn unpack(zip: &Path, to: &Path) -> Result<PathBuf, String> {
    let fail = |e: &dyn std::fmt::Display| tr!("Không giải nén được bản mới: {e}", "Could not unpack the new version: {e}", "无法解压新版本：{e}");
    std::fs::create_dir_all(to).map_err(|e| fail(&e))?;
    let file = io::BufReader::new(std::fs::File::open(zip).map_err(|e| fail(&e))?);
    zip::ZipArchive::new(file).and_then(|mut z| z.extract(to)).map_err(|e| fail(&e))?;
    let inside = std::fs::read_dir(to).map_err(|e| fail(&e))?.flatten().map(|e| e.path()).find(|p| p.join("framelab-app.exe").is_file());
    inside.ok_or_else(|| fail(&"framelab-app.exe"))
}

fn files(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let path = e?.path();
        if path.is_dir() {
            files(&path, base, out)?;
        } else {
            out.push(path.strip_prefix(base).expect("nằm trong base").into());
        }
    }
    Ok(())
}

/// Phần mềm diệt virus hay giữ file vừa ghi trong chốc lát.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..20 {
        match std::fs::rename(from, to) {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(32) => std::thread::sleep(Duration::from_millis(150)),
            done => return done,
        }
    }
    std::fs::rename(from, to)
}

/// Đưa file mới vào chỗ file cũ; hỏng giữa chừng thì trả lại như cũ. Windows cho đổi tên cả file exe đang chạy.
/// File không có trong gói mới (WebView2 của gói đầy đủ, file người dùng tự thêm) được giữ nguyên.
fn swap(staged: &Path, program: &Path, old: &Path) -> io::Result<()> {
    let mut list = Vec::new();
    files(staged, staged, &mut list)?;
    // Người dùng có thể đã sửa project mẫu.
    list.retain(|f| !(f.starts_with("examples") && program.join(f).exists()));
    let mut undo: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut step = |from: PathBuf, to: PathBuf| {
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir)?;
        }
        rename(&from, &to)?;
        undo.push((to, from));
        io::Result::Ok(())
    };
    let result = list.iter().try_for_each(|f| {
        let place = program.join(f);
        if place.exists() {
            step(place.clone(), old.join(f))?;
        }
        step(staged.join(f), place)
    });
    if result.is_err() {
        for (now, before) in undo.iter().rev() {
            let _ = rename(now, before);
        }
    }
    result
}

/// Xoá phần còn lại của lần cập nhật trước.
pub fn clean(program: &Path) {
    let _ = std::fs::remove_dir_all(program.join(WORK));
}

#[cfg(test)]
mod tests {
    use super::*;
    use iroh::SecretKey;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("framelab-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn put(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    fn hex(b: &[u8]) -> String {
        b.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn only_signed_and_newer_releases_are_accepted() {
        let key = SecretKey::from_bytes(&[7; 32]);
        let public = hex(key.public().as_bytes());
        let make = |version: &str, file: &str| {
            let m = format!(r#"{{"version":"{version}","file":"{file}","size":5,"sha256":"00","notes":{{"vi":["Mới"]}}}}"#).into_bytes();
            let s = hex(&key.sign(&m).to_bytes());
            (m, s)
        };
        let (m, s) = make("0.10.0", "FrameLab-0.10.0-x64.zip");
        assert_eq!(open(&m, &s, &public, "0.9.9").unwrap().unwrap().version, "0.10.0");
        assert_eq!(open(&m, &format!("{s}\n"), &public, "0.10.0"), Ok(None), "cùng phiên bản");
        assert_eq!(open(&m, &s, &public, "1.0.0"), Ok(None), "không hạ phiên bản");
        let mut changed = m.clone();
        changed[13] ^= 1;
        assert!(open(&changed, &s, &public, "0.1.0").is_err(), "nội dung bị sửa");
        assert!(open(&m, &s, &hex(SecretKey::from_bytes(&[8; 32]).public().as_bytes()), "0.1.0").is_err(), "khoá khác");
        assert!(open(&m, "", &public, "0.1.0").is_err());
        let (m, s) = make("0.10.0", "../x.zip");
        assert!(open(&m, &s, &public, "0.1.0").is_err(), "tên file không được dẫn đi nơi khác");
    }

    #[test]
    fn the_built_in_key_is_valid() {
        assert!(PublicKey::from_bytes(&bytes(KEY).unwrap()).is_ok());
    }

    #[test]
    fn unpacks_without_help_from_windows() {
        let root = dir("unpack");
        let pack = |name: &str, files: &[(&str, &[u8])]| {
            let path = root.join(name);
            let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            for (file, data) in files {
                z.start_file(*file, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap();
                z.write_all(data).unwrap();
            }
            z.finish().unwrap();
            path
        };
        let big: Vec<u8> = (0..300_000u32).flat_map(|n| n.to_le_bytes()).collect();
        let good = pack("good.zip", &[("App-1/framelab-app.exe", &big), ("App-1/plugins/a/b.json", b"{}")]);
        let app = unpack(&good, &root.join("good")).unwrap();
        assert_eq!(app, root.join("good/App-1"));
        assert_eq!(std::fs::read(app.join("framelab-app.exe")).unwrap(), big);
        assert_eq!(std::fs::read(app.join("plugins/a/b.json")).unwrap(), b"{}");

        assert!(unpack(&pack("empty.zip", &[("x.txt", b"x")]), &root.join("empty")).is_err(), "không có ứng dụng");
        let _ = unpack(&pack("bad.zip", &[("../out.txt", b"x")]), &root.join("bad"));
        assert!(!root.join("out.txt").exists(), "không ghi ra ngoài");
        std::fs::write(root.join("cut.zip"), &std::fs::read(&good).unwrap()[..1000]).unwrap();
        assert!(unpack(&root.join("cut.zip"), &root.join("cut")).is_err(), "file hỏng");
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Thử với gói thật: FRAMELAB_ZIP=đường dẫn cargo test -p framelab-io real_package -- --ignored
    #[test]
    #[ignore = "cần một gói phát hành"]
    fn real_package() {
        let to = dir("real");
        println!("{}", unpack(Path::new(&std::env::var("FRAMELAB_ZIP").unwrap()), &to).unwrap().display());
    }

    #[test]
    fn swap_keeps_what_the_user_owns_and_undoes_a_failure() {
        let d = dir("swap");
        let (program, staged, old) = (d.join("app"), d.join("new"), d.join("old"));
        put(program.join("framelab-app.exe"), "cũ");
        put(program.join("examples/em27.json"), "người dùng đã sửa");
        put(program.join("webview2/runtime/x.dll"), "giữ");
        put(staged.join("framelab-app.exe"), "mới");
        put(staged.join("examples/em27.json"), "mẫu mới");
        put(staged.join("examples/khac.json"), "mẫu thêm");
        put(staged.join("driver/a.exe"), "thêm");
        swap(&staged, &program, &old).unwrap();
        let read = |f: &str| std::fs::read_to_string(program.join(f)).unwrap();
        assert_eq!([read("framelab-app.exe"), read("examples/em27.json"), read("examples/khac.json"), read("webview2/runtime/x.dll"), read("driver/a.exe")], ["mới", "người dùng đã sửa", "mẫu thêm", "giữ", "thêm"]);

        // Một thư mục nằm đúng chỗ của file cuối, và chỗ cất bản cũ bị chiếm: không thay được.
        let again = d.join("again");
        put(again.join("a.txt"), "a");
        put(again.join("framelab-app.exe"), "mới nữa");
        let blocked = d.join("blocked");
        put(blocked.join("framelab-app.exe/x"), "chặn");
        assert!(swap(&again, &program, &blocked).is_err());
        assert_eq!(read("framelab-app.exe"), "mới");
        assert!(!program.join("a.txt").exists(), "file đã thêm được rút lại");
        std::fs::remove_dir_all(d).unwrap();
    }
}
