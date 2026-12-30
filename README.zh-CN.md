# FrameLab

[Tiếng Việt](README.md) | [English](README.en.md) | **简体中文**

FrameLab 在 Windows 上通过 TCP 和串口模拟设备，让您在没有真实设备时也能编写和测试通信软件。

![FrameLab 拓扑页：您的软件、模拟温度计以及连接真实串口的桥接](src/app/ui/src/help/img/zh-window.webp)

## 功能

- **模拟设备**：根据协议手册在界面中定义分帧、报文和流程，无需编写代码。
- **Plugins 设备库**：现成设备，按厂商分类。[添加您的设备](plugins/README.zh-CN.md)。
- **虚拟串口**：软件可像打开真实串口一样打开；也支持 TCP server 和 client。
- **桥接**：放在软件与真实设备之间，用于查看、录制，并让多个软件共用设备。
- **根据录制创建模拟设备**，或逐字节原样回放。
- **有意制造故障**：不回复、校验和错误、数据分段到达、拔线。
- **使用其他机器上的设备**：通过加密的 P2P 连接或 RFC 2217。拥有设备的机器安装 [usbipd-win](https://github.com/dorssel/usbipd-win) 后，也可使用整个 USB 设备。
- 界面支持越南语、英语和中文，浅色与深色主题，应用内提供图文帮助。

![模拟温度计的流程](src/app/ui/src/help/img/zh-flow.webp)

## 安装

从 [Releases 页面](https://github.com/cybergame88/framelab/releases/latest)下载，解压后运行 `framelab-app.exe`：

| 安装包 | 适用情况 |
|---|---|
| `FrameLab-<版本>-x64-full.zip` | 任何 64 位 Windows 10 或 11 电脑，无需再下载任何内容 |
| `FrameLab-<版本>-x64.zip` | 电脑已有 WebView2。此安装包小得多 |

文件尚未进行 Windows 代码签名，首次启动时可能显示“Windows 已保护你的电脑”。请点击**更多信息**，再点击**仍要运行**。

虚拟串口需要 usbip-win2 驱动，安装包中已附带，可在**虚拟串口**页安装。该驱动需要 Windows 10 1903 或更高版本；更旧的 Windows 10（如 LTSB 2016）使用 com0com 提供虚拟串口，使用 usbip-win（实验性）接入其他机器的 USB 设备，两者均随包附带。TCP 和已有串口不需要驱动。

## 一分钟试用

1. 点击**添加设备**，选择 **Plugins…**，添加`EM27 扫码器`，然后点击**运行**。
2. 让您的软件连接到设备的 TCP 地址并发送命令。
3. 在**日志**中查看每个字节。按 **F1** 打开当前页面的帮助。

## 文档

| 文档 | 内容 |
|---|---|
| 应用内帮助 | 所有功能的使用方法，含图片和示例 |
| [项目格式](docs/zh-CN/PROJECT-FORMAT.md) | 项目 `.json` 文件和流量录制文件 |
| [架构](docs/zh-CN/ARCHITECTURE.md) | 源代码的各部分及其协作方式 |
| [参与贡献](docs/zh-CN/CONTRIBUTING.md) | 构建、测试、发布 |
| [安全](docs/zh-CN/SECURITY.md) | 信任模型以及如何报告漏洞 |
| [更新日志](docs/zh-CN/CHANGELOG.md) | 各版本的变化 |
| [计划](docs/PLAN.md)、[检查清单](docs/CHECKLIST.md) | 设计决策和进度，仅越南语 |

## 许可证

Copyright 2026 [Manh Nguyen](https://github.com/cybergame88)

Apache-2.0，见 [LICENSE](LICENSE)。发布包在 `THIRD-PARTY-NOTICES.txt` 和 `driver/LICENSE.txt` 中附有其他组件的许可证。`driver-old` 中的 usbip-win（GPL-3.0）和 `driver-com0com` 中的 com0com（GPL-2.0）是独立程序，均附带源代码。
