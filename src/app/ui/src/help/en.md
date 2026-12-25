# start | Getting started

FrameLab plays the part of a device, so you can write and test communication software without the real one. Your software connects to FrameLab over TCP or a COM port and gets answers as it would from the device.

## Try a sample device

1. Click {{Thêm thiết bị}} on the left and choose `Newland EM27`.
2. Click {{Chạy}} in the top right corner.
3. Connect your software to the TCP address shown in {{Địa chỉ lắng nghe}}. To use a COM port, see [[ports|Virtual COM ports and the driver]].
4. Send a command. The command, the answer and the state appear at once in the {{Nhật ký}} at the bottom of the window.

## Build your first device

This example builds a thermometer: the software sends `TEMP?` and the device answers `TEMP=23.5`. Each line ends with CR LF.

1. Click {{Thêm thiết bị}} and choose {{Thiết bị trống}}. The new device already listens on TCP and splits frames at CR LF (`0D 0A`), so the {{Kết nối}} tab needs no changes.
2. Open the {{Bản tin và biến}} tab, click {{Biến}}, then {{Thêm biến}}. Name it `temp` and give it the value `23.5`.
3. Click {{Thêm bản tin}} and name it `Ask`. Click {{Thêm trường}}, choose the type {{Hằng số}} and enter `54 45 4D 50 3F`. That is `TEMP?` written in hex.
4. Add a message `Answer` with two fields: {{Hằng số}} `54 45 4D 50 3D` (the text `TEMP=`), and {{Chuỗi}} with `$temp` as the value to send.
5. Open the {{Luồng}} tab, click the state box, then {{Thêm bước chuyển}}. Set {{Khi}} to {{Nhận bản tin}} `Ask`, then {{Thêm hành động}} {{Gửi bản tin}} `Answer`.
6. Click {{Chạy}} and let your software send `TEMP?`.
7. On the {{Điều khiển}} tab, change `temp` to another number. The next answer uses the new number.

## Parts of the window

| Part | What it is for |
|---|---|
| {{Sơ đồ}} | See which software, ports and devices are connected. Drag a wire to change a connection |
| {{Phát lại}} | Send recorded traffic again, or create a simulated device from a recording |
| {{Từ xa}} | Use a device plugged into another machine, or let another machine use yours |
| {{Cổng ảo}} | Install the driver and choose COM numbers |
| List of devices and bridges | A green lamp means running, an orange lamp means a fault is being injected on purpose |
| {{Nhật ký}} | Every byte received and sent, with the decoded message, or the reason when it was not understood |

> Press F1 on any page to open the help for that page.

# connection | Connection

The {{Kết nối}} tab of a device says how your software reaches it.

## Choose a connection type

| Type | When to use it |
|---|---|
| TCP server | Your software connects to the device. This is the usual case |
| TCP client | Your software waits and the device connects to it. FrameLab keeps trying until it gets through |
| {{Cổng COM ảo}} | The software can only open a COM port. No cable or USB adapter needed |
| {{Cổng COM có sẵn}} | The software runs on another computer or on a board, connected to this computer by cable |

Bridges also offer {{Thiết bị ở máy khác}} and COM ports over RFC 2217. See [[remote|Remote]].

## TCP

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
- Only one program can open a COM port. Close any other program that is using it first.
- Connecting two computers with RS-232 needs a null-modem (crossed) cable: TX on one side to RX on the other.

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

## Common values

| Character | Hex |
|---|---|
| STX, ETX | `02`, `03` |
| ACK, NAK | `06`, `15` |
| CR, LF | `0D`, `0A` |

## Start and end bytes

- Fill in {{Phần đầu khi gửi}} and {{Phần cuối khi gửi}} if the device answers with different start or end bytes than it receives.
- {{Số byte sau phần cuối}} is for a checksum that follows ETX. For example, enter `1` for one XOR byte after ETX.
- {{Byte thoát}} is for protocols that allow special bytes inside the data, for example `10` (DLE) or `7D`. If the next byte is XORed, also fill in {{XOR byte sau với}}, for example `20`.

## Length field

{{Vị trí trường độ dài}} counts from the first byte of the frame, starting at 0. The length of the whole frame is the value of the field plus {{Cộng thêm}}.

For example, in the frame `AA 03 11 22 33 CS` the field at position 1 has the value 3 and counts only the data. The whole frame is 6 bytes long, so {{Cộng thêm}} is `3`.

## Incomplete and oversized frames

- {{Bỏ khung dở sau (ms)}}: if the software sends half a message and goes silent, that part is dropped after this time.
- {{Độ dài tối đa (byte)}}: longer frames are dropped.
- {{Ngắt khi im lặng}} depends on the timing of Windows and the network. Use it only when the protocol offers nothing else, with 20 ms or more.

# messages | Messages and variables

A message describes the bytes inside a frame. One definition works both ways: it recognises the bytes your software sends and builds the bytes the device sends.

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

# flow | Flow

The flow is the "when this arrives, do that" part. A device is always in one state, and each state has a list of transitions. A simple device needs only one state.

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

# control | Control and faults

Use the {{Điều khiển}} tab while the device is running, for the things you would do by hand on a real device.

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

## Edit while running

Edits do not change the copy that is running. When you see {{Đã sửa, bản đang chạy chưa đổi}}, click {{Chạy lại}} to use the new version.

# log | Log, recording and replay

## Read the log

Each line has the time, the device, a kind and the content; bytes are shown both as hex and as text. {{nhận}} is data from the software to the device, {{gửi}} is the other direction.

- A line marked {{lạ}} is a frame that fits no message, with the reason. Look here first when a device does not answer.
- Filter by device or kind, or search for text and hex.
- {{Tạm dừng}} only freezes the view; the device keeps running.
- The log keeps the last 5000 lines. Record to a file if you need more.
- Drag the top edge of the log to change its height.

## Record traffic to a file

Enter a file name in {{Ghi lưu lượng ra file}} on the page of a device or bridge, for example `record-1.jsonl`. The file is placed next to the project. To record a real device, put a [[bridge|bridge]] between the software and the device and record there.

{{Xuất lưu lượng}} in the log creates the same kind of file, once you have filtered it down to one device.

## Create a simulated device from a recording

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

## Several programs sharing one device

Click {{Thêm phần mềm dùng chung}} for each extra program. Every program receives all data from the device.

- Baud rate, DTR and RTS follow the program at end a.
- Turn on {{Chỉ xem, không gửi được cho thiết bị}} for a program that only watches.
- When two programs send commands, both receive both answers. A program that does not expect unknown answers may get confused.

## Lost data

{{Bị mất}} counts bytes that arrived while nobody was connected at the other end. {{Không nhận được}} counts bytes dropped because the software read too slowly. FrameLab does not keep them to send later, just like a real cable.

# remote | Remote

The machine with the device shares it, and the other machine uses it as if it were plugged in locally. The two machines connect directly over the Internet or a local network, encrypted, with no ports to open on the router.

## The machine with the device

1. Open the {{Từ xa}} page and click {{Thêm thiết bị chia sẻ}}. Choose the COM port or TCP address of the device.
2. Click {{Bắt đầu chia sẻ}}.
3. Under {{Mời một máy}}, choose the devices, {{Quyền}} and {{Hết hạn sau}}, then click {{Tạo mã mời}}.
4. Send the code or its QR image over a channel you trust.
5. When a request comes in, compare the key of the other machine, then click {{Cho phép}}.

After reopening FrameLab you have to turn sharing on again. Closing FrameLab stops sharing.

## The machine that uses the device

1. Open the {{Từ xa}} page and paste the invite code, choose a QR image or scan it with the camera.
2. Click {{Ghép nối}} and wait for the person at the other machine to agree.
3. FrameLab creates a bridge with the settings of the device on the other side. Click {{Chạy}}.
4. Let your software open the COM port at end a.

The virtual COM port opens only while the other machine is connected, and closes when the network is lost, so the software sees the same error as when a cable is pulled. Old commands are not sent again when the network returns.

## Invite codes

- Each code works once only, including {{Không giới hạn}} ones. Another machine needs another code.
- A code alone is not enough: the person at the machine with the device has to agree.
- The code carries the baud rate, parity and port number of the device, but not its internal IP address.
- {{Thu hồi}} disconnects at once, and that machine cannot come back in.

## Who is in control

Only one machine controls a device at a time; the others watch. Click {{Xin quyền điều khiển}} to ask, and the person in control clicks {{Giao quyền cho {0}|PC-2}}.

## Work while the other machine is off

The machine with the device can set {{Gửi kèm bản giả lập}} to send the messages and flow of a device in its project. The receiving side gets a simulated device to use when the real one is not there.

## Direct and relay

The bridge page shows {{trực tiếp}} or {{qua relay}} and the delay. When the two networks do not allow a direct connection, the data goes through a relay server. The relay cannot read it.

- {{Công cộng}}: the relay of the iroh project, fine for trying things out.
- {{Riêng}}: a relay you run yourself, recommended for long-term use.
- {{Không dùng}}: connect only within the same LAN or VPN.

> Every command makes a round trip over the network. If your software reports timeouts, raise its timeout. For protocols like Modbus RTU, set {{Gom khung (ms)}} on the machine with the device.

## The other machine runs hub4com or ser2net

Choose the RFC 2217 connection type at end b of the bridge and enter the address of that machine. It has no encryption and no password, so use it only on a local network or VPN.

# ports | Virtual COM ports and the driver

Virtual COM ports need the usbip-win2 driver, an open source project signed by Microsoft. TCP and existing COM ports do not need it.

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

# project | Projects, tray and shortcuts

## Projects

A project is a `.json` file with all devices and bridges. It is plain text, so it works well with Git and comparison tools. Before you send a project to someone, remove addresses and data they should not see.

- {{{0} chỗ cần sửa|2}} in the top bar lists the problems in the configuration. Click one to go to the right page.
- A device with problems cannot run, but the other devices still can.
- The last 200 steps can be undone.

## Running in the background

- {{Đóng cửa sổ thì chạy tiếp ở khay}}: the X button hides FrameLab in the tray next to the clock and the devices keep running. Click the icon to open it again; right-click to quit.
- {{Chạy project này khi mở máy}}: when you sign in to Windows, FrameLab opens hidden and runs everything in the project that is open now. Save the project first. Only one project can be set this way.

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

The interface is shown with Microsoft WebView2. That part is published by Microsoft and may contact their servers by itself.

## When you share a device

- Other machines see only the devices you add to the sharing list.
- Always compare the key before you click {{Cho phép}}. Ask the other person by phone or chat.
- Anyone with the {{điều khiển}} right can send any command to the device. If the machine can move, have someone stand next to it.
- Review {{Máy được tin}} from time to time and revoke machines that are no longer used.
