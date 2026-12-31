# FrameLab: kế hoạch xây dựng

FrameLab là ứng dụng desktop trên Windows, đóng vai thiết bị ở đầu bên kia của kết nối TCP hoặc serial. Người lập trình mô tả giao thức (khung tin, bản tin, trạng thái) bằng giao diện trực quan, sau đó cho phần mềm của mình kết nối vào như với thiết bị thật.

## 1. Phạm vi

**Bản đầu tiên (MVP) phải làm được**

- Giả lập thiết bị qua TCP server, TCP client và cổng serial.
- Chạy nhiều thiết bị cùng lúc; mỗi TCP server nhận nhiều kết nối.
- Định nghĩa khung tin và bản tin không cần viết code, gồm cả độ dài và checksum tự tính.
- Vẽ luồng giao tiếp dạng sơ đồ trạng thái, xem trạng thái hiện tại khi đang chạy.
- Xem log hex/ASCII, có giải mã từng trường và lý do một khung không khớp.
- Tạo lỗi có chủ đích: trả chậm, không trả lời, sai checksum, cắt khung, ngắt kết nối.
- Xem topology trực tiếp: ứng dụng, cổng, thiết bị và lưu lượng trên từng kết nối.

**Ngay sau MVP (giai đoạn 4):** bắc cầu tới thiết bị thật ở máy khác (serial, TCP) để lập trình và debug từ xa.

**Chưa làm:** USB HID, Bluetooth, CAN, UDP, tự viết driver kernel, bản Linux/macOS.

## 2. Rút ra từ các project tham khảo

### Termission

Termission là terminal serial/TCP có bot script: nhận một mảng byte, gọi `main(data)`, gửi lại mảng byte trả về. Ý tưởng tách `INetworkEngine` khỏi `IBotScriptEngine` đáng giữ. Các điểm FrameLab cần làm khác:

| Termission hiện tại | Hệ quả | FrameLab |
|---|---|---|
| Mỗi lần `ReadAsync` được coi là một bản tin (`BaseNetworkEngine.cs`) | Sai khi dữ liệu bị cắt nhỏ hoặc dính nhau | Có tầng tách khung riêng |
| Bot chỉ là hàm nhận vào, trả ra | Không có sẵn trạng thái, timer hay bản tin chủ động | Máy trạng thái có timer và biến |
| TCP listener phục vụ từng client một | Không thử được nhiều kết nối | Mỗi kết nối là một session riêng |
| Listener luôn bind `IPAddress.Any`, bỏ qua IP cấu hình | Mở cổng ra mạng ngoài ý muốn | Mặc định `127.0.0.1` |
| CR/LF được nối vào cả phản hồi của bot | Làm hỏng khung nhị phân | Byte gửi đi đúng như định nghĩa |
| Nhiều lỗi chỉ ghi ra console | Người dùng không thấy lỗi | Lỗi hiện trong log của giao diện |

### com0com

Đây là phương án dự phòng (xem mục 3). com0com tạo cặp cổng nối chéo: ứng dụng mở `COM5`, FrameLab mở `\\.\CNCB0`. Những khả năng dùng được:

- `setupc.exe` cài, sửa, xoá cặp cổng từ dòng lệnh. Lệnh này cần quyền admin; `--output <file>` giúp lấy kết quả từ tiến trình chạy nâng quyền.
- `EmuBR=yes`: giả lập tốc độ baud. `EmuNoise`: giả lập nhiễu.
- `EmuOverrun=yes` ở cổng nhận: ứng dụng không bị treo khi gửi mà FrameLab chưa chạy.
- `PlugInMode=yes` ở phía ứng dụng: cổng COM biến mất khi FrameLab đóng cổng, giống rút cáp USB.
- `PortName=COM#`: đưa cổng vào lớp Ports cho những ứng dụng không nhận cổng com0com thường.
- IOCTL mở rộng trong `cncext.h`: đọc baud, parity, stop bits mà **ứng dụng** đang đặt, nhờ đó cảnh báo được khi cấu hình sai.

### hub4com

hub4com định tuyến dữ liệu giữa nhiều cổng serial/TCP, có bộ lọc và hỗ trợ RFC 2217. **Luồng giả lập chính không cần hub4com**, vì FrameLab tự mở được cả cổng serial lẫn socket TCP. Thêm hub4com vào giữa chỉ thêm một tiến trình phải quản lý.

FrameLab dùng hub4com như công cụ tuỳ chọn, cho ba việc:

1. Chia một cổng cho nhiều ứng dụng.
2. RFC 2217: đưa cổng COM qua mạng kèm baud và tín hiệu điều khiển.
3. Bắc cầu tới thiết bị thật ở máy khác.

### SerialLoom

[SerialLoom](https://github.com/RahulP5/SerialLoom) quản lý và nối các cổng, còn FrameLab hiểu và giả lập giao thức. Phần nối cổng của họ đáng học:

| Tính năng SerialLoom | FrameLab | Giai đoạn |
|---|---|---|
| Live topology, lưu lượng trên từng dây | Có; thêm trạng thái hiện tại của thiết bị giả lập | 3 |
| Bridge COM ↔ COM / TCP | Có | 2 |
| Bridge qua máy khác, có xác thực | Có; SerialLoom chỉ có TCP/UDP thô | 4 |
| Traffic monitor hex/ASCII | Có; thêm giải mã theo bản tin | 3 |
| Ghi ra file và phát lại | Có; phát lại được theo đúng nhịp thời gian | 3 |
| Split: nhiều ứng dụng dùng chung một thiết bị | Có | 5 |
| Tự chạy khi mở máy, chạy ở khay hệ thống | Có | 5 |
| Dịch vụ phụ để không hỏi quyền admin nhiều lần | Có | 5 |
| CLI và API tự động hoá | CLI từ giai đoạn 1, API sau | 1, 6 |
| UDP, Join, Bus kiểu RS-485 | Khi có nhu cầu | 6 |
| Giả lập GPS NMEA | Làm thành project mẫu, không viết cứng | 6 |

Cách tổ chức cũng nên theo: mỗi đầu nối có luồng đọc và ghi riêng cùng hàng đợi giới hạn, để một đầu chậm không làm nghẽn các đầu khác.

## 3. Cổng COM ảo: chọn driver nào

Tầng serial chỉ cần một cổng để đọc và ghi, nên driver cổng ảo là phần thay được. Có hai điều kiện: **mã nguồn mở với giấy phép cho dùng thương mại**, và phải có chữ ký Windows chấp nhận. Điều kiện thứ hai khó hơn: máy phát triển hiện tại đang bật Secure Boot, nên không dùng được driver test-sign.

### Vì sao không dựa vào com0com

- ReadMe của com0com 3.0.0.0 ghi rõ driver chỉ được test-sign.
- Có người dùng báo bản 3.0.0.0 "signed" vẫn lỗi Code 52 khi bật Secure Boot ([mailing list](https://sourceforge.net/p/com0com/mailman/message/59168049), [bug #32](https://sourceforge.net/p/com0com/bugs/32)).
- Từ bản cập nhật tháng 4/2026, Windows 11 24H2 trở lên bỏ tin cậy mặc định với driver cross-signed, bắt đầu bằng giai đoạn đánh giá và có danh sách ngoại lệ ([Microsoft](https://techcommunity.microsoft.com/blog/windows-itpro-blog/advancing-windows-driver-security-removing-trust-for-the-cross-signed-driver-pro/4504818)). Chưa rõ com0com có trong danh sách không.

Vì vậy com0com chỉ được dùng khi Windows quá cũ cho usbip-win2 (trước 1903). Từ bản 0.7.3, gói kèm bộ cài com0com có chữ ký cùng giấy phép và mã nguồn; FrameLab gọi nó như chương trình riêng, và trang Cổng ảo nói rõ rủi ro trước khi cài.

### So sánh

| Phương án | Chữ ký trên Windows 11 | Giấy phép | Nhận xét |
|---|---|---|---|
| **[usbip-win2](https://github.com/vadimgrn/usbip-win2) + thiết bị USB CDC-ACM viết bằng Rust** | Microsoft ký | BSD-2-Clause | **Phương án chính** |
| com0com | Rủi ro cao | GPL-2.0 | Dự phòng, khi cần CTS/RTS đầy đủ |
| [virtual-com](https://github.com/vcns/virtual-com) (UMDF 2) | Mới có chứng chỉ thử nghiệm | MS-PL | Theo dõi; dự án mới từ 10/2026 |
| Hai đầu USB-UART nối chéo TX/RX, chung GND | Driver của phần cứng | Không áp dụng | Dùng để đối chứng với tín hiệu thật |

### Phương án chính hoạt động thế nào

```
Phần mềm cần thử ──mở COM5──► usbser.sys (driver có sẵn của Windows)
                                   │
                     usbip-win2: bộ điều khiển USB ảo
                                   │ USB/IP qua 127.0.0.1
                     FrameLab: thiết bị USB serial giả lập
```

FrameLab đóng vai chính thiết bị USB, nên **không cần cặp cổng và không cần hub4com**. Baud, parity và DTR mà ứng dụng đặt được gửi thẳng tới FrameLab. Ngắt thiết bị ảo giống hệt rút cáp USB.

[SerialLoom](https://github.com/RahulP5/SerialLoom) (MIT, Rust + Tauri + React Flow) đã phát hành theo đúng cách này, nên có thể tham khảo và dùng lại mã nếu giữ thông báo bản quyền.

**Giới hạn, theo [tài liệu của SerialLoom](https://github.com/RahulP5/SerialLoom/blob/HEAD/docs/USB_PORTS.md):**

- CTS luôn bật, nên không thử được điều khiển luồng RTS/CTS. RTS đổi riêng lẻ không được báo ngay.
- Ứng dụng đặt `ReadIntervalTimeout` có thể nhận lần đọc rỗng trước byte đầu tiên. Một số thư viện Modbus mặc định dùng kiểu timeout này.
- Không phát hiện được break; không có RI.
- Dữ liệu chạy hết tốc độ, không theo baud. FrameLab phải tự giả lập độ trễ theo baud.
- Cài driver cần quyền admin và làm các thiết bị USB 3.0 khởi động lại trong chốc lát.
- Đổi số COM theo ý muốn cũng cần quyền admin.
- Khi phần mềm đọc chậm, `usbser` đầy bộ đệm và huỷ lượt đọc đang dở. usbip-win2 khi đó bỏ dữ liệu vừa nhận, nên FrameLab phải giao lại phần đó. Phần mềm đóng cổng được nhận ra qua việc lượt đọc interrupt bị huỷ.

Không nên tắt Secure Boot trên máy làm việc chính.

### Kết quả thử ngày 2026-12-25

Trên máy Windows 11 (build 26300) đang bật Secure Boot, usbip-win2 0.9.8.1 cài và chạy được. Bản thử EM27 tạo được COM10, trả lời giống từng byte với EM27 thật ở 22/22 lệnh, trung bình 0,2 ms mỗi lượt hỏi đáp. Khi tắt, phần mềm đang mở cổng nhận lỗi như lúc rút cáp. Chưa đo `ReadIntervalTimeout`.

- Crate `usbip` 0.9.0 chưa xử lý baud, DTR và lượt đọc chờ cho CDC, nên phần thiết bị USB được tự viết (`src/prototypes/em27-sim/src/usb.rs`, khoảng 300 dòng).
- Ghi log không được chặn luồng thiết bị: khi đầu nhận log bị đầy, thiết bị ngừng trả lời. Engine phải đẩy log qua hàng đợi có giới hạn.

### Các kiểu thiết bị và cách kết nối

Kiểu kết nối là lựa chọn riêng, tách khỏi giao thức của thiết bị. Cùng một thiết bị chạy được trên mọi kiểu.

**Thiết bị thật cắm vào máy** (để ghi lưu lượng, chia sẻ, so sánh với bản giả lập): cổng COM trên bo mạch, USB-to-COM (CH340, CP210x, FTDI, PL2303), USB CDC và Bluetooth SPP đều hiện thành cổng COM, nên dùng chung một transport. FrameLab nhớ thiết bị theo VID/PID và số seri, không theo số COM, vì số COM có thể đổi khi cắm lại. Chip không có số seri (hay gặp ở CH340) thì nhớ theo vị trí cổng USB.

**Thiết bị giả lập:**

| Phần mềm cần thử ở đâu | Cách nối | Ghi chú |
|---|---|---|
| Cùng máy, mở cổng COM | COM ảo | Dùng cho cả thiết bị gốc là RS-232 hoặc USB-to-COM |
| Cùng máy, tìm cổng theo VID/PID của USB CDC | COM ảo, đặt VID/PID giống thiết bị | Ví dụ EM27: `1EAB:1D06` |
| Cùng máy, đòi đúng driver CH340, FTDI... | Phải giả lập chính con chip đó | Giai đoạn 6. Đặt VID/PID của chip lên cổng CDC sẽ khiến Windows nạp driver của hãng và cổng không chạy |
| Máy khác, PLC, vi điều khiển | FrameLab mở cổng COM thật hoặc USB-to-COM, nối chéo TX/RX | Có CTS/RTS, parity và baud thật |

Khi nối dây phải đúng mức điện áp: RS-232, TTL 3,3 V, TTL 5 V và RS-485 không nối trực tiếp với nhau được. Giao diện nhắc điều này khi chọn cổng thật.

**Hồ sơ thiết bị** gồm giao thức, luồng, thông số cổng mặc định và VID/PID. Hồ sơ lưu thành file riêng để dùng lại và chia sẻ.

## 4. Kiến trúc

```
 Phần mềm cần thử
   │ TCP                     │ COM5
   │                         ▼
   │           usbser.sys + usbip-win2 (hoặc com0com, cáp thật)
   ▼                         ▼
┌──────────────── framelab-io ────────────────┐
│  TCP server / client / USB ảo / Serial      │
└───────────────────┬─────────────────────────┘
                    │ byte + sự kiện kết nối
┌──────────────── framelab-core ──────────────┐
│  Tách khung → Giải mã → Máy trạng thái      │
│  Tạo lỗi    ← Mã hoá  ← Hành động           │
└───────────────────┬─────────────────────────┘
                    │ lệnh / sự kiện
          Giao diện Tauri   hoặc   CLI
```

```
FrameLab/src/
├─ crates/
│  ├─ framelab-core/    model, tách khung, codec, engine; không gọi I/O
│  ├─ framelab-io/      TCP, serial, COM ảo, cầu nối, P2P, RFC 2217
│  ├─ framelab-agent/   chạy trên máy đang cắm thiết bị thật
│  └─ framelab-cli/     chạy project không cần giao diện
├─ app/
│  ├─ src-tauri/        lệnh và sự kiện nối UI với engine
│  └─ ui/               React + TypeScript
└─ examples/            project mẫu
```

`framelab-core` nhận thời gian từ bên ngoài thay vì tự đọc đồng hồ, nên timer và timeout kiểm thử được mà không phải chờ thật.

### Lựa chọn công nghệ

| Phần | Chọn | Lý do |
|---|---|---|
| Async | `tokio` | Nhiều kết nối và timer |
| Serial | `serial2-tokio` | Hỗ trợ sẵn COM trên 9; đọc và ghi đồng thời đã chạy đúng ở giai đoạn 2 |
| Cổng COM ảo | usbip-win2 + phần CDC-ACM tự viết | Driver được Microsoft ký; bản thử đã chạy |
| Kết nối từ xa | `iroh` | P2P trên QUIC, có mã hoá, tự chuyển sang relay |
| Giao diện | Tauri 2 + React Flow | Trình vẽ sơ đồ là phần quan trọng nhất của sản phẩm |
| Script | `rhai` | Thuần Rust, giới hạn được số phép tính |
| Checksum | `crc` + XOR/SUM/LRC tự viết | Khai báo được CRC tuỳ biến |
| File project | JSON có `schemaVersion` | Dễ diff, dễ nâng cấp định dạng |

**Giao diện đã chốt:** Tauri 2 + React Flow. Cùng một thư viện vẽ được cả sơ đồ trạng thái lẫn topology, và SerialLoom cho thấy cách ghép này chạy tốt với Rust. Engine vẫn hoàn toàn bằng Rust.

### Topology

Topology gồm **đầu nối** và **dây nối**. Đầu nối là cổng COM ảo, cổng COM thật, TCP server/client, thiết bị giả lập, hoặc agent ở máy khác. Đổi giữa thiết bị giả lập và thiết bị thật chỉ là kéo dây sang đầu khác; phần mềm đang thử giữ nguyên cấu hình.

```
[Phần mềm của bạn] ── COM5 ──┬── [EM27 giả lập · đang quét]
                             └── [Agent: xưởng A] ── COM3 ── [EM27 thật]
                        (mỗi lúc chỉ một nhánh hoạt động)
```

Trên dây hiện tốc độ byte, lỗi và dữ liệu bị bỏ. Bấm vào dây để mở log của riêng dây đó.

### Bắc cầu tới thiết bị ở máy khác

```
Máy lập trình                                   Máy có thiết bị
Phần mềm ── COM5 ảo ── FrameLab ══ P2P ══ framelab-agent ── COM3 / TCP ── Thiết bị
```

Phần mềm chỉ thấy một cổng COM hoặc địa chỉ TCP cục bộ. Ba kiểu kết nối:

| Kiểu | Dùng khi | Bảo mật |
|---|---|---|
| `framelab-agent` qua P2P | Mặc định cho làm việc từ xa, trong LAN hoặc qua Internet: truyền dữ liệu, baud, DTR/RTS, liệt kê cổng | Mã hoá đầu cuối, xác thực bằng khoá |
| RFC 2217 | Máy kia đã có hub4com, ser2net hoặc bộ chuyển serial-Ethernet hỗ trợ | Không có; chỉ dùng trong LAN hoặc VPN |
| TCP thô | Thiết bị có sẵn cổng TCP | Không có; chỉ dùng trong LAN hoặc VPN |

Quy tắc:

- Agent chỉ mở những cổng được cho phép trong cấu hình của nó; mặc định không cho cổng nào.
- Mỗi thiết bị có một người điều khiển. Người khác chỉ được xem, trừ khi người điều khiển nhường quyền.
- Mất mạng thì đóng cổng COM ảo hoặc kết nối TCP, để phần mềm thấy lỗi như khi rút cáp. Không gửi lại lệnh cũ khi nối lại, vì lệnh có thể làm thiết bị chuyển động.

**P2P bằng [iroh](https://github.com/n0-computer/iroh)** (Rust, MIT/Apache-2.0, bản 1.7.0): mỗi máy có một cặp khoá và kết nối tới nhau bằng khoá công khai, không cần biết IP hay mở cổng trên router.

1. Máy có thiết bị tạo **mã mời** dùng một lần, có hạn, ghi rõ thiết bị được chia sẻ và quyền xem hoặc điều khiển.
2. Máy lập trình dán mã mời. Agent hỏi xác nhận rồi lưu khoá của máy đó vào danh sách tin cậy; thu hồi được bất cứ lúc nào.
3. Hai máy thử kết nối trực tiếp. Nếu NAT hoặc tường lửa không cho phép, dữ liệu đi qua relay. Relay không đọc được nội dung.
4. Topology hiện đường đang dùng (trực tiếp hoặc relay) và độ trễ.

P2P vẫn cần máy chủ hỗ trợ để hai máy tìm thấy nhau và để dự phòng khi không nối trực tiếp được. Relay công cộng của iroh [chỉ dành cho phát triển và thử nghiệm](https://docs.iroh.computer/iroh-services/relays/public), có giới hạn tốc độ. Bản thương mại cần tự chạy `iroh-relay` hoặc thuê, và cho khách hàng tự đặt địa chỉ relay riêng.

**Giới hạn:** độ trễ mạng cộng vào mỗi lượt hỏi đáp, và khoảng cách giữa các byte không được giữ nguyên. Giao thức tách khung bằng khoảng lặng như Modbus RTU có thể lỗi; FrameLab nên gom đủ khung rồi mới chuyển.

**Cách đã làm:**

- Phía có thiết bị chạy `framelab-agent` hoặc bật chia sẻ trong trang "Từ xa" của ứng dụng. Phía lập trình khai báo đầu nối `remote` (máy, thiết bị) hoặc `rfc2217` trong cầu nối.
- Mã mời có kèm mã QR chứa đúng chuỗi mã mời. Ứng dụng đọc QR bằng camera, file ảnh hoặc ảnh dán, và xử lý ngay trên máy. `framelab-agent` vẽ QR khi cửa sổ dòng lệnh đủ rộng (thường khoảng 90 cột). Ai có ảnh QR cũng như có mã mời, nên bước xác nhận ở máy chia sẻ vẫn bắt buộc.
- Mã mời mang theo cấu hình kết nối của từng thiết bị: baud, bit dữ liệu, parity, bit dừng, VID:PID (chỉ khi thiết bị dùng `usbser`), hoặc số cổng TCP. Địa chỉ IP nội bộ của thiết bị TCP không được gửi. Ghép nối xong, bên nhận tự tạo cầu nối với đầu phần mềm theo cấu hình đó. Bản cũ không gửi cấu hình thì dùng mặc định 9600 8N1.
- Thiết bị thật giữ cấu hình của bên mời tới khi phần mềm mở cổng COM ảo. Phần mềm đặt thông số khác thì thiết bị vẫn đổi theo, kèm cảnh báo trong nhật ký.
- Mã mời có hạn 10 phút, 1 giờ, 1 ngày hoặc không giới hạn. Loại nào cũng chỉ dùng một lần, huỷ được và cần xác nhận.
- **Mã cố định** (tắt sẵn) dành cho máy phải vào khi không có ai đồng ý: chuỗi mã chỉ chứa địa chỉ, mật khẩu do người dùng đặt và gửi riêng. Không dùng mã ngắn tự đặt làm địa chỉ, vì tìm máy theo mã ngắn cần một máy chủ danh bạ và ai cũng dò được. Số lần thử đếm chung cho mọi máy, vì kẻ dò tạo khoá mới được bất cứ lúc nào.
- Cổng COM ảo chỉ mở khi đầu ở xa đã kết nối, và đóng khi mất kết nối.
- Khung bị ngắt quãng trên đường truyền có thể được gom lại trước khi chuyển.
- Khoá và danh sách máy tin cậy nằm trong `%APPDATA%\FrameLab`, riêng cho từng chương trình; đổi chỗ bằng biến môi trường `FRAMELAB_DATA`.
- Tắt relay thì mã mời chứa thẳng địa chỉ IP; IP đổi thì phải tạo mã mời mới.
- Mở lại ứng dụng thì phải tự bật lại chia sẻ, trừ khi đã chọn tự chia sẻ lại. Ứng dụng chỉ chạy sau khi có người đăng nhập Windows; chạy trước đăng nhập cần một dịch vụ Windows, chưa làm.

**Ghi rồi giả lập:** lưu lượng đi qua cầu nối được ghi lại và giải mã. Từ bản ghi có thể tạo sẵn bản tin và các cặp hỏi đáp cho thiết bị giả lập, để làm việc tiếp khi không còn thiết bị.

## 5. Mô hình cấu hình thiết bị

Một project gồm nhiều thiết bị. Mỗi thiết bị có năm phần:

1. **Kết nối:** loại, địa chỉ hoặc tên cổng, baud, parity, tín hiệu DTR/RTS.
2. **Khung tin:** quy tắc cắt dòng byte thành khung.
3. **Bản tin:** các trường trong khung. Một định nghĩa dùng cho cả giải mã và mã hoá.
4. **Biến:** dữ liệu của thiết bị, ví dụ nhiệt độ, số seri, bảng thanh ghi.
5. **Luồng:** sơ đồ trạng thái.

**Kiểu tách khung:** ký tự kết thúc; độ dài cố định; trường độ dài; STX/ETX có ký tự thoát; khoảng lặng; dữ liệu thô. Windows không bảo đảm định thời cỡ mili giây, nên kiểu khoảng lặng chỉ dùng khi giao thức không có cách nào khác.

**Kiểu trường:** hằng số, số nguyên/thực (LE/BE), bit, BCD, số dạng ASCII, chuỗi, mảng byte, enum, độ dài tự tính, checksum tự tính (chọn vùng byte). Trường có thể kèm điều kiện `if` để chỉ gửi khi cần, ví dụ prefix của EM27.

**Bản tin dạng danh sách lệnh:** tài liệu EM27 cho thấy bảng trường cố định là chưa đủ. Một khung có thể chứa nhiều lệnh (`@C11ENA1,MIN12,MAX22;`), và phản hồi phải lặp lại từng lệnh kèm trạng thái ACK/NAK/ENQ. Cần thêm kiểu bản tin gồm bảng tham số (tên, mặc định, khoảng giá trị) và mẫu phản hồi cho mỗi lệnh.

### Luồng giao tiếp

Mỗi nút là một trạng thái. Mỗi mũi tên có dạng **khi có sự kiện → nếu thoả điều kiện → thực hiện danh sách hành động → sang trạng thái mới**.

- **Sự kiện:** khởi động, nhận bản tin X, tham số được đặt (`set`), nhận khung không khớp, hết thời gian, theo chu kỳ, kết nối/ngắt, đổi DTR/RTS, người dùng bấm nút.
- **Hành động:** gửi bản tin, chờ, gán biến, đổi tín hiệu, ngắt kết nối, ghi log, chạy script.

Chọn sơ đồ trạng thái kèm danh sách hành động, không chọn sơ đồ nút cho từng phép tính. Tài liệu giao thức thường mô tả theo trạng thái, và sơ đồ vẫn đọc được khi giao thức lớn. Phép tính phức tạp đặt trong script.

**Quy tắc thực thi, cố định từ đầu:**

- Mỗi session xử lý lần lượt từng sự kiện.
- Mũi tên được xét theo thứ tự ưu tiên; mũi tên đầu tiên thoả điều kiện sẽ chạy.
- Hành động chờ không chặn việc nhận dữ liệu; sự kiện đến trong lúc đó được xếp hàng.
- Rời trạng thái thì timer của trạng thái đó bị huỷ.
- Trạng thái hiện tại thuộc từng kết nối (`"scope": "connection"`) hoặc chung cho cả thiết bị (`"device"`, như EM27). Khi chung, phản hồi về đúng kết nối đã hỏi, còn timer và nút bấm gửi cho mọi kết nối. Biến mặc định thuộc thiết bị; có thể khai báo riêng cho từng kết nối.
- Không mũi tên nào khớp thì ghi log kèm lý do, không im lặng bỏ qua.

### Project mẫu: máy quét Newland EM27

Theo tài liệu Unified Commands Set V1.0.2 của Newland. Khung lệnh là `7E 01 30 30 30 30 … 3B 03`, khung phản hồi bắt đầu bằng `02 01 30 30 30 30`.

```
            SCNENA1 → trả ACK
   ┌─────┐ ───────────────────► ┌──────────┐ ── sau 200 ms: gửi dữ liệu đã đặt + CR
   │ TẮT │                      │ ĐANG BẬT │ ◄─┐
   └─────┘ ◄─────────────────── └──────────┘ ──┘ bấm "Quét": gửi dữ liệu
            SCNENA0 → trả ACK, huỷ lượt đọc đang chờ
```

File đầy đủ: [em27.json](../src/examples/em27.json). [scale.json](../src/examples/scale.json) là cân điện tử giả định, minh hoạ checksum, bit, gửi theo chu kỳ và hành động chờ.

Khi dùng cổng COM, chỉ đổi `transport`:

- `{ "type": "serial", "port": "virtual" }`: FrameLab tạo cổng COM ảo. Windows cấp số COM và giữ nguyên số đó cho cùng tên thiết bị; đổi số ở trang Cổng ảo của ứng dụng. Thêm `"simulateBaud": true` để truyền chậm đúng theo baud, `"usbId"` để đổi VID:PID.
- `{ "type": "serial", "port": "COM3", "baud": 9600 }`: cổng có sẵn. Dùng `usb:1EAB:1D06` hoặc `usb:1EAB:1D06:số-seri` để tìm đúng thiết bị dù số COM đổi; lệnh `framelab ports` in sẵn chuỗi này.

Cầu nối khai báo trong `bridges`, mỗi cầu có hai đầu `a` và `b` là hai `transport` bất kỳ, xem [bridge.json](../src/examples/bridge.json). Khi phần mềm đổi baud, parity, DTR hoặc RTS ở cổng ảo, cổng thật ở đầu kia đổi theo.

Thêm phần mềm dùng chung thiết bị ở đầu `b` bằng `extra`: `[{ "name": "Phần mềm 2", "transport": { "type": "serial", "port": "virtual" }, "view": true }]`. Mọi phần mềm nhận đủ dữ liệu; chỉ đầu `a` quyết định baud, DTR và RTS; `view` là chỉ xem. Phần mềm dùng chung đọc không kịp thì tự mất phần dữ liệu của nó.

**Đã thử:** bản viết cứng trong [prototypes/em27-sim](../src/prototypes/em27-sim/README.md) chạy đúng qua TCP và qua COM ảo. Máy thật mặc định ở trạng thái bật.

## 6. Giao diện

| Màn hình | Nội dung |
|---|---|
| Topology | Kéo thả đầu nối, nối dây, xem lưu lượng trực tiếp |
| Thiết bị | Danh sách, bật/tắt, trạng thái kết nối |
| Bản tin | Bảng trường bên cạnh bản xem trước hex; dán hex mẫu để thử giải mã |
| Luồng | Sơ đồ trạng thái; khi chạy, trạng thái hiện tại và mũi tên vừa đi được tô sáng |
| Điều khiển | Sửa biến khi đang chạy, nút gửi tay, công tắc tạo lỗi |
| Log | Thời gian, chiều, hex/ASCII, trường đã giải mã; lọc và xuất file |
| Từ xa | Chia sẻ thiết bị, mã mời, máy tin cậy, thu hồi quyền |
| Cổng ảo | Cài và kiểm tra driver, tạo/xoá cổng, đổi số COM |

**Màu nút:** xanh lá là bắt đầu; đỏ đặc là đang chạy, bấm để dừng; cam là có việc cần chú ý (chưa lưu, bản đang chạy đã cũ, đang rút dây, đang tạo lỗi, nhật ký tạm dừng); viền cam nhấp nháy là đang xử lý; viền đỏ là xoá hoặc thu hồi; đen là việc chính của phần đó. Màu luôn đi kèm chữ hoặc biểu tượng.

**Ngôn ngữ và nền:** tiếng Việt, Anh, Trung; nền sáng, tối hoặc theo Windows. Lần đầu mở, ngôn ngữ theo Windows. Câu tiếng Việt là khoá dịch: thiếu bản dịch ở phần giao diện thì build báo lỗi. `framelab-agent` có `--lang`; CLI `framelab` chỉ có tiếng Việt.

## 7. Lộ trình

Mỗi giai đoạn chỉ kết thúc khi đạt tiêu chí nghiệm thu. Tiến độ: [CHECKLIST.md](CHECKLIST.md).

### Giai đoạn 0: thử rủi ro

- **Đã xong:** cài usbip-win2 khi bật Secure Boot, tạo cổng COM ảo và đối chiếu với EM27 thật.
- Thử với đúng phần mềm sẽ kết nối vào FrameLab, chú ý `ReadIntervalTimeout`. Nếu vướng giới hạn, thử com0com hoặc cặp USB-UART.
- Thử `--serial` với một cặp USB-to-COM nối chéo.
- Thử iroh giữa hai mạng thật (mạng công ty và 4G): có nối trực tiếp được không, độ trễ bao nhiêu.
- Viết chương trình Rust nhỏ mở cổng, đọc và ghi đồng thời; so sánh hai crate serial.
- **Đã xong ở giai đoạn 3:** sơ đồ trạng thái trên React Flow. Mũi tên quay về chính nó được liệt kê ngay trong ô trạng thái; 30 trạng thái vẫn kéo mượt.

**Nghiệm thu:** chốt được phương án cổng ảo, crate serial; mẫu sơ đồ đủ dễ dùng.

### Giai đoạn 1: engine và TCP

**Đã xong** ngày 2026-12-25.

- Model, kiểm tra cấu hình, tách khung, codec, máy trạng thái, TCP server/client, CLI.

**Nghiệm thu:** `framelab run examples/em27.json` qua TCP cho cùng kết quả với bản thử viết cứng, kể cả khi dữ liệu đến từng byte một, khi nhiều khung dính nhau, và khi có 10 client cùng lúc.

### Giai đoạn 2: serial và cầu nối cục bộ

**Đã xong** ngày 2026-12-25, trừ việc thử với cặp USB-to-COM nối chéo vì chưa có phần cứng.

- Cổng COM ảo và mọi cổng COM có sẵn, dùng chung một interface; nhớ thiết bị theo VID/PID và số seri.
- Nối trực tiếp COM ↔ COM và COM ↔ TCP, có ghi lưu lượng.
- Đọc baud/parity/DTR của ứng dụng, cảnh báo khi lệch; giả lập độ trễ theo baud; mô phỏng rút cáp.

**Nghiệm thu:** cùng một project mẫu chạy qua serial mà chỉ đổi phần `transport`.

### Giai đoạn 3: giao diện, hoàn thành MVP

**Đã làm xong** ngày 2026-12-25, còn chờ người dùng mới thử để nghiệm thu.

- Màn hình topology trực tiếp; ghi lưu lượng ra file và phát lại.
- Các màn hình thiết bị, bản tin, luồng, điều khiển và log; tạo lỗi có chủ đích.

**Nghiệm thu:** người chưa dùng FrameLab dựng được EM27 với lệnh bật/tắt từ tài liệu mà không sửa JSON và không viết script.

### Giai đoạn 4: bắc cầu từ xa

**Đã làm xong** ngày 2026-12-25, chưa nghiệm thu vì cần máy thứ hai ở mạng khác. Trên một máy, EM27 thật đã trả lời qua agent, P2P và COM ảo: khoảng 3 ms mỗi lượt khi nối trực tiếp, khoảng 470 ms khi buộc đi qua relay công cộng của iroh. Tắt agent thì phần mềm nhận lỗi sau khoảng 7 giây.

- `framelab-agent`, kết nối P2P qua iroh, mã mời, relay dự phòng, danh sách cổng được phép, quyền điều khiển và quyền xem.
- RFC 2217 client, thử với hub4com ở máy kia.
- Tạo thiết bị giả lập từ lưu lượng đã ghi.

**Nghiệm thu:** hai máy ở hai mạng khác nhau, không mở cổng router; phần mềm trên máy A điều khiển EM27 cắm ở máy B qua COM ảo, cả khi nối trực tiếp lẫn khi buộc đi qua relay; máy đã bị thu hồi quyền không kết nối lại được; rút mạng thì phần mềm nhận lỗi; chuyển sang EM27 giả lập mà không đổi cấu hình phần mềm.

### Giai đoạn 5: quản lý cổng ảo và chia cổng

- Cài driver, tạo, xoá và đổi số COM từ giao diện; chỉ xin quyền admin khi cần.
- Chia một thiết bị cho nhiều ứng dụng; chạy ở khay hệ thống.
- Kiểm tra số COM đã bị chiếm trước khi gán.
- Tuỳ chọn, chỉ làm khi có nhu cầu thật: quản lý cặp cổng com0com qua `setupc.exe`; chạy hub4com cho RFC 2217 và chia cổng.

Hướng dẫn cho người dùng nằm trong ứng dụng, viết ở `src/app/ui/src/help/*.md` (mỗi ngôn ngữ một file). Tên nút trong đó viết dạng `{{Chạy}}` và lấy từ bảng dịch của giao diện; đổi tên nút mà quên sửa hướng dẫn thì bài kiểm tra `help` báo lỗi.

Ứng dụng luôn chạy với quyền thường. Việc cần quyền quản trị do chính `framelab-app.exe --admin …` làm rồi thoát; nó tự kiểm tra lại rằng cổng là của FrameLab, số COM chưa có chủ và bộ cài driver đúng mã SHA-256.

**Nghiệm thu:** trên máy sạch, cài driver, tạo cổng, chạy thiết bị và xoá cổng ngay trong ứng dụng; báo lỗi dễ hiểu khi thiếu driver hoặc driver bị Windows chặn.

### Giai đoạn 6: mở rộng

- Giả lập chip USB-to-COM (FTDI, CH340), script Rhai, mẫu Modbus RTU/TCP, UDP, API tự động hoá, kịch bản kiểm thử tự động có kết quả đạt/không đạt cho CI, bộ cài đặt.

## 8. Kiểm thử

- **Codec và tách khung:** mã hoá rồi giải mã phải ra dữ liệu ban đầu; cắt dữ liệu ở vị trí ngẫu nhiên vẫn cho cùng danh sách khung; fuzz để bảo đảm không panic.
- **Engine:** đồng hồ giả, kiểm tra thứ tự sự kiện, huỷ timer và phiên bản file cũ.
- **TCP:** socket thật trên loopback, chạy trong CI.
- **Giao diện:** `node src/app/ui/build.mjs --e2e` điều khiển ứng dụng thật qua WebView2: dựng EM27 bằng thao tác trên màn hình, sơ đồ kết nối, COM ảo, hộp thoại file. Cần build `framelab-app` bản release trước.
- **Serial:** chạy trên COM ảo thật, cần usbip-win2, tách khỏi CI thông thường: `cargo test -p framelab-io --test serial -- --ignored`.

## 9. Giấy phép

FrameLab phải dùng được cho mục đích thương mại, nên chọn thành phần có giấy phép MIT, BSD, Apache-2.0 hoặc tương đương.

- GPL không cấm bán, nhưng nếu đưa mã GPL vào FrameLab thì phải mở mã FrameLab theo GPL. Termission dùng GPL-3.0; com0com dùng GPL-2.0; mã nguồn hub4com ghi GPL-2.0 trở lên.
- Với các project GPL ở trên: chỉ tham khảo ý tưởng, không chép hoặc dịch mã nguồn sang Rust.
- usbip-win2 dùng BSD-2-Clause, SerialLoom dùng MIT: được bán kèm sản phẩm đóng mã nếu giữ thông báo bản quyền.
- Thư viện của Tauri có năm gói dùng MPL-2.0 (`cssparser`, `cssparser-macros`, `dtoa-short`, `selectors`, `option-ext`): dùng thương mại được; nếu sửa chính các gói đó thì phải công bố phần sửa.
- Chạy `cargo deny` và công cụ tương đương cho npm trong CI để chặn thư viện có giấy phép không phù hợp.
- Trước khi phát hành cần có mã USB VID/PID riêng, không dùng mã thử nghiệm `1209:0001`. Dự án mã nguồn mở có thể xin tại [pid.codes](https://pid.codes).
- Nếu mở mã nguồn: nên dùng Apache-2.0 hoặc MIT để vẫn bán được bản thương mại và nhận đóng góp dễ dàng. Quy tắc không chép mã GPL vẫn giữ nguyên.
- Nếu có dùng com0com/hub4com: gọi `setupc.exe` và `hub4com.exe` như chương trình riêng, không liên kết với mã của chúng. com0com và usbip-win đi kèm gói cùng giấy phép và mã nguồn đầy đủ, như GPL yêu cầu; trước khi bán bản thương mại nên hỏi tư vấn pháp lý.

## 10. Quyết định

**Đã chốt:** giao diện Tauri 2 + React Flow; thành phần mã nguồn mở dùng được thương mại; project mẫu đầu tiên là Newland EM27.

**Đã biết thêm:** EM27 thật nối qua USB CDC, dùng driver `usbser` của Windows, cùng driver với cổng COM ảo.

**Còn mở:**

1. FrameLab dùng giấy phép Apache-2.0. Repo và các bản phát hành đã công khai.
2. Relay cho kết nối từ xa: tự vận hành hay thuê?

## Ghi chú môi trường

- Code nằm trong `src/`, tài liệu trong `docs/`.
- Cargo build ra `C:\temp_build\framelab` (đặt trong `.cargo/config.toml`), không build trong OneDrive. Giao diện được chép sang `C:\temp_build\framelab-ui` rồi mới cài gói và build.
- Build ứng dụng: `node src/app/ui/build.mjs`, rồi `cargo build --release -p framelab-app -p framelab-cli -p framelab-agent` trong `src/`. Kết quả: `C:\temp_build\framelab\release\framelab-app.exe`. Truyền đường dẫn project vào dòng lệnh để mở ngay.
- Đóng gói để chép sang máy khác: `node src/release/make.mjs`. Kết quả là hai file zip trong `C:\temp_build\framelab-release`: bản `-full` kèm WebView2 (chạy ngay, không tải gì, khoảng 1 GB khi giải nén) và bản nhẹ. Mỗi gói gồm ba chương trình, project mẫu, driver usbip-win2, hướng dẫn và giấy phép của các thư viện. File exe không cần Visual C++ Redistributable, chưa ký số.
- Khoá JSON giữ nguyên thứ tự khai báo, vì thứ tự tham số quyết định câu trả lời khi hỏi cả nhóm. Riêng tên chỉ gồm chữ số (ví dụ `101`) bị JavaScript đưa lên đầu khi sửa bằng giao diện.
