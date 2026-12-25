# FrameLab

FrameLab giả lập thiết bị qua TCP và cổng COM trên Windows, để viết và thử phần mềm giao tiếp khi không có thiết bị thật.

- Khai báo khung, bản tin và luồng giao tiếp bằng giao diện, không cần viết mã.
- Cổng COM ảo, cầu nối, ghi và phát lại lưu lượng, tạo lỗi có chủ đích.
- Dùng thiết bị cắm ở máy khác qua kết nối P2P có mã hoá.
- Giao diện tiếng Việt, Anh và Trung.

## Dùng

Tải gói ở trang Releases, giải nén rồi chạy `framelab-app.exe`:

- `FrameLab-<phiên bản>-x64-full.zip`: chạy ngay trên Windows 10/11, không phải tải thêm gì.
- `FrameLab-<phiên bản>-x64.zip`: gói nhẹ, cho máy đã có WebView2.

Bấm F1 trong ứng dụng để mở hướng dẫn. Ứng dụng tự báo khi có bản mới.

## Phát triển

Cần Rust 1.99.1 trở lên, Node.js 22.12 trở lên và Visual Studio Build Tools (C++). Kết quả build nằm ở `C:\temp_build`.

```
cd src
node app/ui/build.mjs                      giao diện
cargo build --release -p framelab-app      ứng dụng
cargo test --workspace                     kiểm tra
node app/ui/build.mjs --e2e                kiểm tra trên ứng dụng thật
node release/make.mjs                      đóng gói
```

Kiến trúc và định dạng project nằm ở [docs/PLAN.md](docs/PLAN.md), tiến độ ở [docs/CHECKLIST.md](docs/CHECKLIST.md).

## Phát hành

1. Sửa phiên bản trong `src/Cargo.toml` và `src/app/src-tauri/tauri.conf.json`, chạy `cargo update -w`.
2. Viết điểm mới vào `src/release/notes.json`.
3. Đẩy tag `v<phiên bản>`. GitHub Actions kiểm tra, đóng gói, ký và phát hành.

Bản cập nhật được ký bằng khoá riêng trong secret `FRAMELAB_SIGNING_KEY`. Xem [src/release/key.mjs](src/release/key.mjs).

## Giấy phép

Apache-2.0, xem [LICENSE](LICENSE). Gói phát hành kèm giấy phép của các thành phần khác trong `THIRD-PARTY-NOTICES.txt` và `driver/LICENSE.txt`.
