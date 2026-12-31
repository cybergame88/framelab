# Checklist

`[x]` nghĩa là đã làm **và** đã có test hoặc lần chạy thật chứng minh. Chi tiết từng giai đoạn: [PLAN.md](PLAN.md).

## Giai đoạn 0: thử rủi ro

- [x] Cài usbip-win2 khi bật Secure Boot
- [x] Tạo cổng COM ảo, đối chiếu 22/22 lệnh với EM27 thật
- [ ] So bản giả lập với EM27 thật lúc đọc một mã
- [x] Thử `ReadIntervalTimeout` trên COM ảo
- [ ] Thử cặp USB-to-COM nối chéo (chưa có phần cứng; cổng thật duy nhất đã thử là EM27 qua USB CDC)
- [ ] Thử iroh giữa hai mạng khác nhau (mới thử trên một máy, xem giai đoạn 4)
- [x] Mẫu sơ đồ trạng thái trên React Flow (30 trạng thái, 90 mũi tên: kéo vẫn đạt 60 khung hình/giây)

## Giai đoạn 1: engine và TCP

- [x] 1.1 Workspace, đọc file project, báo lỗi cấu hình kèm vị trí
- [x] 1.2 Tách khung: ký tự kết thúc, độ dài cố định, trường độ dài, đầu/cuối có ký tự thoát, khoảng lặng, thô
- [x] 1.3 Mã hoá và giải mã bản tin: số, BCD, số ASCII, chuỗi, bit, enum, độ dài, checksum
- [x] 1.4 Bản tin dạng danh sách lệnh (kiểu Newland)
- [x] 1.5 Máy trạng thái: sự kiện, điều kiện, hành động, timer, biến
- [x] 1.6 TCP server và TCP client
- [x] 1.7 CLI: `framelab check`, `framelab run`
- [x] 1.8 Project mẫu `em27.json` và `scale.json`

**Nghiệm thu**

- [x] `em27.json` cho phản hồi giống dữ liệu ghi từ EM27 thật
- [x] `em27.json` cho kết quả giống bản thử viết cứng khi chạy cạnh nhau
- [x] Đúng khi dữ liệu đến từng byte và khi nhiều khung dính nhau
- [x] Đúng khi có 10 client cùng lúc

## Giai đoạn 2: serial và cầu nối cục bộ

- [x] COM ảo và mọi cổng COM có sẵn dùng chung một interface
- [x] Nhớ thiết bị theo VID/PID và số seri
- [x] Nối COM ↔ COM, COM ↔ TCP, có ghi lưu lượng
- [x] Cảnh báo lệch baud/parity, giả lập độ trễ theo baud, mô phỏng rút cáp
- [x] **Nghiệm thu:** cùng project mẫu chạy qua serial mà chỉ đổi `transport`

## Giai đoạn 3: giao diện (MVP)

- [x] Topology trực tiếp, kéo dây để đổi kết nối hoặc tạo cầu nối
- [x] Màn hình thiết bị, bản tin, luồng, điều khiển, log
- [x] Tạo lỗi có chủ đích
- [x] Ghi và phát lại lưu lượng
- [x] Hoàn tác, hỏi lưu khi đóng, mở/lưu/xuất file
- [x] Kiểm thử tự động: dựng EM27 từ thiết bị trống chỉ bằng giao diện, trả lời giống 25/25 lệnh ghi từ máy thật
- [x] Nút quan trọng có màu theo trạng thái
- [x] Giao diện tiếng Việt, Anh, Trung; nền sáng, tối hoặc theo Windows
- [ ] **Nghiệm thu:** người mới dựng được EM27 mà không sửa JSON (cần một người chưa dùng FrameLab thử)

## Giai đoạn 4: bắc cầu từ xa

- [x] `framelab-agent` qua P2P (iroh), mã mời, thu hồi quyền
- [x] Chia sẻ thiết bị ngay từ ứng dụng, trang "Từ xa"
- [x] Mã mời mang cấu hình của bên mời, bên nhận tự tạo thiết bị theo đó; có thời hạn không giới hạn
- [x] Mã QR cho mã mời: hiện trong ứng dụng và `framelab-agent`; đọc bằng camera (thử với camera giả), file ảnh hoặc ảnh dán
- [ ] Quét mã QR bằng camera thật
- [x] Quyền xem và quyền điều khiển, xin và nhường quyền
- [x] RFC 2217 (thử với server của pyserial trên EM27 thật)
- [ ] Thử RFC 2217 với chính hub4com hoặc ser2net
- [x] Tạo thiết bị giả lập từ lưu lượng đã ghi
- [x] Sửa lỗi COM ảo mất một khối 4096 byte khi phần mềm đọc chậm hơn dữ liệu đến
- [x] Trên một máy: EM27 thật qua agent và COM ảo, nối trực tiếp (khoảng 3 ms mỗi lượt) và qua relay công cộng (khoảng 470 ms)
- [x] Gói zip chạy ngay để thử trên máy khác, có bản kèm WebView2 cho máy còn thiếu
- [ ] Mở gói zip trên một máy khác
- [ ] **Nghiệm thu:** điều khiển EM27 ở mạng khác, cả nối trực tiếp lẫn qua relay (cần máy thứ hai ở mạng khác)

## Giai đoạn 5: quản lý cổng ảo và chia cổng

- [x] Trang "Cổng ảo": tình trạng driver, danh sách cổng Windows còn nhớ, tạo cổng trước khi chạy
- [x] Chỉ cho chọn số COM chưa có chủ, kể cả số của thiết bị đang không cắm
- [x] Báo rõ khi máy thiếu driver
- [x] Đổi số và xoá cổng: đổi COM37 thành COM200 rồi trả lời đúng ở số mới; xoá 15 cổng thử, trả lại đủ 15 số
- [ ] Cài driver từ ứng dụng (đã viết; chưa chạy thật)
- [ ] Báo rõ khi driver bị Windows chặn (đã viết; chưa gặp máy bị chặn để thử)
- [x] Chia một thiết bị cho nhiều phần mềm, có đầu chỉ xem; phần mềm đọc chậm không làm chậm phần mềm khác
- [x] Đóng cửa sổ thì chạy tiếp ở khay; mở lần nữa thì hiện lại cửa sổ cũ
- [ ] Bấm thử menu của biểu tượng khay
- [x] Mở ẩn và tự chạy project; đăng ký và bỏ đăng ký chạy cùng Windows
- [ ] Đăng nhập lại Windows và thấy project tự chạy
- [x] Gửi kèm bản giả lập (bản tin, luồng) cho máy được mời
- [x] Hướng dẫn trong ứng dụng (F1 mở đúng phần của trang đang xem, tìm kiếm, ba ngôn ngữ) và trang Thông tin
- [x] Hướng dẫn có hình: ảnh đánh số, sơ đồ kết nối, dải byte, ví dụ hỏi đáp, phần Từ thường gặp
- [x] Tài liệu dự án ba ngôn ngữ: README, thay đổi, đóng góp, bảo mật, kiến trúc, định dạng project; hướng dẫn chạy lần đầu trong gói
- [x] Thông báo thành công, gợi ý và lỗi có màu và biểu tượng riêng
- [x] Mỗi tính năng một khung riêng; trang "Từ xa" tách rõ dùng thiết bị ở máy khác và chia sẻ thiết bị ở máy này
- [x] Tự cập nhật: hỏi bản mới, tải, kiểm tra chữ ký, thay file, mở lại đúng project (thử với máy chủ trên máy này)
- [x] Tự cập nhật từ bản phát hành thật trên GitHub (0.3.9 thử → 0.4.0)
- [x] Chọn baud từ danh sách, có mục cho tốc độ riêng
- [x] Kho Plugins: thiết bị làm sẵn theo hãng, thư mục `plugins` trên git, tìm, xem chi tiết, thêm; có bản kèm khi không có mạng
- [x] 4 thiết bị mẫu theo tài liệu công khai: MT-SICS, PJLink, GPS NMEA, PZEM-004T; trả lời khớp ví dụ trong tài liệu
- [x] Máy quét RTscan RT830C và RT236 trong kho Plugins, trả lời khớp ví dụ trong tài liệu
- [x] Hub USB có quản lý EXSYS EX-1594HMS-PL và EX-1596HMVS-PL, trả lời khớp dữ liệu bắt từ EX-1504HMS
- [x] Driver usbip-win 0.3.6 cho Windows 10 cũ hơn 1903: nhận được ổ USB của máy khác trên LTSB 2016 (người dùng thử, 2026-12-30; mở ổ mất khoảng 5 phút ở độ trễ 200 ms)
- [ ] Trên LTSB 2016: đọc mã từ EM27 qua USB, cài và gỡ driver bằng nút trong ứng dụng
- [x] Dự phòng com0com trên Windows cũ hơn 1903, có cảnh báo (người dùng đã tạo cổng COM ảo bằng com0com thật trên LTSB 2016)
- [ ] Trên LTSB 2016: cài com0com bằng nút trong ứng dụng, và dùng cùng lúc với usbip-win
- [x] Máy nhận xu Comestero RM5 HD (ccTalk), trả lời khớp các gói mẫu trong đặc tả ccTalk 4.7
- [ ] So 9 thiết bị mẫu làm theo tài liệu với máy thật, nhất là bộ lệnh của RT236
- [ ] **Nghiệm thu:** làm được trọn vẹn trên máy sạch

## Giai đoạn 6: mở rộng

- [x] Bảng thanh ghi Modbus RTU, TCP, ASCII: khai báo, dán từ tài liệu, tự trả lời; đã đối chiếu với thư viện pymodbus
- [ ] Thử bảng Modbus với phần mềm đọc thiết bị thật qua cổng COM
- [ ] Script, UDP, giả lập chip CH340/FTDI, kịch bản kiểm thử cho CI, bộ cài đặt

## Giai đoạn 7: chia sẻ thiết bị USB

Có từ bản 0.7.0. Hướng đi: usbipd-win (người dùng tự cài) ở máy có thiết bị, usbip-win2 ở máy nhận, FrameLab chuyển tiếp qua P2P. Bản thử và số đo: [prototypes/usb-share](../src/prototypes/usb-share/README.md).

**Bước 1: thử nghiệm**

- [x] Đánh giá USBAnywhere và bản quyền: chỉ học ý tưởng, không lấy mã GPLv3
- [x] Bản thử chuyển tiếp USB/IP qua iroh; chỉ cho lấy đúng thiết bị được chia sẻ
- [x] Thiết bị HID giả dùng được trong Windows qua P2P trực tiếp và qua relay công cộng, không sai gói nào
- [x] Đo độ trễ: 0,19 ms trực tiếp trên cùng máy, 445 ms qua relay công cộng
- [x] Đứng mạng, rút thiết bị, bên chia sẻ tắt đột ngột: phần mềm nhận lỗi, không treo; tự cắm lại
- [x] Gói thử cho hai máy, có kiểm tra an toàn và gỡ sạch (đã chạy thử script với usbipd giả)
- [x] Máy nhận xem danh sách USB của máy kia rồi chọn; máy kia đồng ý từng thiết bị (đã thử với usbipd giả)
- [x] Thử với usbipd-win và một thiết bị thật chọn từ danh sách: bàn phím Logitech K120, hai máy cùng mạng, 1,4 ms (bản thử, chưa phải trong ứng dụng)
- [ ] Thử với webcam thật, so số khung hình trước và sau
- [x] Thử giữa hai máy cùng mạng
- [ ] Thử giữa hai máy khác mạng
- [ ] Đo tốc độ truyền khối lớn (máy in, camera)

**Bước 2: tích hợp**

- [x] Yêu cầu riêng trong giao thức từ xa, dùng ghép nối, phân quyền, thu hồi sẵn có; bản cũ báo rõ là chưa hỗ trợ
- [x] Nhận ra usbipd-win, liệt kê và chọn thiết bị chia sẻ
- [x] Bước xin quyền quản trị (`usbipd bind`, đóng cổng 3240) với usbipd-win thật
- [x] Cảnh báo khi máy có VirtualBox và khi chọn bàn phím, chuột, ổ đĩa, mạng
- [x] Trang "Từ xa": khung thiết bị USB, hiện ai đang giữ, cắm và rút
- [x] Bài test tự động với thiết bị giả: từ engine, và qua hai ứng dụng thật với driver nhận thật
- [x] Dùng bằng ứng dụng trên hai máy cùng mạng với thiết bị thật (người dùng thử, 2026-12-29)

**Bước 3: hoàn thiện**

- [x] Nhớ đúng thiết bị theo tên trong Windows (VID:PID và số seri), tự cắm lại khi có mạng và khi mở lại ứng dụng
- [x] Xin nhường thiết bị (có test engine)
- [x] Hướng dẫn ba ngôn ngữ
- [x] Tên dễ nhận ra cho thiết bị USB và cổng COM: tên thiết bị tự khai, hãng, gợi ý model từ kho plugin, tên thiết bị Bluetooth (đã xem với EM27, CH340, webcam thật)
- [x] Tìm thiết bị bằng cách rút/cắm (có test với usbipd giả)
- [x] Tìm bằng cách rút/cắm với thiết bị thật (người dùng thử, 2026-12-30)
- [ ] Tên USB giữ nguyên khi thiết bị đang được chia sẻ qua usbipd-win thật
- [ ] Danh sách thiết bị đã thử
- [ ] **Nghiệm thu:** dùng một thiết bị USB thật ở mạng khác bằng phần mềm của hãng

## Luôn sẵn sàng

- [x] Báo khi đường mạng quá chậm trong nhiều giây: thông báo, nhật ký, trang cầu nối, sơ đồ (thử bằng cách hạ mức báo)
- [x] Dùng bản thử trên hai máy thật (người dùng thử, 2026-12-31)
- [ ] Báo đúng lúc trên đường mạng chậm thật, cả với thiết bị USB
- [x] Mở FrameLab khi đăng nhập Windows mà không cần project
- [x] Tự chia sẻ lại khi mở FrameLab; máy đã ghép nối tự nối lại (thử hai ứng dụng thật trên một máy)
- [x] Mã cố định có mật khẩu: vào ngay không cần đồng ý, chỉ lưu dạng băm, giới hạn số lần thử, thu hồi thì tắt mã
- [x] Quyền gắn với đúng thiết bị: tên chuyển sang thiết bị khác thì hỏi lại một lần, cả với mã cố định
- [ ] Khởi động lại một máy thật, đăng nhập, và máy khác dùng được ngay
- [ ] Mã cố định giữa hai máy qua relay, sau khi địa chỉ IP đổi

## An toàn khi dùng với máy và project của người khác

- [x] Bàn phím, chuột, ổ đĩa, mạng và Bluetooth ở máy khác bị chặn trước khi Windows dùng được, tới khi người dùng đồng ý (thử với bàn phím giả qua driver thật)
- [x] Nhắc trước lần đầu cắm một thiết bị USB ở máy khác
- [x] Máy chưa ghép nối chỉ giữ được ít kết nối và bộ nhớ của máy chia sẻ
- [x] Giới hạn số kết nối tới một thiết bị TCP; khung dài tới từng byte không làm chậm máy
- [x] Từ chối ghi vào đường dẫn mạng; hỏi trước khi ghi ra ngoài thư mục project
- [x] Phát hiện cổng 3240 của usbipd-win chưa được chặn hoặc tường lửa đang tắt (đã đọc đúng trạng thái trên một máy thật)
- [ ] Thêm và bỏ quy tắc chặn cổng 3240 qua hộp thoại quyền quản trị, với usbipd-win thật
- [ ] Chia sẻ webcam hoặc thiết bị truyền khối thật sau khi có phần đọc mô tả USB
- [ ] Bàn phím, ổ đĩa thật ở máy khác bị hỏi đúng loại
- [x] Nhắc tải lại gói đầy đủ khi WebView2 trong gói quá sáu tháng

## Cần quyết định

- [x] Giấy phép mã nguồn: Apache-2.0
- [ ] Relay tự vận hành hay thuê
- [ ] Để người dùng tự cài usbipd-win hay gửi kèm trong gói (GPLv3, phải kèm giấy phép và nguồn mã). Đang làm theo cách tự cài
