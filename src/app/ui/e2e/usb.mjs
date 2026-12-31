// Chia sẻ cả thiết bị USB: usbipd-win giả, thiết bị HID giả, còn driver nhận, P2P và Windows là thật.
import { strict as assert } from "node:assert";
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { exe, launch, sleep } from "./app.mjs";
import { until } from "./lib.mjs";

const tool = join(dirname(exe), "usb-share.exe");
if (!existsSync(tool) || !existsSync("C:\\Program Files\\USBip\\usbip.exe")) {
  console.log("usb: BỎ QUA, cần driver usbip-win2 và cargo build --release trong prototypes/usb-share");
  process.exit(0);
}
const dir = mkdtempSync(join(tmpdir(), "framelab-usb-"));
const port = 34000 + (process.pid % 900);
const instance = "USB\\VID_1209&PID_0002\\SECRET";
const device = (BusId, Description, InstanceId, PersistedGuid) => ({ BusId, ClientIPAddress: null, Description, InstanceId, IsForced: false, PersistedGuid, StubInstanceId: null });
writeFileSync(join(dir, "usbipd.cmd"), '@type "%~dp0state.json"\r\n');
const tested = device("1-1", "HID test (tool)", instance, "x");
const keyboard = device("1-3", "USB Keyboard", "USB\\VID_1111&PID_FFF4\\1", null);
const plugged = (...Devices) => writeFileSync(join(dir, "state.json"), JSON.stringify({ Devices }));
plugged(tested, keyboard);
writeFileSync(join(dir, "p.json"), JSON.stringify({ schemaVersion: 1, devices: [], bridges: [] }));
const server = spawn(tool, ["device", "--port", String(port)], { stdio: "ignore" });
const measure = () => { const r = spawnSync(tool, ["measure", "--seconds", "2"], { encoding: "utf8" }); assert.equal(r.status, 0, r.stdout + r.stderr); return r.stdout; };
const data = mkdtempSync(join(tmpdir(), "framelab-data-"));
const env = { FRAMELAB_USBIPD: join(dir, "usbipd.cmd"), FRAMELAB_USBIPD_PORT: String(port) };
let [b, a] = await Promise.all([launch(join(dir, "p.json"), { env }), launch(join(dir, "p.json"), { data })]);
const button = (x, name) => x.page.getByRole("button", { name, exact: true });
/** Mở xong project thì ứng dụng về trang Sơ đồ, nên phải chờ nó. */
const nav = async (x) => { await x.page.getByText("p.json", { exact: true }).waitFor(); await x.page.locator(".side > button", { hasText: "Từ xa" }).first().click(); };
let step = "";
try {
  step = "chọn thiết bị để chia sẻ";
  await nav(b);
  await b.page.getByLabel("Tên máy này").fill("Máy B");
  await b.page.getByLabel("Relay", { exact: true }).selectOption("none");
  const pick = b.page.getByLabel("Thêm thiết bị USB");
  await pick.selectOption({ label: "USB Keyboard [1111:FFF4] ⚠" });
  await b.page.getByText(/Có thể là bàn phím hoặc chuột/).waitFor();
  await b.page.getByText(/Windows sẽ hỏi quyền quản trị một lần/).waitFor();
  await b.page.getByText("USB Keyboard · 1111:FFF4 · cổng USB 1-3 · số seri 1", { exact: true }).waitFor();
  await button(b, "Bỏ USB Keyboard").click();

  step = "tìm bằng cách rút và cắm";
  const usb = b.page.locator("section, fieldset, .part").filter({ has: pick }).last();
  await usb.getByRole("button", { name: "Tìm bằng cách rút/cắm" }).click();
  await usb.getByText(/^Rút thiết bị ra rồi cắm lại/).waitFor();
  await sleep(1500);
  plugged(tested);
  await usb.getByText("Vừa rút: USB Keyboard. Cắm lại đi.").waitFor();
  await b.shot("usb-finder");
  plugged(tested, { ...keyboard, BusId: "1-7" });
  await usb.getByText("Đã tìm thấy: USB Keyboard").waitFor();
  await b.page.getByText(/· cổng USB 1-7 ·/).waitFor();
  await button(b, "Bỏ USB Keyboard").click();
  step = "chia sẻ";
  await pick.selectOption(instance);
  assert.equal(await b.page.getByLabel("Tên thiết bị USB").inputValue(), "HID test (tool)");
  await b.page.getByLabel("Tên thiết bị USB").fill("token");
  await b.shot("usb-setup");
  await button(b, "Bắt đầu chia sẻ").click();
  await b.page.getByLabel("Quyền").selectOption("view");
  await button(b, "Tạo mã mời").click();
  await b.page.locator(".toast").getByText(/không có quyền chỉ xem/).waitFor();
  await b.page.getByLabel("Quyền").selectOption("control");
  await button(b, "Tạo mã mời").click();
  const code = await b.page.getByLabel("Mã mời vừa tạo").inputValue();

  step = "ghép nối và cắm";
  await nav(a);
  await a.page.getByLabel("Mã mời").fill(code);
  await a.page.getByText("Máy B mời bạn dùng: token (điều khiển, thiết bị USB).").waitFor();
  await button(a, "Ghép nối").click();
  await button(b, "Cho phép").click();
  await button(a, "Cắm vào máy này").click();
  await a.page.getByText(/Chỉ cắm khi bạn tin người ở Máy B/).waitFor();
  await a.shot("usb-first");
  await button(a, "Tôi tin, cắm vào").click();
  await a.page.getByText(/^đang cắm, trực tiếp, /).waitFor({ timeout: 20000 });
  await b.page.getByText(/ đang giữ$/).waitFor();
  assert.match(measure(), /sai 0/);
  await a.shot("usb-plugged");
  await b.shot("usb-sharing");

  step = "ngừng chia sẻ rồi chia sẻ lại";
  await button(b, "Dừng chia sẻ").click();
  await a.page.getByText(/Chưa cắm được, đang thử lại/).waitFor({ timeout: 30000 });
  await a.shot("usb-waiting");
  await button(b, "Bắt đầu chia sẻ").click();
  await a.page.getByText(/^đang cắm, /).waitFor({ timeout: 40000 });

  step = "mở lại FrameLab thì tự cắm lại";
  await a.close();
  await until(() => spawnSync("C:\\Program Files\\USBip\\usbip.exe", ["port"], { encoding: "utf8" }).stdout.includes("1209:0002") === false, "Windows gỡ thiết bị của lần trước", 20000);
  a = await launch(join(dir, "p.json"), { data });
  await nav(a);
  await a.page.getByText(/^đang cắm, /).waitFor({ timeout: 40000 });
  assert.match(measure(), /sai 0/);

  step = "rút";
  await button(a, "Rút").click();
  await button(a, "Cắm vào máy này").waitFor({ timeout: 20000 });
  await b.page.getByText("chưa ai dùng").waitFor();
  assert.notEqual(spawnSync(tool, ["measure", "--seconds", "1"]).status, 0, "thiết bị phải biến mất khỏi Windows");
  assert.deepEqual([...a.problems, ...b.problems], []);
  console.log("usb: đạt");
} catch (e) {
  await Promise.all([a.shot("e2e-fail-usb-a"), b.shot("e2e-fail-usb-b")]).catch(() => {});
  console.error(`usb, bước "${step}":`, e.message, a.problems, b.problems);
  process.exitCode = 1;
}
await Promise.all([a.close(), b.close()]);
server.kill();
await sleep(200);
