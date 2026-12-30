# Kiến trúc

**Tiếng Việt** | [English](en/ARCHITECTURE.md) | [简体中文](zh-CN/ARCHITECTURE.md)

Engine viết hoàn toàn bằng Rust. Giao diện chỉ sửa file project và hiện trạng thái.

```mermaid
flowchart TB
  SW["Phần mềm cần thử"] -- "TCP" --> IO
  SW -- "COM" --> DRV["usbser.sys + usbip-win2"] -- "USB/IP, 127.0.0.1" --> IO
  IO["framelab-io<br/>TCP, serial, COM ảo, cầu nối, P2P"] <--> CORE["framelab-core<br/>khung, bản tin, luồng, tạo lỗi"]
  APP["Ứng dụng<br/>Tauri 2 + React Flow"] --> IO
  CLI["framelab-cli"] --> IO
  AGENT["framelab-agent"] --> IO
  IO <-. "P2P qua iroh, có mã hoá" .-> REMOTE["FrameLab ở máy khác"]
```

Trên Windows cũ hơn 10 1903, phần driver ở trên được thay bằng một cặp cổng com0com (bộ cài kèm trong gói): FrameLab mở đầu `FL…`, phần mềm mở đầu mang số COM (`com0com.rs`).

## Các phần

| Thư mục trong `src` | Việc |
|---|---|
| `crates/framelab-core` | Đọc và kiểm tra project, tách khung, mã hoá và giải mã bản tin, máy trạng thái, tạo lỗi. Không gọi I/O |
| `crates/framelab-io` | TCP, cổng COM, COM ảo, cầu nối, ghi và phát lại, học từ bản ghi, RFC 2217, kết nối từ xa, tự cập nhật |
| `crates/framelab-cli` | Chương trình `framelab`: chạy project không cần giao diện |
| `crates/framelab-agent` | Chia sẻ thiết bị không cần giao diện |
| `app/src-tauri` | Lệnh nối giao diện với engine, khay hệ thống, tiến trình có quyền quản trị |
| `app/ui` | Giao diện React và TypeScript, hướng dẫn, kiểm tra trên ứng dụng thật (`e2e`) |
| `examples` | Project mẫu, dùng cho kiểm tra và kèm trong gói |
| `../plugins` | Kho thiết bị theo hãng, ứng dụng đọc trực tiếp từ nhánh `main` |
| `release` | Đóng gói, ký, ghi chú phát hành |

## Đường đi của một lệnh

1. `framelab-io` nhận byte từ TCP hoặc cổng COM, kèm số của kết nối.
2. Bộ tách khung gom byte thành khung, hoặc báo phần thừa.
3. Khung được so với các bản tin mà luồng đang chờ. Không khớp thì ghi lý do vào nhật ký.
4. Máy trạng thái chọn bước chuyển đầu tiên khớp cả sự kiện lẫn điều kiện, rồi chạy các hành động.
5. Bản tin trả lời được dựng, tính độ dài và checksum, bọc khung, đi qua phần tạo lỗi rồi gửi đi.

## Quyết định đáng chú ý

- **Engine nhận thời gian từ bên ngoài.** Nhờ vậy bài kiểm tra timer không phải chờ thật, và kết quả lặp lại được.
- **Ghi log không chặn thiết bị.** Log đi qua hàng đợi có giới hạn; giao diện chậm thì bỏ bớt dòng log chứ thiết bị không ngừng trả lời.
- **Cổng COM ảo là một thiết bị USB CDC-ACM giả lập.** Windows dùng driver `usbser.sys` có sẵn, nên không cần cặp cổng. Baud, DTR và RTS mà phần mềm đặt tới thẳng FrameLab.
- **Mất mạng thì cổng COM ảo đóng.** Phần mềm thấy đúng lỗi như khi rút cáp, và lệnh cũ không bị gửi lại.
- **Mỗi lúc một máy điều khiển.** Máy khác chỉ xem, cho tới khi được giao quyền.

Lý do chi tiết và các phương án đã loại nằm trong [kế hoạch](PLAN.md).
