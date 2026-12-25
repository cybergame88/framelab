// Cập nhật từ đầu đến cuối: máy chủ giả, khoá thử, ứng dụng thật tự thay file rồi mở lại.
// Phải biên dịch riêng một bản nhìn vào máy chủ giả, nên bài này không nằm trong run.mjs:  node e2e/update.mjs
// Sau đó cần build lại ứng dụng trước khi chạy các bài khác.
import { strict as assert } from "node:assert";
import { execFileSync } from "node:child_process";
import { createHash, createPrivateKey, createPublicKey, sign } from "node:crypto";
import { appendFileSync, copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "playwright-core";

const source = process.env.FRAMELAB_SOURCE;
const root = mkdtempSync(join(tmpdir(), "framelab-update-"));
const program = join(root, "app");
const key = createPrivateKey({ key: Buffer.concat([Buffer.from("302e020100300506032b657004220420", "hex"), Buffer.alloc(32, 7)]), format: "der", type: "pkcs8" });
const publicKey = createPublicKey(key).export({ type: "spki", format: "der" }).subarray(-32).toString("hex");
const port = 18765;
execFileSync("cargo", ["build", "--release", "-p", "framelab-app"], { cwd: source, stdio: "inherit", env: { ...process.env, FRAMELAB_TEST_UPDATE_BASE: `http://127.0.0.1:${port}`, FRAMELAB_TEST_UPDATE_KEY: publicKey } });

mkdirSync(join(program, "examples"), { recursive: true });
const exe = join(program, "framelab-app.exe");
copyFileSync("C:\\temp_build\\framelab\\release\\framelab-app.exe", exe);
writeFileSync(join(program, "THIRD-PARTY-NOTICES.txt"), "cũ");
writeFileSync(join(program, "examples", "em27.json"), "người dùng đã sửa");
writeFileSync(join(program, "cua-toi.txt"), "giữ");
const project = join(root, "du-an.json");
cpSync(join(source, "examples", "em27.json"), project);

// Gói mới: cùng ứng dụng, thêm vài byte ở cuối để nhận ra.
const name = "FrameLab-99.0.0-x64";
mkdirSync(join(root, name, "examples"), { recursive: true });
copyFileSync(exe, join(root, name, "framelab-app.exe"));
appendFileSync(join(root, name, "framelab-app.exe"), "BAN MOI");
writeFileSync(join(root, name, "THIRD-PARTY-NOTICES.txt"), "mới");
writeFileSync(join(root, name, "examples", "em27.json"), "mẫu mới");
execFileSync("C:\\Windows\\System32\\tar.exe", ["-a", "-c", "-f", join(root, `${name}.zip`), "-C", root, name]);
const zip = readFileSync(join(root, `${name}.zip`));
const manifest = Buffer.from(JSON.stringify({ version: "99.0.0", file: `${name}.zip`, size: zip.length, sha256: createHash("sha256").update(zip).digest("hex"), notes: { vi: ["Điểm mới thử"], en: ["Test"], zh: ["测试"] } }));
let signature = "00".repeat(64);
let body = Buffer.from(zip).fill(0, 100, 200);
const asked = [];
const server = createServer((q, r) => {
  asked.push(q.url);
  const file = { "/latest/download/update.json": manifest, "/latest/download/update.json.sig": signature, [`/download/v99.0.0/${name}.zip`]: body }[q.url];
  r.writeHead(file ? 200 : 404).end(file);
}).listen(port, "127.0.0.1");

process.env.FRAMELAB_EXE = exe;
const { launch, sleep } = await import("./app.mjs");
const { until } = await import("./lib.mjs");
const isNew = () => readFileSync(exe).subarray(-7).toString() === "BAN MOI";
let a, again, step = "";
const destroy = (page) => page.evaluate(() => void window.__TAURI_INTERNALS__.invoke("plugin:window|destroy", { label: "main" })).catch(() => {});
try {
  a = await launch(project);
  const p = a.page;
  const button = (n) => p.getByRole("button", { name: n, exact: true });
  step = "chữ ký sai: tự hỏi thì im lặng, bấm hỏi thì báo lỗi";
  await until(() => asked.length >= 2, "tự hỏi sau khi mở", 8000);
  await sleep(500);
  assert.equal(await p.getByText(/chữ ký không đúng/).count(), 0);
  assert.equal(await button("Có bản 99.0.0").count(), 0);
  await button("Thông tin").click();
  await button("Kiểm tra bản mới").click();
  await p.getByText(/chữ ký không đúng/).waitFor();

  step = "có bản mới";
  signature = sign(null, manifest, key).toString("hex");
  await button("Kiểm tra bản mới").click();
  await p.getByText("Điểm mới thử").waitFor();
  await p.locator(".prefs select").nth(1).selectOption("light");
  await a.shot("update");
  await p.locator(".side").getByRole("button", { name: /Sơ đồ/ }).click();
  await button("Có bản 99.0.0").click();

  step = "gói bị sửa thì không cài";
  await button("Cập nhật và mở lại").click();
  await p.getByText(/không khớp với mã kiểm tra/).waitFor();
  assert.ok(!isNew());
  assert.ok(!existsSync(join(program, ".update")), "dọn phần tải dở");

  step = "cài khi project chưa lưu: hỏi trước khi mở lại";
  body = zip;
  await p.evaluate(() => localStorage.setItem("version", "0.0.1"));
  await button("Thêm thiết bị").click();
  await p.getByRole("button", { name: /Thiết bị trống/ }).click();
  await button("Thông tin").click();
  await button("Cập nhật và mở lại").click();
  await button("Ở lại").waitFor({ timeout: 20000 });
  assert.ok(isNew());
  await a.shot("update-unsaved");
  await button("Ở lại").click();
  assert.equal(a.child.exitCode, null);
  await button("Mở lại để dùng bản mới").click();
  await button("Không lưu").click();

  step = "mở lại đúng project";
  await until(() => a.child.exitCode !== null, "bản cũ thoát", 10000);
  let browser;
  await until(async () => (browser = await chromium.connectOverCDP(`http://127.0.0.1:${a.port}`).catch(() => null)), "bản mới mở", 15000);
  again = browser.contexts()[0].pages()[0];
  await again.getByText(/FrameLab đã được cập nhật lên \d/).waitFor({ timeout: 8000 });
  await again.locator(".side").getByText(/em27/i).first().waitFor({ timeout: 5000 });
  await again.screenshot({ path: "C:\\temp_build\\framelab-ui\\shots\\update-done.png" });
  const read = (f) => readFileSync(join(program, f), "utf8");
  assert.deepEqual([read("THIRD-PARTY-NOTICES.txt"), read("examples/em27.json"), read("cua-toi.txt")], ["mới", "người dùng đã sửa", "giữ"]);
  await until(() => !existsSync(join(program, ".update")), "dọn bản cũ", 5000);

  step = "tắt tự hỏi";
  await again.getByRole("button", { name: "Thông tin", exact: true }).click();
  await again.getByLabel("Tự kiểm tra khi mở và mỗi ngày").uncheck();
  await sleep(4000);
  const before = asked.length;
  await again.reload();
  await sleep(4500);
  assert.equal(asked.length, before);
  console.log("cập nhật: đạt");
} catch (e) {
  await (again ?? a?.page)?.screenshot({ path: "C:\\temp_build\\framelab-ui\\shots\\e2e-fail-update.png" }).catch(() => {});
  console.error("cập nhật,", step, ":", e.message, asked, a?.problems);
  process.exitCode = 1;
}
if (again) await destroy(again);
await a?.close();
server.close();
await sleep(2500);
try { rmSync(root, { recursive: true, force: true }); } catch { console.log(`còn lại ${root}`); }
process.exit();
