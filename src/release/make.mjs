// Đóng gói để chép sang máy khác:  node src/release/make.mjs
// Kết quả trong C:\temp_build\framelab-release:
//   FrameLab-<phiên bản>-x64-full.zip   kèm WebView2, chạy ngay trên mọi máy Windows 10/11
//   FrameLab-<phiên bản>-x64.zip        gói nhẹ, cho máy đã có WebView2, cũng là gói mà ứng dụng tự tải khi cập nhật
//   update.json, update.json.sig        thông tin bản cập nhật và chữ ký, chỉ có khi máy này có khoá ký (xem key.mjs)
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { signer } from "./key.mjs";
import { com0com } from "./com0com.mjs";
import { oldDriver } from "./usbip-win/build.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const src = dirname(here);
const out = "C:\\temp_build\\framelab-release";
const target = "x86_64-pc-windows-msvc";
const programs = ["framelab-app", "framelab-cli", "framelab-agent"];
const driver = {
  name: "USBip-0.9.8.1-x64.exe",
  url: "https://github.com/vadimgrn/usbip-win2/releases/download/v.0.9.8.1/USBip-0.9.8.1-x64.exe",
  sha256: "38cad6d4432b52d5bb9409d9ad03b72fdffc4ada4cd3a48fbeca1a2752a8518a",
};
const sha256 = (b) => createHash("sha256").update(b).digest("hex");
const run = (cmd, args, env = {}) => execFileSync(cmd, args, { cwd: src, stdio: "inherit", env: { ...process.env, ...env } });

// Hai biến này chỉ dành cho bài kiểm tra cập nhật, không được lọt vào bản phát hành.
delete process.env.FRAMELAB_TEST_UPDATE_BASE;
delete process.env.FRAMELAB_TEST_UPDATE_KEY;

// Không để tên người dùng và đường dẫn của máy build nằm trong file exe.
const home = process.env.CARGO_HOME ?? join(homedir(), ".cargo");
const flags = [[home, "cargo"], [src, "framelab"], [homedir(), "home"]].map(([from, to]) => `--remap-path-prefix=${from}=${to}`).reverse();
run("node", [join(src, "app/ui/build.mjs")]);
run("cargo", ["build", "--release", "--locked", ...programs.flatMap((p) => ["-p", p])], { CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f") });

const meta = JSON.parse(execFileSync("cargo", ["metadata", "--format-version=1", "--locked", "--filter-platform", target], { cwd: src, maxBuffer: 1 << 28 }));
const packages = new Map(meta.packages.map((p) => [p.id, p]));
const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
const version = meta.packages.find((p) => p.name === "framelab-app").version;
const { version: described, ...news } = JSON.parse(readFileSync(join(here, "notes.json"), "utf8"));
if (described !== version) throw new Error(`notes.json đang viết cho bản ${described}, cần sửa cho bản ${version}`);

/** Thư viện có trong sản phẩm, kèm nguyên văn giấy phép. */
function notices() {
  const parts = [];
  const seen = new Set();
  const queue = meta.packages.filter((p) => programs.includes(p.name)).map((p) => p.id);
  while (queue.length) {
    const id = queue.pop();
    if (seen.has(id)) continue;
    seen.add(id);
    const p = packages.get(id);
    if (p.source) parts.push({ name: p.name, version: p.version, license: p.license ?? "?", link: `https://crates.io/crates/${p.name}/${p.version}`, dir: dirname(p.manifest_path) });
    for (const d of nodes.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) queue.push(d.pkg);
  }
  const work = "C:\\temp_build\\framelab-ui\\work";
  for (const [path, p] of Object.entries(JSON.parse(readFileSync(join(work, "package-lock.json"), "utf8")).packages))
    if (path && !p.dev && !p.optional && existsSync(join(work, path))) {
      const name = path.split("node_modules/").pop();
      parts.push({ name, version: p.version, license: p.license ?? "?", link: `https://www.npmjs.com/package/${name}/v/${p.version}`, dir: join(work, path) });
    }
  parts.sort((a, b) => a.name.localeCompare(b.name));
  const texts = new Map(); // nguyên văn -> các gói dùng nó
  for (const p of parts)
    for (const f of readdirSync(p.dir).filter((f) => /^(licen[cs]e|copying|notice|copyright|unlicense)/i.test(f) && statSync(join(p.dir, f)).isFile())) {
      const text = readFileSync(join(p.dir, f), "utf8").replace(/\r\n/g, "\n").trim();
      texts.set(text, [...(texts.get(text) ?? []), `${p.name} ${p.version}`]);
    }
  const line = "=".repeat(78);
  return [
    "FrameLab uses the open source components below. The source code of each one,",
    "including those under MPL-2.0, is available at the link next to it.",
    "",
    "The driver-old folder holds usbip-win 0.3.6, a separate program under GPL-3.0. Its licence and",
    "complete source code are in that folder (LICENSE.txt, source.zip).",
    "",
    "The driver-com0com folder holds com0com 3.0.0.0, a separate program under GPL-2.0 or later. Its licence",
    "and complete source code are in that folder (LICENSE.txt, source.zip).",
    "", ...parts.map((p) => `${p.name} ${p.version}  |  ${p.license}  |  ${p.link}`),
    "", ...[...texts].flatMap(([text, users]) => [line, users.join(", "), line, text, ""]),
  ].join("\n").replace(/\n/g, "\r\n");
}

const cache = join(out, "cache", driver.name);
if (!existsSync(cache)) {
  const r = await fetch(driver.url);
  if (!r.ok) throw new Error(`tải driver: HTTP ${r.status}`);
  mkdirSync(dirname(cache), { recursive: true });
  writeFileSync(cache, Buffer.from(await r.arrayBuffer()));
}
if (sha256(readFileSync(cache)) !== driver.sha256) throw new Error(`${cache} sai mã SHA-256, hãy xoá rồi chạy lại`);

// Microsoft không công bố mã băm cho bộ cài này và cập nhật nó thường xuyên, nên kiểm tra chữ ký số.
const webview = join(out, "cache", "MicrosoftEdgeWebview2Setup.exe");
if (!existsSync(webview)) {
  const r = await fetch("https://go.microsoft.com/fwlink/p/?LinkId=2124703");
  if (!r.ok) throw new Error(`tải WebView2: HTTP ${r.status}`);
  writeFileSync(webview, Buffer.from(await r.arrayBuffer()));
}
checkMicrosoft(webview);
function checkMicrosoft(file) {
  const signature = execFileSync("powershell", ["-NoProfile", "-Command", `$s = Get-AuthenticodeSignature '${file}'; "$($s.Status) $($s.SignerCertificate.Subject)"`], { encoding: "utf8" });
  if (!/^Valid CN=Microsoft Corporation,/.test(signature)) throw new Error(`${file}: chữ ký không đúng: ${signature}`);
}

// Bản WebView2 chạy không cần cài. Giữ nguyên mọi file của Microsoft.
const listing = await (await fetch("https://developer.microsoft.com/microsoft-edge/api/webview2")).json();
const fixed = listing[0].builds.find((b) => b.architecture === "x64").url;
const cab = join(out, "cache", fixed.split("/").pop());
if (!existsSync(cab)) {
  const r = await fetch(fixed);
  if (!r.ok) throw new Error(`tải WebView2: HTTP ${r.status}`);
  writeFileSync(cab, Buffer.from(await r.arrayBuffer()));
}
checkMicrosoft(cab);

const folders = { "driver-old": await oldDriver(join(out, "cache")), "driver-com0com": await com0com(join(out, "cache")) };

const name = `FrameLab-${version}-x64`;
const dir = join(out, name);
rmSync(dir, { recursive: true, force: true });
mkdirSync(join(dir, "driver"), { recursive: true });
for (const f of ["framelab-app.exe", "framelab-agent.exe", "framelab.exe"]) {
  const exe = readFileSync(join(meta.target_directory, "release", f));
  if (exe.includes("vcruntime140.dll") || exe.includes("VCRUNTIME140.dll")) throw new Error(`${f} còn cần Visual C++ Redistributable`);
  for (const p of [homedir(), homedir().replaceAll("\\", "/")]) if (exe.includes(p)) console.warn(`chú ý: ${f} còn chứa ${p}`);
  writeFileSync(join(dir, f), exe);
}
for (const f of readdirSync(join(src, "examples")).filter((f) => f.endsWith(".json"))) cpSync(join(src, "examples", f), join(dir, "examples", f));
// Kho plugin tại thời điểm phát hành, để dùng được cả khi máy không có mạng.
const store = join(src, "..", "plugins");
execFileSync("node", [join(store, "index.mjs"), "--check"], { stdio: "inherit" });
for (const f of ["index.json", ...JSON.parse(readFileSync(join(store, "index.json"), "utf8")).plugins.map((p) => `${p.id}/device.json`)]) cpSync(join(store, f), join(dir, "plugins", f));
cpSync(cache, join(dir, "driver", driver.name));
for (const [to, from] of Object.entries(folders)) cpSync(from, join(dir, to), { recursive: true });
cpSync(webview, join(dir, "webview2", "MicrosoftEdgeWebview2Setup.exe"));
cpSync(join(src, "..", "LICENSE"), join(dir, "LICENSE.txt"));
cpSync(join(here, "usbip-win2-LICENSE.txt"), join(dir, "driver", "LICENSE.txt"));
for (const f of ["HUONG-DAN.txt", "QUICK-START.txt"]) writeFileSync(join(dir, f), readFileSync(join(here, f), "utf8").replaceAll("{version}", version).replace(/\r?\n/g, "\r\n"));
writeFileSync(join(dir, "THIRD-PARTY-NOTICES.txt"), notices());
const pack = (suffix) => {
  const zip = join(out, `${name}${suffix}.zip`);
  rmSync(zip, { force: true });
  execFileSync("C:\\Windows\\System32\\tar.exe", ["-a", "-c", "-f", zip, "-C", out, name]);
  console.log(`${zip}\n  ${(statSync(zip).size / 1e6).toFixed(1)} MB, SHA-256 ${sha256(readFileSync(zip))}`);
};
pack("");
rmSync(join(dir, "webview2", "MicrosoftEdgeWebview2Setup.exe"));
const unpacked = join(out, "unpacked");
rmSync(unpacked, { recursive: true, force: true });
mkdirSync(unpacked);
execFileSync("C:\\Windows\\System32\\expand.exe", ["-F:*", cab, unpacked], { stdio: "ignore" });
renameSync(join(unpacked, readdirSync(unpacked)[0]), join(dir, "webview2", "runtime"));
rmSync(unpacked, { recursive: true, force: true });
pack("-full");
rmSync(dir, { recursive: true, force: true }); // đã nằm trong hai file zip

const key = signer();
if (key) {
  if (!readFileSync(join(src, "crates/framelab-io/src/update.rs"), "utf8").includes(`"${key.publicKey}"`)) throw new Error("khoá ký không khớp với khoá công khai trong update.rs");
  const file = `${name}.zip`;
  const zip = readFileSync(join(out, file));
  const manifest = Buffer.from(JSON.stringify({ version, file, size: zip.length, sha256: sha256(zip), notes: news }, null, 2));
  writeFileSync(join(out, "update.json"), manifest);
  writeFileSync(join(out, "update.json.sig"), key.sign(manifest));
  console.log(`đã ký thông tin cập nhật cho ${version}`);
} else if (process.env.CI) throw new Error("thiếu khoá ký: thêm secret FRAMELAB_SIGNING_KEY");
else console.warn("không có khoá ký nên không tạo update.json");
