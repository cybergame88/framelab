# Đóng góp cho FrameLab

**Tiếng Việt** | [English](docs/en/CONTRIBUTING.md) | [简体中文](docs/zh-CN/CONTRIBUTING.md)

## Chuẩn bị

- Windows 10 hoặc 11 64-bit
- Rust 1.99.1 trở lên
- Node.js 22.12 trở lên
- Visual Studio Build Tools, phần C++

## Build

```
cd src
node app/ui/build.mjs
cargo build --release -p framelab-app
C:\temp_build\framelab\release\framelab-app.exe
```

Mọi kết quả build và `node_modules` nằm ở `C:\temp_build`, không nằm trong repo. Build giao diện trước, vì ứng dụng nhúng giao diện vào file exe.

## Kiểm tra

| Lệnh, chạy trong `src` | Kiểm tra |
|---|---|
| `cargo test --workspace` | Engine, TCP, cầu nối, kết nối từ xa |
| `cargo test -p framelab-io --test serial -- --ignored` | Cổng COM ảo. Cần cài driver usbip-win2 |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lỗi thường gặp trong mã Rust |
| `node app/ui/build.mjs --e2e` | Ứng dụng thật, điều khiển qua WebView2. Build bản release trước |

Bài kiểm tra tự cập nhật chạy riêng: `node e2e/update.mjs` trong `C:\temp_build\framelab-ui\work`, với biến `FRAMELAB_SOURCE` trỏ tới thư mục `src`. Sau đó build lại ứng dụng.

## Quy ước

- Engine (`framelab-core`) không gọi I/O và không đọc đồng hồ.
- Thư viện mới phải có giấy phép MIT, BSD, Apache-2.0 hoặc tương đương. Không chép mã GPL.
- Chữ trên giao diện viết bằng tiếng Việt trong `tr("…")`, kèm bản dịch Anh và Trung trong `app/ui/src/i18n.ts`. Thiếu bản dịch thì build báo lỗi.
- Hướng dẫn trong ứng dụng nằm ở `app/ui/src/help/`. Ba ngôn ngữ phải có cùng số mục, bảng, hình. Cú pháp ghi ở đầu file `Help.tsx`.
- Giao diện đổi thì chụp lại ảnh hướng dẫn: `node e2e/pictures.mjs`, chạy như bài tự cập nhật ở trên.

## Gửi thay đổi

1. Mở issue trước nếu thay đổi lớn, để thống nhất cách làm.
2. Mỗi pull request làm một việc, kèm bài kiểm tra cho phần đã sửa.
3. Ghi thay đổi mà người dùng thấy được vào phần Chưa phát hành của [Thay đổi](CHANGELOG.md), đủ ba ngôn ngữ nếu được.

Đóng góp được phát hành theo giấy phép Apache-2.0 của dự án.

## Phát hành

1. Sửa phiên bản trong `src/Cargo.toml` và `src/app/src-tauri/tauri.conf.json`, chạy `cargo update -w`.
2. Viết điểm mới vào `src/release/notes.json` và [Thay đổi](CHANGELOG.md).
3. Đẩy tag `v<phiên bản>`. GitHub Actions kiểm tra, đóng gói, ký và phát hành.

Bản cập nhật được ký bằng khoá trong secret `FRAMELAB_SIGNING_KEY`, xem [key.mjs](src/release/key.mjs). Phần build không được thấy khoá này: [make.mjs](src/release/make.mjs) đóng gói, rồi [sign.mjs](src/release/sign.mjs) mới ký, ở một job riêng. Chạy tay quy trình Release trên GitHub thì chỉ build thử, không phát hành.
