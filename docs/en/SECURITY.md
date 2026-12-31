# Security

[Tiếng Việt](../../SECURITY.md) | **English** | [简体中文](../zh-CN/SECURITY.md)

## Report a vulnerability

Use **Security → Report a vulnerability** in the GitHub repository to report privately. Please do not open a public issue for a vulnerability that has not been fixed. Include the FrameLab version, the steps to reproduce it, and what an attacker could do.

Only the latest version receives security fixes.

## Trust model

| Part | How it is protected |
|---|---|
| TCP server, TCP client, RFC 2217 | **No encryption and no password.** Listens only on `127.0.0.1` by default. Open it only to networks you trust |
| Devices on other machines | End-to-end encryption over QUIC. A machine is identified by its private key, needs a single-use invite code, and must be allowed by the person at the machine with the device |
| Fixed code (off by default) | A machine with the code and the password gets in without anyone approving. The password has at least 10 characters, is sent only inside the encrypted connection to the key of that machine, and is stored as an Argon2id hash. After 5 wrong tries, only one try per minute is accepted. Revoking a machine also turns the code off |
| Relay | Only passes on encrypted data. Sees the IP addresses and public keys of both machines |
| Self-update | The update information has an ed25519 signature and the package is checked against its SHA-256. If either is wrong, nothing is installed |
| Plugins | Configuration only, no code to run. Downloaded over HTTPS from this repository and checked against the SHA-256 in the list. Cannot choose a network address or write files |
| Virtual COM ports | USB/IP runs over `127.0.0.1`. Software on the same computer may connect to it |
| Shared USB devices | Other machines must pair and be approved. usbipd-win opens port 3240 to the local network without asking; FrameLab closes it in the firewall when you allow sharing. Programs on the same computer can still connect |
| Installing the driver, changing or deleting COM numbers | Windows asks for administrator rights each time. FrameLab only touches ports it created |

## Sensitive data

- `%APPDATA%\FrameLab` holds the private key of the computer and the list of trusted machines. Do not copy it to anyone.
- Traffic recordings and logs contain every byte that passed. Review them before you send them.
- Project files may contain network addresses and sample data.
- FrameLab sends no usage data. It only asks GitHub about new versions, which can be turned off on the About page, and for the list when you open the Plugins page.
