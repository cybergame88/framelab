# usb-share: thử chia sẻ cả thiết bị USB qua P2P

Bản thử của giai đoạn 7, chưa nằm trong ứng dụng.

```text
thiết bị → máy chủ USB/IP (usbipd-win) → usb-share share ══ iroh, mã hoá ══ usb-share use → usbip-win2 → Windows
```

`usb-share` chỉ chuyển tiếp luồng USB/IP. Mã không lấy từ USBAnywhere hay usbipd-win (đều GPLv3); usbipd-win chỉ được dùng như một chương trình riêng, do người dùng tự cài.

## Thử với thiết bị giả

```powershell
cd src/prototypes/usb-share
cargo build --release
usb-share device --port 3240      # cửa sổ 1: thiết bị HID trả lại mọi gói nhận
usb-share share 1-1               # cửa sổ 2: in mã
usb-share use <mã>                # cửa sổ 3: cắm vào Windows
usb-share measure                 # cửa sổ 4: đo thời gian đi về
```

## Thử với thiết bị thật

`node package/make.mjs` tạo gói cho hai máy ở `C:\temp_build\usb-share-package`, làm sẵn các bước dưới đây; đọc `HUONG-DAN.txt` trong gói. Làm bằng tay thì:

**Không cài usbipd-win trên máy đang dùng VirtualBox**: hai bên dùng chung driver `VBoxUSBMon` nhưng khác bản. Từng có báo cáo hỏng USB của VirtualBox, [usbipd-win #230](https://github.com/dorssel/usbipd-win/issues/230); báo cáo đã đóng, nhưng ở đây chưa kiểm tra bản mới còn bị không.

Máy có thiết bị cần Windows 10 1809 trở lên, máy nhận cần 1903 trở lên và driver usbip-win2 (cài từ trang Cổng ảo của FrameLab).

1. Máy có thiết bị: cài [usbipd-win](https://github.com/dorssel/usbipd-win/releases), rồi mở PowerShell bằng quyền quản trị.
2. Bộ cài mở cổng 3240 cho cả mạng nội bộ mà không hỏi ghép nối. Chặn lại, `usb-share` chỉ cần loopback: `Disable-NetFirewallRule -DisplayName usbipd`.
3. `usbipd list`, chọn thiết bị không phải bàn phím, chuột hay ổ đĩa đang dùng, rồi `usbipd bind --busid <busid>`.
4. `usb-share share <busid>` và đưa mã cho máy nhận. Ai có mã đều dùng được thiết bị, tới khi `share` dừng.
5. Máy nhận: `usb-share use <mã>`.
6. Xong thì nhấn Ctrl+C ở cả hai máy, và `usbipd unbind --busid <busid>`.

## Chọn từ danh sách

`usb-share offer` (quyền quản trị) đưa ra danh sách lấy từ `usbipd state`; `use` thấy mã loại này thì hiện danh sách để chọn. Máy có thiết bị phải đồng ý từng cái rồi `offer` mới gọi `usbipd bind`. Máy kia biết tên, VID:PID và busid, không biết số seri. Quyền gắn với đúng thiết bị: cắm thiết bị khác vào cùng cổng thì phải chọn và hỏi lại. `offer` không tự `unbind`; script trong gói làm việc đó khi dừng.

Đã chạy với usbipd giả và thiết bị HID giả: từ chối, đồng ý, xin thẳng busid không hỏi (bị chặn), mất rồi tự cắm lại không hỏi lại, đổi thiết bị cùng cổng (bị chặn).

## Kết quả ngày 2026-12-29

Một máy Windows 11, thiết bị HID giả, gói 64 byte đi và về qua phần mềm Windows. usbip-win2, Windows và iroh là thật; usbipd-win và thiết bị thật chưa thử.

| Đường đi | Số lượt | Sai | Giữa | 99% | Nhiều nhất |
|---|---|---|---|---|---|
| Không qua đường hầm | 167 705 | 0 | 0,04 ms | 0,10 ms | 2,68 ms |
| P2P trực tiếp, cùng máy | 37 654 | 0 | 0,19 ms | 0,36 ms | 2,59 ms |
| Relay công cộng | 22 | 0 | 445 ms | 446 ms | 450 ms |

Chế độ `low-latency` của usbip-win2 gần như không khác (giữa 0,18 ms). Số đo trực tiếp ở trên không có độ trễ của mạng thật: mỗi lượt sẽ cộng thêm thời gian đi về giữa hai máy.

| Sự cố | Kết quả |
|---|---|
| Bên chia sẻ đứng 3 giây | Thiết bị vẫn còn, lượt đang chờ hoàn tất, không mất dữ liệu |
| Bên chia sẻ đứng 9 giây | Sau 5 giây thiết bị bị rút, phần mềm nhận lỗi (không treo); mạng có lại thì tự cắm |
| Rút thiết bị | Phần mềm nhận lỗi ngay; cắm lại thì dùng được sau dưới 1 giây |
| Bên chia sẻ tắt đột ngột | Phần mềm nhận lỗi sau 5 giây, không còn thiết bị treo trong Windows |
| Mã sai, hoặc xin busid khác | Bị từ chối, không cắm gì |

## Rút ra cho bước 2

- Hỏi bên chia sẻ trước khi gọi driver, như `offer` đang làm; với `share`, driver chỉ báo "Incompatible USB/IP protocol version".
- Dùng ghép nối và phân quyền của FrameLab thay cho mã ở đây; phiên đầu tiên giữ thiết bị độc quyền.
- Qua relay công cộng chỉ hợp với thiết bị ít trao đổi: riêng việc Windows nhận thiết bị đã mất khoảng 8 giây.
