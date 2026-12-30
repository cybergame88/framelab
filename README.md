# FrameLab

**Tiếng Việt** | [English](README.en.md) | [简体中文](README.zh-CN.md)

FrameLab giả lập thiết bị qua TCP và cổng COM trên Windows, để viết và thử phần mềm giao tiếp khi không có thiết bị thật.

![Sơ đồ của FrameLab: phần mềm, nhiệt kế giả lập và cầu nối tới một cổng COM thật](src/app/ui/src/help/img/vi-window.webp)

## Làm được gì

- **Giả lập thiết bị** từ tài liệu giao thức: khai báo khung, bản tin và luồng bằng giao diện, không cần viết mã.
- **Kho Plugins** có thiết bị làm sẵn, xếp theo hãng. [Thêm thiết bị của bạn](plugins/README.md).
- **Cổng COM ảo** mà phần mềm mở như cổng thật, hoặc TCP server và client.
- **Cầu nối** đặt giữa phần mềm và thiết bị thật để xem, ghi lại và cho nhiều phần mềm dùng chung.
- **Tạo thiết bị giả lập từ bản ghi** của thiết bị thật, hoặc phát lại đúng từng byte.
- **Tạo lỗi có chủ đích**: không trả lời, sai checksum, dữ liệu tới từng mảnh, rút dây.
- **Dùng thiết bị ở máy khác** qua kết nối P2P có mã hoá, hoặc RFC 2217. Dùng được cả thiết bị USB, khi máy có thiết bị đã cài [usbipd-win](https://github.com/dorssel/usbipd-win).
- Giao diện tiếng Việt, Anh và Trung, nền sáng và tối, hướng dẫn có hình trong ứng dụng.

![Luồng của một nhiệt kế giả lập](src/app/ui/src/help/img/vi-flow.webp)

## Cài đặt

Tải ở [trang Releases](https://github.com/cybergame88/framelab/releases/latest), giải nén rồi chạy `framelab-app.exe`:

| Gói | Dùng khi |
|---|---|
| `FrameLab-<phiên bản>-x64-full.zip` | Máy bất kỳ chạy Windows 10 hoặc 11 64-bit. Không phải tải thêm gì |
| `FrameLab-<phiên bản>-x64.zip` | Máy đã có WebView2. Gói này nhẹ hơn nhiều |

File chưa có chữ ký số của Windows, nên lần đầu có thể hiện "Windows protected your PC". Bấm **More info**, rồi **Run anyway**.

Cổng COM ảo cần driver usbip-win2, có sẵn trong gói và cài từ trang **Cổng ảo**. Driver này cần Windows 10 1903 trở lên; Windows 10 cũ hơn, như LTSB 2016, dùng com0com cho cổng COM ảo và usbip-win (thử nghiệm) cho thiết bị USB ở máy khác, đều kèm trong gói. TCP và cổng COM có sẵn không cần driver.

## Thử trong một phút

1. Bấm **Thêm thiết bị**, chọn **Plugins…**, thêm `Máy quét EM27`, rồi **Chạy**.
2. Cho phần mềm của bạn kết nối tới địa chỉ TCP của thiết bị và gửi lệnh.
3. Xem từng byte trong **Nhật ký**. Bấm **F1** để mở hướng dẫn của trang đang xem.

## Tài liệu

| Tài liệu | Nội dung |
|---|---|
| Hướng dẫn trong ứng dụng | Cách dùng mọi tính năng, có hình và ví dụ |
| [Định dạng project](docs/PROJECT-FORMAT.md) | File `.json` của project và file ghi lưu lượng |
| [Kiến trúc](docs/ARCHITECTURE.md) | Các phần của mã nguồn và cách chúng làm việc với nhau |
| [Đóng góp](CONTRIBUTING.md) | Build, kiểm tra, phát hành |
| [Bảo mật](SECURITY.md) | Mô hình tin cậy và cách báo lỗ hổng |
| [Thay đổi](CHANGELOG.md) | Theo từng phiên bản |
| [Kế hoạch](docs/PLAN.md), [checklist](docs/CHECKLIST.md) | Quyết định thiết kế và tiến độ |

## Giấy phép

Copyright 2026 [Manh Nguyen](https://github.com/cybergame88)

Apache-2.0, xem [LICENSE](LICENSE). Gói phát hành kèm giấy phép của các thành phần khác trong `THIRD-PARTY-NOTICES.txt` và `driver/LICENSE.txt`. usbip-win trong `driver-old` (GPL-3.0) và com0com trong `driver-com0com` (GPL-2.0) là chương trình riêng, có kèm mã nguồn.
