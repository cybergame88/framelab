# Plugins store

[Tiếng Việt](README.md) | **English** | [简体中文](README.zh-CN.md)

Ready-made simulated devices, one folder per manufacturer. The **Plugins** page of FrameLab reads this store straight from the `main` branch, so new devices reach users within minutes, without a new release.

Every device in the store is only for testing software and is not a product of the manufacturer. The description says whether it was compared with a real device or only follows documents, so names do not need the word "test".

```
plugins/
  index.json
  newland/em27/plugin.json
  newland/em27/device.json
```

## Add a device

1. Build and try the device in FrameLab, then save it as a project with only that device.
2. Create the folder `<manufacturer>/<device>`, using only lower-case letters, digits and hyphens. If the manufacturer exists, use its folder.
3. Copy the project there and name it `device.json`.
4. Write `plugin.json` as shown below.
5. Run `node plugins/index.mjs`. It checks every plugin and rewrites `index.json`.
6. Send a pull request. GitHub Actions checks the list and loads the device with the real engine.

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

| Key | Meaning |
|---|---|
| `name`, `kind`, `description` | By language. `en` is required; please add `vi` and `zh` if you can |
| `manufacturer` | Name of the manufacturer, the same throughout its folder |
| `model`, `connection` | Optional: the model and how the real device connects |
| `usb` | Optional: the `VID:PID` list of the real device in capitals, such as `["1EAB:1D06"]`. FrameLab uses it to suggest the model when the device is plugged in. Only list ids read from a real device |
| `version` | Increase it whenever the device changes |
| `needs` | Optional: the oldest FrameLab version that can read `device.json` |
| `texts` | Optional: translations of text found in `device.json`, such as names of the device, states and buttons |

## Try it before sending

```powershell
$env:FRAMELAB_PLUGINS = "C:\path\to\framelab\plugins"
.\framelab-app.exe
```

The variable also accepts an `https://` address, so a company can use its own store.

## Manuals of the sample devices

| Device | Manual used |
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

## Rules

- Say in the description whether the device was compared with a real one or only follows the manual.
- Remove serial numbers, addresses, customer names and any other private data.
- Do not copy the text of manuals or logos. A manufacturer's name only tells which device is simulated and does not imply endorsement.
- When a device is added, FrameLab always changes its connection to TCP on `127.0.0.1` and removes file recording.
- Contributions are released under the Apache-2.0 license of the project.
