// Đóng gói bản thử, dùng được ở cả máy có thiết bị lẫn máy nhận:  node package/make.mjs
// Kết quả: C:\temp_build\usb-share-package\usb-share-test.zip
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const out = "C:\\temp_build\\usb-share-package";
const dir = join(out, "usb-share-test");
const tag = "https://github.com/dorssel/usbipd-win/releases/download/v5.3.0/usbipd-win_5.3.0_x64.msi";
const sha256 = "1c984914aec944de19b64eff232421439629699f8138e3ddc29301175bc6d938";

// crt-static: máy kia không cần cài thêm Visual C++. Đường dẫn của máy này không nằm trong exe.
const flags = ["-Ctarget-feature=+crt-static", `--remap-path-prefix=${homedir()}=home`, `--remap-path-prefix=${dirname(here)}=usb-share`];
execFileSync("cargo", ["build", "--release", "--locked", "--target-dir", join(out, "target")], { cwd: dirname(here), stdio: "inherit", env: { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f") } });

const get = async (url) => {
  const r = await fetch(url);
  if (!r.ok) throw new Error(`${url}: ${r.status}`);
  return Buffer.from(await r.arrayBuffer());
};
// Cùng bộ cài mà FrameLab gửi kèm, xem src/release/make.mjs.
const receiver = "USBip-0.9.8.1-x64.exe";
const [msi, copying, usbip] = await Promise.all([
  get(tag),
  get("https://raw.githubusercontent.com/dorssel/usbipd-win/v5.3.0/COPYING.md"),
  get(`https://github.com/vadimgrn/usbip-win2/releases/download/v.0.9.8.1/${receiver}`),
]);
const check = (name, bytes, want) => {
  if (createHash("sha256").update(bytes).digest("hex") !== want) throw new Error(`${name} tải về không đúng bản gốc`);
};
check("usbipd-win", msi, sha256);
check("usbip-win2", usbip, "38cad6d4432b52d5bb9409d9ad03b72fdffc4ada4cd3a48fbeca1a2752a8518a");

rmSync(dir, { recursive: true, force: true });
mkdirSync(dir, { recursive: true });
writeFileSync(join(dir, "usbipd-win_5.3.0_x64.msi"), msi);
writeFileSync(join(dir, "usbipd-win-COPYING.md"), copying);
writeFileSync(join(dir, receiver), usbip);
cpSync(join(here, "../../../release/usbip-win2-LICENSE.txt"), join(dir, "usbip-win2-LICENSE.txt"));
cpSync(join(out, "target", "release", "usb-share.exe"), join(dir, "usb-share.exe"));
const crlf = (f) => readFileSync(join(here, f), "utf8").replace(/\r?\n/g, "\r\n");
for (const f of ["1-do-webcam.cmd", "2-chia-se.cmd", "3-don-dep.cmd", "may-nhan.cmd"]) writeFileSync(join(dir, f), crlf(f));
// PowerShell 5.1 và Notepad cần BOM để đọc đúng tiếng Việt.
for (const f of ["chia-se.ps1", "may-nhan.ps1", "HUONG-DAN.txt"]) writeFileSync(join(dir, f), "\ufeff" + crlf(f));
rmSync(join(out, "usb-share-test.zip"), { force: true });
execFileSync(join(process.env.SystemRoot, "System32", "tar.exe"), ["-a", "-cf", join(out, "usb-share-test.zip"), "-C", out, "usb-share-test"], { stdio: "inherit" });
console.log(join(out, "usb-share-test.zip"));
