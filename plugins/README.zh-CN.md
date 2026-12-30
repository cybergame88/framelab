# Plugins 设备库

[Tiếng Việt](README.md) | [English](README.en.md) | **简体中文**

现成的模拟设备，每个厂商一个文件夹。FrameLab 的 **Plugins** 页直接从 `main` 分支读取此库，因此新设备几分钟内即可到达用户，无需发布新版本。

库中的所有设备仅用于测试软件，并非厂商产品。描述中会说明设备是否已与真实设备核对，或仅依据资料制作，因此名称无需加“测试”二字。

```
plugins/
  index.json
  newland/em27/plugin.json
  newland/em27/device.json
```

## 添加设备

1. 在 FrameLab 中制作并试运行设备，然后保存为只包含该设备的项目。
2. 创建文件夹 `<厂商>/<设备>`，只使用小写字母、数字和连字符。如厂商已存在，请使用其文件夹。
3. 将项目复制到该处，命名为 `device.json`。
4. 按下面的示例编写 `plugin.json`。
5. 运行 `node plugins/index.mjs`。它会检查所有插件并重写 `index.json`。
6. 提交 pull request。GitHub Actions 会检查目录，并用真实引擎加载设备。

## plugin.json

```json
{
  "name": { "vi": "Cân bàn", "en": "Bench scale", "zh": "台秤" },
  "manufacturer": "ACME",
  "model": "X-100",
  "version": "1.0.0",
  "author": "Your name",
  "kind": { "vi": "Cân", "en": "Scale", "zh": "秤" },
  "description": { "vi": "…", "en": "…", "zh": "…" },
  "connection": "RS-232, 9600 8N1",
  "needs": "0.4.3",
  "texts": { "Chờ": { "en": "Idle", "zh": "等待" } }
}
```

| 键 | 含义 |
|---|---|
| `name`、`kind`、`description` | 按语言填写。必须有 `en`，最好同时提供 `vi` 和 `zh` |
| `manufacturer` | 厂商名称，同一厂商文件夹内保持一致 |
| `model`、`connection` | 可选：型号以及真实设备的连接方式 |
| `usb` | 可选：真实设备的 `VID:PID` 列表，使用大写，例如 `["1EAB:1D06"]`。插入设备时，FrameLab 用它提示型号。只填写从真实设备读取的编号 |
| `version` | 每次修改设备时递增 |
| `needs` | 可选：能读取 `device.json` 的最低 FrameLab 版本 |
| `texts` | 可选：`device.json` 中文字的翻译，如设备、状态和按钮的名称 |

## 提交前测试

```powershell
$env:FRAMELAB_PLUGINS = "C:\path\to\framelab\plugins"
.\framelab-app.exe
```

该变量也接受 `https://` 地址，公司可使用自己的设备库。

## 示例设备的资料

| 设备 | 所用资料 |
|---|---|
| [mettler-toledo/mt-sics](mettler-toledo/mt-sics) | [MT-SICS AX/MX/UMX](https://www.mt.com/dam/P5/labtec/phased-out/1-documents/ax-mx-umx-sics-ba-11780417.pdf) |
| [jbmia/pjlink](jbmia/pjlink) | [PJLink Class 1, 1.04](https://pjlink.jbmia.or.jp/english/data/5-1_PJLink_eng_20131210.pdf) |
| [u-blox/m8](u-blox/m8) | [UBX-13003221](https://cdn.sparkfun.com/assets/0/9/4/3/5/u-blox8-M8_ReceiverDescrProtSpec__UBX-13003221__Public.pdf) |
| [comestero/rm5-hd](comestero/rm5-hd) | [RM5 HD Operating manual](https://www.libertygames.co.uk/blog/wp-content/uploads/2017/06/rm5-hd-tech-manual.pdf), [ccTalk 4.7](https://web.archive.org/web/20171016101730/http://www.cranepi.com/en/files/download/1249) |
| [exsys/ex-1594hms-pl](exsys/ex-1594hms-pl) | [EX-1594HMS](https://media.distrelec.com/Web/Downloads/_m/an/EX-1594HMS_mul_man.pdf), [pycusb](https://github.com/ajfite/pycusb) |
| [exsys/ex-1596hmvs-pl](exsys/ex-1596hmvs-pl) | [EX-1596HMVS-PL](https://www.exsys.ch/en/managed-6-port-usb-2.0-hub-board-with-15kv-esd-surge-protection-EX-1596HMVS-PL), [pycusb](https://github.com/ajfite/pycusb) |
| [peacefair/pzem-004t](peacefair/pzem-004t) | [PZEM-004T V3.0](https://narodmon.com/img/sens/PZEM-004Tv3.pdf) |
| [rtscan/rt830c](rtscan/rt830c) | [Programming Command Guide 1.3](https://asset.conrad.com/media10/add/160267/c1/-/en/002568438ML01/navodila-za-uporabo-2568438-quio-qu-r-870-nfc-citalnik-kartic.pdf) |
| [rtscan/rt236](rtscan/rt236) | [RT204–RT230H Programming Command Manual](https://www.rtscan.net/wp-content/uploads/2021/03/RTscan_Serial_Programming_Command_Manual.pdf) |

## 规则

- 在描述中说明设备是与真实设备核对过，还是仅按手册制作。
- 删除序列号、地址、客户名称等所有私有数据。
- 请勿照抄手册文字或徽标。厂商名称仅用于说明所模拟的设备，不代表厂商认可。
- 添加设备时，FrameLab 总会将连接改为 `127.0.0.1` 上的 TCP，并去除文件录制。
- 贡献内容按本项目的 Apache-2.0 许可证发布。
