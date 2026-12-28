# Định dạng project

**Tiếng Việt** | [English](en/PROJECT-FORMAT.md) | [简体中文](zh-CN/PROJECT-FORMAT.md)

Project là một file JSON UTF-8. Ứng dụng tự đọc và ghi file này; bạn chỉ cần biết định dạng khi tạo project bằng công cụ khác hoặc xem thay đổi trong Git.

```json
{
  "schemaVersion": 1,
  "devices": [{
    "name": "Thermometer",
    "transport": { "type": "tcpServer", "listen": "127.0.0.1:9100" },
    "framing": { "type": "delimiter", "end": "0D 0A" },
    "variables": { "temp": 23.5 },
    "messages": {
      "Ask": { "fields": [{ "const": "54 45 4D 50 3F" }] },
      "Answer": { "fields": [
        { "const": "54 45 4D 50 3D" },
        { "type": "string", "name": "value", "value": "$temp" }
      ] }
    },
    "flow": {
      "initial": "Ready",
      "states": {
        "Ready": { "on": [{ "event": { "received": "Ask" }, "do": [{ "send": "Answer" }] }] }
      }
    }
  }]
}
```

Chuỗi hex viết hoa hoặc thường đều được, có hoặc không có khoảng trắng. Khoá lạ bị báo lỗi, để lỗi gõ nhầm lộ ra ngay. Kiểm tra bằng `framelab check project.json`.

## transport

| type | Các khoá |
|---|---|
| `tcpServer` | `listen` |
| `tcpClient` | `connect`, `reconnectMs` |
| `serial` | `port`, `baud`, `dataBits`, `parity`, `stopBits`, `flowControl`, `dtr`, `rts`, `reconnectMs`, `simulateBaud`, `usbId` |
| `rfc2217` | `connect`, `baud`, `dataBits`, `parity`, `stopBits`, `dtr`, `rts`, `reconnectMs` |
| `remote` | `machine`, `device`, `view`, `reconnectMs` |

`port` là `COM3`, `usb:1EAB:1D06`, `usb:1EAB:1D06:SERIAL` hoặc `virtual`. `parity` là `none`, `odd` hoặc `even`. `flowControl` là `none`, `rtsCts` hoặc `xonXoff`. `simulateBaud` và `usbId` chỉ dùng với `virtual`. `rfc2217` và `remote` chỉ dùng ở đầu `b` của cầu nối.

## framing

| type | Các khoá |
|---|---|
| `delimiter` | `end` |
| `fixed` | `length` |
| `startEnd` | `start`, `end`, `sendStart`, `sendEnd`, `trailer`, `escape` {`byte`, `xor`} |
| `lengthField` | `start`, `offset`, `size`, `endian`, `adjust` |
| `idle` | `gapMs` |
| `raw` | |

Các giá trị `end`, `start`, `sendStart` và `sendEnd` là hex. Mọi kiểu trừ `raw` và `fixed` nhận thêm `maxLength`. Mọi kiểu trừ `raw` và `idle` nhận thêm `timeoutMs`, thời gian chờ trước khi bỏ khung dở. `offset` của `lengthField` tính từ 0; cả khung dài bằng giá trị của trường cộng `adjust`.

## messages

Mỗi bản tin có `fields`, một danh sách trường theo thứ tự byte. `framed`: false gửi đúng các trường mà không thêm phần đầu và cuối khung. Trường có `name`, `type`, và `value` là giá trị khi gửi.

| type | Các khoá |
|---|---|
| `const` | chuỗi hex, viết `"const": "57"` và không cần `type` |
| `uint`, `int` | `size` 1–8, `endian`, `asciiHex` |
| `float` | `size` 4 / 8, `endian` |
| `bcd` | `size` 1–8 |
| `asciiNumber` | `width`, `decimals`, `pad` |
| `string` | `length`, `pad` |
| `bytes` | `length` |
| `bits` | `size` 1–8, `parts` [`name`, `bits`, `value`] |
| `enum` | `size` 1–4, `values` {`name`: 0}, `endian`, `asciiHex` |
| `length` | `size` 1–4, `from`, `to`, `adjust`, `endian`, `asciiHex` |
| `checksum` | `algorithm` / `crc` {`width`, `poly`, `init`, `reflect`, `xorout`}, `from`, `to`, `prefix`, `suffix`, `endian`, `asciiHex` |

`asciiHex` ghi số bằng chữ số hex ASCII. `from` và `to` là tên trường, tính cả hai đầu; bỏ trống thì `length` tính mọi trường phía sau, `checksum` tính mọi trường phía trước.

`endian` là `big` (mặc định) hoặc `little`. `if` cho phép bỏ một trường khi gửi. Bản tin có `"type": "commandList"` là bộ lệnh tham số, gồm `syntax`, `reply` và `parameters`; xem `src/examples/em27.json`.

### Bảng thanh ghi Modbus

Bản tin có `"type": "modbus"` tự trả lời lệnh Modbus 01 đến 06, 15 và 16. Ví dụ đầy đủ ở `src/examples/modbus.json`.

| Trường | Ý nghĩa |
|---|---|
| `mode` | `rtu` (mặc định), `ascii`, `tcp` |
| `unit` | địa chỉ thiết bị, số hoặc `$biến` |
| `alsoUnits` | các địa chỉ khác cũng được trả lời, ví dụ `[248]` |
| `fillGaps` | `true` thì thanh ghi chưa khai báo đọc ra 0, thay vì lỗi 02 |
| `registers` | danh sách thanh ghi |

Mỗi thanh ghi có `table` (`holding` mặc định, `input`, `coil`, `discrete`), `address` tính từ 0, `value` và các trường không bắt buộc: `type` (`uint16` mặc định, `int16`, `uint32`, `int32`, `uint64`, `int64`, `float32`, `float64`, `string` kèm `length` là số thanh ghi), `order` (`ABCD` mặc định, `CDAB`, `BADC`, `DCBA`), `scale` (giá trị thật = số trong thanh ghi × `scale`), `min` và `max` khi ghi, `readOnly`, `note`, `if`. Hai dòng cùng địa chỉ thì dòng có `if` phải đứng trước.

Khung phù hợp: RTU dùng `idle`; TCP dùng `lengthField` với `offset` 4, `size` 2, `adjust` 6; ASCII dùng `startEnd` với `start` "3A", `end` "0D 0A".

## flow

`scope` là `connection` (mặc định, mỗi kết nối một trạng thái) hoặc `device`. Mỗi trạng thái có danh sách `on`; `any` có hiệu lực ở mọi trạng thái. Một bước chuyển gồm `event`, `if`, `do` và `goto`.

| `event` | Ý nghĩa |
|---|---|
| `received`: "Ask" | nhận đúng bản tin đó |
| `set`: "SCNENA", `to`: "1" | tham số được đặt, hoặc biến được ghi qua bảng Modbus; `to` không bắt buộc |
| `afterMs`: 200 | một lần, tính từ lúc vào trạng thái |
| `everyMs`: 1000 | lặp lại |
| `button`: "Scan" | bấm nút trong ứng dụng |
| `connected`: true, `disconnected`: true | phần mềm kết nối hoặc ngắt |
| `unmatched`: true | khung không khớp bản tin nào |
| `start`: true | thiết bị khởi động |

| `do` | Ý nghĩa |
|---|---|
| `send`: "Answer", `with` { } | gửi bản tin, `with` thay giá trị của trường |
| `sendRaw`: "15" | gửi byte hex |
| `toAll`: true | đi cùng `send` hoặc `sendRaw`: gửi tới mọi kết nối |
| `delayMs`: 50 | chờ rồi mới làm việc tiếp theo |
| `assign` {`temp`: 80} | gán biến |
| `increment` {`count`: 1} | cộng vào biến |
| `disconnect`: true | ngắt kết nối |
| `log`: "$temp" | ghi một dòng nhật ký |

Điều kiện viết `{ "left": "$msg.on", "op": "==", "right": 1 }`; `op` là `==`, `!=`, `<`, `<=`, `>` hoặc `>=`. `$name` là biến, `$msg.field` là trường của bản tin vừa nhận, `$Settings.SCNENA` là tham số trong bộ lệnh. `variables` dùng chung cho cả thiết bị, `sessionVariables` riêng cho từng kết nối.

## bridges

```json
{
  "schemaVersion": 1,
  "bridges": [{
    "name": "Scale",
    "a": { "type": "serial", "port": "virtual" },
    "b": { "type": "serial", "port": "COM5", "baud": 9600 },
    "extra": [{ "name": "Monitor", "transport": { "type": "tcpServer", "listen": "127.0.0.1:9200" }, "view": true }],
    "record": "scale.jsonl"
  }]
}
```

`a` là phía phần mềm, `b` là phía thiết bị. `extra` là những phần mềm dùng chung; `view` cho phép xem mà không gửi. `record` cũng dùng được cho thiết bị.

## File ghi lưu lượng

```
{"framelabCapture":1}
{"ms":0,"from":"a","hex":"54454D503F0D0A"}
{"ms":3,"from":"b","hex":"54454D503D32332E350D0A"}
```

Mỗi dòng là một JSON. Dòng đầu cho biết phiên bản. `ms` là thời gian tính từ lúc bắt đầu ghi; `from` là `a` khi byte đến từ phần mềm và `b` khi đến từ thiết bị.
