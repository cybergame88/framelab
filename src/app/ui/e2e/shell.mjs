// Sơ đồ kết nối, hoàn tác, hỏi lưu, lỗi cấu hình, log dồn dập, luồng lớn, đóng cửa sổ.
import { strict as assert } from "node:assert";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launch, sleep } from "./app.mjs";
import { client, cmd, ok, until } from "./lib.mjs";

const dir = mkdtempSync(join(tmpdir(), "framelab-"));
const file = join(dir, "p.json");
const project = JSON.parse(readFileSync(join(process.env.FRAMELAB_SOURCE, "examples/em27.json"), "utf8"));
project.devices[0].transport.listen = "127.0.0.1:9227";
// Luồng 30 trạng thái, mỗi trạng thái 3 mũi tên.
const states = Object.fromEntries(Array.from({ length: 30 }, (_, i) => [`S${i}`, { on: [1, 5, 11].map((k) => ({ event: { button: `n${k}` }, goto: `S${(i + k) % 30}` })) }]));
project.devices.push({ name: "Luồng lớn", transport: { type: "tcpServer", listen: "127.0.0.1:9228" }, framing: { type: "raw" }, flow: { initial: "S0", states } });
writeFileSync(file, JSON.stringify(project));
const read = () => JSON.parse(readFileSync(file, "utf8"));
const a = await launch(file);
const p = a.page;
const step = (s) => console.log("  -", s);
const box = (t) => p.locator(".react-flow__node", { hasText: t }).first();
const drag = async (from, to) => {
  await from.hover();
  await p.mouse.down();
  const b = await to.boundingBox();
  await p.mouse.move(b.x + b.width / 2, b.y + b.height / 2, { steps: 8 });
  await p.mouse.up();
};

try {
  step("sơ đồ cập nhật theo lúc chạy");
  await box("Newland EM27").getByRole("button", { name: "Chạy Newland EM27" }).click();
  await p.locator(".wirelabel.ready", { hasText: "9227" }).waitFor();
  step("màu nút theo trạng thái");
  {
    // Màu nền và độ tương phản của chữ, đo bằng màu trình duyệt thật sự vẽ.
    const look = (button) => button.evaluate((b) => {
      const g = new OffscreenCanvas(1, 1).getContext("2d", { willReadFrequently: true });
      const rgb = (...layers) => { g.clearRect(0, 0, 1, 1); for (const c of layers) { g.fillStyle = c; g.fillRect(0, 0, 1, 1); } return [...g.getImageData(0, 0, 1, 1).data.slice(0, 3)]; };
      const behind = []; for (let e = b; e; e = e.parentElement) behind.unshift(getComputedStyle(e).backgroundColor);
      const [fill, ink] = [rgb(...behind), rgb(...behind, getComputedStyle(b).color)];
      const light = (c) => c.map((v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)).reduce((s, v, i) => s + v * [0.2126, 0.7152, 0.0722][i], 0);
      const [x, y] = [light(fill), light(ink)].sort((m, n) => n - m);
      return { fill, contrast: (x + 0.05) / (y + 0.05) };
    });
    const [most, other] = [([r, g]) => (g > r ? "xanh" : "đỏ"), p.getByRole("button", { name: "Mở", exact: true })];
    const head = (name) => p.locator(".pagehead").getByRole("button", { name, exact: true });
    await p.locator(".side button", { hasText: "Newland EM27" }).click();
    for (const colorScheme of ["light", "dark"]) {
      await p.emulateMedia({ colorScheme });
      const stop = await look(head("Dừng"));
      assert.equal(most(stop.fill), "đỏ");
      await a.shot(`buttons-${colorScheme}-running`);
      await head("Dừng").click();
      const go = await look(head("Chạy"));
      assert.equal(most(go.fill), "xanh");
      assert.notDeepEqual(go.fill, (await look(other)).fill);
      await a.shot(`buttons-${colorScheme}-stopped`);
      await head("Chạy").click();
      await head("Dừng").waitFor();
      const paused = p.getByRole("button", { name: "Tạm dừng" });
      await paused.click();
      const all = { stop, go, paused: await look(p.getByRole("button", { name: /^Xem tiếp/ })), startAll: await look(p.getByRole("button", { name: "Chạy tất cả" })), stopAll: await look(p.getByRole("button", { name: "Dừng tất cả" })) };
      await p.getByRole("button", { name: /^Xem tiếp/ }).click();
      for (const [name, { contrast }] of Object.entries(all)) assert.ok(contrast >= 4.5, `${colorScheme} ${name}: tương phản ${contrast.toFixed(1)}`);
    }
    await p.emulateMedia({ colorScheme: "light" });
    await p.getByRole("button", { name: "Sơ đồ", exact: true }).click();
  }

  const c = await client(9227);
  await p.locator(".wirelabel.live", { hasText: "9227" }).waitFor();

  step("log dồn dập");
  const n = 5000;
  c.send(Buffer.concat(Array.from({ length: n }, () => cmd("@SCNENA*"))));
  let worst = 0;
  const watch = (async () => { for (let i = 0; i < 12; i++) { const t = Date.now(); await p.evaluate(() => new Promise((r) => requestAnimationFrame(r))); worst = Math.max(worst, Date.now() - t); await sleep(60); } })();
  const want = ok("@SCNENA1").length * n;
  assert.equal((await c.take(want, 15000)).length, want, "trả lời đủ");
  await watch;
  console.log(`    ${n} lệnh, giao diện chậm nhất ${worst} ms`);
  assert.ok(worst < 1000);
  await a.shot("e2e-busy");
  c.socket.destroy();
  await p.locator(".wirelabel.ready", { hasText: "9227" }).waitFor();

  step("kéo để đổi kết nối, hoàn tác, làm lại");
  await box("Newland EM27").getByRole("button", { name: "Dừng Newland EM27" }).click();
  await box("Newland EM27").getByRole("button", { name: "Chạy Newland EM27" }).waitFor();
  const port = p.locator(".react-flow__node", { has: p.locator(".box.port") }).first();
  if (await port.count()) {
    const name = await port.locator("strong").innerText();
    await drag(port.locator(".react-flow__handle").first(), box("Phần mềm của bạn").locator(".react-flow__handle").last());
    await box("Cầu nối").waitFor();
    await drag(port.locator(".react-flow__handle").first(), box("Newland EM27").locator(".react-flow__handle").last());
    await p.keyboard.press("Control+s");
    await until(() => read().bridges?.length === 1 && read().devices[0].transport.type === "serial", "cầu nối và thiết bị đã đổi");
    console.log(`    kéo với ${name}: cầu nối b = ${read().bridges[0].b.port}, thiết bị = ${read().devices[0].transport.port}`);
    await p.keyboard.press("Control+z");
    await p.keyboard.press("Control+z");
    await until(async () => (await p.locator(".box.bridge").count()) === 0, "hoàn tác bỏ cầu nối");
    await p.keyboard.press("Control+y");
    await box("Cầu nối").waitFor();
    await p.keyboard.press("Control+z");
  } else console.log("    máy không có cổng COM, bỏ qua phần kéo");
  await drag(box("Phần mềm của bạn").locator(".react-flow__handle").last(), box("Newland EM27").locator(".react-flow__handle").first());
  await p.locator(".wirelabel", { hasText: "COM ảo" }).waitFor();
  await p.keyboard.press("Control+z");
  await p.locator(".wirelabel", { hasText: "9227" }).waitFor();

  step("lỗi cấu hình dẫn tới chỗ sửa");
  await p.locator(".side").getByText("Newland EM27").click();
  await p.getByRole("tab", { name: "Kết nối" }).click();
  await p.getByLabel("Phần cuối khi nhận").fill("3G");
  await p.locator(".side").getByText("Sơ đồ").click();
  await p.getByRole("button", { name: /chỗ cần sửa/ }).click();
  await p.locator(".problems .menu button").first().click();
  await p.locator(".page .errors li").first().waitFor();
  await p.getByLabel("Phần cuối khi nhận").fill("3B 03");
  await p.getByText("Cấu hình hợp lệ").waitFor();

  step("luồng 30 trạng thái");
  await p.locator(".side").getByText("Luồng lớn").click();
  const t = Date.now();
  await p.getByRole("tab", { name: "Luồng" }).click();
  await p.locator(".statename", { hasText: "S29" }).waitFor();
  const opened = Date.now() - t;
  await sleep(500);
  await p.getByRole("button", { name: "Sắp xếp lại" }).click();
  await sleep(400);
  const b = await box("S0").boundingBox();
  await p.evaluate(() => { window.gaps = []; let last = performance.now(); const f = (n) => { window.gaps.push(n - last); last = n; window.going = requestAnimationFrame(f); }; requestAnimationFrame(f); });
  await p.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await p.mouse.down();
  await p.mouse.move(b.x + 150, b.y + 90, { steps: 60 });
  await p.mouse.up();
  const moved = await box("S0").boundingBox();
  assert.ok(Math.abs(moved.x - b.x) > 50, "ô S0 đi theo chuột");
  const gaps = (await p.evaluate(() => (cancelAnimationFrame(window.going), window.gaps))).sort((x, y) => x - y);
  console.log(`    mở trong ${opened} ms, khi kéo: khung hình giữa ${gaps[gaps.length >> 1].toFixed(0)} ms, 95% dưới ${gaps[Math.floor(gaps.length * 0.95)].toFixed(0)} ms`);
  assert.ok(gaps[gaps.length >> 1] < 50);
  await a.shot("e2e-30");

  step("COM ảo");
  const usbip = "C:\\Program Files\\USBip\\usbip.exe";
  let hasUsbip = true;
  let com = "";
  try { execFileSync(usbip, ["port"]); } catch { hasUsbip = false; }
  if (hasUsbip) {
    await p.locator(".side").getByText("Newland EM27").click();
    await p.getByRole("tab", { name: "Kết nối" }).click();
    await p.getByLabel("Kiểu kết nối").selectOption({ label: "Cổng COM ảo" });
    await p.getByRole("button", { name: "Chạy", exact: true }).click();
    await p.getByRole("button", { name: "Dừng", exact: true }).waitFor({ timeout: 25000 });
    await p.locator(".side").getByText("Sơ đồ").click();
    const label = p.locator(".wirelabel", { hasText: /COM\d+/ }).first();
    await label.waitFor();
    com = (await label.innerText()).match(/COM\d+/)[0];
    await sleep(3500);
    assert.equal(await p.locator(".box.port strong").getByText(com, { exact: true }).count(), 0, `${com} không hiện hai lần`);
    const script = `$s=New-Object IO.Ports.SerialPort '${com}',9600; $s.ReadTimeout=3000; $s.Open(); $b=[byte[]](${[...cmd("@SCNENA*")]}); $s.Write($b,0,$b.Length); $o=@(); 1..${ok("@SCNENA1").length} | %{ $o+=$s.ReadByte() }; $s.Close(); $o -join ','`;
    const got = execFileSync("powershell.exe", ["-NoProfile", "-Command", script], { encoding: "utf8" }).trim();
    assert.equal(got, [...ok("@SCNENA1")].join(","), "trả lời qua COM ảo");
    console.log(`    ${com} trả lời đúng`);
    await a.shot("e2e-com");
  } else console.log("    chưa cài usbip-win2, bỏ qua");

  step("hỏi lưu rồi mới đóng");
  await p.getByRole("button", { name: "Mới", exact: true }).click();
  await p.getByRole("button", { name: "Ở lại" }).click();
  assert.equal(await p.locator("dialog").count(), 0);
  let exited = false;
  a.child.on("exit", () => (exited = true));
  const closeWindow = () => execFileSync("powershell.exe", ["-NoProfile", "-Command", `(Get-Process -Id ${a.child.pid}).CloseMainWindow()`]);
  closeWindow();
  await p.getByRole("button", { name: "Không lưu" }).waitFor();
  assert.ok(!exited);
  assert.deepEqual(a.problems, []);
  await p.getByRole("button", { name: "Không lưu" }).click().catch(() => {}); // cửa sổ đóng ngay trong lúc bấm
  await until(() => exited, "ứng dụng thoát", 15000);
  // Chỉ xét cổng của bài này: bài khác chạy song song có cổng ảo riêng.
  if (com) assert.ok(!execFileSync("powershell.exe", ["-NoProfile", "-Command", "[IO.Ports.SerialPort]::GetPortNames()"], { encoding: "utf8" }).split(/\s+/).includes(com), `${com} đã được rút`);
  console.log("khung ứng dụng: đạt");
} catch (e) {
  await a.shot("e2e-fail-shell").catch(() => {});
  console.error(e.message, a.problems);
  process.exitCode = 1;
}
await a.close();
