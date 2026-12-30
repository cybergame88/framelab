# Kho Plugins

**Tiếng Việt** | [English](README.en.md) | [简体中文](README.zh-CN.md)

Thiết bị giả lập làm sẵn, mỗi hãng một thư mục. Trang **Plugins** của FrameLab đọc kho này trực tiếp từ nhánh `main`, nên thiết bị mới tới người dùng sau vài phút, không cần bản phát hành mới.

Mọi thiết bị trong kho chỉ để thử phần mềm, không phải sản phẩm của hãng. Phần mô tả ghi rõ thiết bị đã được so với máy thật hay chỉ làm theo tài liệu. Vì vậy tên thiết bị không cần thêm chữ "test".

```
plugins/
  index.json
  newland/em27/plugin.json
  newland/em27/device.json
```

## Thêm một thiết bị

1. Làm và chạy thử thiết bị trong FrameLab, rồi lưu thành project chỉ có thiết bị đó.
2. Tạo thư mục `<hãng>/<thiết bị>`, chỉ dùng chữ thường không dấu, số và gạch ngang. Hãng đã có thì dùng lại thư mục cũ.
3. Chép project vào đó, đặt tên `device.json`.
4. Viết `plugin.json` theo mẫu ở dưới.
5. Chạy `node plugins/index.mjs`. Lệnh này kiểm tra mọi plugin và ghi lại `index.json`.
6. Gửi pull request. GitHub Actions kiểm tra danh mục và cho engine thật đọc thử thiết bị.

## plugin.json

```json
{
  "name": { "vi": "Cân bàn", "en": "Bench scale", "zh": "台秤" },
  "manufacturer": "ACME",
  "model": "X-100",
  "version": "1.0.0",
  "author": "Your name",
  "kind": { "vi": "Cân", "en": "Scale", "zh": "秤" },
  "description": { "vi": "…", "en": "…", "zh": "…" },
  "connection": "RS-232, 9600 8N1",
  "needs": "0.4.3",
  "texts": { "Chờ": { "en": "Idle", "zh": "等待" } }
}
```

| Khoá | Ý nghĩa |
|---|---|
| `name`, `kind`, `description` | Theo ngôn ngữ. Bắt buộc có `en`, nên có đủ `vi` và `zh` |
| `manufacturer` | Tên hãng, giống nhau trong cả thư mục hãng |
| `model`, `connection` | Không bắt buộc: mẫu máy và cách nối của máy thật |
| `usb` | Không bắt buộc: danh sách `VID:PID` của máy thật, chữ hoa, ví dụ `["1EAB:1D06"]`. FrameLab dùng nó để gợi ý model khi thiết bị được cắm vào. Chỉ ghi mã đọc được từ máy thật |
| `version` | Tăng mỗi khi sửa thiết bị |
| `needs` | Không bắt buộc: phiên bản FrameLab cũ nhất đọc được `device.json` |
| `texts` | Không bắt buộc: bản dịch những chữ có trong `device.json`, như tên thiết bị, trạng thái, nút |

## Thử trước khi gửi

```powershell
$env:FRAMELAB_PLUGINS = "C:\path\to\framelab\plugins"
.\framelab-app.exe
```

Biến này cũng nhận địa chỉ `https://`, để công ty dùng kho riêng.

## Tài liệu của các thiết bị mẫu

| Thiết bị | Tài liệu đã dùng |
|---|---|
| [mettler-toledo/mt-sics](mettler-toledo/mt-sics) | [MT-SICS AX/MX/UMX](https://www.mt.com/dam/P5/labtec/phased-out/1-documents/ax-mx-umx-sics-ba-11780417.pdf) |
| [jbmia/pjlink](jbmia/pjlink) | [PJLink Class 1, 1.04](https://pjlink.jbmia.or.jp/english/data/5-1_PJLink_eng_20131210.pdf) |
| [u-blox/m8](u-blox/m8) | [UBX-13003221](https://cdn.sparkfun.com/assets/0/9/4/3/5/u-blox8-M8_ReceiverDescrProtSpec__UBX-13003221__Public.pdf) |
| [comestero/rm5-hd](comestero/rm5-hd) | [RM5 HD Operating manual](https://www.libertygames.co.uk/blog/wp-content/uploads/2017/06/rm5-hd-tech-manual.pdf), [ccTalk 4.7](https://web.archive.org/web/20171016101730/http://www.cranepi.com/en/files/download/1249) |
| [exsys/ex-1594hms-pl](exsys/ex-1594hms-pl) | [EX-1594HMS](https://media.distrelec.com/Web/Downloads/_m/an/EX-1594HMS_mul_man.pdf), [pycusb](https://github.com/ajfite/pycusb) |
| [exsys/ex-1596hmvs-pl](exsys/ex-1596hmvs-pl) | [EX-1596HMVS-PL](https://www.exsys.ch/en/managed-6-port-usb-2.0-hub-board-with-15kv-esd-surge-protection-EX-1596HMVS-PL), [pycusb](https://github.com/ajfite/pycusb) |
| [peacefair/pzem-004t](peacefair/pzem-004t) | [PZEM-004T V3.0](https://narodmon.com/img/sens/PZEM-004Tv3.pdf) |
| [rtscan/rt830c](rtscan/rt830c) | [Programming Command Guide 1.3](https://asset.conrad.com/media10/add/160267/c1/-/en/002568438ML01/navodila-za-uporabo-2568438-quio-qu-r-870-nfc-citalnik-kartic.pdf) |
| [rtscan/rt236](rtscan/rt236) | [RT204–RT230H Programming Command Manual](https://www.rtscan.net/wp-content/uploads/2021/03/RTscan_Serial_Programming_Command_Manual.pdf) |

## Quy tắc

- Nói rõ trong mô tả thiết bị đã được so với máy thật hay chỉ làm theo tài liệu.
- Bỏ số seri, địa chỉ, tên khách hàng và mọi dữ liệu riêng.
- Không chép nguyên văn tài liệu hay biểu trưng của hãng. Tên hãng chỉ để cho biết thiết bị làm theo máy nào, không có nghĩa là hãng bảo trợ.
- Khi thêm, FrameLab luôn đổi kết nối thành TCP ở `127.0.0.1` và bỏ phần ghi file.
- Đóng góp được phát hành theo giấy phép Apache-2.0 của dự án.
