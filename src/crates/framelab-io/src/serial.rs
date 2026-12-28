//! Cổng COM có sẵn: cổng trên máy, USB-to-COM, thiết bị USB CDC, Bluetooth, com0com.

use framelab_core::{tr, ts};
use crate::link::{Control, Hub, Line, LinkEvent, Once, Out, Pacer};
use crate::ports;
use framelab_core::LogEvent;
use framelab_core::config::{FlowControl, PortRef, Serial};
use serial2_tokio::{self as s2, SerialPort, Settings};
use std::io;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{Instant, sleep, sleep_until};

fn apply(s: &mut Settings, line: &Line) -> io::Result<()> {
    let bad = |what| io::Error::new(io::ErrorKind::InvalidInput, tr!("không hỗ trợ {what}", "{what} is not supported", "不支持{what}"));
    s.set_baud_rate(line.baud)?;
    s.set_char_size(match line.data_bits {
        5 => s2::CharSize::Bits5,
        6 => s2::CharSize::Bits6,
        7 => s2::CharSize::Bits7,
        8 => s2::CharSize::Bits8,
        _ => return Err(bad(ts!("số bit dữ liệu này", "this number of data bits", "此数据位数"))),
    });
    s.set_parity(match line.parity {
        0 => s2::Parity::None,
        1 => s2::Parity::Odd,
        2 => s2::Parity::Even,
        _ => return Err(bad("parity mark/space")),
    });
    s.set_stop_bits(match line.stop {
        0 => s2::StopBits::One,
        2 => s2::StopBits::Two,
        _ => return Err(bad("1.5 stop bit")),
    });
    Ok(())
}

/// Cổng đang mở.
///
/// Đổi thông số và đóng cổng là lời gọi đồng bộ, phải chờ driver. Nếu đầu kia là cổng ảo của chính
/// FrameLab thì driver lại chờ chúng ta, nên làm trên luồng async có thể tự khoá.
struct Handle(Option<Arc<SerialPort>>);

impl Handle {
    fn port(&self) -> &Arc<SerialPort> {
        self.0.as_ref().expect("chỉ rỗng khi đang huỷ")
    }

    async fn blocking(&self, f: impl FnOnce(&SerialPort) -> io::Result<()> + Send + 'static) -> io::Result<()> {
        let port = self.port().clone();
        tokio::task::spawn_blocking(move || f(&port)).await.map_err(io::Error::other)?
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let port = self.0.take();
        std::thread::spawn(move || drop(port));
    }
}

/// `shown`: tên để báo cho người dùng, khi khác tên thật.
fn open(port: &PortRef, shown: Option<&str>, cfg: &Serial) -> io::Result<(SerialPort, String)> {
    let name = match port {
        PortRef::Name(n) => n.clone(),
        PortRef::Usb { vid, pid, serial } => ports::find_usb(*vid, *pid, serial.as_deref())?,
        PortRef::Virtual => unreachable!("cổng ảo do vport xử lý"),
    };
    let opened = SerialPort::open(&name, |mut s: Settings| {
        s.set_raw();
        apply(&mut s, &Line::of(cfg))?;
        s.set_flow_control(match cfg.flow_control {
            FlowControl::None => s2::FlowControl::None,
            FlowControl::RtsCts => s2::FlowControl::RtsCts,
            FlowControl::XonXoff => s2::FlowControl::XonXoff,
        });
        Ok(s)
    });
    let name = shown.map_or(name, Into::into);
    let opened = opened.map_err(|e| {
        let why = match e.kind() {
            io::ErrorKind::NotFound => ts!("không có cổng này", "there is no such port", "没有此端口").to_string(),
            io::ErrorKind::PermissionDenied => ts!("chương trình khác đang dùng", "another program is using it", "正被其他程序占用").to_string(),
            _ => e.to_string(),
        };
        io::Error::new(e.kind(), format!("{name}: {why}"))
    })?;
    opened.set_dtr(cfg.dtr)?;
    if cfg.flow_control != FlowControl::RtsCts {
        opened.set_rts(cfg.rts)?;
    }
    Ok((opened, name))
}

/// Giữ cổng mở, và mở lại mỗi khi mất.
pub async fn run(port: PortRef, shown: Option<String>, cfg: Serial, hub: Hub) {
    let mut once = Once::default();
    loop {
        // Mở cổng có thể lâu (Bluetooth, driver treo), nên không làm trên luồng chung.
        let (p, s, c) = (port.clone(), shown.clone(), cfg.clone());
        match tokio::task::spawn_blocking(move || open(&p, s.as_deref(), &c)).await {
            Ok(Ok((port, name))) => {
                once.clear();
                session(Handle(Some(Arc::new(port))), name, &cfg, &hub).await;
            }
            Ok(Err(e)) => once.report(&hub.log, tr!("Chưa mở được {e}. Sẽ thử lại", "Not opened yet: {e}. Will retry", "尚未打开 {e}，将重试")),
            Err(_) => return,
        }
        sleep(Duration::from_millis(cfg.reconnect_ms.max(10))).await;
    }
}

async fn session(port: Handle, name: String, cfg: &Serial, hub: &Hub) {
    let (id, conn, mut queue) = hub.conn(name.clone(), true);
    hub.send(LinkEvent::Opened(id, conn)).await;
    let read = async {
        let mut buf = vec![0; 4096];
        loop {
            match port.port().read(&mut buf).await {
                Ok(0) => sleep(Duration::from_millis(1)).await,
                Ok(n) => hub.send(LinkEvent::Data(id, buf[..n].to_vec())).await,
                Err(e) => return e,
            }
        }
    };
    let write = async {
        let mut line = Line::of(cfg);
        let mut sent = Pacer(Instant::now());
        while let Some(out) = queue.recv().await {
            match out {
                Out::Data(bytes) => {
                    port.port().write_all(&bytes).await?;
                    sent.add(line.duration(bytes.len()));
                }
                Out::Control(Control::Line(new)) if new == line => {}
                Out::Control(Control::Line(new)) => {
                    sleep_until(sent.0).await; // byte cũ phải đi hết với baud cũ
                    let set = move |port: &SerialPort| {
                        let mut s = port.get_configuration()?;
                        apply(&mut s, &new)?;
                        port.set_configuration(&s)
                    };
                    match port.blocking(set).await {
                        Ok(()) => {
                            line = new;
                            hub.log.send(LogEvent::Note(tr!("{name} đổi sang {new}", "{name} changed to {new}", "{name} 已改为 {new}")));
                        }
                        Err(e) => hub.log.send(LogEvent::Error(tr!("{name} không đổi được sang {new}: {e}", "{name} could not change to {new}: {e}", "{name} 无法改为 {new}：{e}"))),
                    }
                }
                Out::Control(Control::Signals(dtr, rts)) => {
                    let set_rts = cfg.flow_control != FlowControl::RtsCts;
                    let set = move |port: &SerialPort| {
                        port.set_dtr(dtr)?;
                        if set_rts { port.set_rts(rts) } else { Ok(()) }
                    };
                    port.blocking(set).await?;
                }
            }
        }
        sleep_until(sent.0 + Duration::from_millis(20)).await;
        Ok::<_, io::Error>(())
    };
    let end = tokio::select! {
        e = read => Err(e),
        r = write => r,
    };
    if let Err(e) = end {
        hub.log.send(LogEvent::Error(tr!("Mất {name}: {e}", "Lost {name}: {e}", "{name} 已断开：{e}")));
    }
    hub.send(LinkEvent::Closed(id)).await;
}
