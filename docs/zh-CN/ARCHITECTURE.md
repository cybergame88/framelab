# 架构

[Tiếng Việt](../ARCHITECTURE.md) | [English](../en/ARCHITECTURE.md) | **简体中文**

引擎完全使用 Rust 编写。界面只编辑项目文件并显示状态。

```mermaid
flowchart TB
  SW["被测软件"] -- "TCP" --> IO
  SW -- "COM" --> DRV["usbser.sys + usbip-win2"] -- "USB/IP, 127.0.0.1" --> IO
  IO["framelab-io<br/>TCP、串口、虚拟串口、桥接、P2P"] <--> CORE["framelab-core<br/>分帧、报文、流程、故障"]
  APP["应用程序<br/>Tauri 2 + React Flow"] --> IO
  CLI["framelab-cli"] --> IO
  AGENT["framelab-agent"] --> IO
  IO <-. "基于 iroh 的加密 P2P" .-> REMOTE["其他机器上的 FrameLab"]
```

在早于 Windows 10 1903 的系统上，如果已安装 com0com，上图的驱动部分由一对 com0com 端口代替：FrameLab 打开 `FL…` 端，软件打开带串口号的一端（`com0com.rs`）。

## 组成部分

| `src` 中的文件夹 | 作用 |
|---|---|
| `crates/framelab-core` | 读取并检查项目、分帧、报文编解码、状态机、故障注入。不进行 I/O |
| `crates/framelab-io` | TCP、串口、虚拟串口、桥接、录制与回放、根据录制学习、RFC 2217、远程连接、自动更新 |
| `crates/framelab-cli` | `framelab` 程序：无界面运行项目 |
| `crates/framelab-agent` | 无界面共享设备 |
| `app/src-tauri` | 界面与引擎之间的命令、系统托盘、具有管理员权限的进程 |
| `app/ui` | React 和 TypeScript 界面、帮助、真实应用测试（`e2e`） |
| `examples` | 示例项目，用于测试并随安装包提供 |
| `../plugins` | 按厂商分类的设备库，应用直接从 `main` 分支读取 |
| `release` | 打包、签名、发布说明 |

## 一条命令的路径

1. `framelab-io` 从 TCP 或串口接收字节，并带有连接编号。
2. 分帧器把字节组成帧，或报告多余的部分。
3. 将帧与流程正在等待的报文进行比较。不匹配时，把原因写入日志。
4. 状态机选择第一个事件和条件都符合的转换，然后执行其动作。
5. 生成回复报文，计算长度和校验和，加上帧头帧尾，经过故障注入后发送。

## 重要决策

- **引擎从外部获得时间。** 因此定时器测试无需真正等待，结果可重复。
- **日志不会阻塞设备。** 日志经过有界队列；界面较慢时会丢弃部分日志行，但设备不会停止回复。
- **虚拟串口是一个模拟的 USB CDC-ACM 设备。** Windows 使用自带的 `usbser.sys` 驱动，因此不需要成对端口。软件设置的波特率、DTR 和 RTS 直接到达 FrameLab。
- **断网时虚拟串口会关闭。** 软件看到的错误与拔掉线缆相同，旧命令不会重发。
- **同一时间只有一台机器控制。** 其他机器只能查看，直到获得控制权。

详细理由和放弃的方案见[计划](../PLAN.md)（越南语）。
