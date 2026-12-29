//! Đưa ra danh sách thiết bị USB của máy này. Máy kia chọn, người ở máy này đồng ý từng thiết bị.

use crate::say;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io;
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::{Mutex, mpsc};
use tokio::time::timeout;

/// Máy nhận phải chờ lâu hơn khoảng này.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(60);

/// Những gì máy kia được biết. Không gửi số seri của thiết bị.
#[derive(Serialize, Deserialize)]
pub struct Item {
    pub bus: String,
    pub name: String,
    pub id: String,
    pub risky: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct State {
    devices: Vec<Device>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "PascalCase")]
struct Device {
    bus_id: Option<String>,
    description: String,
    instance_id: String,
    persisted_guid: Option<String>,
}

impl Device {
    fn item(&self) -> Item {
        Item {
            bus: self.bus_id.clone().unwrap_or_default(),
            name: self.description.clone(),
            id: usb_id(&self.instance_id),
            risky: risky(&self.description),
        }
    }
}

/// `USB\VID_0C45&PID_6366\SERI` thành `0C45:6366`.
fn usb_id(instance: &str) -> String {
    let part = |key: &str| instance.split_once(key).and_then(|(_, r)| r.get(..4)).unwrap_or("????");
    format!("{}:{}", part("VID_"), part("PID_"))
}

/// Tách nhầm những loại này thì máy có thể không điều khiển được, mất mạng hoặc mất dữ liệu.
fn risky(name: &str) -> bool {
    let name = name.to_lowercase();
    ["input", "keyboard", "mouse", "storage", "scsi", "hub", "bluetooth", "ethernet", "network", "wi-fi", "wifi", "wireless"]
        .iter()
        .any(|w| name.contains(w))
}

pub struct Host {
    usbipd: String,
    /// Busid đã đồng ý, kèm thiết bị lúc đó: cắm thiết bị khác vào cùng cổng thì phải hỏi lại.
    allowed: Mutex<HashMap<String, String>>,
    keyboard: Mutex<mpsc::UnboundedReceiver<String>>,
}

impl Host {
    pub fn new(usbipd: String) -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        std::thread::spawn(move || {
            for line in io::stdin().lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Self { usbipd, allowed: Mutex::default(), keyboard: Mutex::new(rx) }
    }

    async fn run(&self, args: &[&str]) -> io::Result<Vec<u8>> {
        let out = Command::new(&self.usbipd).args(args).stdin(std::process::Stdio::null()).output().await?;
        if out.status.success() {
            return Ok(out.stdout);
        }
        Err(io::Error::other(format!("usbipd: {}", String::from_utf8_lossy(&out.stderr).trim())))
    }

    async fn devices(&self) -> io::Result<Vec<Device>> {
        let state: State = serde_json::from_slice(&self.run(&["state"]).await?)?;
        Ok(state.devices.into_iter().filter(|d| d.bus_id.is_some()).collect())
    }

    pub async fn list(&self) -> io::Result<Vec<Item>> {
        Ok(self.devices().await?.iter().map(Device::item).collect())
    }

    async fn find(&self, bus: &str) -> io::Result<Device> {
        let found = self.devices().await?.into_iter().find(|d| d.bus_id.as_deref() == Some(bus));
        found.ok_or_else(|| io::Error::other("thiết bị không còn cắm ở máy kia"))
    }

    pub async fn check(&self, bus: &str) -> io::Result<()> {
        let device = self.find(bus).await?;
        if self.allowed.lock().await.get(bus) == Some(&device.instance_id) {
            return Ok(());
        }
        Err(io::Error::other("máy kia chưa đồng ý chia sẻ thiết bị này"))
    }

    /// Hỏi người ở máy này rồi mới tách thiết bị khỏi Windows.
    pub async fn ask(&self, bus: &str) -> io::Result<()> {
        // Giữ bàn phím từ đầu để mỗi lúc chỉ có một câu hỏi.
        let mut keyboard = self.keyboard.lock().await;
        if self.check(bus).await.is_ok() {
            return Ok(());
        }
        let device = self.find(bus).await?;
        while keyboard.try_recv().is_ok() {}
        let item = device.item();
        println!("\nMáy kia muốn dùng: {} [{}] ở cổng {bus}. Đồng ý thì máy này tạm mất thiết bị đó.", item.name, item.id);
        let yes = if item.risky { "VAN CHIA SE" } else { "C" };
        if item.risky {
            println!("CẢNH BÁO: có thể là bàn phím, chuột, ổ đĩa hoặc mạng của máy này.");
        }
        println!("Gõ {yes} rồi Enter để đồng ý, Enter để từ chối ({} giây):", ANSWER_WITHIN.as_secs());
        let answer = match timeout(ANSWER_WITHIN, keyboard.recv()).await {
            Ok(line) => line.unwrap_or_default(),
            Err(_) => {
                say("hết giờ, coi như từ chối");
                return Err(io::Error::other("không có ai trả lời ở máy kia"));
            }
        };
        if !(answer.trim() == yes || !item.risky && answer.trim().eq_ignore_ascii_case(yes)) {
            say("đã từ chối");
            return Err(io::Error::other("máy kia từ chối"));
        }
        // Trong lúc chờ, thiết bị ở cổng này có thể đã bị đổi.
        if self.find(bus).await?.instance_id != device.instance_id {
            return Err(io::Error::other("thiết bị ở cổng này vừa đổi, hãy chọn lại"));
        }
        if device.persisted_guid.is_none() {
            self.run(&["bind", "--busid", bus]).await?;
        }
        self.allowed.lock().await.insert(bus.into(), device.instance_id);
        say(format!("đã cho dùng {bus}"));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_serial_and_flags_risky_devices() {
        let json = r#"{"Devices":[{"BusId":"1-4","ClientIPAddress":null,"Description":"USB Input Device","InstanceId":"USB\\VID_046D&PID_C31C\\SERI123","IsForced":false,"PersistedGuid":null,"StubInstanceId":null}]}"#;
        let state: State = serde_json::from_str(json).unwrap();
        let sent = serde_json::to_string(&state.devices[0].item()).unwrap();
        assert_eq!(sent, r#"{"bus":"1-4","name":"USB Input Device","id":"046D:C31C","risky":true}"#);
        assert!(!risky("USB Serial Device (COM5)"));
        assert_eq!(usb_id("ROOT\\X"), "????:????");
    }
}
