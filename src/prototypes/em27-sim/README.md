# em27-sim

Bản thử giả lập máy quét Newland EM27, theo tài liệu Unified Commands Set trong `docs/em27`.

```powershell
cargo run --release -- --tcp 127.0.0.1:9027 --data "https://example.com/abc"
cargo run --release -- --virtual on --data "QR-0001"               # tự tạo cổng COM ảo
cargo run --release -- --serial COM3 --baud 9600 --data "QR-0001"  # cổng có sẵn, nối chéo sang máy khác
```

`--virtual on` cần [usbip-win2](https://github.com/vadimgrn/usbip-win2) 0.9.8.1. Chương trình in ra số COM được cấp.
Thêm `--usb-id 1EAB:1D06` nếu phần mềm tìm máy quét theo VID/PID (chưa thử).

Khi đang chạy, gõ: `set <mã>`, `scan`, `status`, `restart`, `quit`.

| Lệnh | HEX gửi tới máy quét |
|---|---|
| Bật (`SCNENA1`) | `7E 01 30 30 30 30 23 53 43 4E 45 4E 41 31 3B 03` |
| Tắt (`SCNENA0`) | `7E 01 30 30 30 30 23 53 43 4E 45 4E 41 30 3B 03` |

`23` (`#`) là thiết lập tạm thời, đổi thành `40` (`@`) để lưu vĩnh viễn.

## Đối chiếu với máy thật

Ngày 2026-12-25, so với NLS-EM27-01, firmware UJ101.ST.H05.2, qua USB CDC: 22/22 lệnh cho phản hồi giống từng byte,
gồm truy vấn, bật/tắt, giá trị sai (NAK), lệnh lạ (ENQ) và nhiều lệnh trong một khung.
Sau đó kiểm tra thêm: `QRYPDN*` trả giá trị rỗng, `SCNENA01` bị từ chối (NAK). Quy tắc từ chối số có 0 ở đầu được áp dụng cho mọi tham số, nhưng mới kiểm chứng với `SCNENA`.
Lệnh trần `SCNENA1`, không có tiền tố và hậu tố, bị cả hai bỏ qua.

Còn khác hoặc chưa kiểm chứng:

- Sau `SCNENA1`, bản giả lập tự gửi dữ liệu đã đặt một lần sau 200 ms, như có mã nằm sẵn trước ống kính. Chưa so lúc máy thật đọc mã.
- Máy thật trả lời sau khoảng 1-30 ms, bản giả lập trả ngay.
- `SCNMOD` chỉ được lưu lại, chưa đổi cách quét.
- `QRY*` chỉ liệt kê FWV và PDN, máy thật liệt kê 13 mục.
- Chỉ một phần nhỏ bảng lệnh được hỗ trợ (xem `SETTINGS` trong `src/ucs.rs`). Lệnh khác trả ENQ dù máy thật có thể nhận.
- `--serial` chưa được chạy thử. Lệnh `232BAD` được trả ACK nhưng không đổi baud của cổng.
