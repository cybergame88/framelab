# start | Bắt đầu

FrameLab đóng vai thiết bị để bạn viết và thử phần mềm giao tiếp khi không có thiết bị thật. Phần mềm của bạn kết nối tới FrameLab qua TCP hoặc cổng COM, và nhận được câu trả lời như từ thiết bị.

## Chạy thử thiết bị mẫu

1. Bấm {{Thêm thiết bị}} ở bên trái, chọn `Newland EM27`.
2. Bấm {{Chạy}} ở góc phải.
3. Cho phần mềm của bạn kết nối tới địa chỉ TCP ghi ở {{Địa chỉ lắng nghe}}. Muốn dùng cổng COM, xem [[ports|Cổng COM ảo và driver]].
4. Gửi một lệnh. Lệnh, câu trả lời và trạng thái hiện ngay trong {{Nhật ký}} ở cuối cửa sổ.

## Tự tạo thiết bị đầu tiên

Ví dụ này tạo một nhiệt kế: phần mềm gửi `TEMP?`, thiết bị trả lời `TEMP=23.5`. Mỗi dòng kết thúc bằng CR LF.

1. Bấm {{Thêm thiết bị}}, chọn {{Thiết bị trống}}. Thiết bị mới đã nghe TCP và chia khung theo CR LF (`0D 0A`), nên tab {{Kết nối}} không cần sửa gì.
2. Mở tab {{Bản tin và biến}}, bấm {{Biến}}, rồi {{Thêm biến}}. Đặt tên `temp`, giá trị `23.5`.
3. Bấm {{Thêm bản tin}}, đặt tên `Ask`. Bấm {{Thêm trường}}, chọn loại {{Hằng số}}, điền `54 45 4D 50 3F`. Đó là chữ `TEMP?` viết bằng hex.
4. Thêm bản tin `Answer` có hai trường: {{Hằng số}} `54 45 4D 50 3D` (chữ `TEMP=`), và {{Chuỗi}} có giá trị khi gửi là `$temp`.
5. Mở tab {{Luồng}}, bấm vào ô trạng thái, bấm {{Thêm bước chuyển}}. Chọn {{Khi}} {{Nhận bản tin}} `Ask`, rồi {{Thêm hành động}} {{Gửi bản tin}} `Answer`.
6. Bấm {{Chạy}} và cho phần mềm gửi `TEMP?`.
7. Ở tab {{Điều khiển}}, đổi `temp` thành số khác. Lần hỏi sau thiết bị trả lời số mới.

## Các phần của màn hình

| Phần | Dùng để |
|---|---|
| {{Sơ đồ}} | Xem phần mềm, cổng, thiết bị nào đang nối với nhau. Kéo dây để đổi kết nối |
| {{Phát lại}} | Gửi lại lưu lượng đã ghi, hoặc tạo thiết bị giả lập từ bản ghi |
| {{Từ xa}} | Dùng thiết bị cắm ở máy khác, hoặc cho máy khác dùng thiết bị ở máy này |
| {{Cổng ảo}} | Cài driver, chọn số COM |
| Danh sách thiết bị và cầu nối | Đèn xanh là đang chạy, đèn cam là đang tạo lỗi có chủ đích |
| {{Nhật ký}} | Mọi byte nhận và gửi, kèm bản tin đã hiểu và lý do khi không hiểu |

> Bấm F1 ở bất kỳ trang nào để mở phần hướng dẫn của trang đó.

# connection | Kết nối

Tab {{Kết nối}} của thiết bị cho biết phần mềm tới thiết bị bằng đường nào.

## Chọn kiểu kết nối

| Kiểu | Khi nào dùng |
|---|---|
| TCP server | Phần mềm của bạn tự kết nối tới thiết bị. Đây là trường hợp thường gặp |
| TCP client | Phần mềm của bạn chờ, thiết bị kết nối tới. FrameLab tự thử lại khi chưa kết nối được |
| {{Cổng COM ảo}} | Phần mềm chỉ mở được cổng COM. Không cần dây hay bộ chuyển USB |
| {{Cổng COM có sẵn}} | Phần mềm chạy ở máy khác hoặc trên bo mạch, nối với máy này bằng dây |

Cầu nối còn có {{Thiết bị ở máy khác}} và cổng COM qua RFC 2217. Xem [[remote|Từ xa]].

## TCP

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
- Một cổng COM chỉ một phần mềm mở được. Đóng phần mềm khác đang dùng nó trước.
- Nối hai máy bằng RS-232 thì cần dây chéo: TX của bên này vào RX của bên kia.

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

## Giá trị thường dùng

| Ký tự | Hex |
|---|---|
| STX, ETX | `02`, `03` |
| ACK, NAK | `06`, `15` |
| CR, LF | `0D`, `0A` |

## Có phần đầu và phần cuối

- Điền {{Phần đầu khi gửi}} và {{Phần cuối khi gửi}} nếu thiết bị trả lời bằng phần đầu, phần cuối khác lúc nhận.
- {{Số byte sau phần cuối}} dành cho checksum đứng sau ETX. Ví dụ một byte XOR sau ETX thì điền `1`.
- {{Byte thoát}} dành cho giao thức cho phép byte đặc biệt nằm trong dữ liệu, ví dụ `10` (DLE) hoặc `7D`. Nếu byte sau đó được XOR, điền thêm {{XOR byte sau với}}, ví dụ `20`.

## Có trường độ dài

{{Vị trí trường độ dài}} đếm từ byte đầu khung, bắt đầu từ 0. Độ dài cả khung bằng giá trị của trường cộng với {{Cộng thêm}}.

Ví dụ khung `AA 03 11 22 33 CS`, trường ở vị trí 1 có giá trị 3 và chỉ đếm phần dữ liệu. Cả khung dài 6 byte, nên {{Cộng thêm}} là `3`.

## Khung dở và khung quá dài

- {{Bỏ khung dở sau (ms)}}: phần mềm gửi nửa bản tin rồi im thì phần đó bị bỏ sau thời gian này.
- {{Độ dài tối đa (byte)}}: khung dài hơn thì bị bỏ.
- {{Ngắt khi im lặng}} phụ thuộc vào nhịp của Windows và của mạng. Chỉ dùng khi giao thức không có cách nào khác, và nên đặt từ 20 ms trở lên.

# messages | Bản tin và biến

Bản tin mô tả các byte bên trong khung. Một định nghĩa dùng cho cả hai chiều: nhận ra byte phần mềm gửi tới, và dựng byte để thiết bị gửi đi.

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

# flow | Luồng

Luồng là phần "khi nhận cái này thì làm cái kia". Thiết bị luôn ở một trạng thái, và mỗi trạng thái có danh sách bước chuyển. Thiết bị đơn giản chỉ cần một trạng thái.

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

# control | Điều khiển và tạo lỗi

Tab {{Điều khiển}} dùng khi thiết bị đang chạy, để làm những việc mà với thiết bị thật bạn phải làm bằng tay.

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

## Sửa khi đang chạy

Sửa cấu hình không làm đổi bản đang chạy. Khi thấy {{Đã sửa, bản đang chạy chưa đổi}}, bấm {{Chạy lại}} để dùng bản mới.

# log | Nhật ký, ghi và phát lại

## Đọc nhật ký

Mỗi dòng có thời gian, thiết bị, loại và nội dung; byte hiện cả dạng hex lẫn dạng chữ. {{nhận}} là byte từ phần mềm tới thiết bị, {{gửi}} là chiều ngược lại.

- Dòng {{lạ}} là khung không khớp bản tin nào, kèm lý do. Đây là chỗ nên xem đầu tiên khi thiết bị không trả lời.
- Lọc theo thiết bị, theo loại, hoặc tìm chữ và hex.
- {{Tạm dừng}} chỉ dừng màn hình, thiết bị vẫn chạy.
- Nhật ký giữ 5000 dòng gần nhất. Cần nhiều hơn thì ghi ra file.
- Kéo mép trên của nhật ký để đổi chiều cao.

## Ghi lưu lượng ra file

Điền tên file ở {{Ghi lưu lượng ra file}} trong trang thiết bị hoặc cầu nối, ví dụ `ghi-1.jsonl`. File nằm cạnh project. Để ghi thiết bị thật, đặt một [[bridge|cầu nối]] giữa phần mềm và thiết bị rồi ghi ở đó.

{{Xuất lưu lượng}} trong nhật ký cũng tạo ra file cùng dạng, sau khi bạn lọc còn một thiết bị.

## Tạo thiết bị giả lập từ bản ghi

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

## Nhiều phần mềm dùng chung một thiết bị

Bấm {{Thêm phần mềm dùng chung}} cho mỗi phần mềm thêm vào. Mọi phần mềm nhận đủ dữ liệu của thiết bị.

- Baud, DTR và RTS theo phần mềm ở đầu a.
- Bật {{Chỉ xem, không gửi được cho thiết bị}} cho phần mềm chỉ theo dõi.
- Hai phần mềm cùng gửi lệnh thì câu trả lời tới cả hai. Phần mềm nào không quen thấy câu trả lời lạ có thể bị nhầm.

## Dữ liệu bị mất

{{Bị mất}} là byte tới khi đầu kia chưa có ai kết nối. {{Không nhận được}} là byte bị bỏ vì phần mềm đọc quá chậm. FrameLab không giữ lại để gửi sau, giống như dây thật.

# remote | Từ xa

Máy có thiết bị chia sẻ, máy kia dùng như thiết bị cắm tại chỗ. Hai máy nối thẳng với nhau qua Internet hoặc mạng nội bộ, có mã hoá, không cần mở cổng trên router.

## Máy có thiết bị

1. Vào trang {{Từ xa}}, bấm {{Thêm thiết bị chia sẻ}}. Chọn cổng COM hoặc địa chỉ TCP của thiết bị.
2. Bấm {{Bắt đầu chia sẻ}}.
3. Ở {{Mời một máy}}, chọn thiết bị, {{Quyền}} và {{Hết hạn sau}}, rồi bấm {{Tạo mã mời}}.
4. Gửi mã hoặc ảnh mã QR qua kênh bạn tin tưởng.
5. Khi có yêu cầu, so khoá của máy kia rồi bấm {{Cho phép}}.

Mở lại FrameLab thì phải bật chia sẻ lại. Đóng FrameLab là ngừng chia sẻ.

## Máy dùng thiết bị

1. Vào trang {{Từ xa}}, dán mã mời, chọn ảnh QR hoặc quét bằng camera.
2. Bấm {{Ghép nối}} và chờ người ở máy kia đồng ý.
3. FrameLab tự tạo cầu nối theo cấu hình của thiết bị bên kia. Bấm {{Chạy}}.
4. Cho phần mềm mở cổng COM ở đầu a.

Cổng COM ảo chỉ mở khi máy kia đã kết nối, và đóng khi mất mạng, để phần mềm thấy lỗi như khi rút cáp. Lệnh cũ không được gửi lại khi có mạng trở lại.

## Mã mời

- Mỗi mã chỉ dùng được một lần, kể cả loại {{Không giới hạn}}. Máy khác cần mã khác.
- Có mã vẫn chưa vào được: người ở máy có thiết bị phải đồng ý.
- Mã mời mang theo baud, parity và số cổng của thiết bị, không mang địa chỉ IP nội bộ của thiết bị.
- {{Thu hồi}} ngắt ngay và máy đó không vào lại được.

## Ai đang điều khiển

Mỗi lúc chỉ một máy điều khiển thiết bị, những máy khác chỉ xem. Bấm {{Xin quyền điều khiển}} để xin, và người đang điều khiển bấm {{Giao quyền cho {0}|PC-2}}.

## Làm việc khi máy kia tắt

Máy có thiết bị chọn {{Gửi kèm bản giả lập}} để gửi bản tin và luồng của một thiết bị trong project. Bên nhận có thêm một thiết bị giả lập và dùng nó khi thiết bị thật không có mặt.

## Trực tiếp và relay

Trang cầu nối ghi {{trực tiếp}} hoặc {{qua relay}} kèm độ trễ. Khi hai mạng không cho nối thẳng, dữ liệu đi qua máy chủ relay. Relay không đọc được nội dung.

- {{Công cộng}}: relay của dự án iroh, hợp với thử nghiệm.
- {{Riêng}}: relay do bạn tự chạy, nên có khi dùng lâu dài.
- {{Không dùng}}: chỉ kết nối trong cùng mạng LAN hoặc VPN.

> Mỗi lệnh phải đi một vòng qua mạng. Nếu phần mềm báo hết thời gian chờ, hãy tăng thời gian chờ của nó. Với giao thức như Modbus RTU, đặt {{Gom khung (ms)}} ở máy có thiết bị.

## Máy kia dùng hub4com hoặc ser2net

Chọn kiểu kết nối RFC 2217 ở đầu b của cầu nối và điền địa chỉ máy đó. Kiểu này không mã hoá và không có mật khẩu, nên chỉ dùng trong mạng nội bộ hoặc VPN.

# ports | Cổng COM ảo và driver

Cổng COM ảo cần driver usbip-win2, một dự án mã nguồn mở có chữ ký của Microsoft. TCP và cổng COM có sẵn không cần driver này.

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

# project | Project, khay và phím tắt

## Project

Mỗi project là một file `.json` chứa mọi thiết bị và cầu nối. Đó là file chữ, nên đưa vào Git và so sánh được. Khi gửi project cho người khác, xoá địa chỉ và dữ liệu mà họ không nên thấy.

- {{{0} chỗ cần sửa|2}} ở thanh trên cùng liệt kê lỗi trong cấu hình. Bấm vào lỗi để tới đúng trang.
- Thiết bị còn lỗi thì chưa chạy được, nhưng các thiết bị khác vẫn chạy.
- Hoàn tác được 200 bước gần nhất.

## Chạy nền

- {{Đóng cửa sổ thì chạy tiếp ở khay}}: bấm dấu X thì FrameLab ẩn xuống khay cạnh đồng hồ, thiết bị vẫn chạy. Bấm vào biểu tượng để mở lại; bấm chuột phải để thoát hẳn.
- {{Chạy project này khi mở máy}}: khi bạn đăng nhập Windows, FrameLab mở ẩn và chạy mọi thứ trong project đang mở. Lưu project trước. Chỉ một project được đặt như vậy.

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

Giao diện hiện bằng WebView2 của Microsoft. Phần này do Microsoft phát hành và có thể tự liên hệ máy chủ của họ.

## Khi chia sẻ thiết bị

- Máy khác chỉ thấy những thiết bị bạn thêm vào danh sách chia sẻ.
- Luôn so khoá trước khi bấm {{Cho phép}}. Hỏi người kia qua điện thoại hoặc trò chuyện.
- Người có quyền {{điều khiển}} gửi được mọi lệnh cho thiết bị. Với máy có thể chuyển động, nên có người đứng cạnh.
- Định kỳ xem lại {{Máy được tin}} và thu hồi những máy không còn dùng.
