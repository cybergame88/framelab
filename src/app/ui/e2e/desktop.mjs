// Cổng ảo, phần mềm dùng chung, khay hệ thống, một FrameLab duy nhất, chạy cùng Windows.
// Không bấm gì cần quyền quản trị, vì Windows sẽ hỏi người ngồi trước máy.
import { strict as assert } from "node:assert";
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { exe, launch, sleep } from "./app.mjs";
import { client, cmd, expectReply, ok, until } from "./lib.mjs";

const dir = mkdtempSync(join(tmpdir(), "framelab-desktop-"));
const em27 = JSON.parse(readFileSync(join(process.env.FRAMELAB_SOURCE, "examples/em27.json"), "utf8"));
em27.devices[0].transport.listen = "127.0.0.1:9627";
const tcp = (n) => ({ type: "tcpServer", listen: `127.0.0.1:${n}` });
em27.bridges = [{ name: "Cầu chung", a: tcp(9628), b: { type: "tcpClient", connect: "127.0.0.1:9627" } }];
const file = join(dir, "Dự án một.json");
writeFileSync(file, JSON.stringify(em27));
const second = join(dir, "hai.json");
em27.devices[0].name = "Máy hai";
writeFileSync(second, JSON.stringify({ ...em27, bridges: [] }));

const data = mkdtempSync(join(tmpdir(), "framelab-data-"));
const RUN = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const runLines = () => { try { return execFileSync("reg", ["query", RUN], { encoding: "utf8" }).split(/\r?\n/).filter((l) => /FrameLab/.test(l)); } catch { return []; } };
const visible = (child) => execFileSync("powershell.exe", ["-NoProfile", "-Command", `(Get-Process -Id ${child.pid}).MainWindowTitle`], { encoding: "utf8" }).trim() !== ""; // biểu tượng khay cũng có một cửa sổ, nhưng không tên
const closeWindow = (child) => execFileSync("powershell.exe", ["-NoProfile", "-Command", `(Get-Process -Id ${child.pid}).CloseMainWindow()`]);
const before = runLines();
let a = await launch(file, { data });
let p = a.page;
let step = "";
const button = (name) => p.getByRole("button", { name, exact: true });
const nav = (name) => p.locator(".side > button", { hasText: name }).first().click();
try {
  step = "phần mềm dùng chung";
  await nav("Cầu chung");
  await button("Thêm phần mềm dùng chung").click();
  await button("Thêm phần mềm dùng chung").click();
  assert.deepEqual(await p.getByLabel("Tên phần mềm dùng chung").evaluateAll((x) => x.map((e) => e.value)), ["Phần mềm 2", "Phần mềm 3"]);
  const end = (n) => p.locator("section", { has: p.getByLabel("Tên phần mềm dùng chung") }).nth(n);
  for (const n of [0, 1]) {
    assert.equal(await end(n).getByLabel("Kiểu kết nối").locator("option").count(), 4, "không nối qua máy khác");
    await end(n).getByLabel("Kiểu kết nối").selectOption("tcpServer");
    await end(n).getByLabel("Địa chỉ lắng nghe").fill(`127.0.0.1:${9629 + n}`);
  }
  await end(1).getByText("Chỉ xem, không gửi được cho thiết bị").click();
  await p.getByText("Cấu hình hợp lệ").waitFor();
  await button("Chạy tất cả").click();
  await until(async () => (await p.locator(".side .lamp.run").count()) === 2, "mọi thứ đang chạy");
  const apps = [];
  for (const port of [9628, 9629, 9630]) apps.push(await client(port));
  await until(async () => (await p.locator(".facts dd", { hasText: "127.0.0.1:" }).count()) >= 6, "mọi đầu có kết nối");
  for (const [k, q, r] of [[0, "@SCNENA*", "@SCNENA1"], [1, "#SCNENA0", "#SCNENA0"], [0, "@SCNENA*", "@SCNENA0"]]) {
    apps[k].send(cmd(q));
    for (const x of apps) assert.equal((await x.take(ok(r).length)).toString("latin1"), ok(r).toString("latin1"), `${q}: mọi phần mềm cùng nhận`);
  }
  apps[2].send(cmd("#SCNENA1"));
  await p.getByText(/vì đầu này chỉ được xem/).waitFor();
  await expectReply(apps[0], cmd("@SCNENA*"), ok("@SCNENA0"), "đầu chỉ xem không đổi được gì");
  await a.shot("bridge-shared");
  await nav("Sơ đồ");
  await p.locator(".wirelabel.live", { hasText: "Phần mềm 3:" }).waitFor();
  await sleep(300);
  await a.shot("topology-shared");

  step = "cổng ảo";
  await nav("Cầu chung");
  await button("Dừng tất cả").click();
  await until(() => apps[0].closed(), "dừng hết");
  await end(0).getByLabel("Kiểu kết nối").selectOption("virtual");
  await button("Chọn số COM hoặc cài driver…").click();
  const card = p.locator(".card", { hasText: "Cầu chung Phần mềm 2" });
  await card.waitFor();
  const ready = /đang chạy tốt/;
  await p.getByText(ready).or(p.locator(".page section").first().locator(".errors")).first().waitFor({ timeout: 10000 });
  if (await p.getByText(ready).count()) {
    if (await card.getByRole("button", { name: "Tạo cổng" }).count()) await card.getByRole("button", { name: "Tạo cổng" }).click();
    const pick = p.getByLabel("Số COM của Cầu chung Phần mềm 2");
    await pick.waitFor({ timeout: 30000 });
    const now = await pick.inputValue();
    const options = await pick.locator("option").evaluateAll((x) => x.map((e) => [e.value, e.disabled, e.textContent]));
    assert.equal(options.length, 256);
    assert.equal(options.find(([v]) => v === now)[1], false);
    const list = await p.evaluate(() => window.__TAURI_INTERNALS__.invoke("list_ports"));
    for (const { name } of list) if (name !== `COM${now}`) assert.ok(options.find(([v]) => `COM${v}` === name)[1], `${name} đang có chủ`);
    const free = options.filter(([, off]) => !off).at(-1)[0];
    await pick.selectOption(free);
    await button("Đổi 1 số COM").waitFor();
    await a.shot("ports");
    await button("Thôi").click();
    assert.equal(await pick.inputValue(), now);
    // Số xem trước đúng là số khi chạy, và đang chạy thì không đổi được.
    await button("Chạy tất cả").click();
    await until(async () => (await card.getByText("đang cắm", { exact: true }).count()) === 1, "cổng đang cắm", 20000);
    assert.ok(await pick.isDisabled());
    await nav("Cầu chung");
    await end(0).locator(".facts dd.mono", { hasText: `COM${now}` }).waitFor();
    await button("Dừng tất cả").click();
    await until(async () => (await p.locator(".lamp.run").count()) === 0, "dừng hết", 15000);
    console.log(`    COM${now} được tạo trước, còn trống tới COM${free}`);
  } else console.log("    driver chưa sẵn sàng, bỏ qua phần tạo cổng");

  step = "chạy ở khay";
  await p.keyboard.press("Control+z"); // trở lại TCP
  await p.keyboard.press("Control+s");
  await button("Lưu").waitFor();
  await button("Chạy tất cả").click();
  await until(async () => (await p.locator(".side .lamp.run").count()) === 2, "chạy lại");
  const c = await client(9627);
  await p.getByText("Đóng cửa sổ thì chạy tiếp ở khay").click();
  await until(() => p.getByLabel("Đóng cửa sổ thì chạy tiếp ở khay").isChecked(), "đã bật khay");
  let exited = false;
  a.child.on("exit", () => (exited = true));
  closeWindow(a.child);
  await until(() => !visible(a.child), "cửa sổ ẩn");
  await expectReply(c, cmd("@SCNENA*"), ok("@SCNENA1"), "vẫn chạy khi cửa sổ ẩn");
  assert.ok(!exited);

  step = "mở lần nữa";
  const again = async (args) => {
    const child = spawn(exe, args, { env: { ...process.env, FRAMELAB_DATA: data } });
    let code;
    child.on("exit", (x) => (code = x));
    await until(() => code !== undefined, "lần mở sau tự thoát", 10000);
    assert.equal(code, 0);
  };
  await again([]);
  await until(() => visible(a.child), "cửa sổ hiện lại");
  await again([second]);
  await p.locator(".side button", { hasText: "Máy hai" }).waitFor();
  assert.equal(await p.locator(".side button", { hasText: "Cầu chung" }).count(), 0);
  await until(() => c.closed(), "project cũ đã dừng");

  step = "chạy cùng Windows";
  const auto = p.getByLabel("Chạy project này khi mở máy");
  await auto.click();
  await until(() => runLines().length === before.length + 1, "có mục chạy cùng Windows");
  const line = runLines().find((l) => !before.includes(l));
  assert.ok(line.includes(`"${second}"`) && line.includes("--tray"), line);
  // Bỏ project thì vẫn mở FrameLab; bỏ nốt ô kia thì mới hết.
  await auto.click();
  const mine = () => runLines().find((l) => !before.includes(l));
  await until(() => mine() && !mine().includes(second), "chỉ còn mở FrameLab");
  assert.ok(mine().trimEnd().endsWith("--tray"), mine());
  const open = p.locator(".prefs").getByLabel("Mở FrameLab khi đăng nhập Windows");
  assert.ok(await open.isChecked());
  await open.click();
  await until(() => runLines().length === before.length, "đã bỏ mục chạy cùng Windows");
  await a.shot("tray-prefs");

  step = "thoát từ khay";
  await p.getByRole("button", { name: "Thêm thiết bị" }).click();
  await p.getByRole("button", { name: /^Thiết bị trống/ }).click();
  closeWindow(a.child);
  await until(() => !visible(a.child), "ẩn lần hai");
  await p.evaluate(() => window.__TAURI_INTERNALS__.invoke("plugin:event|emit", { event: "quit", payload: null }));
  await until(() => visible(a.child), "hiện lại để hỏi lưu");
  assert.deepEqual(a.problems, []);
  await button("Không lưu").click().catch(() => {});
  await until(() => exited, "ứng dụng thoát", 15000);
  await a.close();

  step = "mở ẩn khi đăng nhập";
  a = await launch(second, { data: mkdtempSync(join(tmpdir(), "framelab-data-")), flags: ["--tray"] });
  p = a.page;
  assert.ok(!visible(a.child), "cửa sổ không hiện");
  const d = await client(9627);
  await expectReply(d, cmd("@SCNENA*"), ok("@SCNENA1"), "project tự chạy");
  await p.evaluate(() => window.__TAURI_INTERNALS__.invoke("show_window"));
  await until(() => visible(a.child), "mở được cửa sổ");
  assert.ok(existsSync(second));
  assert.deepEqual(a.problems, []);
  await a.close();

  step = "máy chưa có driver";
  // Windows chép ProgramW6432 đè lên ProgramFiles của tiến trình 64-bit.
  const programs = Object.keys(process.env).filter((k) => /^(programfiles|programw6432)$/i.test(k));
  a = await launch(second, { env: Object.fromEntries(programs.map((k) => [k, dir])) });
  p = a.page;
  await nav("Máy hai");
  await p.getByRole("tab", { name: "Kết nối" }).click();
  await p.getByLabel("Kiểu kết nối").selectOption("virtual");
  await p.locator(".pagehead").getByRole("button", { name: "Chạy", exact: true }).click();
  await p.locator(".toast.error").getByText(/chưa cài driver cổng COM ảo.*Mở trang “Cổng ảo”/).waitFor();
  await a.shot("toast-error");
  await button("Chọn số COM hoặc cài driver…").click();
  await p.getByText(/chưa có driver usbip-win2/).waitFor();
  // Chạy từ gói phát hành thì có nút cài, chạy từ thư mục build thì chỉ dẫn chỗ tải.
  const packaged = existsSync(join(exe, "..", "driver"));
  await (packaged ? button("Cài driver") : p.getByText(/Gói này không kèm bộ cài driver/)).waitFor();
  await a.shot("ports-no-driver");

  step = "Windows quá cũ cho driver";
  // Giả câu trả lời của phía Rust; cách nhận ra Windows cũ có bài kiểm tra riêng trong vport.rs.
  const old = (com0com, more = {}) => p.evaluate((answer) => {
    window.realFetch ??= window.fetch;
    window.fetch = (url, ...rest) => (String(url).endsWith("/driver") ? Promise.resolve(new Response(JSON.stringify(answer), { headers: { "Content-Type": "application/json", "Tauri-Response": "ok" } })) : window.realFetch(url, ...rest));
  }, { state: "unsupported", why: "bản dựng 14393 quá cũ", canInstall: true, old: false, canInstallCom0com: true, com0com, ...more });
  const none = { installed: false, version: null, problem: null, secureBoot: false };
  const good = { installed: true, version: "3.0.0.0", problem: null, secureBoot: false };
  await old({ ...none, secureBoot: true });
  await button("Kiểm tra lại").click();
  await button("Cài com0com").waitFor();
  await button("Cài driver cũ").waitFor();
  assert.equal(await button("Cài driver").count() + await button("Cài lại driver").count(), 0, "không mời cài usbip-win2");
  await p.getByText(/Secure Boot đang bật trên máy này/).waitFor();
  await p.getByText(/lưu khoá khôi phục trước/).waitFor();
  await p.getByText(/gây màn hình xanh/).waitFor();
  await p.getByRole("button", { name: "Đóng" }).first().click({ timeout: 1000 }).catch(() => {});
  await a.shot("ports-old-windows");
  await old(none, { old: null, canInstallCom0com: false });
  await button("Kiểm tra lại").click();
  await p.getByText(/Không thấy bộ cài com0com/).waitFor();
  assert.equal(await button("Cài com0com").count() + await button("Cài driver cũ").count(), 0, "gói thiếu file thì không mời cài");
  await old({ ...good, problem: "Windows chặn (Code 52)", secureBoot: true });
  await button("Kiểm tra lại").click();
  await p.getByText("Windows chặn (Code 52)", { exact: true }).waitFor();
  await p.getByText(/lưu khoá khôi phục trước/).waitFor();
  assert.equal(await button("Cài com0com").count(), 0, "đã cài rồi thì không mời cài nữa");
  await a.shot("ports-com0com-blocked");
  await old(none, { state: "ready", version: "usbip-win 0.3.6", old: true });
  await button("Kiểm tra lại").click();
  await p.getByText(/đang dùng tạm driver usbip-win/).waitFor();
  await button("Cài com0com").waitFor();
  await old(good, { state: "ready", version: "usbip-win 0.3.6", old: true });
  await button("Kiểm tra lại").click();
  await p.getByText("Máy này dùng com0com 3.0.0.0 để tạo cổng COM ảo.").waitFor();
  await p.getByText("Driver cũ usbip-win đang chạy.").waitFor();
  await button("Gỡ driver cũ").waitFor();
  assert.equal(await p.locator(".page section").first().locator(".errors").count(), 0, "dùng được thì không còn báo đỏ");
  await a.shot("ports-old-windows-ready");
  console.log("cổng ảo, dùng chung, khay: đạt");
} catch (e) {
  await a.shot("e2e-fail-desktop").catch(() => {});
  console.error(`máy tính, bước "${step}":`, e.message, a.problems);
  process.exitCode = 1;
}
await a.close();
