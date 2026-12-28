# 项目格式

[Tiếng Việt](../PROJECT-FORMAT.md) | [English](../en/PROJECT-FORMAT.md) | **简体中文**

项目是一个 UTF-8 编码的 JSON 文件，由应用程序读写。只有在用其他工具创建项目或在 Git 中查看更改时，才需要了解此格式。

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

十六进制字符串不区分大小写，可带或不带空格。未知的键会报错，以便立即发现拼写错误。可用 `framelab check project.json` 检查文件。

## transport

| type | 键 |
|---|---|
| `tcpServer` | `listen` |
| `tcpClient` | `connect`, `reconnectMs` |
| `serial` | `port`, `baud`, `dataBits`, `parity`, `stopBits`, `flowControl`, `dtr`, `rts`, `reconnectMs`, `simulateBaud`, `usbId` |
| `rfc2217` | `connect`, `baud`, `dataBits`, `parity`, `stopBits`, `dtr`, `rts`, `reconnectMs` |
| `remote` | `machine`, `device`, `view`, `reconnectMs` |

`port` 可以是 `COM3`、`usb:1EAB:1D06`、`usb:1EAB:1D06:SERIAL` 或 `virtual`。`parity` 为 `none`、`odd` 或 `even`。`flowControl` 为 `none`、`rtsCts` 或 `xonXoff`。`simulateBaud` 和 `usbId` 只能与 `virtual` 一起使用。`rfc2217` 和 `remote` 只能用在桥接的 `b` 端。

## framing

| type | 键 |
|---|---|
| `delimiter` | `end` |
| `fixed` | `length` |
| `startEnd` | `start`, `end`, `sendStart`, `sendEnd`, `trailer`, `escape` {`byte`, `xor`} |
| `lengthField` | `start`, `offset`, `size`, `endian`, `adjust` |
| `idle` | `gapMs` |
| `raw` | |

`end`、`start`、`sendStart` 和 `sendEnd` 为十六进制。除 `raw` 和 `fixed` 外，所有类型都可使用 `maxLength`。除 `raw` 和 `idle` 外，所有类型都可使用 `timeoutMs`，即丢弃不完整帧之前的等待时间。`lengthField` 的 `offset` 从 0 开始；整帧长度等于字段值加上 `adjust`。

## messages

每条报文包含 `fields`，即按字节顺序排列的字段列表。`framed` 为 false 时只发送字段，不加帧头和帧尾。字段有 `name`、`type`，以及发送时使用的 `value`。

| type | 键 |
|---|---|
| `const` | 十六进制字符串，写作 `"const": "57"`，无需 `type` |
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

`asciiHex` 以 ASCII 十六进制数字写入数值。`from` 和 `to` 是字段名，两端都包含在内；省略时，`length` 计算其后的所有字段，`checksum` 计算其前的所有字段。

`endian` 为 `big`（默认）或 `little`。`if` 可在发送时省略某个字段。带有 `"type": "commandList"` 的报文是参数命令集，包含 `syntax`、`reply` 和 `parameters`；见 `src/examples/em27.json`。

### Modbus 寄存器表

带有 `"type": "modbus"` 的报文会自动应答 Modbus 功能码 01 到 06、15 和 16。完整示例见 `src/examples/modbus.json`。

| 字段 | 含义 |
|---|---|
| `mode` | `rtu`（默认）、`ascii`、`tcp` |
| `unit` | 设备地址，数字或 `$变量` |
| `alsoUnits` | 同样应答的其他地址，例如 `[248]` |
| `fillGaps` | 为 `true` 时，未声明的寄存器读出 0，而不是错误 02 |
| `registers` | 寄存器列表 |

每个寄存器包含 `table`（默认 `holding`，另有 `input`、`coil`、`discrete`）、从 0 起的 `address`、`value`，以及可选字段：`type`（默认 `uint16`，另有 `int16`、`uint32`、`int32`、`uint64`、`int64`、`float32`、`float64`，以及 `string`，其 `length` 为寄存器数）、`order`（默认 `ABCD`，另有 `CDAB`、`BADC`、`DCBA`）、`scale`（实际值 = 寄存器中的数 × `scale`）、写入时的 `min` 和 `max`、`readOnly`、`note`、`if`。两行地址相同时，带 `if` 的行必须在前。

匹配的分帧：RTU 用 `idle`；TCP 用 `lengthField`，`offset` 4、`size` 2、`adjust` 6；ASCII 用 `startEnd`，`start` "3A"、`end` "0D 0A"。

## flow

`scope` 为 `connection`（默认，每个连接有自己的状态）或 `device`。每个状态有一个 `on` 列表；`any` 在所有状态下有效。转换包含 `event`、`if`、`do` 和 `goto`。

| `event` | 含义 |
|---|---|
| `received`: "Ask" | 收到该报文 |
| `set`: "SCNENA", `to`: "1" | 参数被设置，或变量经 Modbus 表被写入；`to` 可省略 |
| `afterMs`: 200 | 从进入状态起计时，只发生一次 |
| `everyMs`: 1000 | 重复 |
| `button`: "Scan" | 在应用中按下按钮 |
| `connected`: true, `disconnected`: true | 软件连接或断开 |
| `unmatched`: true | 帧不符合任何报文 |
| `start`: true | 设备启动 |

| `do` | 含义 |
|---|---|
| `send`: "Answer", `with` { } | 发送报文，`with` 替换字段的值 |
| `sendRaw`: "15" | 发送十六进制字节 |
| `toAll`: true | 与 `send` 或 `sendRaw` 一起使用：发给所有连接 |
| `delayMs`: 50 | 等待后再执行下一个动作 |
| `assign` {`temp`: 80} | 给变量赋值 |
| `increment` {`count`: 1} | 给变量加值 |
| `disconnect`: true | 断开连接 |
| `log`: "$temp" | 写入一行日志 |

条件写作 `{ "left": "$msg.on", "op": "==", "right": 1 }`；`op` 为 `==`、`!=`、`<`、`<=`、`>` 或 `>=`。`$name` 是变量，`$msg.field` 是刚收到的报文中的字段，`$Settings.SCNENA` 是命令集中的参数。`variables` 属于整个设备，`sessionVariables` 属于每个连接。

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

`a` 是软件端，`b` 是设备端。`extra` 列出共用设备的软件；`view` 表示只能查看，不能发送。`record` 也可用于设备。

## 流量录制文件

```
{"framelabCapture":1}
{"ms":0,"from":"a","hex":"54454D503F0D0A"}
{"ms":3,"from":"b","hex":"54454D503D32332E350D0A"}
```

每行是一个 JSON 对象。第一行为版本。`ms` 是从开始录制起的时间；`from` 为 `a` 表示字节来自软件，为 `b` 表示来自设备。
