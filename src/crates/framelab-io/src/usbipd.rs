//! usbipd-win ở máy có thiết bị USB: xem có gì, và thiết bị nào đã được đưa ra.
//!
//! usbipd-win là chương trình riêng (GPL-3.0) do người dùng tự cài; ở đây chỉ gọi nó.

use crate::firewall::{self, Exposed};
use crate::{names, system};
use framelab_core::{tr, ts};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::PathBuf;
use std::process::Stdio;
use tokio::process::Command;

#[derive(Debug, Clone)]
pub struct Usbipd {
    exe: PathBuf,
    pub(crate) port: u16,
}

impl Default for Usbipd {
    /// Hai biến môi trường để bài test dùng bản giả. Phần chạy với quyền quản trị dùng `installed_exe`.
    fn default() -> Self {
        Self {
            exe: std::env::var_os("FRAMELAB_USBIPD").map_or_else(installed_exe, PathBuf::from),
            port: std::env::var("FRAMELAB_USBIPD_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(3240),
        }
    }
}

pub fn installed_exe() -> PathBuf {
    system::programs().join(r"usbipd-win\usbipd.exe")
}

/// Loại thiết bị mà tách nhầm thì máy khó dùng tiếp hoặc mất dữ liệu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Risk {
    Input,
    Storage,
    Network,
}

#[derive(Debug, Clone, Serialize)]
pub struct UsbDevice {
    pub bus: String,
    /// Tên ngắn, để đặt cho thiết bị khi chia sẻ.
    pub name: String,
    /// Tên kèm hãng và model, để nhận ra thiết bị.
    pub label: String,
    /// Tên theo driver, từ usbipd-win.
    pub driver: String,
    /// Thiết bị gồm những gì: camera, âm thanh, COM5.
    pub parts: Vec<String>,
    /// VID:PID
    pub id: String,
    /// Tên trong Windows, có số seri nếu thiết bị có: nhận ra đúng thiết bị khi cắm lại.
    pub instance: String,
    /// Đã `usbipd bind`.
    pub bound: bool,
    pub risk: Option<Risk>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct State {
    devices: Vec<Raw>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Raw {
    bus_id: Option<String>,
    description: String,
    instance_id: String,
    persisted_guid: Option<String>,
}

impl Usbipd {
    #[cfg(all(test, windows))]
    pub fn fake(exe: PathBuf, port: u16) -> Self {
        Self { exe, port }
    }

    pub fn installed(&self) -> bool {
        self.exe.is_file()
    }

    /// Máy khác trong mạng có lấy được thiết bị mà không qua FrameLab không. Bản giả của bài test thì không xét.
    pub fn exposed(&self) -> Option<Exposed> {
        (self.exe == installed_exe()).then(firewall::exposed)?
    }

    /// Thiết bị đang cắm.
    pub async fn devices(&self) -> io::Result<Vec<UsbDevice>> {
        if !self.installed() {
            return Err(io::Error::new(io::ErrorKind::NotFound, ts!("máy này chưa cài usbipd-win", "usbipd-win is not installed on this computer", "此电脑尚未安装 usbipd-win")));
        }
        let mut command = Command::new(&self.exe);
        command.arg("state").stdin(Stdio::null()).kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let out = command.output().await?;
        if !out.status.success() {
            let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(io::Error::other(tr!("usbipd-win báo lỗi: {why}", "usbipd-win reported an error: {why}", "usbipd-win 报错：{why}")));
        }
        parse(&out.stdout)
    }
}

fn parse(json: &[u8]) -> io::Result<Vec<UsbDevice>> {
    let state: State = serde_json::from_slice(json).map_err(io::Error::other)?;
    let device = |d: Raw| {
        let bus = d.bus_id.filter(|b| is_bus(b))?;
        let id = usb_id(&d.instance_id)?;
        let known = names::of(&d.instance_id, &d.description);
        Some(UsbDevice {
            bus,
            risk: risk(&d.instance_id, &d.description).or_else(|| risk(&d.instance_id, &known.name)),
            id,
            label: known.label(),
            name: known.name,
            driver: d.description,
            parts: names::parts(&d.instance_id),
            instance: d.instance_id,
            bound: d.persisted_guid.is_some(),
        })
    };
    Ok(state.devices.into_iter().filter_map(device).collect())
}

/// Còn thiết bị nào được phép chia sẻ không, kể cả cái đang rút. `json` là kết quả của `usbipd state`.
pub fn any_bound(json: &[u8]) -> io::Result<bool> {
    let state: State = serde_json::from_slice(json).map_err(io::Error::other)?;
    Ok(state.devices.iter().any(|d| d.persisted_guid.is_some()))
}

/// Busid như `1-4` hay `2-1.3`. Nó đi vào dòng lệnh, và có thể tới từ máy khác.
pub fn is_bus(bus: &str) -> bool {
    let number = |s: &str| !s.is_empty() && s.len() <= 3 && s.bytes().all(|b| b.is_ascii_digit());
    bus.len() < 32 && bus.split_once('-').is_some_and(|(hub, ports)| number(hub) && ports.split('.').all(number))
}

/// `USB\VID_0C45&PID_6366\SERI` thành `0C45:6366`.
fn usb_id(instance: &str) -> Option<String> {
    let part = |key: &str| Some(instance.split_once(key)?.1.get(..4)?.to_uppercase());
    Some(format!("{}:{}", part("VID_")?, part("PID_")?))
}

fn risk(instance: &str, name: &str) -> Option<Risk> {
    let name = name.to_lowercase();
    let named = |words: &[&str]| words.iter().any(|w| name.contains(w));
    let classes = classes(instance);
    // Thứ tự theo mức phiền khi mất.
    if classes.contains(&Risk::Input) || named(&["keyboard", "mouse"]) {
        Some(Risk::Input)
    } else if classes.contains(&Risk::Storage) || named(&["storage", "scsi", "card reader"]) {
        Some(Risk::Storage)
    } else if classes.contains(&Risk::Network) || named(&["bluetooth", "ethernet", "wireless", "wi-fi"]) {
        Some(Risk::Network)
    } else {
        None
    }
}

/// Loại mà Windows đã xếp cho thiết bị có VID và PID này.
pub(crate) fn seen_by_windows(vid: u16, pid: u16) -> Vec<Risk> {
    classes(&format!(r"USB\VID_{vid:04X}&PID_{pid:04X}\"))
}

/// Loại theo Windows của mọi phần trong thiết bị. Thiết bị khác cùng VID:PID cũng được tính, vì cùng loại.
#[cfg(windows)]
fn classes(instance: &str) -> Vec<Risk> {
    let Some(model) = instance.split('\\').nth(1) else { return vec![] };
    let mut found = Vec::new();
    for bus in ["USB", "HID"] {
        let Ok(root) = windows_registry::LOCAL_MACHINE.open(format!(r"SYSTEM\CurrentControlSet\Enum\{bus}")) else { continue };
        let Ok(models) = root.keys() else { continue };
        for m in models.filter(|m| m.get(..model.len()).is_some_and(|s| s.eq_ignore_ascii_case(model)) && matches!(m.as_bytes().get(model.len()), None | Some(b'&'))) {
            let Ok(key) = root.open(&m) else { continue };
            let Ok(instances) = key.keys() else { continue };
            for i in instances {
                let Ok(node) = key.open(&i) else { continue };
                let class = node.get_string("ClassGUID").unwrap_or_default();
                let compatible = node.get_multi_string("CompatibleIDs").unwrap_or_default();
                found.extend(class_risk(&class, &compatible));
            }
        }
    }
    found
}

#[cfg(not(windows))]
fn classes(_: &str) -> Vec<Risk> {
    vec![]
}

#[cfg_attr(not(windows), allow(dead_code))]
fn class_risk(class: &str, compatible: &[String]) -> Option<Risk> {
    let usb = |text: &str| compatible.iter().any(|c| c.to_ascii_lowercase().starts_with(&format!(r"usb\{text}")));
    match class.trim_start_matches('{').get(..8).unwrap_or_default().to_ascii_lowercase().as_str() {
        "4d36e96b" | "4d36e96f" => Some(Risk::Input),                // Keyboard, Mouse
        "4d36e967" | "4d36e97b" | "4d36e970" => Some(Risk::Storage), // DiskDrive, SCSIAdapter, MTD
        "4d36e972" | "e0cbf06c" => Some(Risk::Network),              // Net, Bluetooth
        _ if usb("class_03&subclass_01&prot_01") || usb("class_03&subclass_01&prot_02") => Some(Risk::Input),
        _ if usb("class_08") => Some(Risk::Storage),
        _ if usb("class_e0") => Some(Risk::Network),
        _ => None,
    }
}

/// VirtualBox dùng chung driver với usbipd-win.
pub fn has_virtualbox() -> bool {
    #[cfg(windows)]
    return windows_registry::LOCAL_MACHINE.open(r"SOFTWARE\Oracle\VirtualBox").is_ok();
    #[cfg(not(windows))]
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_state_of_usbipd() {
        let json = br#"{"Devices":[
            {"BusId":"1-4","ClientIPAddress":null,"Description":"USB Serial Device","InstanceId":"USB\\VID_1eab&PID_FFF1\\A1","IsForced":false,"PersistedGuid":"x","StubInstanceId":null},
            {"BusId":null,"ClientIPAddress":null,"Description":"Unplugged","InstanceId":"USB\\VID_1111&PID_2222\\Z","IsForced":false,"PersistedGuid":"y","StubInstanceId":null},
            {"BusId":"1-5.2","ClientIPAddress":null,"Description":"Realtek USB 2.0 Card Reader","InstanceId":"USB\\VID_FFF2&PID_FFF3\\5&1","IsForced":false,"PersistedGuid":null,"StubInstanceId":null}]}"#;
        let d = parse(json).unwrap();
        assert_eq!(d.len(), 2);
        assert_eq!((d[0].bus.as_str(), d[0].id.as_str(), d[0].bound, d[0].risk), ("1-4", "1EAB:FFF1", true, None));
        assert_eq!((d[1].bus.as_str(), d[1].bound, d[1].risk), ("1-5.2", false, Some(Risk::Storage)));
        assert!(parse(b"{}").is_err());
        assert!(any_bound(json).unwrap());
        assert!(!any_bound(br#"{"Devices":[]}"#).unwrap());
        // Chỉ còn cái đang rút.
        assert!(any_bound(br#"{"Devices":[{"BusId":null,"Description":"x","InstanceId":"y","PersistedGuid":"z"}]}"#).unwrap());
    }

    #[test]
    fn knows_risky_classes_and_bad_bus_ids() {
        let ids = |s: &str| vec![s.to_string()];
        assert_eq!(class_risk("{4d36e96b-e325-11ce-bfc1-08002be10318}", &[]), Some(Risk::Input));
        assert_eq!(class_risk("", &ids(r"USB\Class_03&SubClass_01&Prot_01")), Some(Risk::Input));
        assert_eq!(class_risk("", &ids(r"USB\Class_08&SubClass_06&Prot_50")), Some(Risk::Storage));
        assert_eq!(class_risk("", &ids(r"USB\Class_0e&SubClass_03&Prot_00")), None);
        assert!(["1-4", "12-1.3.2"].iter().all(|b| is_bus(b)));
        assert!(["", "1", "-1", "1-", "1-4 -a", "--all", "1-4.", "1-\u{661}"].iter().all(|b| !is_bus(b)));
    }
}
