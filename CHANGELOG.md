# Thay đổi

**Tiếng Việt** | [English](docs/en/CHANGELOG.md) | [简体中文](docs/zh-CN/CHANGELOG.md)

## 0.9.0 (2026-12-31)

- Bảo mật: bàn phím, chuột, ổ đĩa, card mạng và Bluetooth ở máy khác bị chặn trước khi Windows dùng được, tới khi bạn đồng ý. Mỗi thiết bị chỉ hỏi một lần; máy quét mã vạch kiểu bàn phím cũng được hỏi. Lần đầu cắm một thiết bị USB ở máy khác thì FrameLab nhắc trước.
- Bảo mật: khi chia sẻ thiết bị USB, FrameLab chặn cổng 3240 của usbipd-win bằng quy tắc tường lửa riêng và kiểm tra lại mỗi lần. Windows có thể hỏi quyền quản trị thêm một lần sau khi cập nhật. Trong lúc bị chặn, WSL không dùng được usbipd-win; trả hết thiết bị về Windows thì bỏ chặn.
- FrameLab báo khi tường lửa của Windows đang tắt, và nhắc khi đã dừng chia sẻ mà thiết bị USB chưa được trả về Windows.
- Bảo mật: máy chưa ghép nối chỉ giữ được rất ít kết nối và bộ nhớ. Mỗi thiết bị TCP nhận tối đa 64 kết nối cùng lúc, và khung dài tới từng byte không còn làm chậm máy.
- Bảo mật: project không ghi được vào đường dẫn mạng, và tên cổng COM không được là đường dẫn. File ghi lưu lượng nằm ngoài thư mục project thì ứng dụng hỏi một lần trước khi ghi.
- Nhắc tải lại gói đầy đủ khi WebView2 kèm trong gói đã quá sáu tháng tuổi.

## 0.8.1 (2026-12-31)

- Bảo mật: project, plugin hoặc cấu hình nhận từ máy khác có thời gian hay độ dài quá lớn bị từ chối, kèm chỗ sai, thay vì làm FrameLab treo hoặc tắt. Mức tối đa là 30 ngày và 1 MiB.
- Bảo mật: các chương trình của FrameLab chỉ nạp thư viện của Windows từ thư mục hệ thống, và phần chạy với quyền quản trị không còn dựa vào biến môi trường để tìm chương trình.
- Bảo mật: tên và lời nhắn nhận từ máy khác được lọc ký tự điều khiển trước khi hiện ra hoặc ghi vào nhật ký.
- Bảo mật: bản phát hành được ký ở một bước riêng, tách khỏi bước build.

## 0.8.0 (2026-12-31)

- Mã cố định: đặt một mã và mật khẩu để máy được chia sẻ vào dùng bất cứ lúc nào, không cần ai bấm đồng ý. Tắt sẵn; mật khẩu từ 10 ký tự, và thu hồi một máy thì mã cũng tắt. Cả hai máy cần FrameLab 0.8.0.
- Mục “Luôn sẵn sàng” ở trang Từ xa: mở FrameLab khi đăng nhập Windows và tự chia sẻ lại các thiết bị lần trước. FrameLab chỉ chạy sau khi có người đăng nhập, và máy không được ngủ.
- Báo khi đường mạng chậm liên tục trong vài giây, ở trang cầu nối, sơ đồ, nhật ký và thiết bị USB.
- Bảo mật: quyền dùng gắn với đúng cổng COM, địa chỉ TCP hoặc thiết bị USB đã cho phép. Nếu tên đó chuyển sang thiết bị khác, FrameLab chặn và hỏi lại. Sau khi cập nhật, mỗi máy đã ghép nối cần được bấm Cho phép lại một lần; không cần mã mời mới.

## 0.7.3 (2026-12-30)

- Windows 10 cũ hơn 1903, như LTSB 2016: com0com 3.0.0.0 có sẵn trong gói, cài bằng một nút ở trang Cổng ảo, không phải tải gì.
- Trên các máy đó, cổng COM ảo dùng com0com, còn driver usbip-win cũ chỉ lo thiết bị USB của máy khác. Trước đây cài usbip-win làm FrameLab bỏ qua com0com. Nếu bạn đã tạo cổng bằng usbip-win, hãy tạo lại sau khi cài com0com; số COM có thể khác.
- Windows 10 1903 trở lên không đổi, vẫn dùng usbip-win2.

## 0.7.2 (2026-12-30)

- Thử nghiệm: Windows 10 cũ hơn 1903, như LTSB 2016, dùng được thiết bị USB ở máy khác và cổng COM ảo bằng driver usbip-win 0.3.6 kèm trong gói. Cài và gỡ ở trang Cổng ảo. Có người từng báo driver này gây màn hình xanh, nên hãy sao lưu máy và đọc hướng dẫn trước. Windows mới vẫn dùng usbip-win2.
- Sửa: máy chưa có driver hoặc Windows quá cũ không còn mượn thiết bị USB của máy kia mỗi giây một lần rồi báo lỗi.
- Trang Từ xa báo khi độ trễ cao, vì ổ USB có thể mất vài phút mới mở được.

## 0.7.1 (2026-12-30)

- Thiết bị USB và cổng COM hiện tên mà chính thiết bị khai báo, kèm hãng, thay cho tên chung như "USB Serial Device". Cổng COM Bluetooth hiện tên thiết bị Bluetooth. Bộ chuyển USB-COM thường chỉ khai báo tên con chip.
- Nút "Tìm bằng cách rút/cắm": rút thiết bị rồi cắm lại, FrameLab chọn đúng thiết bị hoặc cổng COM vừa cắm.
- Dưới cổng COM đang chọn có tên đầy đủ, VID:PID, số seri và driver. Hai thiết bị USB cùng tên được phân biệt bằng vị trí cổng cắm.

## 0.7.0 (2026-12-29)

- Trang Từ xa chia sẻ được cả thiết bị USB, như token, máy in, máy quét: thiết bị hiện trong Windows của máy kia và dùng được bằng phần mềm của hãng. Dùng chung cách ghép nối, cho phép và thu hồi như trước. Mỗi lúc một máy giữ thiết bị, máy khác xin nhường được; mất mạng hoặc mở lại FrameLab thì tự cắm lại.
- Máy có thiết bị USB cần tự cài usbipd-win (Windows 10 1809 trở lên), máy dùng cần driver ở trang Cổng ảo (Windows 10 1903 trở lên). Cả hai máy cần FrameLab 0.7.0. Đọc cảnh báo trong ứng dụng trước nếu máy có VirtualBox.
- framelab-agent có lệnh usb để liệt kê thiết bị USB, và chia sẻ được chúng.

## 0.6.0 (2026-12-28)

- Kho Plugins có thêm hai máy quét RTscan (RT830C, RT236), hai hub USB có quản lý EXSYS (EX-1594HMS-PL, EX-1596HMVS-PL), và máy nhận xu Comestero RM5 HD (ccTalk). Tên thiết bị bỏ chữ "(test)"; trang Plugins có một lưu ý chung thay cho nó. FrameLab 0.4.3 trở lên thấy ngay, không cần cập nhật.
- Windows cũ hơn Windows 10 1903 (như LTSB 2016): nếu máy đã cài com0com, FrameLab dùng nó để tạo cổng COM ảo, đổi số và xoá cổng. usbip-win2 vẫn được dùng trên mọi máy chạy được nó. Trang Cổng ảo có cách cài com0com, tình trạng Secure Boot và những điều cần cân nhắc trước khi cài.

## 0.5.0 (2026-12-28)

- Bảng thanh ghi Modbus RTU, TCP và ASCII: khai báo hoặc dán bảng từ tài liệu, FrameLab tự trả lời lệnh đọc, ghi và báo lỗi. Có hướng dẫn trong ứng dụng và project mẫu `modbus.json`.
- Bỏ ô "Số lẻ" ở trường số nguyên và BCD; ô này làm project báo lỗi khi chạy.
- Kho Plugins có thêm 4 thiết bị mẫu: cân Mettler Toledo MT-SICS, máy chiếu PJLink, GPS u-blox M8 (NMEA) và đồng hồ điện PZEM-004T (Modbus RTU). FrameLab 0.4.3 trở lên thấy ngay, không cần cập nhật.

## 0.4.4 (2026-12-28)

- Sửa: tự cập nhật báo lỗi giải nén (os error 2) trên Windows cũ hơn Windows 10 1803. Máy bị lỗi này cần tải bản mới bằng tay một lần.

## 0.4.3 (2026-12-28)

- Kho Plugins: thiết bị giả lập làm sẵn, xếp theo hãng, lấy từ GitHub, có bản kèm trong gói khi không có mạng. Máy quét mã và cân mẫu chuyển từ menu Thêm thiết bị vào đây.
- Trên Windows cũ hơn Windows 10 1903, trang Cổng ảo nói rõ driver không hỗ trợ và gợi ý cách thay thế, thay vì báo bộ cài dừng với mã 1.

## 0.4.2 (2026-12-28)

- Trang Thông tin có tác giả, địa chỉ mã nguồn, nút mở trang GitHub và nút báo lỗi.

## 0.4.1 (2026-12-25)

- Hướng dẫn trong ứng dụng chi tiết hơn, có ảnh đánh số, sơ đồ kết nối, dải byte và ví dụ hỏi đáp.
- Thêm phần Từ thường gặp, mẫu luồng thường gặp, và đoạn PowerShell để thử khi chưa có phần mềm.
- Giải thích kỹ kết nối RFC 2217.
- Tài liệu dự án bằng tiếng Việt, Anh và Trung.

## 0.4.0 (2026-12-25)

Bản đầu tiên phát hành trên GitHub.

- Tự báo khi có bản mới, cập nhật bằng một lần bấm. Gói cập nhật được kiểm tra chữ ký.
- Hướng dẫn đầy đủ trong ứng dụng, bấm F1 để mở phần của trang đang xem.
- Mỗi tính năng một khung riêng, thông báo có màu theo loại, chọn baud từ danh sách.
- Sửa: trang Cổng ảo báo lỗi trên máy chưa từng cắm thiết bị USB.
- Sửa: tắt chia sẻ rồi bật lại ngay có thể bị từ chối, hoặc làm mã mời cũ mất tác dụng.

## Trước 0.4.0

Các bản dùng thử, không phát hành công khai: engine giả lập, TCP, cổng COM thật và ảo, trình vẽ luồng, cầu nối, ghi và phát lại, tạo lỗi, kết nối từ xa, mã QR, quản lý số COM, chạy ở khay.
