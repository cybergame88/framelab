# Bảo mật

**Tiếng Việt** | [English](docs/en/SECURITY.md) | [简体中文](docs/zh-CN/SECURITY.md)

## Báo lỗ hổng

Dùng mục **Security → Report a vulnerability** của repo trên GitHub để báo riêng. Đừng mở issue công khai cho lỗ hổng chưa được sửa. Hãy ghi phiên bản FrameLab, các bước tái hiện, và điều kẻ tấn công làm được.

Chỉ phiên bản mới nhất được sửa lỗi bảo mật.

## Mô hình tin cậy

| Phần | Bảo vệ thế nào |
|---|---|
| TCP server, TCP client, RFC 2217 | **Không mã hoá, không mật khẩu.** Mặc định chỉ nghe ở `127.0.0.1`. Chỉ mở ra mạng mà bạn tin tưởng |
| Thiết bị ở máy khác | Mã hoá hai đầu bằng QUIC. Máy được nhận diện bằng khoá riêng, phải có mã mời dùng một lần và được người ở máy có thiết bị đồng ý |
| Mã cố định (tắt sẵn) | Máy có mã và mật khẩu vào được mà không cần ai đồng ý. Mật khẩu từ 10 ký tự, chỉ gửi trong kết nối đã mã hoá tới đúng khoá của máy đó, và lưu dạng băm Argon2id. Sai 5 lần thì mỗi phút chỉ thử được một lần. Thu hồi một máy là tắt luôn mã |
| Relay | Chỉ chuyển tiếp dữ liệu đã mã hoá. Thấy địa chỉ IP và khoá công khai của hai máy |
| Tự cập nhật | Thông tin bản mới có chữ ký ed25519, gói tải về được so mã SHA-256. Sai thì không cài |
| Plugins | Chỉ là cấu hình, không có mã chạy. Tải qua HTTPS từ repo này và so mã SHA-256 với danh mục. Không chọn được địa chỉ mạng, không ghi được file |
| Cổng COM ảo | USB/IP chạy qua `127.0.0.1`. Phần mềm trên cùng máy có thể kết nối tới |
| Thiết bị USB được chia sẻ | Máy khác phải ghép nối và được cho phép. usbipd-win mở cổng 3240 cho mạng nội bộ mà không hỏi; FrameLab đóng cổng này trên tường lửa khi bạn cho phép chia sẻ. Chương trình trên cùng máy vẫn nối tới được |
| Cài driver, đổi hoặc xoá số COM | Windows hỏi quyền quản trị cho từng lần. FrameLab chỉ đụng tới cổng do nó tạo |

## Dữ liệu nhạy cảm

- `%APPDATA%\FrameLab` chứa khoá riêng của máy và danh sách máy được tin. Không chép cho người khác.
- File ghi lưu lượng và nhật ký chứa mọi byte đã đi qua. Xem lại trước khi gửi.
- File project có thể chứa địa chỉ mạng và dữ liệu mẫu.
- FrameLab không gửi số liệu sử dụng. Ứng dụng chỉ hỏi GitHub về bản mới (tắt được ở trang Thông tin) và danh mục khi bạn mở trang Plugins.
