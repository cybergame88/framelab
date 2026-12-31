# Changelog

[Tiếng Việt](../../CHANGELOG.md) | **English** | [简体中文](../zh-CN/CHANGELOG.md)

## 0.9.0 (2026-12-31)

- Security: keyboards, mice, disks, network and Bluetooth adapters on another machine are blocked before Windows can use them, until you agree. Each device is asked about only once; barcode scanners that act as keyboards are asked about too. FrameLab also warns before you plug in a USB device from another machine for the first time.
- Security: when USB devices are shared, FrameLab blocks usbipd-win's port 3240 with its own firewall rule and checks it every time. Windows may ask for administrator rights once more after this update. While it is blocked, WSL cannot use usbipd-win; the block is removed when every device has been returned to Windows.
- FrameLab tells you when the Windows firewall is off, and reminds you when sharing has stopped but a USB device has not been returned to Windows.
- Security: machines that are not paired can hold only a few connections and little memory. Each TCP device accepts at most 64 connections at a time, and long frames arriving byte by byte no longer slow the computer down.
- Security: projects cannot record to network paths, and a COM port name cannot be a path. When a recording file is outside the project folder, the application asks once before writing.
- A reminder to download the full package again when its bundled WebView2 is more than six months old.

## 0.8.1 (2026-12-31)

- Security: projects, plugins and settings received from another machine are refused when a time or length is too large, with the place of the mistake, instead of freezing or closing FrameLab. The limits are 30 days and 1 MiB.
- Security: FrameLab programs load Windows libraries only from the system folder, and the part that runs as administrator no longer relies on environment variables to find programs.
- Security: control characters are removed from names and messages received from other machines before they are shown or logged.
- Security: releases are signed in a separate step, apart from the build.

## 0.8.0 (2026-12-31)

- Fixed code: set a code and a password so that the machines you share with can connect at any time, without anyone approving. Off by default; the password needs at least 10 characters, and revoking a machine also turns the code off. Both machines need FrameLab 0.8.0.
- “Always available” on the Remote page: open FrameLab at sign-in to Windows and resume sharing the same devices. FrameLab only runs after someone signs in, and the computer must not go to sleep.
- A warning when the network stays slow for several seconds, on the bridge page, in the topology, in the log and for USB devices.
- Security: permission is tied to the exact COM port, TCP address or USB device that was allowed. If the name moves to another device, FrameLab blocks it and asks again. After updating, each paired machine has to be allowed once more; no new invitation is needed.

## 0.7.3 (2026-12-30)

- Windows 10 older than 1903, such as LTSB 2016: com0com 3.0.0.0 is included in the package and installed with one button on the Virtual ports page. Nothing has to be downloaded.
- On those computers virtual COM ports use com0com, and the older usbip-win driver only handles USB devices of other machines. Until now, installing usbip-win made FrameLab ignore com0com. If you created ports with usbip-win, create them again after installing com0com; the COM numbers may change.
- Nothing changes on Windows 10 1903 or later, which still uses usbip-win2.

## 0.7.2 (2026-12-30)

- Experimental: Windows 10 older than 1903, such as LTSB 2016, can use USB devices of other machines and virtual COM ports with the included usbip-win 0.3.6 driver. Install and remove it on the Virtual ports page. Blue screens have been reported with this driver, so back up the computer and read the help first. Newer Windows still uses usbip-win2.
- Fixed: a computer without the driver, or with Windows that is too old, no longer claims the other machine's USB device every second only to report an error.
- The Remote page tells you when latency is high, because a USB drive may then take several minutes to open.

## 0.7.1 (2026-12-30)

- USB devices and COM ports show the name the device itself reports, with its maker, instead of a generic name such as "USB Serial Device". Bluetooth COM ports show the name of the Bluetooth device. USB-to-serial adapters usually report only the name of their chip.
- The "Find by unplugging" button: unplug the device and plug it back in, and FrameLab selects the device or COM port that was just plugged in.
- The selected COM port shows its full name, VID:PID, serial number and driver. Two USB devices with the same name are told apart by the USB port they are plugged into.

## 0.7.0 (2026-12-29)

- The Remote page can share whole USB devices such as tokens, printers and scanners: the device appears in Windows on the other machine and works with the manufacturer's software. Pairing, approval and revoking work as before. One machine holds the device at a time and others can ask for it; it plugs itself back in after a network loss or when FrameLab is reopened.
- The machine with the USB device needs usbipd-win, which you install yourself (Windows 10 1809 or later); the machine using it needs the driver from the Virtual ports page (Windows 10 1903 or later). Both machines need FrameLab 0.7.0. If VirtualBox is installed, read the warning in the application first.
- framelab-agent has a usb command that lists USB devices, and can share them.

## 0.6.0 (2026-12-28)

- New in the Plugins store: two RTscan scanners (RT830C, RT236), two EXSYS managed USB hubs (EX-1594HMS-PL, EX-1596HMVS-PL) and the Comestero RM5 HD coin acceptor (ccTalk). Device names no longer end in "(test)"; the Plugins page has one general note instead. FrameLab 0.4.3 and later show them right away, without an update.
- Windows older than Windows 10 1903 (such as LTSB 2016): if com0com is installed, FrameLab uses it to create, renumber and delete virtual COM ports. usbip-win2 is still used wherever it runs. The Virtual ports page explains how to install com0com, shows the state of Secure Boot and lists what to consider first.

## 0.5.0 (2026-12-28)

- Modbus RTU, TCP and ASCII register table: enter or paste the table from a manual, and FrameLab answers reads and writes and reports errors by itself. Includes a help page and the sample project `modbus.json`.
- Removed the "Decimals" box from integer and BCD fields; using it made the project fail to run.
- Four more sample devices in the Plugins store: Mettler Toledo MT-SICS balance, PJLink projector, u-blox M8 GPS (NMEA) and PZEM-004T energy meter (Modbus RTU). FrameLab 0.4.3 and later show them right away, without an update.

## 0.4.4 (2026-12-28)

- Fixed: self-update failed to unpack (os error 2) on Windows older than Windows 10 1803. Computers with this error need to download the new version by hand once.

## 0.4.3 (2026-12-28)

- Plugins store: ready-made simulated devices sorted by manufacturer, read from GitHub, with a copy in the package for computers without a network. The sample scanner and scale moved here from the Add device menu.
- On Windows older than Windows 10 1903, the Virtual ports page says that the driver is not supported and suggests alternatives, instead of reporting that the installer stopped with code 1.

## 0.4.2 (2026-12-28)

- The About page shows the author and the source code address, with buttons to open GitHub and to report a problem.

## 0.4.1 (2026-12-25)

- More detailed help inside the application, with numbered screenshots, connection diagrams, byte strips and example dialogues.
- New glossary, common flow patterns, and a PowerShell snippet for testing without your own software.
- RFC 2217 connections explained in detail.
- Project documentation in Vietnamese, English and Chinese.

## 0.4.0 (2026-12-25)

The first version released on GitHub.

- Tells you about new versions and updates with one click. The signature of the update is checked.
- Full help inside the application; press F1 for the page you are on.
- Each feature has its own frame, notifications are coloured by kind, and the baud rate is chosen from a list.
- Fixed: the Virtual ports page showed an error on computers that never had a USB device.
- Fixed: turning sharing off and right back on could be refused, or make earlier invite codes useless.

## Before 0.4.0

Trial versions that were not released publicly: the simulation engine, TCP, real and virtual COM ports, the flow editor, bridges, recording and replay, fault injection, remote access, QR codes, COM number management, running in the tray.
