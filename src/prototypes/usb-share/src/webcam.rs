//! Đếm khung hình webcam qua Media Foundation, để so lúc cắm trực tiếp với lúc đi qua P2P.
//!
//! Chỉ đếm số khung, cỡ và khoảng cách giữa chúng; nội dung hình không được đọc hay lưu.

use std::io;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree};
use windows::core::{GUID, PWSTR, Result};

const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
/// Không có khung nào trong thời gian này thì coi như hình đã đứng hẳn.
const STUCK: Duration = Duration::from_secs(20);

enum Event {
    Name(String),
    Mode(String),
    Frame(usize),
    End(Result<()>),
}

pub fn run(name: String, seconds: u64, list: bool) -> io::Result<()> {
    if list {
        for d in unsafe { cameras() }? {
            println!("{}", d.0);
        }
        return Ok(());
    }
    // ReadSample có thể chờ mãi khi thiết bị đứng, nên đọc ở luồng riêng.
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let end = unsafe { read(&name, seconds, &tx) };
        let _ = tx.send(Event::End(end));
    });
    let mut frames: Vec<(Instant, usize)> = Vec::new();
    loop {
        match rx.recv_timeout(STUCK) {
            Ok(Event::Name(n)) => println!("camera: {n}"),
            Ok(Event::Mode(m)) => {
                report(&mut frames);
                println!("{m}");
            }
            Ok(Event::Frame(n)) => frames.push((Instant::now(), n)),
            Ok(Event::End(end)) => {
                report(&mut frames);
                return end.map_err(io::Error::other);
            }
            Err(_) => {
                report(&mut frames);
                return Err(io::Error::other(format!("không có khung hình nào trong {} giây", STUCK.as_secs())));
            }
        }
    }
}

fn report(frames: &mut Vec<(Instant, usize)>) {
    let all = std::mem::take(frames);
    let [first, .., last] = &all[..] else {
        if !all.is_empty() {
            println!("  chỉ có 1 khung hình");
        }
        return;
    };
    let time = (last.0 - first.0).as_secs_f64();
    let bytes: usize = all[1..].iter().map(|f| f.1).sum();
    let gap = all.windows(2).map(|w| w[1].0 - w[0].0).max().unwrap_or_default();
    println!(
        "  {} khung trong {time:.1} s = {:.1} hình/giây, {:.1} Mbit/s, khoảng trống dài nhất {} ms",
        all.len(),
        (all.len() - 1) as f64 / time,
        bytes as f64 * 8.0 / time / 1e6,
        gap.as_millis()
    );
}

unsafe fn cameras() -> Result<Vec<(String, IMFActivate)>> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 1)?;
        let attributes = attributes.expect("MFCreateAttributes đã thành công");
        attributes.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
        let (mut list, mut count) = (std::ptr::null_mut(), 0);
        MFEnumDeviceSources(&attributes, &mut list, &mut count)?;
        let mut found = Vec::new();
        for i in 0..count as usize {
            let Some(d) = (*list.add(i)).take() else { continue };
            let (mut text, mut n) = (PWSTR::null(), 0);
            let name = match d.GetAllocatedString(&MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &mut text, &mut n) {
                Ok(()) => text.to_string().unwrap_or_default(),
                Err(_) => String::new(),
            };
            CoTaskMemFree(Some(text.0 as _));
            found.push((name, d));
        }
        CoTaskMemFree(Some(list as _));
        Ok(found)
    }
}

/// Tên kiểu ảnh: bốn ký tự đầu của GUID.
fn kind(g: &GUID) -> String {
    String::from_utf8_lossy(&g.data1.to_le_bytes()).trim_end().to_string()
}

unsafe fn read(name: &str, seconds: u64, tx: &mpsc::Sender<Event>) -> Result<()> {
    unsafe {
        let wanted = name.to_lowercase();
        let Some((name, device)) = cameras()?.into_iter().find(|d| d.0.to_lowercase().contains(&wanted)) else {
            return Err(windows::core::Error::new(MF_E_NOT_FOUND, "không thấy camera nào khớp"));
        };
        let _ = tx.send(Event::Name(name));
        let source: IMFMediaSource = device.ActivateObject()?;
        let reader = MFCreateSourceReaderFromMediaSource(&source, None)?;
        let mut modes = Vec::new();
        for i in 0.. {
            let Ok(t) = reader.GetNativeMediaType(VIDEO, i) else { break };
            let (size, rate) = (t.GetUINT64(&MF_MT_FRAME_SIZE)?, t.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(1));
            let fps = (rate >> 32) as f64 / (rate as u32).max(1) as f64;
            modes.push((kind(&t.GetGUID(&MF_MT_SUBTYPE)?), (size >> 32) as u32, size as u32, fps, t));
        }
        // Ảnh nén lớn nhất, rồi ảnh thô 640x480: một bên nhẹ, một bên nặng cho đường mạng.
        let compressed = modes.iter().filter(|m| m.0 == "MJPG").max_by_key(|m| (m.1 * m.2, m.3 as u32));
        let raw = modes.iter().filter(|m| m.0 == "YUY2" && (m.1, m.2) == (640, 480)).max_by_key(|m| m.3 as u32);
        let mut chosen: Vec<_> = compressed.into_iter().chain(raw).collect();
        if chosen.is_empty() {
            chosen.extend(modes.first());
        }
        for (kind, w, h, fps, t) in chosen {
            reader.SetCurrentMediaType(VIDEO, None, t)?;
            let _ = tx.send(Event::Mode(format!("{kind} {w}x{h}, camera hứa {fps:.0} hình/giây")));
            // Tính từ khung đầu, vì camera cần thời gian khởi động.
            let mut end = None;
            while end.is_none_or(|e| Instant::now() < e) {
                let (mut flags, mut sample) = (0, None);
                reader.ReadSample(VIDEO, 0, None, Some(&mut flags), None, Some(&mut sample))?;
                if flags & (MF_SOURCE_READERF_ERROR.0 | MF_SOURCE_READERF_ENDOFSTREAM.0) as u32 != 0 {
                    return Err(windows::core::Error::new(MF_E_END_OF_STREAM, "camera ngừng gửi"));
                }
                if let Some(s) = sample {
                    end.get_or_insert_with(|| Instant::now() + Duration::from_secs(seconds));
                    let _ = tx.send(Event::Frame(s.GetTotalLength()? as usize));
                }
            }
        }
        source.Shutdown()
    }
}
