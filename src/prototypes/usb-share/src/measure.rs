//! Dùng thiết bị HID thử như một phần mềm bình thường, và đo thời gian đi về.

use crate::device::{PID, REPORT, VID};
use crate::say;
use std::fs::File;
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

pub fn run(seconds: u64) -> io::Result<()> {
    let end = Instant::now() + Duration::from_secs(seconds);
    let (mut times, mut wrong, mut n) = (Vec::new(), 0, 0u64);
    let mut device: Option<File> = None;
    while Instant::now() < end {
        let Some(d) = &mut device else {
            device = find().and_then(|p| File::options().read(true).write(true).open(p).ok());
            if device.is_some() {
                say("phần mềm mở được thiết bị");
            } else {
                std::thread::sleep(Duration::from_millis(50));
            }
            continue;
        };
        n += 1;
        // Byte đầu là số report, luôn 0 với thiết bị này.
        let mut out = [0; REPORT + 1];
        out[1..9].copy_from_slice(&n.to_le_bytes());
        let mut back = [0; REPORT + 1];
        let start = Instant::now();
        match d.write_all(&out).and_then(|_| d.read_exact(&mut back)) {
            Ok(()) => {
                let t = start.elapsed();
                wrong += (back != out) as u32;
                if t > Duration::from_secs(1) {
                    say(format!("một lượt mất {:.1} s", t.as_secs_f64()));
                }
                times.push(t);
            }
            Err(e) => {
                say(format!("thiết bị mất khi đang dùng, báo lỗi sau {:.1} s: {e}", start.elapsed().as_secs_f64()));
                device = None;
            }
        }
    }
    times.sort();
    if times.is_empty() {
        return Err(io::Error::other("không có lượt nào đi về"));
    }
    let at = |p: usize| times[(times.len() - 1) * p / 100].as_secs_f64() * 1000.0;
    println!("{} lượt, sai {wrong}; ms: ít nhất {:.2}, giữa {:.2}, 95% {:.2}, 99% {:.2}, nhiều nhất {:.2}", times.len(), at(0), at(50), at(95), at(99), at(100));
    Ok(())
}

#[cfg(windows)]
fn find() -> Option<String> {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{CM_Get_Device_Interface_List_SizeW, CM_Get_Device_Interface_ListW};
    use windows_sys::Win32::Devices::HumanInterfaceDevice::HidD_GetHidGuid;
    unsafe {
        let mut guid = std::mem::zeroed();
        HidD_GetHidGuid(&mut guid);
        let mut size = 0;
        if CM_Get_Device_Interface_List_SizeW(&mut size, &guid, std::ptr::null(), 0) != 0 {
            return None;
        }
        let mut list = vec![0; size as usize];
        if CM_Get_Device_Interface_ListW(&guid, std::ptr::null(), list.as_mut_ptr(), size, 0) != 0 {
            return None;
        }
        let want = format!("vid_{VID:04x}&pid_{PID:04x}");
        list.split(|c| *c == 0).map(String::from_utf16_lossy).find(|p| p.to_lowercase().contains(&want))
    }
}

#[cfg(not(windows))]
fn find() -> Option<String> {
    None
}
