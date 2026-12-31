//! Bản thử: chia sẻ cả thiết bị USB qua P2P (iroh).
//!
//! `share` chạy cạnh một máy chủ USB/IP (usbipd-win, usbipd của Linux, hoặc `device` ở đây), `use` chạy
//! ở máy nhận có usbip-win2. FrameLab chỉ chuyển tiếp luồng USB/IP, không hiểu nội dung URB.

mod device;
mod measure;
mod offer;
mod tunnel;
#[cfg(windows)]
mod webcam;

use std::process::ExitCode;

const USAGE: &str = "Cách dùng:
  usb-share share <busid> [--server 127.0.0.1:3240] [--relay public|none]
                                    chia sẻ một thiết bị đã được máy chủ USB/IP đưa ra, in mã để dùng
  usb-share offer [--usbipd <đường dẫn>] [--code-file <file>] [--server ...] [--relay ...]
                                    đưa ra danh sách thiết bị USB, máy kia chọn, máy này đồng ý (cần quyền quản trị)
  usb-share use <mã> [--relay-only] [--low-latency]
                                    cắm thiết bị đó vào Windows của máy này, tự cắm lại khi mất
  usb-share device [--port 3240] [--as keyboard|hidden-keyboard]
                                    máy chủ USB/IP với một thiết bị HID thử (busid 1-1), trả lại mọi gói nhận;
                                    --as: giả bàn phím, không gửi phím nào, để thử việc chặn
  usb-share measure [--seconds 10]  đo thời gian đi về với thiết bị HID thử, qua Windows
  usb-share webcam [--name <phần tên>] [--seconds 10] [--list]
                                    đếm khung hình webcam gửi về, không xem và không lưu ảnh";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().any(|a| a == name);
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let result = match (args.first().map(String::as_str), args.get(1)) {
        (Some("measure"), _) => measure::run(value("--seconds").and_then(|s| s.parse().ok()).unwrap_or(10)),
        #[cfg(windows)]
        (Some("webcam"), _) => webcam::run(
            value("--name").unwrap_or_default(),
            value("--seconds").and_then(|s| s.parse().ok()).unwrap_or(10),
            flag("--list"),
        ),
        (Some("device"), _) => {
            let role = match value("--as").as_deref() {
                Some("keyboard") => device::Role::Keyboard,
                Some("hidden-keyboard") => device::Role::HiddenKeyboard,
                _ => device::Role::Vendor,
            };
            block(device::run(value("--port").and_then(|p| p.parse().ok()).unwrap_or(3240), role))
        }
        (Some(what @ ("share" | "offer")), bus) if what == "offer" || bus.is_some() => block(async {
            let offer = match bus {
                Some(bus) if what == "share" => tunnel::Offer::One(bus.clone()),
                _ => tunnel::Offer::Any(offer::Host::new(
                    value("--usbipd").unwrap_or_else(|| r"C:\Program Files\usbipd-win\usbipd.exe".into()),
                )),
            };
            let server = value("--server").unwrap_or_else(|| "127.0.0.1:3240".into());
            tunnel::share(offer, server, value("--relay").as_deref() != Some("none"), value("--code-file")).await
        }),
        (Some("use"), Some(code)) => block(tunnel::attach(code.clone(), flag("--relay-only"), flag("--low-latency"))),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Lỗi: {e}");
            ExitCode::FAILURE
        }
    }
}

fn block(f: impl Future<Output = std::io::Result<()>>) -> std::io::Result<()> {
    tokio::runtime::Runtime::new()?.block_on(f)
}

/// In kèm giờ tính từ lúc chạy, để đọc được thời gian mất và nối lại.
pub fn say(text: impl std::fmt::Display) {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    println!("{:.3} {text}", t.as_secs_f64() % 100_000.0);
}
