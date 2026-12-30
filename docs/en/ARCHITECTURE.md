# Architecture

[Tiếng Việt](../ARCHITECTURE.md) | **English** | [简体中文](../zh-CN/ARCHITECTURE.md)

The engine is written entirely in Rust. The interface only edits the project file and shows the state.

```mermaid
flowchart TB
  SW["Software under test"] -- "TCP" --> IO
  SW -- "COM" --> DRV["usbser.sys + usbip-win2"] -- "USB/IP, 127.0.0.1" --> IO
  IO["framelab-io<br/>TCP, serial, virtual COM, bridges, P2P"] <--> CORE["framelab-core<br/>frames, messages, flow, faults"]
  APP["Application<br/>Tauri 2 + React Flow"] --> IO
  CLI["framelab-cli"] --> IO
  AGENT["framelab-agent"] --> IO
  IO <-. "P2P over iroh, encrypted" .-> REMOTE["FrameLab on another machine"]
```

On Windows older than 10 1903, the driver part above is replaced by a pair of com0com ports (its installer is in the package): FrameLab opens the `FL…` end, the software opens the end with the COM number (`com0com.rs`).

## Parts

| Folder in `src` | Purpose |
|---|---|
| `crates/framelab-core` | Reads and checks projects, splits frames, encodes and decodes messages, runs the state machine, injects faults. No I/O |
| `crates/framelab-io` | TCP, COM ports, virtual COM ports, bridges, recording and replay, learning from recordings, RFC 2217, remote access, self-update |
| `crates/framelab-cli` | The `framelab` program: runs projects without the interface |
| `crates/framelab-agent` | Shares devices without the interface |
| `app/src-tauri` | Commands between the interface and the engine, system tray, the process with administrator rights |
| `app/ui` | The React and TypeScript interface, the help, tests on the real application (`e2e`) |
| `examples` | Sample projects, used by the tests and included in the package |
| `../plugins` | The device store by manufacturer, read by the application straight from the `main` branch |
| `release` | Packaging, signing, release notes |

## The path of a command

1. `framelab-io` receives bytes from TCP or a COM port, with the number of the connection.
2. The frame splitter collects bytes into frames, or reports what is left over.
3. The frame is compared with the messages the flow is waiting for. If none matches, the reason goes to the log.
4. The state machine picks the first transition whose event and conditions match, then runs its actions.
5. The answer is built, its length and checksum are computed, it is framed, passes through fault injection and is sent.

## Notable decisions

- **The engine is given the time from outside.** Timer tests do not have to wait, and their results are repeatable.
- **Logging never blocks a device.** The log goes through a bounded queue; a slow interface loses log lines, but the device keeps answering.
- **A virtual COM port is a simulated USB CDC-ACM device.** Windows uses its own `usbser.sys` driver, so no port pairs are needed. The baud rate, DTR and RTS set by the software reach FrameLab directly.
- **When the network is lost, the virtual COM port closes.** The software sees the same error as when a cable is pulled, and old commands are not sent again.
- **One machine controls at a time.** Others only view until they are given control.

Detailed reasons and rejected alternatives are in the [plan](../PLAN.md), in Vietnamese.
