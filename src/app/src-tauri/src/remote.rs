//! Kết nối từ xa: máy này dùng thiết bị ở máy khác (`client`), và chia sẻ thiết bị của mình (`agent`).

use crate::Result;
use framelab_io::LogSink;
use framelab_io::remote::agent::{Agent, Config, Status};
use framelab_io::remote::client::{Client, Machine, install};
use framelab_io::remote::usb::UsbStatus;
use framelab_io::remote::{Access, Invite, NEVER, Rights, Setups, data_dir};
use serde::Serialize;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, RwLock};

#[derive(Default)]
pub struct Remote {
    /// Mở khi cần tới lần đầu, để người không dùng thì không có gì được tạo ra.
    client: Mutex<Option<Arc<Client>>>,
    agent: RwLock<Option<Agent>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    key: String,
    machines: Vec<Machine>,
    relay_only: bool,
    share: String,
    auto: bool,
}

#[derive(Serialize)]
pub struct InvitePreview {
    name: String,
    devices: Rights,
    setups: Setups,
    /// None là không hết hạn.
    expires: Option<u64>,
    /// Mã cố định, cần nhập thêm mật khẩu.
    password: bool,
}

fn share_file() -> std::path::PathBuf {
    data_dir("share").join("share.json")
}

/// Có file này là tự chia sẻ lại khi mở FrameLab.
fn auto_file() -> std::path::PathBuf {
    data_dir("share").join("auto")
}

pub fn set_auto(on: bool) -> std::io::Result<()> {
    if on {
        std::fs::create_dir_all(data_dir("share"))?;
        return std::fs::write(auto_file(), "");
    }
    match std::fs::remove_file(auto_file()) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

impl Remote {
    pub async fn client(&self) -> Result<Arc<Client>> {
        let mut c = self.client.lock().await;
        if let Some(c) = &*c {
            return Ok(c.clone());
        }
        let new = Arc::new(Client::open(&data_dir("app")).map_err(|e| e.to_string())?);
        install(new.clone());
        *c = Some(new.clone());
        Ok(new)
    }

    pub async fn info(&self) -> Result<Info> {
        let c = self.client().await?;
        let share = std::fs::read_to_string(share_file()).unwrap_or("{}".into());
        Ok(Info { key: c.key(), machines: c.machines(), relay_only: c.relay_only(), share, auto: auto_file().is_file() })
    }

    pub fn preview(code: &str) -> Result<InvitePreview> {
        let i = Invite::decode(code)?;
        Ok(InvitePreview { name: i.name, devices: i.devices, setups: i.setups, expires: Some(i.expires).filter(|e| *e != NEVER), password: i.password })
    }

    pub async fn start_share(&self, config: &str, log: LogSink) -> Result<()> {
        let mut agent = self.agent.write().await;
        if agent.is_some() {
            return Ok(());
        }
        let parsed = Config::parse(config)?;
        let started = Agent::start(&data_dir("share"), parsed, log).await.map_err(|e| e.to_string())?;
        std::fs::write(share_file(), config).map_err(|e| e.to_string())?;
        *agent = Some(started);
        Ok(())
    }

    /// Chia sẻ lại với cấu hình lần trước, nếu người dùng đã chọn như vậy.
    pub async fn resume_share(&self, log: LogSink) -> Result<()> {
        if !auto_file().is_file() {
            return Ok(());
        }
        let Ok(config) = std::fs::read_to_string(share_file()) else { return Ok(()) };
        let done = self.start_share(&config, log.clone()).await;
        if let Err(e) = &done {
            // Cửa sổ có thể đang ẩn, nên phải để lại trong log.
            log.send(framelab_core::LogEvent::Error(e.clone()));
        }
        done
    }

    /// Cắm lại những thiết bị USB đang dùng ở lần trước. Chưa ghép nối máy nào thì không tạo gì.
    pub async fn restore_usb(&self, log: LogSink) {
        if !data_dir("app").join("machines.json").is_file() {
            return;
        }
        let Ok(c) = self.client().await else { return };
        for (machine, device) in c.wanted_usb() {
            let _ = c.plug_usb(&machine, &device, log.clone());
        }
    }

    /// None trong Err: đang bận, giao diện giữ trạng thái cũ.
    pub fn usb_status(&self) -> std::result::Result<Vec<UsbStatus>, ()> {
        Ok(self.client.try_lock().map_err(|_| ())?.as_ref().map(|c| c.usb_status()).unwrap_or_default())
    }

    pub async fn stop_share(&self) {
        let agent = self.agent.write().await.take();
        if let Some(a) = agent {
            a.stop().await;
        }
    }

    /// Báo cho các máy khác trước khi thoát.
    pub async fn close(&self) {
        self.stop_share().await;
        if let Some(c) = &*self.client.lock().await {
            c.close_usb().await;
            c.close().await;
        }
    }

    pub async fn with_agent<T>(&self, f: impl AsyncFnOnce(&Agent) -> Result<T>) -> Result<T> {
        match &*self.agent.read().await {
            Some(a) => f(a).await,
            None => Err(framelab_core::ts!("Chưa bật chia sẻ", "Sharing is off", "尚未开启共享").into()),
        }
    }

    pub async fn invite(&self, devices: Vec<String>, access: Access, minutes: Option<u64>) -> Result<String> {
        let rights: Rights = devices.into_iter().map(|d| (d, access)).collect();
        let valid = minutes.map(|m| Duration::from_secs(m.clamp(1, 7 * 24 * 60) * 60));
        self.with_agent(async |a| a.invite(rights, valid).await).await
    }

    /// None trong Err: đang bận, giao diện giữ trạng thái cũ.
    pub fn share_status(&self) -> std::result::Result<Option<Status>, ()> {
        Ok(self.agent.try_read().map_err(|_| ())?.as_ref().map(Agent::status))
    }
}
