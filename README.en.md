# FrameLab

[Tiếng Việt](README.md) | **English** | [简体中文](README.zh-CN.md)

FrameLab simulates devices over TCP and COM ports on Windows, so you can write and test communication software without the real device.

![The FrameLab topology page: your software, a simulated thermometer and a bridge to a real COM port](src/app/ui/src/help/img/en-window.webp)

## What it does

- **Simulates a device** from its protocol manual: define frames, messages and the flow in the interface, without writing code.
- **Plugins store** with ready-made devices, sorted by manufacturer. [Add your own](plugins/README.en.md).
- **Virtual COM ports** that software opens like real ones, or TCP server and client.
- **Bridges** between your software and a real device, to watch, record and share it among several programs.
- **Creates a simulated device from a recording** of the real one, or replays it byte for byte.
- **Injects faults on purpose**: no answer, wrong checksum, data in small pieces, a pulled cable.
- **Uses devices on other machines** over encrypted P2P connections, or RFC 2217. Whole USB devices work too, when [usbipd-win](https://github.com/dorssel/usbipd-win) is installed on the machine that has them.
- Interface in Vietnamese, English and Chinese, light and dark themes, illustrated help inside the application.

![The flow of a simulated thermometer](src/app/ui/src/help/img/en-flow.webp)

## Install

Download from the [Releases page](https://github.com/cybergame88/framelab/releases/latest), unpack and run `framelab-app.exe`:

| Package | Use it when |
|---|---|
| `FrameLab-<version>-x64-full.zip` | Any 64-bit Windows 10 or 11 computer. Nothing else to download |
| `FrameLab-<version>-x64.zip` | WebView2 is already installed. This package is much smaller |

The files have no Windows code signature yet, so the first start may show "Windows protected your PC". Click **More info**, then **Run anyway**.

Virtual COM ports need the usbip-win2 driver, which is included and installed from the **Virtual ports** page. The driver needs Windows 10 1903 or later; older Windows 10, such as LTSB 2016, uses com0com for virtual COM ports and usbip-win (experimental) for USB devices of other machines, both included in the package. TCP and existing COM ports do not need it.

## Try it in a minute

1. Click **Add device**, choose **Plugins…**, add `EM27 scanner`, then **Run**.
2. Connect your software to the TCP address of the device and send a command.
3. Watch every byte in the **Log**. Press **F1** for help on the page you are viewing.

## Documentation

| Document | Contents |
|---|---|
| Help inside the application | How to use every feature, with pictures and examples |
| [Project format](docs/en/PROJECT-FORMAT.md) | The project `.json` file and the traffic recording file |
| [Architecture](docs/en/ARCHITECTURE.md) | The parts of the source code and how they work together |
| [Contributing](docs/en/CONTRIBUTING.md) | Build, test, release |
| [Security](docs/en/SECURITY.md) | The trust model and how to report a vulnerability |
| [Changelog](docs/en/CHANGELOG.md) | Changes in each version |
| [Plan](docs/PLAN.md), [checklist](docs/CHECKLIST.md) | Design decisions and progress, in Vietnamese |

## License

Copyright 2026 [Manh Nguyen](https://github.com/cybergame88)

Apache-2.0, see [LICENSE](LICENSE). Release packages include the licenses of other components in `THIRD-PARTY-NOTICES.txt` and `driver/LICENSE.txt`. usbip-win in `driver-old` (GPL-3.0) and com0com in `driver-com0com` (GPL-2.0) are separate programs, included with their source code.
