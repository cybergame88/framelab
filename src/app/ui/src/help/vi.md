# start | Bắt đầu

FrameLab đóng vai thiết bị để bạn viết và thử phần mềm giao tiếp khi không có thiết bị thật. Phần mềm của bạn kết nối tới FrameLab qua TCP hoặc cổng COM, và nhận được câu trả lời như từ thiết bị.

```chain
Phần mềm của bạn | TCP hoặc COM | FrameLab đóng vai thiết bị
```

## Bạn muốn làm gì?

```pick
start:1 | Thử ngay cho biết | Chạy thiết bị mẫu, mất khoảng một phút. Đọc tiếp ở dưới
connection | Tôi có tài liệu giao thức, chưa có thiết bị | Khai báo kết nối, khung, bản tin rồi luồng
bridge | Tôi có thiết bị thật, muốn xem nó nói gì | Đặt cầu nối ở giữa để nghe và ghi lại
log | Tôi có bản ghi, muốn có thiết bị giả lập | Tạo thiết bị từ bản ghi, không phải khai báo tay
control | Phần mềm chạy rồi, muốn thử lúc có sự cố | Tạo lỗi: mất byte, sai checksum, rút dây
remote | Thiết bị nằm ở máy khác | Dùng nó qua mạng như cắm tại chỗ
```

## Chạy thử thiết bị mẫu

1. Bấm {{Thêm thiết bị}} ở bên trái, chọn `Plugins…`. Ở thiết bị `Máy quét EM27`, bấm {{Thêm}}.
2. Bấm {{Chạy}} ở góc phải.
3. Cho phần mềm của bạn kết nối tới địa chỉ TCP ghi ở {{Địa chỉ lắng nghe}}. Muốn dùng cổng COM, xem [[ports|Cổng COM ảo và driver]].
4. Gửi một lệnh. Lệnh, câu trả lời và trạng thái hiện ngay trong {{Nhật ký}} ở cuối cửa sổ.

Với thiết bị mẫu, một lần bật máy quét diễn ra như sau:

```talk
Phần mềm của bạn | Máy quét EM27
> | `@SCNENA1` | bật đọc mã
< | `@SCNENA1` + ACK | đã nhận lệnh
. | sau 200 ms
< | `QR-0001` | mã vạch đọc được
```

## Chưa có phần mềm để thử?

Dán đoạn này vào PowerShell để gửi `TEMP?` tới nhiệt kế ở phần sau và in câu trả lời. Đổi `9100` thành số cổng của thiết bị.

```
$c = New-Object Net.Sockets.TcpClient("127.0.0.1", 9100)
$s = $c.GetStream()
$b = [Text.Encoding]::ASCII.GetBytes("TEMP?" + [char]13 + [char]10)
$s.Write($b, 0, $b.Length)
$r = New-Object byte[] 256
$n = $s.Read($r, 0, 256)
[Text.Encoding]::ASCII.GetString($r, 0, $n)
$c.Close()
```

## Tự tạo thiết bị đầu tiên

Ví dụ này tạo một nhiệt kế: phần mềm gửi `TEMP?`, thiết bị trả lời `TEMP=23.5`. Mỗi dòng kết thúc bằng CR LF.

```bytes
Phần mềm gửi: `TEMP?`
data | 54 45 4D 50 3F | T E M P ?
frame | 0D 0A | CR LF
Thiết bị trả lời: `TEMP=23.5`
data | 54 45 4D 50 3D | T E M P =
data | 32 33 2E 35 | giá trị của biến `temp`
frame | 0D 0A | CR LF
```

1. Bấm {{Thêm thiết bị}}, chọn {{Thiết bị trống}}. Thiết bị mới đã nghe TCP và chia khung theo CR LF (`0D 0A`), nên tab {{Kết nối}} không cần sửa gì.
2. Mở tab {{Bản tin và biến}}, bấm {{Biến}}, rồi {{Thêm biến}}. Đặt tên `temp`, giá trị `23.5`.
3. Bấm {{Thêm bản tin}}, đặt tên `Ask`. Bấm {{Thêm trường}}, chọn loại {{Hằng số}}, điền `54 45 4D 50 3F`. Đó là chữ `TEMP?` viết bằng hex.
4. Thêm bản tin `Answer` có hai trường: {{Hằng số}} `54 45 4D 50 3D` (chữ `TEMP=`), và {{Chuỗi}} có giá trị khi gửi là `$temp`.
5. Mở tab {{Luồng}}, bấm vào ô trạng thái, bấm {{Thêm bước chuyển}}. Chọn {{Khi}} {{Nhận bản tin}} `Ask`, rồi {{Thêm hành động}} {{Gửi bản tin}} `Answer`.
6. Bấm {{Chạy}} và cho phần mềm gửi `TEMP?`.
7. Ở tab {{Điều khiển}}, đổi `temp` thành số khác. Lần hỏi sau thiết bị trả lời số mới.

## Các phần của màn hình

```shot window
Trang {{Sơ đồ}} khi một thiết bị đang chạy
```

1. {{Thêm thiết bị}}: thiết bị trống, cầu nối, hoặc thiết bị làm sẵn trong `Plugins`.
2. Vùng làm việc của trang đang mở. Ở {{Sơ đồ}}, mỗi dây là một kết nối; dây xanh là đang có dữ liệu đi qua được.
3. {{Chạy tất cả}} và {{Dừng tất cả}}.
4. {{Nhật ký}}: luôn hiện ở mọi trang.
5. {{Từ xa}} và {{Cổng ảo}}: thiết bị ở máy khác, và số COM.
6. {{Hướng dẫn}} và {{Thông tin}}. Đổi ngôn ngữ và nền sáng hay tối ở ngay dưới.

| Phần | Dùng để |
|---|---|
| {{Sơ đồ}} | Xem phần mềm, cổng, thiết bị nào đang nối với nhau. Kéo dây để đổi kết nối |
| {{Phát lại}} | Gửi lại lưu lượng đã ghi, hoặc tạo thiết bị giả lập từ bản ghi |
| {{Từ xa}} | Dùng thiết bị cắm ở máy khác, hoặc cho máy khác dùng thiết bị ở máy này |
| {{Cổng ảo}} | Cài driver, chọn số COM |
| {{Thêm thiết bị}} | Thiết bị trống, cầu nối, hoặc thiết bị làm sẵn theo hãng trong [[plugins|Plugins]] |
| Danh sách thiết bị và cầu nối | Đèn xanh là đang chạy, đèn cam là đang tạo lỗi có chủ đích |
| {{Nhật ký}} | Mọi byte nhận và gửi, kèm bản tin đã hiểu và lý do khi không hiểu |

> Bấm F1 ở bất kỳ trang nào để mở phần hướng dẫn của trang đó.

# connection | Kết nối

Tab {{Kết nối}} của thiết bị cho biết phần mềm tới thiết bị bằng đường nào.

```shot connection
Tab {{Kết nối}} của một nhiệt kế nghe TCP
```

1. {{Kiểu kết nối}}: đường đi giữa phần mềm và thiết bị.
2. {{Địa chỉ lắng nghe}}: địa chỉ mà phần mềm của bạn phải mở.
3. {{Cách chia khung}}: chỗ bắt đầu và kết thúc của mỗi bản tin. Xem [[framing|Chia khung]].
4. {{Chạy}}: thiết bị chỉ trả lời khi đang chạy.

## Chọn kiểu kết nối

| Kiểu | Khi nào dùng |
|---|---|
| TCP server | Phần mềm của bạn tự kết nối tới thiết bị. Đây là trường hợp thường gặp |
| TCP client | Phần mềm của bạn chờ, thiết bị kết nối tới. FrameLab tự thử lại khi chưa kết nối được |
| {{Cổng COM ảo}} | Phần mềm chỉ mở được cổng COM. Không cần dây hay bộ chuyển USB |
| {{Cổng COM có sẵn}} | Phần mềm chạy ở máy khác hoặc trên bo mạch, nối với máy này bằng dây |

Cầu nối còn có {{Thiết bị ở máy khác}} và cổng COM qua RFC 2217. Xem [[remote|Từ xa]].

```chain
Phần mềm | > mở TCP | FrameLab, TCP server
Phần mềm, đang chờ | FrameLab gọi tới | FrameLab, TCP client
Phần mềm | mở COM11 | FrameLab, {{Cổng COM ảo}}
Phần mềm ở máy khác | dây RS-232, COM5 | FrameLab, {{Cổng COM có sẵn}}
```

## TCP

| Điền ở {{Địa chỉ lắng nghe}} | Ai kết nối được | Phần mềm mở địa chỉ |
|---|---|---|
| `127.0.0.1:9100` | Chỉ phần mềm trên máy này | `127.0.0.1`, cổng 9100 |
| `0.0.0.0:9100` | Mọi máy trong mạng | Địa chỉ IP của máy này, ví dụ `192.168.1.20`, cổng 9100 |

- `127.0.0.1:9100` chỉ nhận kết nối từ chính máy này. Dùng `0.0.0.0:9100` để máy khác trong mạng vào được; Windows có thể hỏi bạn cho phép qua tường lửa.
- Nhiều phần mềm kết nối cùng lúc được. Mỗi thiết bị cần một số cổng riêng.
- Kết nối TCP không có mật khẩu và không mã hoá. Chỉ dùng `0.0.0.0` trong mạng bạn tin tưởng.

## Cổng COM ảo

Cổng COM xuất hiện trong Windows khi bạn chạy thiết bị và biến mất khi dừng, như lúc cắm và rút thiết bị thật. Số COM không đổi giữa các lần chạy. Cần cài driver một lần, xem [[ports|Cổng COM ảo và driver]].

- Phần mềm đặt baud nào cũng được, vì dữ liệu không đi qua dây. Bật {{Truyền chậm đúng theo baud mà phần mềm đặt}} nếu muốn thử tốc độ và thời gian chờ như thật.
- `VID:PID` chỉ cần khi phần mềm tìm thiết bị theo mã USB, ví dụ `1EAB:1D06`.

## Cổng COM có sẵn

- Chọn cổng rồi chọn baud, bit dữ liệu, parity và bit dừng giống phía bên kia. Phần lớn thiết bị dùng 9600, 8, không parity, 1.
- Tốc độ không có trong danh sách thì chọn {{Khác…}} rồi điền số.
- Danh sách ghi {{{0} (nhận theo thiết bị USB)|COM5}} khi FrameLab nhận ra bộ chuyển USB. Chọn dòng đó thì vẫn đúng thiết bị cả khi số COM đổi.
- Tên thiết bị do chính nó khai khi cắm, kèm hãng nếu biết. Bộ chuyển USB-COM chỉ cho biết tên con chip, không biết máy gì nối phía sau. Chữ "có thể là" là gợi ý theo mã USB, vì nhiều model dùng chung một mã.
- Không chắc cổng nào? Bấm {{Tìm bằng cách rút/cắm}}, rút thiết bị rồi cắm lại. FrameLab chọn đúng cổng vừa cắm.
- Một cổng COM chỉ một phần mềm mở được. Đóng phần mềm khác đang dùng nó trước.
- Nối hai máy bằng RS-232 thì cần dây chéo: TX của bên này vào RX của bên kia.

```chain
TX của máy này | > | RX của máy kia
RX của máy này | < | TX của máy kia
GND của máy này | | GND của máy kia
```

# framing | Chia khung

Dữ liệu trên TCP và cổng COM là một dòng byte liền. Khung cho FrameLab biết một bản tin bắt đầu và kết thúc ở đâu. Chọn sai cách chia khung là lý do thường gặp nhất khiến thiết bị không trả lời.

## Chọn theo tài liệu của thiết bị

| Tài liệu viết | Chọn |
|---|---|
| Mỗi lệnh kết thúc bằng CR, LF hoặc CR LF | {{Kết thúc bằng ký tự cố định}} |
| Có STX … ETX, hoặc phần đầu và phần cuối cố định | {{Có phần đầu và phần cuối}} |
| Bản tin nào cũng dài bằng nhau | {{Độ dài cố định}} |
| Có trường Length hoặc Size | {{Có trường độ dài}} |
| Các bản tin cách nhau một khoảng im lặng, như Modbus RTU | {{Ngắt khi im lặng}} |
| Không có quy tắc nào | {{Không chia khung}} |

Cùng một ý, bốn cách đóng khung. Màu cam là byte của khung, xanh dương là dữ liệu, xanh lá là checksum:

```bytes
{{Kết thúc bằng ký tự cố định}}: `0D 0A`
data | 54 45 4D 50 3F | dữ liệu
frame | 0D 0A | hết khung
{{Có phần đầu và phần cuối}}: `02` … `03`, thêm 1 byte sau phần cuối
frame | 02 | STX, bắt đầu
data | 52 | dữ liệu
frame | 03 | ETX, hết
check | 51 | XOR
{{Có trường độ dài}}
frame | AA | đồng bộ
frame | 03 | còn 3 byte dữ liệu
data | 11 22 33 | dữ liệu
check | CS | checksum
{{Ngắt khi im lặng}}: hết khung khi không còn byte nào tới trong một lúc
data | 01 03 00 00 00 02 | lệnh Modbus RTU
check | C4 0B | CRC
```

## Giá trị thường dùng

| Ký tự | Hex |
|---|---|
| STX, ETX | `02`, `03` |
| ACK, NAK | `06`, `15` |
| CR, LF | `0D`, `0A` |

## Có phần đầu và phần cuối

Ví dụ `Cân điện tử` mẫu dùng STX, ETX và một byte XOR. Cách điền:

| Ô | Giá trị |
|---|---|
| {{Phần đầu khi nhận}} | `02` |
| {{Phần cuối khi nhận}} | `03` |
| {{Số byte sau phần cuối}} | `1` |

```bytes
Phần mềm hỏi cân nặng
frame | 02 | {{Phần đầu khi nhận}}
data | 52 | lệnh `R`
frame | 03 | {{Phần cuối khi nhận}}
check | 51 | 1 byte sau phần cuối
```

- Điền {{Phần đầu khi gửi}} và {{Phần cuối khi gửi}} nếu thiết bị trả lời bằng phần đầu, phần cuối khác lúc nhận.
- {{Số byte sau phần cuối}} dành cho checksum đứng sau ETX. Ví dụ một byte XOR sau ETX thì điền `1`.
- {{Byte thoát}} dành cho giao thức cho phép byte đặc biệt nằm trong dữ liệu, ví dụ `10` (DLE) hoặc `7D`. Nếu byte sau đó được XOR, điền thêm {{XOR byte sau với}}, ví dụ `20`.

## Có trường độ dài

{{Vị trí trường độ dài}} đếm từ byte đầu khung, bắt đầu từ 0. Độ dài cả khung bằng giá trị của trường cộng với {{Cộng thêm}}.

Ví dụ khung `AA 03 11 22 33 CS`, trường ở vị trí 1 có giá trị 3 và chỉ đếm phần dữ liệu. Cả khung dài 6 byte, nên {{Cộng thêm}} là `3`.

```bytes
Vị trí của từng byte
frame | AA | vị trí 0
frame | 03 | vị trí 1, trường độ dài
data | 11 | vị trí 2
data | 22 | vị trí 3
data | 33 | vị trí 4
check | CS | vị trí 5
```

## Khung dở và khung quá dài

- {{Bỏ khung dở sau (ms)}}: phần mềm gửi nửa bản tin rồi im thì phần đó bị bỏ sau thời gian này.
- {{Độ dài tối đa (byte)}}: khung dài hơn thì bị bỏ.
- {{Ngắt khi im lặng}} phụ thuộc vào nhịp của Windows và của mạng. Chỉ dùng khi giao thức không có cách nào khác, và nên đặt từ 20 ms trở lên.

## Không chắc nên chọn gì?

1. Tìm trong tài liệu một ví dụ có đủ byte, cả lệnh lẫn câu trả lời.
2. So byte đầu và byte cuối của nhiều ví dụ. Byte nào luôn giống nhau thường là khung.
3. Chọn cách chia khung, rồi dán ví dụ vào {{Thử với dữ liệu nhận được}} ở tab {{Bản tin và biến}}.
4. Kết quả {{Chưa đủ một khung.}} nghĩa là FrameLab chưa thấy chỗ kết thúc: sai phần cuối, hoặc sai {{Cộng thêm}}.

# messages | Bản tin và biến

Bản tin mô tả các byte bên trong khung. Một định nghĩa dùng cho cả hai chiều: nhận ra byte phần mềm gửi tới, và dựng byte để thiết bị gửi đi.

Thiết bị nói Modbus thì dùng [[modbus|bảng thanh ghi Modbus]], không cần viết từng bản tin.

```shot messages
Bản tin `Answer` của nhiệt kế
```

1. Danh sách bản tin. {{Biến}} nằm ở cuối danh sách.
2. Các trường của bản tin, đúng theo thứ tự byte.
3. {{Byte sẽ gửi}}: kết quả tính ngay khi bạn sửa.
4. {{Thử với dữ liệu nhận được}}: dán byte vào để xem FrameLab hiểu ra bản tin nào.

## Trường

Khai báo từng trường theo đúng thứ tự trong tài liệu.

| Loại | Dùng cho |
|---|---|
| {{Hằng số}} | Byte không đổi, như mã lệnh. Điền bằng hex |
| {{Chuỗi}}, {{Mảng byte}} | Chữ hoặc byte bất kỳ. Để trống {{Số byte}} thì trường dài tuỳ ý |
| {{Số viết bằng chữ}} | Số gửi dưới dạng chữ, như ` 12.50` |
| {{Số nguyên không dấu}}, {{Số nguyên có dấu}}, {{Số thực}} | Số nhị phân. Chọn {{Cao trước}} hoặc {{Thấp trước}} theo tài liệu |
| BCD | Mỗi nửa byte là một chữ số |
| {{Các bit}} | Nhiều cờ nằm chung một byte |
| {{Danh sách mã}} | Mỗi mã có một tên, viết như `off = 0, on = 1` |
| {{Độ dài (tự tính)}}, {{Checksum (tự tính)}} | FrameLab tính khi gửi và kiểm tra khi nhận |

- {{Số lẻ}} là số chữ số sau dấu phẩy. Số nguyên `1250` với 2 số lẻ được hiểu là 12.50.
- Mỗi bản tin nhận chỉ nên có một trường dài tuỳ ý, để biết trường đó dừng ở đâu.
- {{Chỉ gửi khi}} cho phép bỏ một trường khi gửi, ví dụ chỉ gửi phần đầu khi nó được bật.

## Ví dụ: từ tài liệu tới các trường

Tài liệu của cân viết: "Trả lời gồm chữ `W`, một byte trạng thái, cân nặng 8 ký tự có 2 số lẻ, rồi XOR tính cả ETX".

```bytes
Cân 12.50 kg, đã đứng yên
frame | 02 | STX
data | 57 | `W`
data | 41 | trạng thái
data | 20 20 20 31 32 2E 35 30 | ` 12.50` đủ 8 ký tự
frame | 03 | ETX
check | 1D | XOR
```

| Phần trong tài liệu | Loại trường | Điền |
|---|---|---|
| Chữ `W` | {{Hằng số}} | `57` |
| Byte trạng thái | {{Các bit}} | bit thấp nhất là `$stable`, 7 bit còn lại bằng 32 |
| Cân nặng | {{Số viết bằng chữ}} | rộng 8, 2 số lẻ, giá trị `$weight` |
| XOR | {{Checksum (tự tính)}} | `xor8`, {{Tính thêm byte sau}} `03` |

STX và ETX thuộc khung nên không khai báo thành trường. Mở thiết bị mẫu `Cân điện tử` để xem ví dụ này đã điền sẵn.

## Ký tự đặc biệt và biến

- Trong ô chữ, viết `\r`, `\n`, `\t` hoặc `\x02` cho ký tự không gõ được. Viết `\\` để có dấu `\`.
- Viết `$ten` để lấy giá trị của biến `ten`. Viết `$$` để có chữ `$` ở đầu.
- `$msg.truong` là giá trị một trường của bản tin vừa nhận. `$msg.raw` là toàn bộ byte của nó.
- `$Settings.SCNENA` là giá trị hiện tại của tham số `SCNENA` trong bộ lệnh tên `Settings`.

## Biến

| Loại | Ý nghĩa |
|---|---|
| {{Biến của thiết bị}} | Dùng chung cho mọi kết nối. Đổi được ở tab {{Điều khiển}} khi đang chạy |
| {{Biến của từng kết nối}} | Mỗi phần mềm kết nối có một bản riêng, mất khi ngắt |

## Checksum

Có sẵn sum8, sum16, xor8, lrc8, crc8, crc16Modbus, crc16Ccitt, crc16Xmodem và crc32. Chọn {{CRC tự khai báo}} nếu tài liệu cho đa thức khác.

- {{Tính từ}} và {{Đến}} chọn những trường được tính. Mặc định là từ trường đầu tới trường ngay trước checksum.
- Nếu tài liệu tính cả STX hoặc ETX, điền vào {{Tính thêm byte trước}} và {{Tính thêm byte sau}}, vì hai byte đó thuộc khung chứ không thuộc bản tin.

Kiểm tra nhanh bằng tay với lệnh đọc cân: `52` XOR `03` = `51`, đúng byte cuối trong ví dụ. Nếu lệch, thử thêm hoặc bớt STX, ETX trong phần được tính.

## Thử trước khi chạy

- {{Byte sẽ gửi}} hiện ngay kết quả khi bạn sửa. So với ví dụ trong tài liệu của thiết bị.
- Dán một đoạn hex vào {{Thử với dữ liệu nhận được}} để xem FrameLab chia khung và hiểu nó thế nào. Khi không hiểu, lý do được ghi theo từng bản tin.

> FrameLab chỉ nhận ra những bản tin có bước chuyển {{Nhận bản tin}} trong luồng. Nếu một khung khớp nhiều bản tin thì lấy bản tin đứng trước trong danh sách.

# parameters | Bộ lệnh tham số

Nhiều máy quét và đầu đọc nhận lệnh dạng chữ, mỗi lệnh gồm tên tham số và giá trị. Với loại này, dùng {{Thêm bộ lệnh tham số}} thay vì viết từng bản tin. FrameLab tự lưu giá trị, kiểm tra khoảng hợp lệ và tự trả lời; không cần vẽ luồng.

## Các lệnh có sẵn

Ví dụ theo cú pháp Newland, với tham số `SCNENA`:

| Lệnh | Ý nghĩa |
|---|---|
| `@SCNENA0` | Đặt bằng 0 và lưu lâu dài |
| `#SCNENA0` | Đặt bằng 0, mất khi tắt nguồn |
| `@SCNENA*` | Hỏi giá trị hiện tại |
| `@SCNENA&` | Hỏi giá trị mặc định |
| `@SCNENA^` | Hỏi khoảng hợp lệ |
| `@C11ENA1,MIN12,MAX22` | Nhiều tham số cùng nhóm `C11` trong một lệnh |

Đổi các ký tự này và mã trả lời trong {{Cú pháp lệnh và mã trả lời}}.

```talk
Phần mềm | Máy quét
> | `@SCNENA0` | tắt đọc mã
< | `@SCNENA0` + ACK | được
> | `@SCNENA*` | đang là gì?
< | `@SCNENA0` + ACK | đang là 0
> | `@SCNENA9` | sai khoảng 0-1
< | `@SCNENA9` + NAK | bị từ chối, giá trị cũ còn nguyên
```

## Thêm tham số

Bấm {{Dán nhiều dòng}} để thêm hàng loạt từ tài liệu hoặc bảng tính. Mỗi dòng gồm tên, giá trị mặc định và khoảng:

```
SCNENA  1  0-1
SCNMOD  2  0|2-4|7
CPRSET  hex 10
QRYFWV  1.0.2 chỉ đọc
FACDEF  khôi phục
```

- `0|2-4|7` cho phép 0, từ 2 đến 4, và 7.
- `hex 10` là chuỗi hex dài tối đa 10 byte.
- `khôi phục` đưa mọi tham số về mặc định khi nhận lệnh.

## Phản ứng khi tham số đổi

Trong [[flow|Luồng]], dùng sự kiện {{Tham số được đặt}} để thiết bị làm thêm việc. Ví dụ EM27 mẫu chuyển sang trạng thái bật khi `SCNENA` được đặt bằng 1, rồi gửi mã vạch.

> {{Tắt rồi bật thiết bị}} ở tab {{Điều khiển}} bỏ những giá trị lưu tạm. Dừng rồi chạy lại thì mọi tham số về mặc định.

# modbus | Bảng thanh ghi Modbus

Đồng hồ điện, biến tần, PLC và nhiều cảm biến nói Modbus: phần mềm đọc và ghi những thanh ghi được đánh số. Với loại này, bấm {{Thêm bảng Modbus}} rồi chép bảng thanh ghi trong tài liệu của thiết bị vào. FrameLab tự trả lời, tự tính CRC và tự báo lỗi đúng chuẩn; không cần vẽ luồng.

```talk
Phần mềm | Đồng hồ điện
> | `01 04 00 00 00 02 71 CB` | đọc 2 thanh ghi input từ 0
< | `01 04 04 43 66 33 33 5A FA` | 230.2 V
> | `01 04 00 64 00 01 70 15` | thanh ghi 100 không có trong bảng
< | `01 84 02 C2 C1` | báo lỗi 02
```

## Tạo bảng

1. Ở tab {{Bản tin và biến}}, bấm {{Thêm bảng Modbus}}.
2. Chọn {{Kiểu truyền}}: Modbus RTU cho cổng COM và RS-485, Modbus TCP cho mạng.
3. Nhập {{Địa chỉ thiết bị}}, thường là 1. Có thể lấy từ một biến, ví dụ `$address`.
4. Bấm {{Thêm thanh ghi}} cho từng dòng, hoặc {{Dán nhiều dòng}}.
5. Nếu thấy cảnh báo về chia khung, bấm {{Sửa cách chia khung}}.

> Các loại chip chuyển USB sang COM và mạng có thể tách một lệnh RTU thành nhiều đoạn. Khi FrameLab báo sai CRC liên tục, tăng khoảng im lặng ở tab {{Kết nối}}.

## Địa chỉ tính từ 0

Tài liệu thường ghi địa chỉ theo hai cách. FrameLab dùng địa chỉ thật trong byte, bắt đầu từ 0. Ô địa chỉ nhận cả số thường (72) và hex (`0x48` hoặc `48h`).

| Tài liệu ghi | Bảng | Địa chỉ |
|---|---|---|
| 40001 | {{Holding (4x), đọc và ghi}} | 0 |
| 30073 | {{Input (3x), chỉ đọc}} | 72 |
| 00001 | {{Coil (0x), bit đọc và ghi}} | 0 |
| 10001 | {{Discrete (1x), bit chỉ đọc}} | 0 |

## Các cột

- {{Kiểu}}: `uint16` và `int16` chiếm một thanh ghi; `uint32`, `int32`, `float32` chiếm hai; loại 64 bit chiếm bốn.
- {{Giá trị}}: thường là một biến như `$voltage`. Đổi biến ở tab {{Điều khiển}} thì lần đọc sau trả giá trị mới.
- {{Hệ số}}: giá trị thật bằng số trong thanh ghi nhân hệ số. Tài liệu ghi "đơn vị 0.1 V" thì nhập 0.1; biến bằng 230.2 sẽ gửi 2302.
- {{Thêm…}}: {{Thứ tự byte}}, khoảng cho phép khi ghi, {{Chỉ đọc}} và điều kiện.

> Số đọc về vô nghĩa dù đúng địa chỉ thường là do thứ tự byte. Thử {{CDAB, đổi chỗ hai thanh ghi}} trước.

Hai dòng có thể cùng địa chỉ nếu dòng trên có {{Chỉ dùng dòng này khi}}. Ví dụ báo động: dòng trên trả 1 khi `$power` lớn hơn `$limit`, dòng dưới trả 0.

## Dán nhiều dòng

```
input 0 float32 voltage 230.2
input 0x0006 float32/CDAB current 1.5
holding 20 uint16 limit 1000 0.1
40021 int16 offset
coil 0 relay
```

Mỗi dòng gồm bảng, địa chỉ, kiểu, tên biến, giá trị đầu, hệ số và ghi chú. Biến chưa có được tạo luôn. Chuỗi viết là `string:8`, tức dài 8 thanh ghi.

## Khi phần mềm ghi

Ghi vào thanh ghi thì biến đổi theo, trừ khi dòng đó là {{Chỉ đọc}} hoặc giá trị là hằng số. Trong [[flow|Luồng]], sự kiện {{Tham số được đặt}} với tên biến cho thiết bị làm thêm việc, ví dụ bật relay khi coil được ghi 1.

## Lệnh và mã lỗi

Có các lệnh 01 đến 06, 15 và 16.

| Mã lỗi | Khi nào |
|---|---|
| 01 | Lệnh chưa hỗ trợ |
| 02 | Thanh ghi không có trong bảng, hoặc ghi vào thanh ghi chỉ đọc |
| 03 | Số lượng sai, hoặc giá trị ngoài khoảng cho phép |
| 04 | Giá trị của biến không vừa kiểu, ví dụ 70000 trong `uint16` |

Muốn thanh ghi chưa khai báo trả 0 thay vì lỗi 02, chọn {{Đọc thanh ghi không có trong bảng thì trả 0}}. Lệnh gửi cho địa chỉ khác được bỏ qua và ghi trong [[log|nhật ký]].

# flow | Luồng

Luồng là phần "khi nhận cái này thì làm cái kia". Thiết bị luôn ở một trạng thái, và mỗi trạng thái có danh sách bước chuyển. Thiết bị đơn giản chỉ cần một trạng thái.

```chain
Bình thường | > bấm nút Làm nóng | Quá nóng
Quá nóng | > bấm nút Làm nguội | Bình thường
```

```shot flow
Luồng của nhiệt kế có hai trạng thái, đang chọn một bước chuyển
```

1. Ô trạng thái. Hình tam giác cam đánh dấu trạng thái ban đầu, viền xanh là trạng thái hiện tại.
2. Bước chuyển đang chọn. Bấm vào nhãn trên dây để sửa.
3. {{Khi}}: sự kiện làm bước chuyển chạy.
4. {{Nếu}}: điều kiện, có thể bỏ trống.
5. {{Thì}}: việc cần làm, theo thứ tự từ trên xuống.
6. {{Rồi chuyển sang}}: trạng thái tiếp theo.

## Vẽ luồng

1. Bấm {{Thêm trạng thái}} để có ô mới. Bấm vào ô để đổi tên.
2. Kéo từ chấm bên phải của một ô sang ô khác để tạo bước chuyển, hoặc chọn ô rồi bấm {{Thêm bước chuyển}}.
3. Chọn sự kiện ở {{Khi}}, điều kiện ở {{Nếu}}, và hành động ở {{Thì}}.
4. {{Rồi chuyển sang}} chọn trạng thái tiếp theo, hoặc {{Ở nguyên trạng thái}}.

Khi thiết bị đang chạy, ô trạng thái hiện tại được tô viền xanh và bước chuyển vừa chạy nháy sáng.

## Sự kiện

| Sự kiện | Xảy ra khi |
|---|---|
| {{Nhận bản tin}} | Phần mềm gửi tới đúng bản tin đó |
| {{Tham số được đặt}} | Một tham số trong bộ lệnh được đặt, có thể chỉ xét một giá trị |
| {{Sau một khoảng thời gian}} | Một lần, tính từ lúc vào trạng thái |
| {{Lặp theo chu kỳ}} | Lặp lại chừng nào còn ở trạng thái đó |
| {{Bấm nút}} | Bạn bấm nút ở tab {{Điều khiển}}, ví dụ cò quét |
| {{Phần mềm kết nối}}, {{Phần mềm ngắt}} | Mở hoặc đóng TCP, mở hoặc đóng cổng COM |
| {{Nhận khung lạ}} | Khung không khớp bản tin nào, dùng để trả lời NAK |
| {{Thiết bị khởi động}} | Khi chạy, hoặc khi tắt rồi bật thiết bị |

## Hành động

Các hành động chạy lần lượt từ trên xuống. {{Chờ}} hoãn những hành động đứng sau nó. Dữ liệu tới trong lúc chờ được xếp hàng, không bị mất.

{{Ghi log}} viết được biến trong câu, ví dụ `Lần đọc $count: $weight kg`.

## Quy tắc chọn bước chuyển

- Với mỗi sự kiện, FrameLab xét từ trên xuống và chỉ chạy bước đầu tiên khớp cả sự kiện lẫn điều kiện. Đặt bước có điều kiện lên trước bước không có điều kiện.
- {{Mọi trạng thái}} được xét sau các bước chuyển của trạng thái hiện tại.
- Rời trạng thái thì các bước chờ theo thời gian của nó bị huỷ.

## Từng kết nối hay cả thiết bị

- {{Từng kết nối}}: mỗi phần mềm có trạng thái riêng, như khi mỗi kết nối là một phiên đăng nhập.
- {{Cả thiết bị}}: mọi phần mềm thấy cùng một trạng thái, như máy quét hoặc cân. Câu trả lời về đúng phần mềm đã hỏi; dữ liệu gửi theo thời gian hoặc nút bấm tới mọi phần mềm.

## Mẫu thường gặp

| Muốn thiết bị | {{Khi}} | {{Thì}} |
|---|---|---|
| Hỏi thì trả lời | {{Nhận bản tin}} | {{Gửi bản tin}} |
| Trả lời chậm như thật | {{Nhận bản tin}} | {{Chờ}} 300 ms, rồi {{Gửi bản tin}} |
| Tự gửi số liệu mỗi giây | {{Lặp theo chu kỳ}} 1000 ms | {{Gửi bản tin}} |
| Báo lệnh sai | {{Nhận khung lạ}} | {{Gửi byte hex}} `15` |
| Gửi lời chào khi có kết nối | {{Phần mềm kết nối}} | {{Gửi bản tin}} |
| Đếm số lần đọc | {{Nhận bản tin}} | {{Cộng vào biến}}, rồi {{Gửi bản tin}} |
| Bắt đăng nhập trước | {{Nhận bản tin}} có điều kiện đúng mật khẩu | {{Gửi bản tin}}, rồi chuyển sang trạng thái đã đăng nhập |

# control | Điều khiển và tạo lỗi

Tab {{Điều khiển}} dùng khi thiết bị đang chạy, để làm những việc mà với thiết bị thật bạn phải làm bằng tay.

```shot control
Tab {{Điều khiển}} khi nhiệt kế đang chạy
```

1. {{Trạng thái}}: địa chỉ, số kết nối, trạng thái của luồng, và nút {{Rút dây}}.
2. {{Nút bấm}}: các nút lấy từ luồng.
3. {{Biến}}: đổi giá trị thiết bị sẽ trả lời.
4. {{Gửi tay}}: gửi ngay một bản tin hoặc byte bất kỳ.
5. {{Tạo lỗi}}: làm hỏng có chủ đích những gì thiết bị gửi.

## Thao tác với thiết bị

- {{Nút bấm}}: mỗi sự kiện {{Bấm nút}} trong luồng có một nút ở đây.
- {{Biến}}: đổi giá trị rồi bấm Enter, có hiệu lực từ lần gửi sau. Project không đổi theo.
- {{Gửi tay}}: gửi một bản tin hoặc byte hex bất kỳ ngay lập tức.
- {{Rút dây}}: ngắt kết nối và không cho kết nối lại tới khi bấm {{Cắm lại}}. Cổng COM ảo biến mất khỏi Windows như khi rút cáp.
- {{Tắt rồi bật thiết bị}}: về trạng thái ban đầu mà không ngắt kết nối.

## Tạo lỗi có chủ đích

Chọn kiểu lỗi, số lần, rồi bấm {{Bật lỗi này}}. Để trống {{Số lần}} thì lỗi còn tới khi bạn tắt.

| Lỗi | Dùng để kiểm tra phần mềm |
|---|---|
| {{Không trả lời}} | Có hết thời gian chờ và báo lỗi, hay treo |
| {{Trả lời chậm}} | Thời gian chờ đặt có đủ dài không |
| {{Sai một bit}}, {{Sai checksum}} | Có kiểm tra checksum và hỏi lại không |
| {{Chỉ gửi nửa đầu}} | Có kẹt khi thiếu byte không |
| {{Gửi rời từng byte}} | Có ghép đúng khi dữ liệu tới thành nhiều mảnh không |
| {{Gửi hai lần}} | Có xử lý một câu trả lời hai lần không |
| {{Ngắt kết nối giữa chừng}} | Có tự kết nối lại không |

> Lỗi ghép mảnh rất hay gặp trong phần mềm đọc TCP và cổng COM, nên thử {{Gửi rời từng byte}} với mọi giao thức.

Ví dụ với nhiệt kế. Phần mềm viết đúng phải cho cùng một kết quả ở hai lần đầu, và hỏi lại ở lần thứ ba:

```talk
Phần mềm | Thiết bị
> | `TEMP?` | bình thường
< | `TEMP=23.5` | một mảnh
> | `TEMP?` | bật {{Gửi rời từng byte}}
< | `T` `E` `M` `P` `=` `2` `3` … | nhiều mảnh, phải ghép lại
> | `TEMP?` | bật {{Không trả lời}}
. | hết thời gian chờ, phần mềm hỏi lại hoặc báo lỗi
```

Cách thử một lượt đầy đủ:

1. Cho phần mềm chạy bình thường trước, để chắc phần cấu hình đã đúng.
2. Bật từng lỗi một, {{Số lần}} là `1`, rồi làm lại đúng thao tác đó trên phần mềm.
3. Ghi lại phần mềm có báo lỗi rõ ràng không, và lần hỏi sau có trở lại bình thường không.
4. Cuối cùng bấm {{Rút dây}}, chờ vài giây, bấm {{Cắm lại}}.

## Sửa khi đang chạy

Sửa cấu hình không làm đổi bản đang chạy. Khi thấy {{Đã sửa, bản đang chạy chưa đổi}}, bấm {{Chạy lại}} để dùng bản mới.

# log | Nhật ký, ghi và phát lại

## Đọc nhật ký

```shot log
Hai lần hỏi: lần đầu đúng, lần sau gửi nhầm `HELLO`
```

1. {{nhận}}: phần mềm gửi `TEMP?`, kèm CR LF ở cuối.
2. {{gửi}}: thiết bị trả lời bằng bản tin `Answer`.
3. {{lạ}}: khung `HELLO` không khớp. Lý do ghi rõ byte nhận được và byte cần có.
4. {{Xuất lưu lượng}}: lưu ra file để phát lại. {{Xuất chữ}} lưu dạng chữ để đọc hoặc gửi cho người khác.

Mỗi dòng có thời gian, thiết bị, loại và nội dung; byte hiện cả dạng hex lẫn dạng chữ. {{nhận}} là byte từ phần mềm tới thiết bị, {{gửi}} là chiều ngược lại.

- Dòng {{lạ}} là khung không khớp bản tin nào, kèm lý do. Đây là chỗ nên xem đầu tiên khi thiết bị không trả lời.
- Lọc theo thiết bị, theo loại, hoặc tìm chữ và hex.
- {{Tạm dừng}} chỉ dừng màn hình, thiết bị vẫn chạy.
- Nhật ký giữ 5000 dòng gần nhất. Cần nhiều hơn thì ghi ra file.
- Kéo mép trên của nhật ký để đổi chiều cao.

## Ghi lưu lượng ra file

Điền tên file ở {{Ghi lưu lượng ra file}} trong trang thiết bị hoặc cầu nối, ví dụ `ghi-1.jsonl`. File nằm cạnh project. Để ghi thiết bị thật, đặt một [[bridge|cầu nối]] giữa phần mềm và thiết bị rồi ghi ở đó.

File nằm ngoài thư mục project thì FrameLab hỏi một lần trước khi ghi. Không ghi được vào đường dẫn mạng như `\\may\chung`.

{{Xuất lưu lượng}} trong nhật ký cũng tạo ra file cùng dạng, sau khi bạn lọc còn một thiết bị.

## Tạo thiết bị giả lập từ bản ghi

```chain
Phần mềm | cầu nối ghi lại | Thiết bị thật
File `ghi-1.jsonl` | > {{Phát lại}} | Thiết bị giả lập
```

1. Ghi lại lúc phần mềm làm việc với thiết bị thật. Cho phần mềm chạy qua mọi chức năng bạn cần.
2. Vào trang {{Phát lại}}, bấm {{Chọn file…}}.
3. Bấm {{Tạo thiết bị giả lập từ file này}}.

Mỗi lệnh khác nhau thành một bản tin, và thiết bị mới trả lời như trong bản ghi dù phần mềm hỏi theo thứ tự nào. Lệnh có nhiều câu trả lời khác nhau thì được trả lời lần lượt. Dữ liệu thiết bị tự gửi thành nút bấm. Kết quả là một thiết bị bình thường, sửa tiếp được.

## Phát lại đúng như đã ghi

{{Bắt đầu phát lại}} gửi lại đúng các byte theo đúng thứ tự, để tái hiện một lỗi đã gặp.

- {{Đóng vai}} thiết bị để thử phần mềm, hoặc đóng vai phần mềm để thử thiết bị thật.
- {{Chờ phía kia gửi đủ như bản ghi rồi mới trả lời}} giữ đúng lượt hỏi đáp dù phần mềm nhanh hay chậm hơn lúc ghi.
- FrameLab báo vị trí byte đầu tiên mà phía kia gửi khác bản ghi.

> Đóng vai phần mềm với thiết bị thật là gửi lệnh thật. Kiểm tra bản ghi không có lệnh làm thiết bị chuyển động hoặc đổi cấu hình.

# bridge | Cầu nối

Cầu nối chuyển dữ liệu giữa hai đầu và ghi lại mọi thứ đi qua. Dùng khi có thiết bị thật.

```chain
Phần mềm | đầu a: COM11 ảo | FrameLab ghi lại | đầu b: COM5 | Thiết bị thật
```

## Khi nào dùng

- Xem phần mềm và thiết bị thật nói gì với nhau.
- Cho phần mềm chỉ biết cổng COM dùng thiết bị TCP, hoặc ngược lại.
- Cho nhiều phần mềm dùng chung một thiết bị.
- Dùng thiết bị ở máy khác, xem [[remote|Từ xa]].

## Nghe lén một thiết bị cổng COM

1. Đóng phần mềm đang dùng thiết bị.
2. Bấm {{Thêm thiết bị}}, chọn {{Cầu nối}}.
3. {{Đầu b (phía thiết bị)}}: chọn {{Cổng COM có sẵn}} và cổng của thiết bị thật.
4. {{Đầu a (phía phần mềm)}}: để {{Cổng COM ảo}}, hoặc chọn TCP.
5. Bấm {{Chạy}}, rồi cho phần mềm mở cổng COM ghi ở đầu a.

Khi phần mềm đổi baud, parity, DTR hoặc RTS ở cổng ảo, cổng thật đổi theo. Đổi giữa thiết bị thật và thiết bị giả lập chỉ cần kéo dây ở trang {{Sơ đồ}}, phần mềm giữ nguyên cấu hình.

```shot bridge
Cầu nối giữa một cổng COM ảo và thiết bị thật ở COM5
```

1. {{Đầu a (phía phần mềm)}}: phần mềm của bạn mở đầu này.
2. {{Đầu b (phía thiết bị)}}: baud và parity phải giống thiết bị thật.
3. {{Thêm phần mềm dùng chung}}: cho phần mềm thứ hai cùng xem hoặc cùng dùng.
4. {{Chạy}}: từ lúc này mọi byte đi qua đều hiện trong {{Nhật ký}}.

## Nhiều phần mềm dùng chung một thiết bị

```chain
Phần mềm chính, COM11 | đọc và ghi | Cầu nối | COM5 | Thiết bị thật
Phần mềm giám sát, COM12 | chỉ xem | Cầu nối
```

Bấm {{Thêm phần mềm dùng chung}} cho mỗi phần mềm thêm vào. Mọi phần mềm nhận đủ dữ liệu của thiết bị.

- Baud, DTR và RTS theo phần mềm ở đầu a.
- Bật {{Chỉ xem, không gửi được cho thiết bị}} cho phần mềm chỉ theo dõi.
- Hai phần mềm cùng gửi lệnh thì câu trả lời tới cả hai. Phần mềm nào không quen thấy câu trả lời lạ có thể bị nhầm.

## Dữ liệu bị mất

{{Bị mất}} là byte tới khi đầu kia chưa có ai kết nối. {{Không nhận được}} là byte bị bỏ vì phần mềm đọc quá chậm. FrameLab không giữ lại để gửi sau, giống như dây thật.

# remote | Từ xa

Máy có thiết bị chia sẻ, máy kia dùng như thiết bị cắm tại chỗ. Hai máy nối thẳng với nhau qua Internet hoặc mạng nội bộ, có mã hoá, không cần mở cổng trên router.

```chain
Phần mềm ở máy A | COM ảo | FrameLab máy A | mã hoá, qua Internet | FrameLab máy B | COM5 | Thiết bị thật
```

Ghép nối chỉ làm một lần cho mỗi cặp máy:

```talk
Máy B, có thiết bị | Máy A, có phần mềm
> | mã mời hoặc ảnh QR | gửi qua trò chuyện, email
< | {{Ghép nối}} | máy A dán mã
> | {{Cho phép}} | sau khi so khoá
. | máy A bấm {{Chạy}} và dùng thiết bị
```

## Máy có thiết bị

1. Vào trang {{Từ xa}}, bấm {{Thêm thiết bị chia sẻ}}. Chọn cổng COM hoặc địa chỉ TCP của thiết bị.
2. Bấm {{Bắt đầu chia sẻ}}.
3. Ở {{Mời một máy}}, chọn thiết bị, {{Quyền}} và {{Hết hạn sau}}, rồi bấm {{Tạo mã mời}}.
4. Gửi mã hoặc ảnh mã QR qua kênh bạn tin tưởng.
5. Khi có yêu cầu, so khoá của máy kia rồi bấm {{Cho phép}}.

Đóng FrameLab là ngừng chia sẻ. Mở lại thì phải bật chia sẻ lại, trừ khi bạn chọn {{Tự chia sẻ lại khi mở FrameLab}}.

```shot share
Khung {{Chia sẻ thiết bị ở máy này}} trước khi bật
```

1. Tên để máy kia nhận ra thiết bị.
2. {{Cổng}} mà thiết bị thật đang cắm.
3. {{Bắt đầu chia sẻ}}. Sau đó mới tạo được mã mời.

## Máy dùng thiết bị

1. Vào trang {{Từ xa}}, dán mã mời, chọn ảnh QR hoặc quét bằng camera.
2. Bấm {{Ghép nối}} và chờ người ở máy kia đồng ý.
3. FrameLab tự tạo cầu nối theo cấu hình của thiết bị bên kia. Bấm {{Chạy}}.
4. Cho phần mềm mở cổng COM ở đầu a.

Cổng COM ảo chỉ mở khi máy kia đã kết nối, và đóng khi mất mạng, để phần mềm thấy lỗi như khi rút cáp. Lệnh cũ không được gửi lại khi có mạng trở lại.

## Mã mời

- Mỗi mã chỉ dùng được một lần, kể cả loại {{Không giới hạn}}. Máy khác cần mã khác.
- Có mã vẫn chưa vào được: người ở máy có thiết bị phải đồng ý.
- Quyền đi theo đúng cổng COM, địa chỉ hoặc thiết bị USB lúc bạn cho phép. Đặt lại tên đó cho thiết bị khác thì FrameLab hỏi {{Cho phép lại {0} dùng: {1}?|PC-2|em27}} trước. Sau khi cập nhật từ bản cũ, mỗi máy được hỏi lại một lần.
- Mã mời mang theo baud, parity và số cổng của thiết bị, không mang địa chỉ IP nội bộ của thiết bị.
- {{Thu hồi}} ngắt ngay và máy đó không vào lại được.

## Dùng bất cứ lúc nào

Máy đã được cho phép một lần thì được tin lâu dài. Để nó dùng thiết bị mà không ai phải bấm gì ở máy này:

1. Ở {{Luôn sẵn sàng}}, chọn {{Tự chia sẻ lại khi mở FrameLab}} và {{Mở FrameLab khi đăng nhập Windows}}.
2. Tắt chế độ ngủ của máy có thiết bị. Sau khi khởi động, phải có người đăng nhập Windows thì FrameLab mới chạy.

Nếu bạn biết trước những máy sẽ dùng, làm vậy là đủ và an toàn nhất: mời từng máy bằng mã mời thường.

## Mã cố định

Chỉ cần khi có máy mới phải vào lúc không có ai ở máy có thiết bị. Mã dùng được nhiều lần và không hỏi bạn đồng ý.

1. Khi đang chia sẻ, bấm {{Đặt mã cố định…}}, chọn thiết bị và quyền.
2. Đặt mật khẩu từ 10 ký tự, hoặc bấm {{Tạo mật khẩu ngẫu nhiên}}. Ghi lại mật khẩu, vì FrameLab không hiện lại được.
3. Gửi mã và mật khẩu qua hai kênh khác nhau.

> Ai có cả mã và mật khẩu đều dùng được thiết bị. Chỉ đưa vào mã này những thiết bị không gây nguy hiểm khi điều khiển từ xa, và chọn {{chỉ xem}} nếu đủ dùng.

- Nhập sai quá 5 lần thì mỗi phút chỉ thử được một lần. Máy đã vào không bị ảnh hưởng.
- Máy vào bằng mã này có ghi {{vào bằng mã cố định}} ở {{Máy được tin}}. Thỉnh thoảng hãy xem lại danh sách.
- {{Thu hồi}} một máy thì mã cố định cũng tắt, vì máy đó có thể biết mật khẩu. Các máy khác vẫn dùng được.
- Đổi mật khẩu hoặc tắt mã không ngắt những máy đã vào.
- Máy nhập mã cần FrameLab từ bản có tính năng này. Khi tắt relay, mã chỉ dùng được tới khi địa chỉ IP của máy đổi.

## Ai đang điều khiển

Mỗi lúc chỉ một máy điều khiển thiết bị, những máy khác chỉ xem. Bấm {{Xin quyền điều khiển}} để xin, và người đang điều khiển bấm {{Giao quyền cho {0}|PC-2}}.

## Làm việc khi máy kia tắt

Máy có thiết bị chọn {{Gửi kèm bản giả lập}} để gửi bản tin và luồng của một thiết bị trong project. Bên nhận có thêm một thiết bị giả lập và dùng nó khi thiết bị thật không có mặt.

## Trực tiếp và relay

```chain
Máy A | {{trực tiếp}}, nhanh nhất | Máy B
Máy A | {{qua relay}} | Relay | vẫn mã hoá | Máy B
```

Trang cầu nối ghi {{trực tiếp}} hoặc {{qua relay}} kèm độ trễ. Khi hai mạng không cho nối thẳng, dữ liệu đi qua máy chủ relay. Relay không đọc được nội dung.

- {{Công cộng}}: relay của dự án iroh, hợp với thử nghiệm.
- {{Riêng}}: relay do bạn tự chạy, nên có khi dùng lâu dài.
- {{Không dùng}}: chỉ kết nối trong cùng mạng LAN hoặc VPN.

FrameLab báo khi đường mạng quá chậm trong vài giây liền: trễ trên 150 ms với cổng COM và TCP, trên 50 ms với cả thiết bị USB. Lúc đó thử để hai máy cùng mạng hoặc cùng VPN, dùng cáp thay Wi-Fi, và tránh đi qua relay.

> Mỗi lệnh phải đi một vòng qua mạng. Nếu phần mềm báo hết thời gian chờ, hãy tăng thời gian chờ của nó. Với giao thức như Modbus RTU, đặt {{Gom khung (ms)}} ở máy có thiết bị.

## Cả thiết bị USB

Dùng khi thiết bị không có cổng COM hoặc cần phần mềm và driver của hãng: token, máy in, máy quét, máy đo. Nó hiện trong Windows của máy kia như cắm tại chỗ.

```chain
Thiết bị USB | usbipd-win | FrameLab máy B | mã hoá, qua Internet | FrameLab máy A | driver usbip-win2 | Phần mềm của hãng
```

Máy có thiết bị:

1. Cài usbipd-win, mục {{Thiết bị USB}} trên trang {{Từ xa}} có nút mở trang tải. Cần Windows 10 1809 trở lên.
2. Chọn thiết bị ở {{Thêm thiết bị USB…}}, rồi bấm {{Bắt đầu chia sẻ}}. Lần đầu Windows hỏi quyền quản trị.
   Tên trong danh sách do thiết bị tự khai; nếu không chắc, bấm {{Tìm bằng cách rút/cắm}} rồi rút và cắm lại thiết bị.
3. Tạo mã mời với quyền {{điều khiển}}. Thiết bị USB không có quyền chỉ xem.

Máy dùng thiết bị:

1. Cài driver ở trang {{Cổng ảo}} nếu chưa có. Cần Windows 10 1903 trở lên. Windows cũ hơn, như LTSB 2016, dùng driver cũ đang thử nghiệm, cũng cài ở trang đó. Nếu thiết bị có cổng COM, chia sẻ cổng COM là cách ổn định hơn.
2. Ghép nối, rồi bấm {{Cắm vào máy này}} ở {{Máy đã ghép nối}}. Chỉ cắm thiết bị của người bạn tin.
   Nếu thiết bị là bàn phím, chuột, ổ đĩa, card mạng hoặc Bluetooth, FrameLab chặn trước khi Windows dùng được nó và hỏi bạn. Máy quét mã vạch kiểu bàn phím cũng bị hỏi. Bạn chỉ phải đồng ý một lần cho mỗi thiết bị.
3. Bấm {{Rút}} khi xong, để máy khác dùng được.

Mỗi lúc chỉ một máy giữ thiết bị, và máy có thiết bị tạm mất nó. Máy khác bấm {{Xin nhường}}, thiết bị tự chuyển sang khi máy đang giữ bấm {{Rút}}. Mất mạng thì thiết bị bị rút, có mạng lại thì tự cắm. Mở lại FrameLab cũng tự cắm lại, tới khi bạn bấm {{Rút}}.

> Đừng chia sẻ bàn phím, chuột, ổ đĩa hay card mạng mà máy đó đang dùng. FrameLab cảnh báo những loại này nhưng có thể sót.

- **VirtualBox** dùng chung driver với usbipd-win. Tắt hẳn máy ảo trước; USB trong máy ảo có thể hỏng và phải cài lại VirtualBox.
- **Màn hình xanh**: có người báo driver của usbipd-win gây lỗi này trên Windows 11. Lưu mọi việc trước lần đầu.
- **Relay** chậm hơn nhiều. Camera và ổ đĩa có thể không chạy, thiết bị khác có thể mất vài giây mới hiện ra.
- **Cổng 3240**: usbipd-win mở cổng này cho cả mạng nội bộ mà không hỏi. FrameLab chặn nó bằng quy tắc tường lửa `FrameLab usbipd 3240`, kiểm tra lại mỗi lần chia sẻ, và bỏ quy tắc này khi mọi thiết bị đã được trả về Windows. Trong lúc bị chặn, WSL cũng không dùng được usbipd-win. Tường lửa của Windows phải đang bật; phần mềm tường lửa khác thì bạn tự chặn cổng này.
- {{Trả hẳn về Windows}} bỏ quyền chia sẻ đã cấp cho thiết bị. Dừng chia sẻ thì quyền đó vẫn còn, nên hãy bấm nút này khi không dùng nữa.

## Kết nối RFC 2217: hub4com, ser2net, bộ chuyển serial sang mạng

RFC 2217 là chuẩn để dùng một cổng COM ở xa qua TCP. Chọn kiểu này khi máy hoặc hộp mạng giữ cổng COM không cài được FrameLab.

```chain
Phần mềm | COM ảo | FrameLab | RFC 2217, `192.168.1.50:4000` | ser2net hoặc hộp mạng | COM | Thiết bị thật
```

| | TCP thường | RFC 2217 | {{Thiết bị ở máy khác}} |
|---|---|---|---|
| Gửi và nhận dữ liệu | Có | Có | Có |
| Đổi baud, parity từ xa | Không | Có | Có |
| Bật tắt DTR, RTS từ xa | Không | Có | Có |
| Mã hoá, phải ghép nối | Không | Không | Có |
| Máy kia cần | Thiết bị TCP | Phần mềm hoặc hộp hỗ trợ RFC 2217 | FrameLab |

1. Bật RFC 2217 ở máy kia. Bộ chuyển đổi có thể gọi chế độ này là "RFC2217" hoặc "Telnet COM port control".
2. Tạo cầu nối, ở {{Đầu b (phía thiết bị)}} chọn kiểu kết nối RFC 2217.
3. Điền địa chỉ và số cổng của máy kia, ví dụ `192.168.1.50:4000`, rồi chọn baud.
4. Bấm {{Chạy}} và cho phần mềm mở đầu a.

> RFC 2217 không mã hoá và không có mật khẩu. Chỉ dùng trong mạng nội bộ hoặc VPN.

# ports | Cổng COM ảo và driver

Cổng COM ảo cần driver usbip-win2, một dự án mã nguồn mở có chữ ký của Microsoft. TCP và cổng COM có sẵn không cần driver này.

Driver chạy trên Windows 10 phiên bản 1903 (bản dựng 18362) trở lên và Windows 11. Windows cũ hơn, kể cả LTSB 2016 và LTSC 2019, không cài được. Những máy đó dùng com0com, có kèm trong gói. Xem phần cuối của mục này.

```chain
Phần mềm | mở COM11 | Windows và driver | | Thiết bị giả lập
```

```shot ports
Trang {{Cổng ảo}} khi driver đã cài
```

1. {{Driver}}: tình trạng driver, và nút cài khi máy chưa có.
2. {{Cổng ảo của project này}}: chọn số COM cho từng thiết bị.
3. {{Cổng ảo khác của FrameLab}}: cổng còn lại từ trước, xoá được.

## Cài driver

1. Vào trang {{Cổng ảo}}. Nếu máy chưa có driver, trang này có nút {{Cài driver}}.
2. Dừng việc đang chạy qua USB, vì thiết bị USB có thể mất kết nối vài giây trong lúc cài.
3. Bấm {{Cài driver}} và đồng ý khi Windows hỏi quyền quản trị.
4. Nếu được yêu cầu, khởi động lại Windows.

Chỉ cần cài một lần, ở máy chạy phần mềm cần thử. Không cần Internet.

## Chọn số COM

- Bấm {{Tạo cổng}} để Windows cấp số trước khi chạy lần đầu.
- Dừng thiết bị, chọn số khác trong danh sách rồi bấm {{Đổi {0} số COM|1}}. Việc này cần quyền quản trị.
- Số đang có thiết bị khác giữ thì không chọn được.
- Phần mềm cũ có khi chỉ hiểu COM1 tới COM9; hãy chọn số nhỏ cho chúng.

Windows nhớ số theo tên của thiết bị hoặc cầu nối. Đổi tên thì cổng được cấp số mới, và cổng cũ nằm lại ở {{Cổng ảo khác của FrameLab}}.

## Dọn cổng cũ

{{Cổng ảo khác của FrameLab}} liệt kê những cổng còn lại từ lần chạy trước hoặc từ project khác. Xoá để trả số COM về cho Windows. FrameLab chỉ đụng tới cổng do chính nó tạo.

## Gỡ driver

Mở Settings của Windows, vào Apps, tìm tên bắt đầu bằng `USBip` rồi gỡ.

## Windows cũ hơn 1903

usbip-win2 không chạy trên những máy này, như LTSB 2016. Gói có sẵn hai driver khác, cài ở trang {{Cổng ảo}}. Chỉ cài phần bạn cần:

| Việc cần làm | Driver |
|---|---|
| Phần mềm mở cổng COM ảo | com0com |
| Cắm thiết bị USB của máy khác vào máy này | usbip-win, đang thử nghiệm |

Hai driver dùng chung được trên một máy. Trên Windows 10 1903 trở lên, FrameLab chỉ dùng usbip-win2.

## Cổng COM ảo trên Windows cũ: com0com

com0com là chương trình mã nguồn mở khác (GPL-2.0), tạo cặp cổng COM nối chéo. Bộ cài và mã nguồn nằm trong thư mục `driver-com0com` của gói.

> Driver com0com có từ năm 2012 và không còn được cập nhật. Chỉ cài trên máy dùng để thử. Máy công ty hoặc máy sản xuất: hỏi bộ phận IT, hoặc dùng hai bộ chuyển USB-COM nối chéo.

1. Vào trang {{Cổng ảo}}, bấm {{Cài com0com}} và đồng ý khi Windows hỏi quyền quản trị.
2. Windows hỏi có cài driver của CyberCircuits không, đây là bên đã ký driver: chọn `Install`.
3. Bấm {{Tạo cổng}} cho từng thiết bị và đồng ý khi Windows hỏi. Số COM hiện ra là số mà phần mềm phải mở.

Muốn gỡ, mở Settings của Windows, vào Apps, tìm `Null-modem emulator (com0com)`. Mọi cổng COM ảo sẽ mất theo.

Nếu trang báo Code 52, Windows đã chặn driver, thường do Secure Boot đang bật:

- Tắt Secure Boot trong BIOS có thể giúp được, nhưng làm máy kém an toàn hơn.
- Ổ đĩa dùng BitLocker: lưu khoá khôi phục trước khi tắt, nếu không có thể không mở được máy.
- Không bật chế độ TESTSIGNING của Windows để cài driver này.

Khác với usbip-win2:

- Cổng COM có mặt cả khi thiết bị không chạy. Lúc đó phần mềm mở được cổng nhưng không nhận được trả lời.
- FrameLab không thấy baud và parity mà phần mềm đặt, nên không báo được khi đặt sai. Trong cầu nối, đặt baud của thiết bị thật bằng tay.
- VID:PID không có tác dụng.

## Thiết bị USB trên Windows cũ: usbip-win (thử nghiệm)

usbip-win 0.3.6 cho phép cắm thiết bị USB của máy khác vào Windows cũ. Cổng COM ảo không cần nó; nó chỉ làm thay khi máy chưa có com0com, hoặc khi Windows chặn com0com.

> Có người từng báo driver này gây màn hình xanh. Sao lưu máy và dừng máy móc trước khi cài. Máy công ty hoặc máy sản xuất: hỏi bộ phận IT.

1. Vào trang {{Cổng ảo}}, bấm {{Cài driver cũ}} và đồng ý khi Windows hỏi.
2. Khi trang báo {{Driver cũ usbip-win đang chạy.}}, vào {{Từ xa}} để cắm thiết bị.
3. Muốn bỏ, rút hết thiết bị rồi bấm {{Gỡ driver cũ}}.

Không nên ghi dữ liệu quan trọng lên ổ USB qua driver này. Ở mạng có độ trễ cao, ổ USB có thể mất vài phút mới mở được; máy quét và thiết bị COM ít bị ảnh hưởng hơn.

Nếu Windows không khởi động được sau khi cài, vào Safe Mode, mở Command Prompt bằng quyền quản trị rồi chạy lệnh sau, thay `C:\FrameLab` bằng thư mục của bạn:

```
cd C:\FrameLab\driver-old
usbip.exe uninstall
```

Nếu Safe Mode cũng không vào được, mở Command Prompt trong màn hình sửa chữa của Windows rồi đổi tên file driver. Một trong hai file có thể không có, và ổ Windows ở đó có thể mang chữ khác `C`:

```
ren C:\Windows\System32\drivers\usbip_vhci_ude.sys usbip_vhci_ude.bak
ren C:\Windows\System32\drivers\usbip_vhci.sys usbip_vhci.bak
```

# plugins | Plugins

Kho thiết bị giả lập làm sẵn, xếp theo hãng sản xuất. Thêm một thiết bị vào project rồi sửa tuỳ ý; kho không đổi theo.

> Mọi thiết bị ở đây chỉ để thử phần mềm, không phải sản phẩm của hãng. Bấm {{Chi tiết}} để biết thiết bị đã được so với máy thật chưa.

```shot plugins
Trang `Plugins`
```

1. {{Hãng}}: chỉ hiện thiết bị của một hãng.
2. {{Tìm thiết bị}}: tìm theo tên, hãng, mẫu máy hoặc mô tả.
3. {{Thêm}}: đưa thiết bị vào project đang mở.
4. {{Chi tiết}}: xem bản tin, trạng thái, nút và biến trước khi thêm.

## Thêm một thiết bị

1. Bấm {{Thêm thiết bị}} rồi `Plugins…`.
2. Chọn thiết bị, bấm {{Thêm}}.
3. Ở tab {{Kết nối}}, chọn cách phần mềm kết nối tới. Mặc định là TCP, chỉ nhận từ máy này.
4. Bấm {{Chạy}}.

## Khi không có mạng

FrameLab lấy danh mục từ GitHub, nên thiết bị mới có ngay mà không cần cập nhật ứng dụng. Không vào được mạng thì trang này dùng bản kèm trong gói và báo lý do.

## Plugin có an toàn không?

Plugin chỉ là cấu hình: khung, bản tin, luồng. Nó không chứa mã chạy, không chọn được địa chỉ mạng và không ghi được file. FrameLab kiểm tra nội dung tải về khớp với danh mục trước khi thêm.

## Đóng góp thiết bị

1. Làm thiết bị trong FrameLab và lưu thành project chỉ có thiết bị đó.
2. Bấm {{Đóng góp thiết bị}} để mở trang GitHub, và làm theo hướng dẫn ở đó.

> Bỏ dữ liệu riêng khỏi thiết bị trước khi gửi: số seri, địa chỉ, tên khách hàng. Không chép nguyên văn tài liệu của hãng.

# project | Project, khay và phím tắt

## Project

Mỗi project là một file `.json` chứa mọi thiết bị và cầu nối. Đó là file chữ, nên đưa vào Git và so sánh được. Khi gửi project cho người khác, xoá địa chỉ và dữ liệu mà họ không nên thấy.

- {{{0} chỗ cần sửa|2}} ở thanh trên cùng liệt kê lỗi trong cấu hình. Bấm vào lỗi để tới đúng trang.
- Thiết bị còn lỗi thì chưa chạy được, nhưng các thiết bị khác vẫn chạy.
- Hoàn tác được 200 bước gần nhất.

## Chạy nền

- {{Đóng cửa sổ thì chạy tiếp ở khay}}: bấm dấu X thì FrameLab ẩn xuống khay cạnh đồng hồ, thiết bị vẫn chạy. Bấm vào biểu tượng để mở lại; bấm chuột phải để thoát hẳn.
- {{Mở FrameLab khi đăng nhập Windows}}: FrameLab mở ẩn ở khay, không cần project. Hợp với máy chỉ để chia sẻ thiết bị, xem [[remote|Từ xa]].
- {{Chạy project này khi mở máy}}: như trên, và chạy luôn mọi thứ trong project đang mở. Lưu project trước. Chỉ một project được đặt như vậy.

## Cập nhật

FrameLab hỏi bản mới khi mở và mỗi ngày một lần. Khi có, nút màu xanh hiện ở góc dưới bên trái.

1. Vào trang {{Thông tin}}, đọc những điểm mới.
2. Bấm {{Cập nhật và mở lại}}. FrameLab tải gói mới, kiểm tra chữ ký, thay file rồi mở lại project đang làm.

- FrameLab không tự cài khi bạn chưa bấm, vì mở lại sẽ dừng các thiết bị đang chạy.
- Project, khoá của máy và project mẫu bạn đã sửa được giữ nguyên.
- Bỏ chọn {{Tự kiểm tra khi mở và mỗi ngày}} nếu máy không nên ra Internet.
- Hai máy đang kết nối từ xa nên cập nhật cùng lúc.

## Phím tắt

| Phím | Việc |
|---|---|
| F1 | Hướng dẫn của trang đang mở |
| Ctrl+S | Lưu |
| Ctrl+Shift+S | Lưu thành file khác |
| Ctrl+O | Mở project |
| Ctrl+N | Project mới |
| Ctrl+Z, Ctrl+Y | Hoàn tác, làm lại |

# cli | Dòng lệnh

Hai chương trình này nằm cạnh ứng dụng, dùng cho máy không có người ngồi hoặc cho kiểm thử tự động.

## framelab

```
framelab check project.json
framelab run project.json
framelab ports
framelab bridge virtual COM3@115200 ghi.jsonl
framelab learn ghi.jsonl project.json
framelab pair FRAMELAB1-...
```

- `check` trả về mã lỗi khác 0 khi project sai, nên dùng được trong kiểm thử tự động.
- `run` chạy mọi thiết bị trong project. Khi đang chạy, gõ `press`, `set`, `status`, `unplug`, `plug`, `restart` hoặc `quit`.
- `bridge` nối hai đầu mà không cần project.
- `learn` tạo thiết bị giả lập từ bản ghi.
- Chạy `framelab` không kèm gì để xem đủ các lệnh.

## framelab-agent

Chia sẻ thiết bị mà không cần giao diện, ví dụ trên máy đặt cạnh thiết bị.

```
framelab-agent init
framelab-agent ports
framelab-agent run
```

`init` tạo file cấu hình và in đường dẫn của nó. Thêm thiết bị vào file đó, rồi `run`. Khi đang chạy, gõ `invite em27 control 60` để tạo mã mời có hạn 60 phút cho thiết bị `em27`, và `yes 1` để đồng ý yêu cầu số 1.

> Ứng dụng, `framelab` và `framelab-agent` có khoá riêng. Ghép nối ở chương trình này không dùng được ở chương trình kia.

# trouble | Khi gặp trục trặc

## Phần mềm không kết nối được

- Đèn cạnh tên thiết bị phải xanh. Nếu không, bấm {{Chạy}} và đọc thông báo.
- TCP: phần mềm phải dùng đúng số cổng. Từ máy khác thì {{Địa chỉ lắng nghe}} phải là `0.0.0.0`, và tường lửa phải cho qua.
- Báo địa chỉ đang được dùng: chương trình khác giữ số cổng đó. Đổi số cổng, hoặc dừng chương trình kia.

## Kết nối được nhưng thiết bị không trả lời

Xem {{Nhật ký}} theo thứ tự này:

1. Không có dòng {{nhận}}: phần mềm chưa gửi gì, hoặc gửi tới chỗ khác.
2. Có {{nhận}} mà không có {{bản tin}} hay {{lạ}}: khung chưa kết thúc. Kiểm tra [[framing|cách chia khung]] và byte kết thúc.
3. Có dòng {{lạ}}: đọc lý do ở cuối dòng. Thường là sai mã lệnh, sai độ dài hoặc sai checksum.
4. Có {{bản tin}} mà không có {{gửi}}: trạng thái hiện tại không có bước chuyển cho bản tin đó, hoặc điều kiện chưa đúng.
5. Có {{gửi}} mà phần mềm không thấy: kiểm tra phần đầu, phần cuối khi gửi, và xem có đang bật tạo lỗi không.

## Không mở được cổng COM có sẵn

- Phần mềm khác đang giữ cổng, kể cả một FrameLab khác hoặc cửa sổ Serial Monitor. Đóng nó rồi thử lại.
- Cổng không có trong danh sách: rút ra cắm lại, và xem thiết bị có cần driver riêng không.
- Đọc ra toàn ký tự lạ: baud hoặc parity không khớp.

## Cổng COM ảo không xuất hiện

- Mở trang {{Cổng ảo}} để xem tình trạng driver và cách sửa.
- Windows cũ hơn Windows 10 1903 không dùng được driver usbip-win2. Hãy cài com0com có sẵn trong gói ở trang {{Cổng ảo}}, xem [[ports|Cổng COM ảo và driver]]. Nếu Windows chặn nó, dùng TCP, hoặc hai bộ chuyển USB-COM nối chéo TX với RX: FrameLab mở một cổng, phần mềm mở cổng kia.
- Trang {{Cổng ảo}} báo Code 52: Windows chặn driver com0com, thường do Secure Boot đang bật.
- Cổng chỉ có mặt khi thiết bị đang chạy. Có phần mềm chỉ đọc danh sách cổng lúc mở, nên hãy chạy thiết bị trước.

## Kết nối từ xa không được

- Hai máy phải cùng vào được Internet và cùng phiên bản FrameLab.
- Máy có thiết bị phải đang mở và đang chia sẻ.
- Mã đã dùng hoặc hết hạn: tạo mã mới.
- Mạng công ty có thể chặn. Thử một mạng khác, ví dụ 4G, để biết có phải do mạng không.

## Gửi thông tin để được giúp

1. Vào trang {{Thông tin}}, bấm {{Sao chép thông tin máy}}.
2. Trong {{Nhật ký}}, bấm {{Xuất chữ}} để lưu ra file.
3. Xem lại trước khi gửi: nhật ký có thể chứa dữ liệu của thiết bị.

# terms | Từ thường gặp

## Dữ liệu

| Từ | Nghĩa |
|---|---|
| Byte, hex | Một byte là một số từ 0 tới 255. Hex viết nó bằng hai ký tự, ví dụ chữ `A` là `41` |
| ASCII | Bảng quy ước chữ nào ứng với byte nào |
| Khung | Một đoạn byte có đầu có cuối, chứa đúng một bản tin. Xem [[framing|Chia khung]] |
| Bản tin | Phần có nghĩa bên trong khung. Xem [[messages|Bản tin và biến]] |
| Checksum, CRC | Số tính từ các byte trước đó, để bên nhận biết dữ liệu có bị sai không |
| ACK, NAK | Trả lời "được" và "không được", thường là byte `06` và `15` |

## Cổng COM

| Từ | Nghĩa |
|---|---|
| Baud | Tốc độ truyền. Hai bên phải đặt giống nhau |
| 9600 8N1 | Baud 9600, 8 bit dữ liệu, không parity, 1 bit dừng |
| Parity | Một bit thêm vào mỗi byte để phát hiện lỗi |
| DTR, RTS | Hai chân tín hiệu mà phần mềm bật tắt được. Có thiết bị chỉ chạy khi DTR bật |
| VID:PID | Mã hãng và mã sản phẩm của thiết bị USB |

## Mạng

| Từ | Nghĩa |
|---|---|
| TCP server, client | Bên chờ kết nối và bên chủ động kết nối |
| Số cổng | Số đứng sau dấu hai chấm trong địa chỉ, ví dụ `9100` trong `127.0.0.1:9100`. Khác với cổng COM |
| Relay | Máy chủ chuyển tiếp khi hai máy không nối thẳng được |
| RFC 2217 | Chuẩn dùng cổng COM ở xa qua TCP. Xem [[remote|Từ xa]] |

# privacy | Dữ liệu và bảo mật

## FrameLab lưu gì trên máy

| Nơi | Nội dung |
|---|---|
| File project | Thiết bị, cầu nối và địa chỉ bạn khai báo |
| `%APPDATA%\FrameLab` | Khoá của máy này, danh sách máy được tin, thiết bị bạn chia sẻ |
| File ghi lưu lượng | Mọi byte đã đi qua, kể cả dữ liệu nhạy cảm nếu thiết bị gửi |

Không chép thư mục `%APPDATA%\FrameLab` cho người khác. Ai có khoá trong đó thì đóng giả được máy của bạn.

## FrameLab gửi gì ra ngoài

FrameLab không có tài khoản và không gửi số liệu sử dụng. FrameLab chỉ ra mạng khi bạn kết nối TCP, ghép nối, chia sẻ thiết bị, dùng thiết bị ở máy khác, và khi hỏi bản mới.

Việc hỏi bản mới gửi yêu cầu tới GitHub, nên GitHub thấy địa chỉ IP của bạn. Không có thông tin nào về máy hay project được gửi kèm. Tắt được ở trang {{Thông tin}}.

Với relay {{Công cộng}}, máy chủ của dự án iroh giúp hai máy tìm thấy nhau. Máy chủ đó thấy địa chỉ IP và khoá công khai của máy, nhưng không đọc được dữ liệu. Muốn tránh, đặt Relay thành {{Riêng}} hoặc {{Không dùng}}.

Giao diện hiện bằng WebView2 của Microsoft. Phần này do Microsoft phát hành và có thể tự liên hệ máy chủ của họ. Gói đầy đủ (-full) mang theo một bản riêng, và tự cập nhật không thay bản đó. Khi nó quá sáu tháng tuổi, FrameLab nhắc bạn tải lại gói đầy đủ.

## Project của người khác

Project chỉ là cấu hình, không chứa chương trình. Nhưng khi chạy, nó mở cổng, kết nối tới địa chỉ và ghi file theo những gì được khai trong đó. Chỉ chạy project của người bạn tin, và xem trang {{Sơ đồ}} trước khi bấm {{Chạy tất cả}}.

## Khi chia sẻ thiết bị

- Máy khác chỉ thấy những thiết bị bạn thêm vào danh sách chia sẻ.
- Luôn so khoá trước khi bấm {{Cho phép}}. Hỏi người kia qua điện thoại hoặc trò chuyện.
- Người có quyền {{điều khiển}} gửi được mọi lệnh cho thiết bị. Với máy có thể chuyển động, nên có người đứng cạnh.
- Định kỳ xem lại {{Máy được tin}} và thu hồi những máy không còn dùng.
