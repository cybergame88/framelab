// Bàn phím giả ở máy khác phải bị chặn trước khi Windows nhận nó, cho tới khi người dùng đồng ý.
import { strict as assert } from "node:assert";
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { exe, launch, sleep } from "./app.mjs";
import { until } from "./lib.mjs";

const tool = join(dirname(exe), "usb-share.exe");
const usbip = "C:\\Program Files\\USBip\\usbip.exe";
if (!existsSync(tool) || !existsSync(usbip)) {
  console.log("usb-guard: BỎ QUA, cần driver usbip-win2 và cargo build --release trong prototypes/usb-share");
  process.exit(0);
}
const kinds = [["keyboard", "0003"], ["hidden-keyboard", "0004"]];
const dir = mkdtempSync(join(tmpdir(), "framelab-guard-"));
writeFileSync(join(dir, "p.json"), JSON.stringify({ schemaVersion: 1, devices: [], bridges: [] }));
/** Bàn phím đang có trong Windows. */
const keyboards = (pid) => spawnSync("powershell.exe", ["-NoProfile", "-Command", `@(Get-PnpDevice -PresentOnly -Class Keyboard -ErrorAction SilentlyContinue | Where-Object InstanceId -like 'HID\\VID_1209&PID_${pid}*').Count`], { encoding: "utf8" }).stdout.trim();

async function test([kind, pid], order) {
  const base = 35000 + (process.pid % 900) + order;
  const home = join(dir, kind);
  const data = mkdtempSync(join(tmpdir(), "framelab-data-"));
  spawnSync("cmd", ["/c", "mkdir", home]);
  writeFileSync(join(home, "usbipd.cmd"), '@type "%~dp0state.json"\r\n');
  const instance = `USB\\VID_1209&PID_${pid}\\X`;
  writeFileSync(join(home, "state.json"), JSON.stringify({ Devices: [{ BusId: "1-1", ClientIPAddress: null, Description: "Barcode scanner", InstanceId: instance, IsForced: false, PersistedGuid: "x", StubInstanceId: null }] }));
  const server = spawn(tool, ["device", "--port", String(base), "--as", kind], { stdio: "ignore" });
  const [b, a] = await Promise.all([launch(join(dir, "p.json"), { env: { FRAMELAB_USBIPD: join(home, "usbipd.cmd"), FRAMELAB_USBIPD_PORT: String(base) } }), launch(join(dir, "p.json"), { data })]);
  const button = (x, name) => x.page.getByRole("button", { name, exact: true });
  const nav = async (x) => { await x.page.getByText("p.json", { exact: true }).waitFor(); await x.page.locator(".side > button", { hasText: "Từ xa" }).first().click(); };
  let step = "";
  try {
    step = "chia sẻ và ghép nối";
    await Promise.all([nav(b), nav(a)]);
    await b.page.getByLabel("Tên máy này").fill("Máy B");
    await b.page.getByLabel("Relay", { exact: true }).selectOption("none");
    await b.page.getByLabel("Thêm thiết bị USB").selectOption(instance);
    await b.page.getByLabel("Tên thiết bị USB").fill("scanner");
    await button(b, "Bắt đầu chia sẻ").click();
    await b.page.getByLabel("Quyền").selectOption("control");
    await button(b, "Tạo mã mời").click();
    await a.page.getByLabel("Mã mời").fill(await b.page.getByLabel("Mã mời vừa tạo").inputValue());
    await button(a, "Ghép nối").click();
    await button(b, "Cho phép").click();

    step = "chặn";
    await button(a, "Cắm vào máy này").click();
    await button(a, "Tôi tin, cắm vào").click();
    const started = Date.now();
    await a.page.getByText(/^Đã chặn: thiết bị này là bàn phím/).waitFor({ timeout: 30000 });
    const took = Date.now() - started;
    assert.equal(keyboards(pid), "0", "Windows không được thấy bàn phím");
    await a.shot(`usb-blocked-${kind}`);
    // Không tự thử lại sau lưng người dùng.
    await sleep(3000);
    assert.equal(keyboards(pid), "0");
    await a.page.getByText("đang chờ bạn đồng ý").waitFor();

    step = "đồng ý";
    await button(a, "Đồng ý và cắm lại").click();
    await a.page.getByText(/^đang cắm, /).waitFor({ timeout: 30000 });
    await until(async () => keyboards(pid) === "1", "Windows nhận bàn phím sau khi đồng ý", 20000);
    step = "rút";
    await button(a, "Rút").click();
    await button(a, "Cắm vào máy này").waitFor({ timeout: 20000 });
    await until(async () => keyboards(pid) === "0", "bàn phím đã rút", 20000);
    assert.deepEqual([...a.problems, ...b.problems], []);
    console.log(`usb-guard ${kind}: đạt, chặn sau ${took} ms`);
  } catch (e) {
    await Promise.all([a.shot(`e2e-fail-guard-a-${kind}`), b.shot(`e2e-fail-guard-b-${kind}`)]).catch(() => {});
    console.error(`usb-guard ${kind}, bước "${step}":`, e.message, a.problems, b.problems);
    process.exitCode = 1;
  }
  await Promise.all([a.close(), b.close()]);
  server.kill();
}
await Promise.all(kinds.map(test));
