# Plugins store

[Tiếng Việt](README.md) | **English** | [简体中文](README.zh-CN.md)

Ready-made simulated devices, one folder per manufacturer. The **Plugins** page of FrameLab reads this store straight from the `main` branch, so new devices reach users within minutes, without a new release.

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
| `version` | Increase it whenever the device changes |
| `needs` | Optional: the oldest FrameLab version that can read `device.json` |
| `texts` | Optional: translations of text found in `device.json`, such as names of the device, states and buttons |

## Try it before sending

```powershell
$env:FRAMELAB_PLUGINS = "C:\path\to\framelab\plugins"
.\framelab-app.exe
```

The variable also accepts an `https://` address, so a company can use its own store.

## Rules

- Say in the description whether the device was compared with a real one or only follows the manual.
- Remove serial numbers, addresses, customer names and any other private data.
- Do not copy the text of manuals or logos. A manufacturer's name only tells which device is simulated and does not imply endorsement.
- When a device is added, FrameLab always changes its connection to TCP on `127.0.0.1` and removes file recording.
- Contributions are released under the Apache-2.0 license of the project.
