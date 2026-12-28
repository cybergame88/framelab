# Project format

[Tiếng Việt](../PROJECT-FORMAT.md) | **English** | [简体中文](../zh-CN/PROJECT-FORMAT.md)

A project is a UTF-8 JSON file. The application reads and writes it for you; you only need the format to create projects with other tools or to review changes in Git.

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

Hex strings may be upper or lower case, with or without spaces. Unknown keys are errors, so that typing mistakes show up at once. Check a file with `framelab check project.json`.

## transport

| type | Keys |
|---|---|
| `tcpServer` | `listen` |
| `tcpClient` | `connect`, `reconnectMs` |
| `serial` | `port`, `baud`, `dataBits`, `parity`, `stopBits`, `flowControl`, `dtr`, `rts`, `reconnectMs`, `simulateBaud`, `usbId` |
| `rfc2217` | `connect`, `baud`, `dataBits`, `parity`, `stopBits`, `dtr`, `rts`, `reconnectMs` |
| `remote` | `machine`, `device`, `view`, `reconnectMs` |

`port` is `COM3`, `usb:1EAB:1D06`, `usb:1EAB:1D06:SERIAL` or `virtual`. `parity` is `none`, `odd` or `even`. `flowControl` is `none`, `rtsCts` or `xonXoff`. `simulateBaud` and `usbId` only work with `virtual`. `rfc2217` and `remote` only work at end `b` of a bridge.

## framing

| type | Keys |
|---|---|
| `delimiter` | `end` |
| `fixed` | `length` |
| `startEnd` | `start`, `end`, `sendStart`, `sendEnd`, `trailer`, `escape` {`byte`, `xor`} |
| `lengthField` | `start`, `offset`, `size`, `endian`, `adjust` |
| `idle` | `gapMs` |
| `raw` | |

`end`, `start`, `sendStart` and `sendEnd` are hex. Every type except `raw` and `fixed` also takes `maxLength`. Every type except `raw` and `idle` also takes `timeoutMs`, the time before an incomplete frame is dropped. The `offset` of `lengthField` counts from 0; the whole frame is as long as the value of the field plus `adjust`.

## messages

Each message has `fields`, a list of fields in byte order. `framed`: false sends just the fields, without the start and end of the frame. A field has a `name`, a `type`, and a `value` used when sending.

| type | Keys |
|---|---|
| `const` | a hex string, written `"const": "57"`, no `type` needed |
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

`asciiHex` writes the number as ASCII hex digits. `from` and `to` are field names, both included; without them `length` covers every field after it and `checksum` every field before it.

`endian` is `big` (the default) or `little`. `if` can leave out a field when sending. A message with `"type": "commandList"` is a parameter command set with `syntax`, `reply` and `parameters`; see `src/examples/em27.json`.

### Modbus register table

A message with `"type": "modbus"` answers Modbus functions 01 to 06, 15 and 16 by itself. See `src/examples/modbus.json` for a full example.

| Field | Meaning |
|---|---|
| `mode` | `rtu` (the default), `ascii`, `tcp` |
| `unit` | device address, a number or a `$variable` |
| `alsoUnits` | other addresses that are answered too, for example `[248]` |
| `fillGaps` | with `true`, undeclared registers read as 0 instead of error 02 |
| `registers` | the list of registers |

Each register has a `table` (`holding` by default, `input`, `coil`, `discrete`), an `address` counted from 0, a `value`, and optional fields: `type` (`uint16` by default, `int16`, `uint32`, `int32`, `uint64`, `int64`, `float32`, `float64`, `string` with `length` in registers), `order` (`ABCD` by default, `CDAB`, `BADC`, `DCBA`), `scale` (real value = number in the register × `scale`), `min` and `max` for writes, `readOnly`, `note`, `if`. When two rows share an address, the one with `if` must come first.

Matching framing: `idle` for RTU; `lengthField` with `offset` 4, `size` 2, `adjust` 6 for TCP; `startEnd` with `start` "3A", `end` "0D 0A" for ASCII.

## flow

`scope` is `connection` (the default, one state per connection) or `device`. Each state has a list `on`; `any` applies in every state. A transition has `event`, `if`, `do` and `goto`.

| `event` | Meaning |
|---|---|
| `received`: "Ask" | that message arrives |
| `set`: "SCNENA", `to`: "1" | the parameter is set, or the variable is written through a Modbus table; `to` is optional |
| `afterMs`: 200 | once, counted from entering the state |
| `everyMs`: 1000 | repeats |
| `button`: "Scan" | a button is clicked in the application |
| `connected`: true, `disconnected`: true | software connects or disconnects |
| `unmatched`: true | a frame matches no message |
| `start`: true | the device starts |

| `do` | Meaning |
|---|---|
| `send`: "Answer", `with` { } | send a message, `with` replaces field values |
| `sendRaw`: "15" | send hex bytes |
| `toAll`: true | together with `send` or `sendRaw`: send to every connection |
| `delayMs`: 50 | wait before the next action |
| `assign` {`temp`: 80} | set variables |
| `increment` {`count`: 1} | add to variables |
| `disconnect`: true | disconnect |
| `log`: "$temp" | write a log line |

A condition is written `{ "left": "$msg.on", "op": "==", "right": 1 }`; `op` is `==`, `!=`, `<`, `<=`, `>` or `>=`. `$name` is a variable, `$msg.field` a field of the message just received, `$Settings.SCNENA` a parameter in a command set. `variables` belong to the whole device, `sessionVariables` to each connection.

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

`a` is the software side, `b` the device side. `extra` lists programs that share the device; `view` lets one watch without sending. `record` also works for devices.

## Traffic recordings

```
{"framelabCapture":1}
{"ms":0,"from":"a","hex":"54454D503F0D0A"}
{"ms":3,"from":"b","hex":"54454D503D32332E350D0A"}
```

Each line is a JSON object. The first line gives the version. `ms` is the time since recording started; `from` is `a` for bytes from the software and `b` for bytes from the device.
