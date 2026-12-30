// Chụp lại mọi ảnh trong hướng dẫn, đủ ba ngôn ngữ, từ ứng dụng thật:  node e2e/pictures.mjs
// Ảnh ghi vào src/app/ui/src/help/img. Chạy lại khi giao diện đổi, rồi build lại.
// Cổng COM và driver là dữ liệu mẫu, để ảnh không lộ gì của máy đang chụp.
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launch, sleep } from "./app.mjs";
import { client } from "./lib.mjs";

const ui = join(process.env.FRAMELAB_SOURCE, "app/ui/src");
const out = join(ui, "help/img");
mkdirSync(out, { recursive: true });
const source = readFileSync(join(ui, "i18n.ts"), "utf8");
const words = new Function(`return ${source.slice(source.indexOf("const words = {") + 14, source.indexOf("} satisfies") + 1)}`)();
const names = {
  vi: { device: "Nhiệt kế", bridge: "Cân thật", ok: "Bình thường", hot: "Quá nóng", heat: "Làm nóng", cool: "Làm nguội", pc: "PC-B" },
  en: { device: "Thermometer", bridge: "Real scale", ok: "Normal", hot: "Too hot", heat: "Heat up", cool: "Cool down", pc: "PC-B" },
  zh: { device: "温度计", bridge: "真实电子秤", ok: "正常", hot: "过热", heat: "加热", cool: "降温", pc: "PC-B" },
};

async function run(lang, tcp) {
  const n = names[lang];
  const t = (key) => (lang === "vi" ? key : words[key][lang === "en" ? 0 : 1]);
  const answer = { event: { received: "Ask" }, do: [{ send: "Answer" }] };
  const project = {
    schemaVersion: 1,
    devices: [{
      name: n.device,
      transport: { type: "tcpServer", listen: `127.0.0.1:${tcp}` },
      framing: { type: "delimiter", end: "0D 0A" },
      variables: { temp: 23.5 },
      messages: {
        Ask: { fields: [{ const: "54 45 4D 50 3F" }] },
        Answer: { fields: [{ const: "54 45 4D 50 3D" }, { type: "string", name: "value", value: "$temp" }] },
      },
      flow: { scope: "device", initial: n.ok, states: {
        [n.ok]: { on: [answer, { event: { button: n.heat }, do: [{ assign: { temp: 80 } }], goto: n.hot }] },
        [n.hot]: { on: [{ event: { everyMs: 1000 }, do: [{ send: "Answer" }] }, answer, { event: { button: n.cool }, do: [{ assign: { temp: 23.5 } }], goto: n.ok }] },
      } },
    }],
    bridges: [{ name: n.bridge, a: { type: "serial", port: "virtual", baud: 9600 }, b: { type: "serial", port: "COM5", baud: 9600 } }],
  };
  const file = join(mkdtempSync(join(tmpdir(), "framelab-pictures-")), "demo.json");
  writeFileSync(file, JSON.stringify(project));
  const a = await launch(file, { lang });
  const p = a.page;
  const cdp = await p.context().newCDPSession(p);
  let high = 860;
  const size = (height) => cdp.send("Emulation.setDeviceMetricsOverride", { width: 1360, height: (high = height), deviceScaleFactor: 1, mobile: false });
  await size(860);
  await p.evaluate((label) => {
    const known = [{ instance: "a", com: "COM11", owner: label, present: false }, { instance: "b", com: "COM12", owner: "PLC", present: false }];
    const sample = {
      list_ports: [{ name: "COM5", description: "FT232R USB UART · FTDI", driver: "USB Serial Port", reference: "usb:0403:6001" }],
      driver: { state: "ready", version: "0.9.8.1", canInstall: true },
      virtual_ports: { ports: known, instances: ["a"], taken: { 5: "USB Serial Port" } },
    };
    const real = window.fetch;
    window.fetch = (url, ...rest) => {
      const cmd = String(url).split("/").pop();
      return cmd in sample ? Promise.resolve(new Response(JSON.stringify(sample[cmd]), { headers: { "Content-Type": "application/json", "Tauri-Response": "ok" } })) : real(url, ...rest);
    };
  }, `${n.bridge} a`);
  const button = (key) => p.getByRole("button", { name: t(key), exact: true });
  const nav = (key) => p.locator(".side > button", { hasText: t(key) }).first();
  const tab = (key) => p.getByRole("tab", { name: t(key), exact: true });
  const section = (key) => p.locator("section").filter({ has: p.getByRole("heading", { name: t(key), exact: true }) }).last();
  /** Đánh số từng phần tử rồi chụp vùng `area` (các phần tử cần thấy, hoặc cả cửa sổ). */
  const shot = async (name, marks, area) => {
    await p.mouse.move(700, 5);
    await sleep(350);
    const boxes = [];
    for (const m of marks) boxes.push(await m.first().boundingBox({ timeout: 4000 }));
    const left = area ? (name === "log" ? 0 : 208) : 0;
    await p.evaluate(([boxes, left, top]) => boxes.forEach((b, i) => {
      const ring = Object.assign(document.createElement("div"), { className: "picture-mark" });
      ring.style.cssText = `position:fixed;z-index:9999;left:${b.x - 3}px;top:${b.y - 3}px;width:${b.width + 6}px;height:${b.height + 6}px;border:2px solid #ff4f00;border-radius:6px;pointer-events:none;box-sizing:border-box`;
      const dot = document.createElement("div");
      dot.textContent = i + 1;
      dot.style.cssText = `position:fixed;left:${Math.max(left + 3, b.x - 14)}px;top:${Math.max(top + 3, b.y - 14)}px;width:24px;height:24px;border-radius:50%;background:#ff4f00;color:#121315;font:700 13px/24px "Segoe UI";text-align:center;box-shadow:0 0 0 2px #fff`;
      ring.append(dot);
      document.body.append(ring);
    }), [boxes, left, area && name !== "log" ? 45 : 0]);
    let clip = { x: 0, y: 0, width: 1360, height: high };
    if (area) {
      const all = [];
      for (const l of area) all.push(await l.first().boundingBox());
      all.push(...boxes.map((b) => ({ x: b.x - 6, y: b.y - 6, width: b.width + 12, height: b.height + 12 })));
      const x = Math.max(left, Math.min(...all.map((b) => b.x)) - 10), y = Math.max(45, Math.min(...all.map((b) => b.y)) - 10);
      clip = { x, y, width: Math.min(1360, Math.max(...all.map((b) => b.x + b.width)) + 10) - x, height: Math.min(high, Math.max(...all.map((b) => b.y + b.height)) + 10) - y };
    }
    const { data } = await cdp.send("Page.captureScreenshot", { format: "webp", quality: 86, clip: { ...clip, scale: area ? 1.5 : 1.25 } });
    writeFileSync(join(out, `${lang}-${name}.webp`), Buffer.from(data, "base64"));
    await p.evaluate(() => document.querySelectorAll(".picture-mark").forEach((x) => x.remove()));
  };
  let step = "";
  try {
    step = "connection";
    await p.locator(".side").getByText(n.device).click();
    await tab("Kết nối").click();
    await shot("connection", [p.getByLabel(t("Kiểu kết nối")), p.getByLabel(t("Địa chỉ lắng nghe")), p.getByLabel(t("Cách chia khung")), button("Chạy")], [p.locator(".pagehead"), section("Kết nối"), section("Khung dữ liệu")]);
    step = "chạy";
    await button("Chạy").click();
    await button("Dừng").waitFor();
    const c = await client(tcp);
    const say = async (s) => { c.send(Buffer.from(s)); await sleep(250); };
    await say("TEMP?\r\n");
    await say("HELLO\r\n");
    step = "messages";
    await size(1040);
    await tab("Bản tin và biến").click();
    await p.locator(".sublist").getByText("Answer").click();
    await p.getByLabel(t("Dữ liệu thử")).fill("54 45 4D 50 3F 0D 0A");
    await p.locator(".decoded").waitFor();
    await shot("messages", [p.locator(".sublist"), p.locator(".fields"), p.locator(".preview"), p.locator(".decoder")], [p.locator(".pagehead"), p.locator(".editor")]);
    step = "flow";
    await size(860);
    await tab("Luồng").click();
    await p.locator(".transition").filter({ hasText: n.heat }).first().click();
    await sleep(700);
    const inspector = p.locator(".inspector");
    await shot("flow", [p.locator(".statehead").first(), p.locator(".transition.chosen"), inspector.getByLabel(t("Khi"), { exact: true }), inspector.getByRole("heading", { name: t("Nếu") }), inspector.getByRole("heading", { name: t("Thì") }), inspector.getByRole("heading", { name: t("Rồi chuyển sang") })], [p.locator(".pagehead"), inspector]);
    step = "control";
    await tab("Điều khiển").click();
    await shot("control", ["Trạng thái", "Nút bấm", "Biến", "Gửi tay", "Tạo lỗi"].map(section), [p.locator(".pagehead")]);
    step = "log";
    const row = (text) => p.locator(".rows > *").filter({ hasText: text });
    await shot("log", [...["nhận", "gửi", "lạ"].map((k) => row(t(k)).first().locator("> *").nth(2)), button("Xuất lưu lượng")], [p.locator("section.log")]);
    step = "window";
    await nav("Sơ đồ").click();
    await sleep(900);
    await shot("window", [button("Thêm thiết bị"), p.locator(".react-flow__pane"), button("Chạy tất cả"), p.locator("section.log"), nav("Từ xa"), p.locator(".helpnav")]);
    step = "bridge";
    await p.locator(".side").getByText(n.bridge).click();
    await sleep(300);
    await shot("bridge", [section("Đầu a (phía phần mềm)"), section("Đầu b (phía thiết bị)"), button("Thêm phần mềm dùng chung"), button("Chạy")], [p.locator(".pagehead")]);
    step = "ports";
    if (await p.getByText("Bluetooth").count()) throw new Error("ảnh có dữ liệu thật của máy");
    await nav("Cổng ảo").click();
    await sleep(300);
    await shot("ports", ["Driver", "Cổng ảo của project này", "Cổng ảo khác của FrameLab"].map(section), []);
    step = "plugins";
    await button("Thêm thiết bị").click();
    await p.locator(".addmenu .menu").getByRole("button", { name: /^Plugins/ }).click();
    const card = p.locator("[data-plugin='framelab/scale']");
    await card.waitFor();
    await shot("plugins", [p.locator(".shelves > nav"), p.locator(".store > header input"), card.getByRole("button", { name: t("Thêm"), exact: true }), card.getByRole("button", { name: t("Chi tiết"), exact: true })], [p.locator(".store > header"), p.locator("[data-plugin='newland/em27']")]);
    step = "share";
    await size(1500);
    await nav("Từ xa").click();
    await p.getByLabel(t("Tên máy này")).fill(n.pc);
    await button("Thêm thiết bị chia sẻ").click();
    const share = section("Chia sẻ thiết bị ở máy này");
    await share.scrollIntoViewIfNeeded();
    await shot("share", [share.getByLabel(t("Tên thiết bị")), share.getByLabel(t("Cổng"), { exact: true }), button("Bắt đầu chia sẻ")], [share]);
    c.socket.destroy();
    console.log(lang, "đủ ảnh");
  } catch (e) {
    await a.shot(`pictures-fail-${lang}`).catch(() => {});
    console.error(lang, step, e.message.split("\n").slice(0, 4).join(" "));
    process.exitCode = 1;
  }
  await a.close();
}
await Promise.all([["vi", 9100], ["en", 9101], ["zh", 9102]].map(([l, port]) => run(l, port)));
process.exit();
