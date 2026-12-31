# start | Getting started

FrameLab plays the part of a device, so you can write and test communication software without the real one. Your software connects to FrameLab over TCP or a COM port and gets answers as it would from the device.

```chain
Your software | TCP or COM | FrameLab plays the device
```

## What do you want to do?

```pick
start:1 | Just try it | Run a sample device in about a minute. Read on below
connection | I have the protocol manual but no device | Set up the connection, frames, messages, then the flow
bridge | I have the real device and want to see its traffic | Put a bridge in between to listen and record
log | I have a recording and want a simulated device | Create the device from the recording, nothing to type in
control | My software works, now I want to test trouble | Inject faults: lost bytes, wrong checksums, a pulled cable
remote | The device is on another machine | Use it over the network as if it were plugged in here
```

## Try a sample device

1. Click {{Thêm thiết bị}} on the left and choose `Plugins…`. At `EM27 scanner`, click {{Thêm}}.
2. Click {{Chạy}} in the top right corner.
3. Connect your software to the TCP address shown in {{Địa chỉ lắng nghe}}. To use a COM port, see [[ports|Virtual COM ports and the driver]].
4. Send a command. The command, the answer and the state appear at once in the {{Nhật ký}} at the bottom of the window.

With the sample device, turning the scanner on goes like this:

```talk
Your software | EM27 scanner
> | `@SCNENA1` | turn scanning on
< | `@SCNENA1` + ACK | command accepted
. | 200 ms later
< | `QR-0001` | the scanned barcode
```

## No software to test with yet?

Paste this into PowerShell to send `TEMP?` to the thermometer from the next part and print the answer. Change `9100` to the port number of your device.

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

## Build your first device

This example builds a thermometer: the software sends `TEMP?` and the device answers `TEMP=23.5`. Each line ends with CR LF.

```bytes
The software sends: `TEMP?`
data | 54 45 4D 50 3F | T E M P ?
frame | 0D 0A | CR LF
The device answers: `TEMP=23.5`
data | 54 45 4D 50 3D | T E M P =
data | 32 33 2E 35 | value of the variable `temp`
frame | 0D 0A | CR LF
```

1. Click {{Thêm thiết bị}} and choose {{Thiết bị trống}}. The new device already listens on TCP and splits frames at CR LF (`0D 0A`), so the {{Kết nối}} tab needs no changes.
2. Open the {{Bản tin và biến}} tab, click {{Biến}}, then {{Thêm biến}}. Name it `temp` and give it the value `23.5`.
3. Click {{Thêm bản tin}} and name it `Ask`. Click {{Thêm trường}}, choose the type {{Hằng số}} and enter `54 45 4D 50 3F`. That is `TEMP?` written in hex.
4. Add a message `Answer` with two fields: {{Hằng số}} `54 45 4D 50 3D` (the text `TEMP=`), and {{Chuỗi}} with `$temp` as the value to send.
5. Open the {{Luồng}} tab, click the state box, then {{Thêm bước chuyển}}. Set {{Khi}} to {{Nhận bản tin}} `Ask`, then {{Thêm hành động}} {{Gửi bản tin}} `Answer`.
6. Click {{Chạy}} and let your software send `TEMP?`.
7. On the {{Điều khiển}} tab, change `temp` to another number. The next answer uses the new number.

## Parts of the window

```shot window
The {{Sơ đồ}} page while one device is running
```

1. {{Thêm thiết bị}}: an empty device, a bridge, or a ready-made device from `Plugins`.
2. The working area of the open page. On the {{Sơ đồ}} page each wire is a connection; a green wire is live.
3. {{Chạy tất cả}} and {{Dừng tất cả}}.
4. {{Nhật ký}}: always visible, on every page.
5. {{Từ xa}} and {{Cổng ảo}}: devices on other machines, and COM numbers.
6. {{Hướng dẫn}} and {{Thông tin}}. The language and the light or dark theme are right below.

| Part | What it is for |
|---|---|
| {{Sơ đồ}} | See which software, ports and devices are connected. Drag a wire to change a connection |
| {{Phát lại}} | Send recorded traffic again, or create a simulated device from a recording |
| {{Từ xa}} | Use a device plugged into another machine, or let another machine use yours |
| {{Cổng ảo}} | Install the driver and choose COM numbers |
| {{Thêm thiết bị}} | An empty device, a bridge, or a ready-made device by manufacturer from [[plugins|Plugins]] |
| List of devices and bridges | A green lamp means running, an orange lamp means a fault is being injected on purpose |
| {{Nhật ký}} | Every byte received and sent, with the decoded message, or the reason when it was not understood |

> Press F1 on any page to open the help for that page.

# connection | Connection

The {{Kết nối}} tab of a device says how your software reaches it.

```shot connection
The {{Kết nối}} tab of a thermometer listening on TCP
```

1. {{Kiểu kết nối}}: the path between your software and the device.
2. {{Địa chỉ lắng nghe}}: the address your software has to open.
3. {{Cách chia khung}}: where each message starts and ends. See [[framing|Framing]].
4. {{Chạy}}: the device only answers while it is running.

## Choose a connection type

| Type | When to use it |
|---|---|
| TCP server | Your software connects to the device. This is the usual case |
| TCP client | Your software waits and the device connects to it. FrameLab keeps trying until it gets through |
| {{Cổng COM ảo}} | The software can only open a COM port. No cable or USB adapter needed |
| {{Cổng COM có sẵn}} | The software runs on another computer or on a board, connected to this computer by cable |

Bridges also offer {{Thiết bị ở máy khác}} and COM ports over RFC 2217. See [[remote|Remote]].

```chain
Software | > opens TCP | FrameLab, TCP server
Software, waiting | FrameLab dials | FrameLab, TCP client
Software | opens COM11 | FrameLab, {{Cổng COM ảo}}
Software on another machine | RS-232 cable, COM5 | FrameLab, {{Cổng COM có sẵn}}
```

## TCP

| Enter in {{Địa chỉ lắng nghe}} | Who can connect | The software opens |
|---|---|---|
| `127.0.0.1:9100` | Only software on this computer | `127.0.0.1`, port 9100 |
| `0.0.0.0:9100` | Any computer on the network | The IP address of this computer, for example `192.168.1.20`, port 9100 |

- `127.0.0.1:9100` accepts connections from this computer only. Use `0.0.0.0:9100` to let other machines on the network in; Windows may ask you to allow it through the firewall.
- Several programs can connect at the same time. Each device needs its own port number.
- TCP connections have no password and no encryption. Use `0.0.0.0` only on a network you trust.

## Virtual COM port

The COM port appears in Windows when you run the device and disappears when you stop it, like plugging and unplugging a real one. The COM number stays the same between runs. The driver has to be installed once, see [[ports|Virtual COM ports and the driver]].

- The software can set any baud rate, because the data does not travel over a wire. Turn on {{Truyền chậm đúng theo baud mà phần mềm đặt}} to test real speeds and timeouts.
- `VID:PID` is only needed when the software finds the device by its USB code, for example `1EAB:1D06`.

## Existing COM port

- Choose the port, then the same baud rate, data bits, parity and stop bits as the other side. Most devices use 9600, 8, no parity, 1.
- For a speed that is not in the list, choose {{Khác…}} and enter the number.
- The list shows {{{0} (nhận theo thiết bị USB)|COM5}} when FrameLab recognises the USB adapter. Choose that line and it stays the right device even if its COM number changes.
- The name is the one the device reports when plugged in, with its maker when known. A USB to COM adapter only reports its chip, not what is connected behind it. "Possibly" is a hint from the USB id, because several models can share one.
- Not sure which port? Press {{Tìm bằng cách rút/cắm}}, unplug the device and plug it back in. FrameLab selects the port that just appeared.
- Only one program can open a COM port. Close any other program that is using it first.
- Connecting two computers with RS-232 needs a null-modem (crossed) cable: TX on one side to RX on the other.

```chain
TX of this machine | > | RX of the other machine
RX of this machine | < | TX of the other machine
GND of this machine | | GND of the other machine
```

# framing | Framing

Data on TCP and COM ports is one continuous stream of bytes. Framing tells FrameLab where a message starts and ends. Wrong framing is the most common reason a device does not answer.

## Choose from the device manual

| The manual says | Choose |
|---|---|
| Every command ends with CR, LF or CR LF | {{Kết thúc bằng ký tự cố định}} |
| STX … ETX, or a fixed header and trailer | {{Có phần đầu và phần cuối}} |
| Every message has the same length | {{Độ dài cố định}} |
| There is a Length or Size field | {{Có trường độ dài}} |
| Messages are separated by silence, like Modbus RTU | {{Ngắt khi im lặng}} |
| No rule at all | {{Không chia khung}} |

The same idea, framed in four ways. Orange is framing, blue is data, green is the checksum:

```bytes
{{Kết thúc bằng ký tự cố định}}: `0D 0A`
data | 54 45 4D 50 3F | data
frame | 0D 0A | end of frame
{{Có phần đầu và phần cuối}}: `02` … `03`, plus 1 byte after the end
frame | 02 | STX, start
data | 52 | data
frame | 03 | ETX, end
check | 51 | XOR
{{Có trường độ dài}}
frame | AA | sync
frame | 03 | 3 data bytes follow
data | 11 22 33 | data
check | CS | checksum
{{Ngắt khi im lặng}}: the frame ends when no byte arrives for a while
data | 01 03 00 00 00 02 | Modbus RTU command
check | C4 0B | CRC
```

## Common values

| Character | Hex |
|---|---|
| STX, ETX | `02`, `03` |
| ACK, NAK | `06`, `15` |
| CR, LF | `0D`, `0A` |

## Start and end bytes

The sample `Scale` uses STX, ETX and one XOR byte. Fill in:

| Box | Value |
|---|---|
| {{Phần đầu khi nhận}} | `02` |
| {{Phần cuối khi nhận}} | `03` |
| {{Số byte sau phần cuối}} | `1` |

```bytes
The software asks for the weight
frame | 02 | {{Phần đầu khi nhận}}
data | 52 | command `R`
frame | 03 | {{Phần cuối khi nhận}}
check | 51 | 1 byte after the end
```

- Fill in {{Phần đầu khi gửi}} and {{Phần cuối khi gửi}} if the device answers with different start or end bytes than it receives.
- {{Số byte sau phần cuối}} is for a checksum that follows ETX. For example, enter `1` for one XOR byte after ETX.
- {{Byte thoát}} is for protocols that allow special bytes inside the data, for example `10` (DLE) or `7D`. If the next byte is XORed, also fill in {{XOR byte sau với}}, for example `20`.

## Length field

{{Vị trí trường độ dài}} counts from the first byte of the frame, starting at 0. The length of the whole frame is the value of the field plus {{Cộng thêm}}.

For example, in the frame `AA 03 11 22 33 CS` the field at position 1 has the value 3 and counts only the data. The whole frame is 6 bytes long, so {{Cộng thêm}} is `3`.

```bytes
Position of each byte
frame | AA | position 0
frame | 03 | position 1, the length field
data | 11 | position 2
data | 22 | position 3
data | 33 | position 4
check | CS | position 5
```

## Incomplete and oversized frames

- {{Bỏ khung dở sau (ms)}}: if the software sends half a message and goes silent, that part is dropped after this time.
- {{Độ dài tối đa (byte)}}: longer frames are dropped.
- {{Ngắt khi im lặng}} depends on the timing of Windows and the network. Use it only when the protocol offers nothing else, with 20 ms or more.

## Not sure what to choose?

1. Find an example in the manual that shows every byte, both the command and the answer.
2. Compare the first and last bytes of several examples. Bytes that are always the same are usually framing.
3. Choose the framing, then paste the example into {{Thử với dữ liệu nhận được}} on the {{Bản tin và biến}} tab.
4. The result {{Chưa đủ một khung.}} means that FrameLab has not found the end: the end bytes or {{Cộng thêm}} are wrong.

# messages | Messages and variables

A message describes the bytes inside a frame. One definition works both ways: it recognises the bytes your software sends and builds the bytes the device sends.

For a device that speaks Modbus, use the [[modbus|Modbus register table]] instead of writing each message.

```shot messages
The `Answer` message of the thermometer
```

1. The list of messages. {{Biến}} is at the end of the list.
2. The fields of the message, in byte order.
3. {{Byte sẽ gửi}}: the result, updated as you edit.
4. {{Thử với dữ liệu nhận được}}: paste bytes to see which message FrameLab recognises.

## Fields

Declare the fields in the same order as in the manual.

| Type | Used for |
|---|---|
| {{Hằng số}} | Bytes that never change, such as a command code. Enter them in hex |
| {{Chuỗi}}, {{Mảng byte}} | Any text or bytes. Leave {{Số byte}} empty for a field of any length |
| {{Số viết bằng chữ}} | Numbers sent as text, such as ` 12.50` |
| {{Số nguyên không dấu}}, {{Số nguyên có dấu}}, {{Số thực}} | Binary numbers. Choose {{Cao trước}} or {{Thấp trước}} as the manual says |
| BCD | Each half byte is one digit |
| {{Các bit}} | Several flags in one byte |
| {{Danh sách mã}} | Each code has a name, written as `off = 0, on = 1` |
| {{Độ dài (tự tính)}}, {{Checksum (tự tính)}} | FrameLab calculates them when sending and checks them when receiving |

- {{Số lẻ}} is the number of digits after the decimal point. The integer `1250` with 2 decimals is read as 12.50.
- A received message should have at most one field of any length, so that its end can be found.
- {{Chỉ gửi khi}} lets you leave a field out when sending, for example a prefix that is sent only when enabled.

## Example: from the manual to fields

The manual of the scale says: "The answer is the letter `W`, a status byte, the weight in 8 characters with 2 decimals, then an XOR that includes ETX".

```bytes
12.50 kg on the scale, stable
frame | 02 | STX
data | 57 | `W`
data | 41 | status
data | 20 20 20 31 32 2E 35 30 | ` 12.50` padded to 8 characters
frame | 03 | ETX
check | 1D | XOR
```

| Part in the manual | Field type | Enter |
|---|---|---|
| Letter `W` | {{Hằng số}} | `57` |
| Status byte | {{Các bit}} | the lowest bit is `$stable`, the other 7 bits equal 32 |
| Weight | {{Số viết bằng chữ}} | width 8, 2 decimals, value `$weight` |
| XOR | {{Checksum (tự tính)}} | `xor8`, {{Tính thêm byte sau}} `03` |

STX and ETX belong to the frame, so they are not fields. Open the sample device `Scale` to see this example filled in.

## Special characters and variables

- In text boxes, write `\r`, `\n`, `\t` or `\x02` for characters you cannot type. Write `\\` for a `\`.
- Write `$name` to use the value of the variable `name`. Write `$$` for a leading `$`.
- `$msg.field` is the value of a field of the message just received. `$msg.raw` is all of its bytes.
- `$Settings.SCNENA` is the current value of the parameter `SCNENA` in the command set named `Settings`.

## Variables

| Type | Meaning |
|---|---|
| {{Biến của thiết bị}} | Shared by all connections. Can be changed on the {{Điều khiển}} tab while running |
| {{Biến của từng kết nối}} | Each connected program has its own copy, lost when it disconnects |

## Checksums

sum8, sum16, xor8, lrc8, crc8, crc16Modbus, crc16Ccitt, crc16Xmodem and crc32 are built in. Choose {{CRC tự khai báo}} if the manual gives another polynomial.

- {{Tính từ}} and {{Đến}} choose the fields that are covered. By default this runs from the first field to the one just before the checksum.
- If the manual includes STX or ETX in the calculation, enter them in {{Tính thêm byte trước}} and {{Tính thêm byte sau}}, because those bytes belong to the frame, not to the message.

A quick check by hand with the read command of the scale: `52` XOR `03` = `51`, which is the last byte in the example. If yours differs, try including or leaving out STX and ETX.

## Test before running

- {{Byte sẽ gửi}} shows the result as you edit. Compare it with the examples in the device manual.
- Paste some hex into {{Thử với dữ liệu nhận được}} to see how FrameLab splits and reads it. When it cannot, the reason is given for each message.

> FrameLab only recognises messages that have a {{Nhận bản tin}} transition in the flow. If a frame fits several messages, the one that comes first in the list is used.

# parameters | Parameter command sets

Many scanners and readers take text commands made of a parameter name and a value. For these, use {{Thêm bộ lệnh tham số}} instead of writing every message. FrameLab stores the values, checks the allowed range and answers by itself; no flow needed.

## Built-in commands

With the Newland syntax and the parameter `SCNENA`:

| Command | Meaning |
|---|---|
| `@SCNENA0` | Set to 0 and save permanently |
| `#SCNENA0` | Set to 0, lost at power off |
| `@SCNENA*` | Ask for the current value |
| `@SCNENA&` | Ask for the default value |
| `@SCNENA^` | Ask for the allowed range |
| `@C11ENA1,MIN12,MAX22` | Several parameters of the group `C11` in one command |

Change these characters and the reply codes in {{Cú pháp lệnh và mã trả lời}}.

```talk
Software | Scanner
> | `@SCNENA0` | turn scanning off
< | `@SCNENA0` + ACK | done
> | `@SCNENA*` | what is it now?
< | `@SCNENA0` + ACK | it is 0
> | `@SCNENA9` | outside the range 0-1
< | `@SCNENA9` + NAK | refused, the old value stays
```

## Add parameters

Click {{Dán nhiều dòng}} to add many at once from a manual or a spreadsheet. Each line has a name, a default value and a range:

```
SCNENA  1  0-1
SCNMOD  2  0|2-4|7
CPRSET  hex 10
QRYFWV  1.0.2 read-only
FACDEF  reset
```

- `0|2-4|7` allows 0, 2 to 4, and 7.
- `hex 10` is a hex string of up to 10 bytes.
- `reset` sets every parameter back to its default when the command arrives.

## React to a change

In the [[flow|Flow]], use the event {{Tham số được đặt}} to make the device do more. For example, the EM27 sample goes to its on state when `SCNENA` is set to 1, then sends a barcode.

> {{Tắt rồi bật thiết bị}} on the {{Điều khiển}} tab discards values that were set temporarily. Stopping and running again sets every parameter back to its default.

# modbus | Modbus register table

Energy meters, inverters, PLCs and many sensors speak Modbus: the software reads and writes numbered registers. For these, click {{Thêm bảng Modbus}} and copy the register table from the device manual. FrameLab answers, computes the CRC and reports errors by the standard on its own; no flow needed.

```talk
Software | Energy meter
> | `01 04 00 00 00 02 71 CB` | read 2 input registers from 0
< | `01 04 04 43 66 33 33 5A FA` | 230.2 V
> | `01 04 00 64 00 01 70 15` | register 100 is not in the table
< | `01 84 02 C2 C1` | error 02
```

## Create the table

1. On the {{Bản tin và biến}} tab, click {{Thêm bảng Modbus}}.
2. Choose the {{Kiểu truyền}}: Modbus RTU for COM ports and RS-485, Modbus TCP for networks.
3. Enter the {{Địa chỉ thiết bị}}, usually 1. It can come from a variable such as `$address`.
4. Click {{Thêm thanh ghi}} for each row, or {{Dán nhiều dòng}}.
5. If you see a warning about framing, click {{Sửa cách chia khung}}.

> USB to COM chips and networks can split one RTU command into several pieces. If FrameLab keeps reporting a wrong CRC, raise the silence time on the {{Kết nối}} tab.

## Addresses start at 0

Manuals write addresses in two ways. FrameLab uses the real address in the bytes, starting at 0. The address box takes decimal (72) and hex (`0x48` or `48h`).

| The manual says | Table | Address |
|---|---|---|
| 40001 | {{Holding (4x), đọc và ghi}} | 0 |
| 30073 | {{Input (3x), chỉ đọc}} | 72 |
| 00001 | {{Coil (0x), bit đọc và ghi}} | 0 |
| 10001 | {{Discrete (1x), bit chỉ đọc}} | 0 |

## Columns

- {{Kiểu}}: `uint16` and `int16` take one register; `uint32`, `int32` and `float32` take two; 64-bit types take four.
- {{Giá trị}}: usually a variable such as `$voltage`. Change the variable on the {{Điều khiển}} tab and the next read returns the new value.
- {{Hệ số}}: the real value is the number in the register times the scale. If the manual says "unit 0.1 V", enter 0.1; a variable of 230.2 is sent as 2302.
- {{Thêm…}}: {{Thứ tự byte}}, the range allowed when writing, {{Chỉ đọc}} and a condition.

> Meaningless numbers at the right address usually mean a wrong byte order. Try {{CDAB, đổi chỗ hai thanh ghi}} first.

Two rows can share an address if the upper one has {{Chỉ dùng dòng này khi}}. An alarm, for example: the upper row returns 1 when `$power` is greater than `$limit`, the lower row returns 0.

## Paste many lines

```
input 0 float32 voltage 230.2
input 0x0006 float32/CDAB current 1.5
holding 20 uint16 limit 1000 0.1
40021 int16 offset
coil 0 relay
```

Each line has a table, address, type, variable name, initial value, scale and note. Missing variables are created. Write a string as `string:8`, meaning 8 registers long.

## When the software writes

Writing a register changes its variable, unless the row is {{Chỉ đọc}} or its value is a constant. In the [[flow|Flow]], the event {{Tham số được đặt}} with the variable name makes the device do more, for example switch a relay when a coil is set to 1.

## Commands and error codes

Functions 01 to 06, 15 and 16 are supported.

| Error | When |
|---|---|
| 01 | The function is not supported |
| 02 | The register is not in the table, or a read-only register is written |
| 03 | A wrong count, or a value outside the allowed range |
| 04 | The variable does not fit the type, for example 70000 in `uint16` |

To make undeclared registers return 0 instead of error 02, turn on {{Đọc thanh ghi không có trong bảng thì trả 0}}. Commands for another address are ignored and noted in the [[log|log]].

# flow | Flow

The flow is the "when this arrives, do that" part. A device is always in one state, and each state has a list of transitions. A simple device needs only one state.

```chain
Normal | > Heat up button | Too hot
Too hot | > Cool down button | Normal
```

```shot flow
The flow of a thermometer with two states, one transition selected
```

1. A state box. The orange triangle marks the initial state, the green outline the current one.
2. The selected transition. Click the label on a wire to edit it.
3. {{Khi}}: the event that runs the transition.
4. {{Nếu}}: conditions, may be left empty.
5. {{Thì}}: what to do, in order from top to bottom.
6. {{Rồi chuyển sang}}: the next state.

## Draw a flow

1. Click {{Thêm trạng thái}} for a new box. Click the box to rename it.
2. Drag from the dot on the right of a box to another box to create a transition, or select a box and click {{Thêm bước chuyển}}.
3. Choose the event under {{Khi}}, conditions under {{Nếu}} and actions under {{Thì}}.
4. {{Rồi chuyển sang}} chooses the next state, or {{Ở nguyên trạng thái}}.

While the device runs, the current state has a green outline and the transition that just ran flashes.

## Events

| Event | Happens when |
|---|---|
| {{Nhận bản tin}} | The software sends that message |
| {{Tham số được đặt}} | A parameter of a command set is set, optionally to one given value |
| {{Sau một khoảng thời gian}} | Once, counted from entering the state |
| {{Lặp theo chu kỳ}} | Again and again while in that state |
| {{Bấm nút}} | You press the button on the {{Điều khiển}} tab, for example a scan trigger |
| {{Phần mềm kết nối}}, {{Phần mềm ngắt}} | TCP is opened or closed, or the COM port is opened or closed |
| {{Nhận khung lạ}} | A frame fits no message; use it to answer NAK |
| {{Thiết bị khởi động}} | The device starts, or is turned off and on |

## Actions

Actions run one after another from top to bottom. {{Chờ}} delays the actions after it. Data that arrives during the wait is queued, not lost.

{{Ghi log}} can use variables in the text, for example `Reading $count: $weight kg`.

## Which transition runs

- For each event, FrameLab looks from top to bottom and runs only the first transition whose event and conditions both match. Put transitions with conditions above those without.
- {{Mọi trạng thái}} is checked after the transitions of the current state.
- Leaving a state cancels its timed transitions.

## Per connection or whole device

- {{Từng kết nối}}: each program has its own state, as when every connection is its own login session.
- {{Cả thiết bị}}: all programs see the same state, like a scanner or a scale. Answers go to the program that asked; data sent by a timer or a button goes to every program.

## Common patterns

| The device should | {{Khi}} | {{Thì}} |
|---|---|---|
| Answer a question | {{Nhận bản tin}} | {{Gửi bản tin}} |
| Answer slowly, like the real one | {{Nhận bản tin}} | {{Chờ}} 300 ms, then {{Gửi bản tin}} |
| Send readings every second | {{Lặp theo chu kỳ}} 1000 ms | {{Gửi bản tin}} |
| Report a wrong command | {{Nhận khung lạ}} | {{Gửi byte hex}} `15` |
| Greet a new connection | {{Phần mềm kết nối}} | {{Gửi bản tin}} |
| Count the reads | {{Nhận bản tin}} | {{Cộng vào biến}}, then {{Gửi bản tin}} |
| Require a login first | {{Nhận bản tin}} with the condition that the password is right | {{Gửi bản tin}}, then go to the logged-in state |

# control | Control and faults

Use the {{Điều khiển}} tab while the device is running, for the things you would do by hand on a real device.

```shot control
The {{Điều khiển}} tab while the thermometer is running
```

1. {{Trạng thái}}: the address, the connections, the state of the flow, and the {{Rút dây}} button.
2. {{Nút bấm}}: buttons taken from the flow.
3. {{Biến}}: change the values the device answers with.
4. {{Gửi tay}}: send a message or any bytes right away.
5. {{Tạo lỗi}}: spoil on purpose what the device sends.

## Operate the device

- {{Nút bấm}}: every {{Bấm nút}} event in the flow has a button here.
- {{Biến}}: change a value and press Enter; it applies from the next message on. The project itself does not change.
- {{Gửi tay}}: send a message or any hex bytes right away.
- {{Rút dây}}: disconnects and refuses new connections until you click {{Cắm lại}}. A virtual COM port disappears from Windows, as when a cable is pulled.
- {{Tắt rồi bật thiết bị}}: goes back to the initial state without disconnecting.

## Inject faults on purpose

Choose a fault and how many times, then click {{Bật lỗi này}}. Leave {{Số lần}} empty to keep the fault until you turn it off.

| Fault | What it checks in your software |
|---|---|
| {{Không trả lời}} | Whether it times out and reports it, or hangs |
| {{Trả lời chậm}} | Whether the timeout is long enough |
| {{Sai một bit}}, {{Sai checksum}} | Whether it checks the checksum and asks again |
| {{Chỉ gửi nửa đầu}} | Whether it gets stuck on missing bytes |
| {{Gửi rời từng byte}} | Whether it joins data that arrives in pieces |
| {{Gửi hai lần}} | Whether it handles one answer twice |
| {{Ngắt kết nối giữa chừng}} | Whether it reconnects by itself |

> Joining pieces wrongly is a very common bug in software that reads TCP and COM ports, so try {{Gửi rời từng byte}} with every protocol.

An example with the thermometer. Correct software gives the same result the first two times, and asks again the third time:

```talk
Software | Device
> | `TEMP?` | normal
< | `TEMP=23.5` | one piece
> | `TEMP?` | with {{Gửi rời từng byte}} on
< | `T` `E` `M` `P` `=` `2` `3` … | many pieces to join
> | `TEMP?` | with {{Không trả lời}} on
. | time runs out, the software asks again or reports an error
```

How to run a full round of tests:

1. Let the software work normally first, to be sure that the setup is right.
2. Turn on one fault at a time with {{Số lần}} set to `1`, and repeat the same operation in the software.
3. Note whether the software reports a clear error, and whether the next request works again.
4. Finally click {{Rút dây}}, wait a few seconds and click {{Cắm lại}}.

## Edit while running

Edits do not change the copy that is running. When you see {{Đã sửa, bản đang chạy chưa đổi}}, click {{Chạy lại}} to use the new version.

# log | Log, recording and replay

## Read the log

```shot log
Two requests: the first is right, the second sends `HELLO` by mistake
```

1. {{nhận}}: the software sends `TEMP?` with CR LF at the end.
2. {{gửi}}: the device answers with the message `Answer`.
3. {{lạ}}: the frame `HELLO` does not match. The reason shows the bytes received and the bytes needed.
4. {{Xuất lưu lượng}}: save to a file for replay. {{Xuất chữ}} saves text to read or send to someone.

Each line has the time, the device, a kind and the content; bytes are shown both as hex and as text. {{nhận}} is data from the software to the device, {{gửi}} is the other direction.

- A line marked {{lạ}} is a frame that fits no message, with the reason. Look here first when a device does not answer.
- Filter by device or kind, or search for text and hex.
- {{Tạm dừng}} only freezes the view; the device keeps running.
- The log keeps the last 5000 lines. Record to a file if you need more.
- Drag the top edge of the log to change its height.

## Record traffic to a file

Enter a file name in {{Ghi lưu lượng ra file}} on the page of a device or bridge, for example `record-1.jsonl`. The file is placed next to the project. To record a real device, put a [[bridge|bridge]] between the software and the device and record there.

If the file is outside the project folder, FrameLab asks once before recording. Network paths such as `\\server\share` are refused.

{{Xuất lưu lượng}} in the log creates the same kind of file, once you have filtered it down to one device.

## Create a simulated device from a recording

```chain
Software | the bridge records | Real device
File `record-1.jsonl` | > {{Phát lại}} | Simulated device
```

1. Record your software working with the real device. Go through every function you need.
2. Open the {{Phát lại}} page and click {{Chọn file…}}.
3. Click {{Tạo thiết bị giả lập từ file này}}.

Each different command becomes a message, and the new device answers as recorded in whatever order the software asks. A command that got different answers is answered in turn. Data the device sent on its own becomes buttons. The result is a normal device that you can keep editing.

## Replay exactly what was recorded

{{Bắt đầu phát lại}} sends the same bytes in the same order, to reproduce a problem you have seen.

- {{Đóng vai}} the device to test software, or the software to test a real device.
- {{Chờ phía kia gửi đủ như bản ghi rồi mới trả lời}} keeps the question and answer turns in step even if the software is faster or slower than when recorded.
- FrameLab reports the first byte where the other side differs from the recording.

> Playing the software against a real device sends real commands. Make sure the recording has none that move the device or change its settings.

# bridge | Bridges

A bridge passes data between two ends and records everything that goes through. Use it when you have a real device.

```chain
Software | end a: virtual COM11 | FrameLab records | end b: COM5 | Real device
```

## When to use one

- See what the software and the real device say to each other.
- Let software that only knows COM ports use a TCP device, or the other way round.
- Let several programs share one device.
- Use a device on another machine, see [[remote|Remote]].

## Listen in on a COM port device

1. Close the software that is using the device.
2. Click {{Thêm thiết bị}} and choose {{Cầu nối}}.
3. {{Đầu b (phía thiết bị)}}: choose {{Cổng COM có sẵn}} and the port of the real device.
4. {{Đầu a (phía phần mềm)}}: keep {{Cổng COM ảo}}, or choose TCP.
5. Click {{Chạy}}, then let the software open the COM port shown at end a.

When the software changes the baud rate, parity, DTR or RTS of the virtual port, the real port follows. To switch between the real and the simulated device, just drag the wire on the {{Sơ đồ}} page; the software keeps its settings.

```shot bridge
A bridge between a virtual COM port and the real device on COM5
```

1. {{Đầu a (phía phần mềm)}}: your software opens this end.
2. {{Đầu b (phía thiết bị)}}: the baud rate and parity must match the real device.
3. {{Thêm phần mềm dùng chung}}: let a second program watch or use the device too.
4. {{Chạy}}: from now on every byte that passes appears in the {{Nhật ký}}.

## Several programs sharing one device

```chain
Main software, COM11 | read and write | Bridge | COM5 | Real device
Monitoring software, COM12 | view only | Bridge
```

Click {{Thêm phần mềm dùng chung}} for each extra program. Every program receives all data from the device.

- Baud rate, DTR and RTS follow the program at end a.
- Turn on {{Chỉ xem, không gửi được cho thiết bị}} for a program that only watches.
- When two programs send commands, both receive both answers. A program that does not expect unknown answers may get confused.

## Lost data

{{Bị mất}} counts bytes that arrived while nobody was connected at the other end. {{Không nhận được}} counts bytes dropped because the software read too slowly. FrameLab does not keep them to send later, just like a real cable.

# remote | Remote

The machine with the device shares it, and the other machine uses it as if it were plugged in locally. The two machines connect directly over the Internet or a local network, encrypted, with no ports to open on the router.

```chain
Software on machine A | virtual COM | FrameLab on A | encrypted, over the Internet | FrameLab on B | COM5 | Real device
```

Pairing is done once for each pair of machines:

```talk
Machine B, has the device | Machine A, has the software
> | invite code or QR image | sent by chat or email
< | {{Ghép nối}} | machine A pastes the code
> | {{Cho phép}} | after comparing the keys
. | machine A clicks {{Chạy}} and uses the device
```

## The machine with the device

1. Open the {{Từ xa}} page and click {{Thêm thiết bị chia sẻ}}. Choose the COM port or TCP address of the device.
2. Click {{Bắt đầu chia sẻ}}.
3. Under {{Mời một máy}}, choose the devices, {{Quyền}} and {{Hết hạn sau}}, then click {{Tạo mã mời}}.
4. Send the code or its QR image over a channel you trust.
5. When a request comes in, compare the key of the other machine, then click {{Cho phép}}.

Closing FrameLab stops sharing. After reopening it you have to turn sharing on again, unless you choose {{Tự chia sẻ lại khi mở FrameLab}}.

```shot share
The {{Chia sẻ thiết bị ở máy này}} panel before sharing starts
```

1. The name by which the other machine knows the device.
2. The {{Cổng}} the real device is plugged into.
3. {{Bắt đầu chia sẻ}}. Invite codes can be created after that.

## The machine that uses the device

1. Open the {{Từ xa}} page and paste the invite code, choose a QR image or scan it with the camera.
2. Click {{Ghép nối}} and wait for the person at the other machine to agree.
3. FrameLab creates a bridge with the settings of the device on the other side. Click {{Chạy}}.
4. Let your software open the COM port at end a.

The virtual COM port opens only while the other machine is connected, and closes when the network is lost, so the software sees the same error as when a cable is pulled. Old commands are not sent again when the network returns.

## Invite codes

- Each code works once only, including {{Không giới hạn}} ones. Another machine needs another code.
- A code alone is not enough: the person at the machine with the device has to agree.
- Permission belongs to the COM port, address or USB device you allowed. If you give its name to a different device, FrameLab first asks {{Cho phép lại {0} dùng: {1}?|PC-2|em27}}. After updating from an older version, it asks once for each machine.
- The code carries the baud rate, parity and port number of the device, but not its internal IP address.
- {{Thu hồi}} disconnects at once, and that machine cannot come back in.

## Available at any time

A machine that was allowed once stays trusted. To let it use the devices without anyone clicking at this machine:

1. Under {{Luôn sẵn sàng}}, choose {{Tự chia sẻ lại khi mở FrameLab}} and {{Mở FrameLab khi đăng nhập Windows}}.
2. Turn off sleep on the machine with the device. After a restart, someone has to sign in to Windows before FrameLab runs.

If you know in advance which machines will use the devices, this is enough and the safest way: invite each one with a normal invite code.

## Fixed code

Needed only when a new machine has to get in while nobody is at the machine with the device. The code works many times and does not ask for your approval.

1. While sharing, click {{Đặt mã cố định…}} and choose the devices and access.
2. Set a password of at least 10 characters, or click {{Tạo mật khẩu ngẫu nhiên}}. Write it down, because FrameLab cannot show it again.
3. Send the code and the password through two different channels.

> Anyone with both the code and the password can use the devices. Include only devices that are safe to control from a distance, and choose {{chỉ xem}} if that is enough.

- After 5 wrong passwords, only one try per minute is accepted. Machines that already came in are not affected.
- Machines that used this code show {{vào bằng mã cố định}} under {{Máy được tin}}. Review the list from time to time.
- {{Thu hồi}} on any machine also turns the fixed code off, because that machine may know the password. The others keep working.
- Changing the password or turning the code off does not disconnect machines that already came in.
- The machine entering the code needs a FrameLab version with this feature. With the relay off, the code works only until the IP address of the machine changes.

## Who is in control

Only one machine controls a device at a time; the others watch. Click {{Xin quyền điều khiển}} to ask, and the person in control clicks {{Giao quyền cho {0}|PC-2}}.

## Work while the other machine is off

The machine with the device can set {{Gửi kèm bản giả lập}} to send the messages and flow of a device in its project. The receiving side gets a simulated device to use when the real one is not there.

## Direct and relay

```chain
Machine A | {{trực tiếp}}, fastest | Machine B
Machine A | {{qua relay}} | Relay | still encrypted | Machine B
```

The bridge page shows {{trực tiếp}} or {{qua relay}} and the delay. When the two networks do not allow a direct connection, the data goes through a relay server. The relay cannot read it.

- {{Công cộng}}: the relay of the iroh project, fine for trying things out.
- {{Riêng}}: a relay you run yourself, recommended for long-term use.
- {{Không dùng}}: connect only within the same LAN or VPN.

FrameLab tells you when the network stays too slow for several seconds: more than 150 ms delay for COM ports and TCP, more than 50 ms for whole USB devices. Then try putting both machines on the same network or VPN, use a cable instead of Wi-Fi, and avoid the relay.

> Every command makes a round trip over the network. If your software reports timeouts, raise its timeout. For protocols like Modbus RTU, set {{Gom khung (ms)}} on the machine with the device.

## Whole USB devices

Use this when the device has no COM port, or needs the manufacturer's software and driver: tokens, printers, scanners, instruments. It appears in Windows on the other machine as if plugged in there.

```chain
USB device | usbipd-win | FrameLab on machine B | encrypted, over the Internet | FrameLab on machine A | usbip-win2 driver | Manufacturer's software
```

The machine with the device:

1. Install usbipd-win. {{Thiết bị USB}} on the {{Từ xa}} page has a button that opens the download page. Needs Windows 10 1809 or later.
2. Choose the device under {{Thêm thiết bị USB…}}, then click {{Bắt đầu chia sẻ}}. The first time, Windows asks for administrator rights.
   The name in the list is the one the device reports; if you are not sure, press {{Tìm bằng cách rút/cắm}}, then unplug the device and plug it back in.
3. Create an invite code with {{điều khiển}} access. USB devices cannot be shared view-only.

The machine using the device:

1. Install the driver on the {{Cổng ảo}} page if it is missing. Needs Windows 10 1903 or later. Older Windows, such as LTSB 2016, uses an older, experimental driver, installed on the same page. If the device has a COM port, sharing that COM port is more reliable.
2. Pair, then click {{Cắm vào máy này}} under {{Máy đã ghép nối}}. Only plug in devices from people you trust.
   If the device is a keyboard, mouse, disk, network or Bluetooth adapter, FrameLab blocks it before Windows can use it and asks you. Barcode scanners that act as keyboards are asked about too. You agree only once for each device.
3. Click {{Rút}} when done, so that other machines can use it.

Only one machine holds the device at a time, and the machine it is plugged into loses it meanwhile. Another machine can click {{Xin nhường}}; the device moves over when the holder clicks {{Rút}}. If the network drops, the device is unplugged, and it plugs itself back in when the network returns. It also plugs back in when FrameLab is reopened, until you click {{Rút}}.

> Do not share a keyboard, mouse, disk or network adapter that the machine is using. FrameLab warns about these, but may miss some.

- **VirtualBox** shares a driver with usbipd-win. Shut down virtual machines first; USB in virtual machines may break until VirtualBox is reinstalled.
- **Blue screen**: someone reported that the usbipd-win driver causes one on Windows 11. Save all work before the first use.
- **Relay** connections are much slower. Cameras and disks may not work, and other devices may take several seconds to appear.
- **Port 3240**: usbipd-win opens this port to the local network without asking. FrameLab blocks it with the firewall rule `FrameLab usbipd 3240`, checks it each time sharing starts, and removes the rule when every device has been returned to Windows. While it is blocked, WSL cannot use usbipd-win either. The Windows firewall must be on; if you use another firewall, block this port there yourself.
- {{Trả hẳn về Windows}} removes the sharing permission given to the device. The permission stays after sharing stops, so click this when you no longer need it.

## RFC 2217 connections: hub4com, ser2net, serial-to-network converters

RFC 2217 is a standard for using a distant COM port over TCP. Choose it when the machine or network box that holds the COM port cannot run FrameLab.

```chain
Software | virtual COM | FrameLab | RFC 2217, `192.168.1.50:4000` | ser2net or network box | COM | Real device
```

| | Plain TCP | RFC 2217 | {{Thiết bị ở máy khác}} |
|---|---|---|---|
| Send and receive data | Yes | Yes | Yes |
| Change baud rate and parity remotely | No | Yes | Yes |
| Switch DTR and RTS remotely | No | Yes | Yes |
| Encrypted, needs pairing | No | No | Yes |
| The other side needs | A TCP device | Software or a box with RFC 2217 | FrameLab |

1. Turn on RFC 2217 on the other side. A converter may call this mode "RFC2217" or "Telnet COM port control".
2. Create a bridge and choose the connection type RFC 2217 at {{Đầu b (phía thiết bị)}}.
3. Enter the address and port number of the other side, for example `192.168.1.50:4000`, and choose the baud rate.
4. Click {{Chạy}} and let the software open end a.

> RFC 2217 has no encryption and no password. Use it only inside a local network or a VPN.

# ports | Virtual COM ports and the driver

Virtual COM ports need the usbip-win2 driver, an open source project signed by Microsoft. TCP and existing COM ports do not need it.

The driver runs on Windows 10 version 1903 (build 18362) or later and on Windows 11. It cannot be installed on older Windows, including LTSB 2016 and LTSC 2019. Those computers use com0com, which is included in the package. See the end of this page.

```chain
Software | opens COM11 | Windows and the driver | | Simulated device
```

```shot ports
The {{Cổng ảo}} page with the driver installed
```

1. {{Driver}}: the state of the driver, and the install button when it is missing.
2. {{Cổng ảo của project này}}: choose the COM number for each device.
3. {{Cổng ảo khác của FrameLab}}: ports left from before, which can be deleted.

## Install the driver

1. Open the {{Cổng ảo}} page. If the driver is missing, the page has an {{Cài driver}} button.
2. Stop anything running over USB, because USB devices may disconnect for a few seconds during the installation.
3. Click {{Cài driver}} and agree when Windows asks for administrator rights.
4. Restart Windows if you are asked to.

This is needed once, on the machine that runs the software under test. No Internet needed.

## Choose the COM number

- Click {{Tạo cổng}} to have Windows assign a number before the first run.
- Stop the device, choose another number in the list and click {{Đổi {0} số COM|1}}. This needs administrator rights.
- Numbers held by other devices cannot be chosen.
- Some old software only understands COM1 to COM9; choose a small number for it.

Windows remembers the number by the name of the device or bridge. After a rename the port gets a new number, and the old port stays under {{Cổng ảo khác của FrameLab}}.

## Clean up old ports

{{Cổng ảo khác của FrameLab}} lists ports left from earlier runs or from other projects. Delete them to give the COM numbers back to Windows. FrameLab only touches ports it created itself.

## Remove the driver

Open Windows Settings, go to Apps, find the entry that starts with `USBip` and uninstall it.

## Windows older than 1903

usbip-win2 does not run on these computers, such as LTSB 2016. The package includes two other drivers, installed on the {{Cổng ảo}} page. Install only the one you need:

| What you want to do | Driver |
|---|---|
| Let software open a virtual COM port | com0com |
| Plug another machine's USB device into this computer | usbip-win, experimental |

Both can be used on one computer. On Windows 10 1903 or later, FrameLab uses only usbip-win2.

## Virtual COM ports on older Windows: com0com

com0com is a separate open source program (GPL-2.0) that creates pairs of crossed COM ports. Its installer and source code are in the `driver-com0com` folder of the package.

> The com0com driver dates from 2012 and is no longer updated. Install it only on a test computer. On a company or production computer, ask the IT department, or use two crossed USB-to-COM adapters.

1. On the {{Cổng ảo}} page, click {{Cài com0com}} and agree when Windows asks for administrator rights.
2. Windows asks whether to install a driver from CyberCircuits, who signed it: choose `Install`.
3. Click {{Tạo cổng}} for each device and agree when Windows asks. The COM number shown is the one the software has to open.

To remove it, open Windows Settings, go to Apps and find `Null-modem emulator (com0com)`. All its virtual COM ports are removed too.

If the page reports Code 52, Windows has blocked the driver, usually because Secure Boot is on:

- Turning Secure Boot off in the BIOS may help, but it makes the computer less safe.
- If the drive uses BitLocker, save the recovery key before turning it off, or you may be locked out.
- Do not turn on the TESTSIGNING mode of Windows to install this driver.

Differences from usbip-win2:

- The COM port exists even when the device is not running. The software can then open the port but gets no reply.
- FrameLab does not see the baud rate and parity that the software sets, so it cannot warn about wrong ones. In a bridge, set the baud rate of the real device by hand.
- VID:PID has no effect.

## USB devices on older Windows: usbip-win (experimental)

usbip-win 0.3.6 plugs USB devices of other machines into older Windows. Virtual COM ports do not need it; it only stands in when com0com is not installed or Windows blocks it.

> Blue screens have been reported with this driver. Back up the computer and stop any machinery before installing. On a company or production computer, ask the IT department.

1. On the {{Cổng ảo}} page, click {{Cài driver cũ}} and agree when Windows asks.
2. When the page says {{Driver cũ usbip-win đang chạy.}}, go to {{Từ xa}} to plug in a device.
3. To remove it, unplug all devices, then click {{Gỡ driver cũ}}.

Do not write important data to USB drives through this driver. On a network with high latency, a USB drive may take several minutes to open; scanners and COM devices are affected less.

If Windows does not start after the installation, start in Safe Mode, open Command Prompt as administrator and run the following, with your own folder instead of `C:\FrameLab`:

```
cd C:\FrameLab\driver-old
usbip.exe uninstall
```

If Safe Mode does not start either, open Command Prompt from the Windows recovery screen and rename the driver files. One of them may not exist, and the Windows drive may have a letter other than `C` there:

```
ren C:\Windows\System32\drivers\usbip_vhci_ude.sys usbip_vhci_ude.bak
ren C:\Windows\System32\drivers\usbip_vhci.sys usbip_vhci.bak
```

# plugins | Plugins

A store of ready-made simulated devices, sorted by manufacturer. Add a device to the project and change it as you like; the store stays as it is.

> Every device here is only for testing software and is not a product of the manufacturer. Click {{Chi tiết}} to see whether it was compared with a real device.

```shot plugins
The `Plugins` page
```

1. {{Hãng}}: show the devices of one manufacturer only.
2. {{Tìm thiết bị}}: search by name, manufacturer, model or description.
3. {{Thêm}}: put the device into the open project.
4. {{Chi tiết}}: see its messages, states, buttons and variables before adding it.

## Add a device

1. Click {{Thêm thiết bị}} and then `Plugins…`.
2. Choose a device and click {{Thêm}}.
3. In the {{Kết nối}} tab, choose how your software connects. The default is TCP, from this computer only.
4. Click {{Chạy}}.

## Without a network

FrameLab reads the list from GitHub, so new devices appear without updating the application. Without a network the page uses the copy included in the package and shows the reason.

## Are plugins safe?

A plugin is only configuration: frames, messages, a flow. It contains no code to run, cannot choose a network address and cannot write files. FrameLab checks that the download matches the list before adding it.

## Contribute a device

1. Build the device in FrameLab and save it as a project with only that device.
2. Click {{Đóng góp thiết bị}} to open the GitHub page, and follow the steps there.

> Remove private data from the device first: serial numbers, addresses, customer names. Do not copy the text of a manufacturer's manual.

# project | Projects, tray and shortcuts

## Projects

A project is a `.json` file with all devices and bridges. It is plain text, so it works well with Git and comparison tools. Before you send a project to someone, remove addresses and data they should not see.

- {{{0} chỗ cần sửa|2}} in the top bar lists the problems in the configuration. Click one to go to the right page.
- A device with problems cannot run, but the other devices still can.
- The last 200 steps can be undone.

## Running in the background

- {{Đóng cửa sổ thì chạy tiếp ở khay}}: the X button hides FrameLab in the tray next to the clock and the devices keep running. Click the icon to open it again; right-click to quit.
- {{Mở FrameLab khi đăng nhập Windows}}: FrameLab opens hidden in the tray, no project needed. Good for a machine that only shares devices, see [[remote|Remote]].
- {{Chạy project này khi mở máy}}: the same, and also runs everything in the project that is open now. Save the project first. Only one project can be set this way.

## Updates

FrameLab checks for a new version when it starts and once a day. When there is one, a green button appears at the bottom left.

1. Open the {{Thông tin}} page and read what is new.
2. Click {{Cập nhật và mở lại}}. FrameLab downloads the new package, checks its signature, replaces the files and reopens your project.

- FrameLab never installs anything until you click, because restarting stops the running devices.
- Projects, the key of this machine and sample projects you edited are kept.
- Clear {{Tự kiểm tra khi mở và mỗi ngày}} if the computer should not go online.
- Two machines that work together remotely should be updated at the same time.

## Keyboard shortcuts

| Key | Action |
|---|---|
| F1 | Help for the current page |
| Ctrl+S | Save |
| Ctrl+Shift+S | Save as another file |
| Ctrl+O | Open a project |
| Ctrl+N | New project |
| Ctrl+Z, Ctrl+Y | Undo, redo |

# cli | Command line

These two programs sit next to the application, for machines nobody sits at and for automated tests. The messages of `framelab` are in Vietnamese only.

## framelab

```
framelab check project.json
framelab run project.json
framelab ports
framelab bridge virtual COM3@115200 record.jsonl
framelab learn record.jsonl project.json
framelab pair FRAMELAB1-...
```

- `check` returns a non-zero exit code when the project has errors, so it works in automated tests.
- `run` runs every device in the project. While it runs, type `press`, `set`, `status`, `unplug`, `plug`, `restart` or `quit`.
- `bridge` connects two ends without a project.
- `learn` creates a simulated device from a recording.
- Run `framelab` on its own to see all commands.

## framelab-agent

Shares devices without a user interface, for example on a computer next to the device.

```
framelab-agent init
framelab-agent ports
framelab-agent run
```

`init` creates a configuration file and prints its path. Add your devices to that file, then use `run`. While it runs, type `invite em27 control 60` to create an invite code for the device `em27` that is valid for 60 minutes, and `yes 1` to accept request 1.

> The application, `framelab` and `framelab-agent` each have their own key. Pairing in one of them does not carry over to the others.

# trouble | Troubleshooting

## The software cannot connect

- The lamp next to the device name has to be green. If not, click {{Chạy}} and read the message.
- TCP: the software has to use the right port number. From another machine, {{Địa chỉ lắng nghe}} has to be `0.0.0.0` and the firewall has to allow it.
- The address is reported as in use: another program holds that port number. Change the number or stop that program.

## It connects but the device does not answer

Check the {{Nhật ký}} in this order:

1. No {{nhận}} line: the software sent nothing, or sent it somewhere else.
2. There is {{nhận}} but neither {{bản tin}} nor {{lạ}}: the frame has not ended. Check the [[framing|framing]] and the end bytes.
3. There is a {{lạ}} line: read the reason at its end. It is usually a wrong command code, length or checksum.
4. There is {{bản tin}} but no {{gửi}}: the current state has no transition for that message, or its condition does not hold.
5. There is {{gửi}} but the software sees nothing: check the start and end bytes used for sending, and whether a fault is turned on.

## An existing COM port does not open

- Another program holds the port, including another FrameLab or a Serial Monitor window. Close it and try again.
- The port is not in the list: unplug it and plug it in again, and check whether the device needs its own driver.
- Only strange characters arrive: the baud rate or parity does not match.

## The virtual COM port does not appear

- Open the {{Cổng ảo}} page to see the state of the driver and how to fix it.
- Windows older than Windows 10 1903 cannot use the usbip-win2 driver. Install com0com, included in the package, on the {{Cổng ảo}} page, see [[ports|Virtual COM ports and the driver]]. If Windows blocks it, use TCP, or two USB-to-COM adapters with TX and RX crossed: FrameLab opens one port, the software opens the other.
- The {{Cổng ảo}} page reports Code 52: Windows blocks the com0com driver, usually because Secure Boot is on.
- The port exists only while the device is running. Some software reads the list of ports only when it starts, so run the device first.

## Remote access does not work

- Both machines need Internet access and the same version of FrameLab.
- FrameLab has to be open and sharing on the machine with the device.
- The code was used or has expired: create a new one.
- A company network may block it. Try another network, such as a phone hotspot, to find out.

## Send information to get help

1. Open the {{Thông tin}} page and click {{Sao chép thông tin máy}}.
2. In the {{Nhật ký}}, click {{Xuất chữ}} to save it to a file.
3. Look through it before sending: the log can contain data from your device.

# terms | Glossary

## Data

| Term | Meaning |
|---|---|
| Byte, hex | A byte is a number from 0 to 255. Hex writes it with two characters; the letter `A` is `41` |
| ASCII | The table that says which byte stands for which character |
| Frame | A run of bytes with a start and an end that holds exactly one message. See [[framing|Framing]] |
| Message | The meaningful part inside a frame. See [[messages|Messages and variables]] |
| Checksum, CRC | A number computed from the bytes before it, so that the receiver can detect damage |
| ACK, NAK | The answers "accepted" and "refused", usually the bytes `06` and `15` |

## COM ports

| Term | Meaning |
|---|---|
| Baud rate | The transmission speed. Both sides must use the same value |
| 9600 8N1 | 9600 baud, 8 data bits, no parity, 1 stop bit |
| Parity | One extra bit per byte to detect errors |
| DTR, RTS | Two signal pins that software can switch. Some devices only work while DTR is on |
| VID:PID | The vendor and product numbers of a USB device |

## Network

| Term | Meaning |
|---|---|
| TCP server, client | The side that waits for connections and the side that makes them |
| Port number | The number after the colon in an address, such as `9100` in `127.0.0.1:9100`. Not a COM port |
| Relay | A server that passes data on when two machines cannot connect directly |
| RFC 2217 | A standard for using a distant COM port over TCP. See [[remote|Remote]] |

# privacy | Data and security

## What FrameLab stores on this computer

| Place | Content |
|---|---|
| Project file | The devices, bridges and addresses you entered |
| `%APPDATA%\FrameLab` | The key of this machine, the trusted machines, the devices you share |
| Recordings | Every byte that went through, including sensitive data if the device sends any |

Do not copy the folder `%APPDATA%\FrameLab` to other people. Whoever has the key in it can pretend to be your machine.

## What FrameLab sends out

FrameLab has no accounts and sends no usage data. It uses the network only when you connect over TCP, pair, share a device, use a device on another machine, and when it checks for updates.

Checking for updates sends a request to GitHub, so GitHub sees your IP address. Nothing about your computer or projects is sent. You can turn it off on the {{Thông tin}} page.

With the {{Công cộng}} relay, servers of the iroh project help the two machines find each other. Those servers see the IP address and public key of the machine, but cannot read the data. To avoid them, set Relay to {{Riêng}} or {{Không dùng}}.

The interface is shown with Microsoft WebView2. That part is published by Microsoft and may contact their servers by itself. The full package (-full) carries its own copy, which automatic updates do not replace. When that copy is more than six months old, FrameLab reminds you to download the full package again.

## Projects from other people

A project is only configuration and contains no program. When it runs, however, it opens ports, connects to addresses and writes files as described in it. Only run projects from people you trust, and look at the {{Sơ đồ}} page before clicking {{Chạy tất cả}}.

## When you share a device

- Other machines see only the devices you add to the sharing list.
- Always compare the key before you click {{Cho phép}}. Ask the other person by phone or chat.
- Anyone with the {{điều khiển}} right can send any command to the device. If the machine can move, have someone stand next to it.
- Review {{Máy được tin}} from time to time and revoke machines that are no longer used.
