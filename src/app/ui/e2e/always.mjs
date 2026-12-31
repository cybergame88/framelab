// Máy B luôn sẵn sàng: mã cố định, tự chia sẻ lại sau khi mở lại; máy A được báo khi đường mạng quá chậm.
import { strict as assert } from "node:assert";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launch } from "./app.mjs";
import { client, cmd, expectReply, ok, until } from "./lib.mjs";

const dir = mkdtempSync(join(tmpdir(), "framelab-always-"));
const project = JSON.parse(readFileSync(join(process.env.FRAMELAB_SOURCE, "examples/em27.json"), "utf8"));
project.devices[0].transport.listen = "127.0.0.1:9727";
// Thiết bị chạy ở máy A, để nó còn đó khi máy B mở lại.
writeFileSync(join(dir, "a.json"), JSON.stringify(project));
const data = mkdtempSync(join(tmpdir(), "framelab-data-"));
const good = "Kho so 5, tu ben trai";
// Mức 0 ms: đường nào cũng thành quá chậm.
let [b, a] = await Promise.all([launch(null, { data }), launch(join(dir, "a.json"), { env: { FRAMELAB_SLOW_MS: "0" } })]);
const button = (x, name) => x.page.getByRole("button", { name, exact: true });
const nav = (x) => x.page.locator(".side > button", { hasText: "Từ xa" }).first().click();
let step = "";
try {
  step = "B đặt mã cố định";
  await button(a, "Chạy tất cả").click();
  await nav(b);
  await b.page.getByLabel("Tên máy này").fill("Máy B");
  await b.page.getByLabel("Relay", { exact: true }).selectOption("none");
  await button(b, "Thêm thiết bị chia sẻ").click();
  await b.page.getByLabel("Tên thiết bị").fill("em27");
  await b.page.getByLabel("Kiểu kết nối").selectOption("tcpClient");
  await b.page.getByLabel("Địa chỉ").fill("127.0.0.1:9727");
  await button(b, "Bắt đầu chia sẻ").click();
  await b.page.getByLabel("Tự chia sẻ lại khi mở FrameLab").click();
  await until(() => existsSync(join(data, "share", "auto")), "nhớ lựa chọn");
  await button(b, "Đặt mã cố định…").click();
  const password = b.page.getByLabel("Đặt mật khẩu");
  await password.fill("123456789012");
  await button(b, "Bật mã cố định").click();
  await b.page.locator(".toast.error").getByText(/dễ đoán/).waitFor();
  await button(b, "Tạo mật khẩu ngẫu nhiên").click();
  assert.match(await password.inputValue(), /^([a-z2-9]{4}-){3}[a-z2-9]{4}$/);
  await b.shot("fixed-setup");
  await password.fill(good);
  await button(b, "Bật mã cố định").click();
  const shown = b.page.getByRole("textbox", { name: "Mã cố định" });
  await shown.waitFor();
  const code = await shown.inputValue();
  assert.match(code, /^FRAMELAB1-/);
  await shown.scrollIntoViewIfNeeded();
  await b.shot("fixed-on");

  step = "A vào bằng mật khẩu";
  await nav(a);
  await a.page.getByLabel("Mã mời").fill(code);
  const enter = a.page.getByLabel("Mật khẩu");
  await enter.waitFor();
  assert.ok(await button(a, "Ghép nối").isDisabled());
  await enter.fill("sai mat khau roi");
  await button(a, "Ghép nối").click();
  await a.page.locator(".toast.error").getByText(/mật khẩu sai/).waitFor();
  await a.shot("fixed-enter");
  await enter.fill(good);
  await button(a, "Ghép nối").click();
  await a.page.locator(".toast.ok").getByText(/Đã ghép nối với Máy B/).waitFor();
  assert.equal(await b.page.getByRole("alert").getByText(/xin dùng/).count(), 0);
  await b.page.getByText("vào bằng mã cố định", { exact: true }).waitFor();

  step = "báo đường mạng chậm";
  await a.page.getByLabel("Địa chỉ lắng nghe").fill("127.0.0.1:9728");
  await a.page.locator(".pagehead").getByRole("button", { name: "Chạy", exact: true }).click();
  await a.page.locator(".toast.info").getByText(/Đường mạng tới Máy B\/em27 quá chậm/).waitFor({ timeout: 20000 });
  await a.page.locator(".errors").getByText(/^Đường mạng quá chậm/).waitFor();
  await until(async () => (await a.page.locator(".rows").innerText()).includes("Đường mạng tới Máy B/em27 quá chậm"), "có trong log");
  await a.shot("slow");
  await a.page.locator(".side > button", { hasText: "Sơ đồ" }).click();
  await a.page.locator(".wirelabel", { hasText: "quá chậm" }).waitFor();
  const c = await client(9728);
  await expectReply(c, cmd("@SCNENA*"), ok("@SCNENA1"), "dùng được");

  step = "mở lại B";
  assert.deepEqual(b.problems, []);
  await b.close();
  await until(() => c.closed(), "phần mềm thấy mất kết nối", 15000);
  b = await launch(null, { data, flags: ["--tray"] });
  const again = async () => {
    try { const d = await client(9728); await expectReply(d, cmd("@SCNENA*"), ok("@SCNENA1"), "sau khi mở lại"); return true; } catch { return false; }
  };
  await until(again, "A dùng lại được mà không ai bấm gì", 30000);

  step = "đổi thiết bị thì hỏi lại";
  assert.deepEqual(b.problems, []);
  await b.close();
  const saved = join(data, "share", "share.json");
  // Cùng tên, địa chỉ khác (vẫn tới thiết bị đó, để thấy nó chạy lại sau khi cho phép).
  writeFileSync(saved, readFileSync(saved, "utf8").replace("127.0.0.1:9727", "localhost:9727"));
  b = await launch(null, { data });
  await nav(b);
  await b.page.getByRole("alert").getByText(/^Cho phép lại .* dùng: em27 \(điều khiển\)\?$/).waitFor({ timeout: 20000 });
  await b.page.getByText(/Thiết bị đã đổi từ lúc đặt mã/).waitFor();
  await until(async () => (await a.page.locator(".rows").innerText()).includes("cho phép lại"), "lý do trong log của A");
  assert.ok(!(await again()));
  await b.shot("allow-again");
  await button(b, "Cho phép").click();
  await until(again, "dùng lại được sau khi cho phép", 30000);

  step = "thu hồi thì tắt mã";
  await nav(b);
  await b.page.getByRole("textbox", { name: "Mã cố định" }).waitFor();
  await button(b, "Thu hồi").click();
  await b.page.locator(".toast.info").getByText(/tắt mã cố định/).waitFor();
  await button(b, "Đặt mã cố định…").waitFor();
  assert.deepEqual([...a.problems, ...b.problems], []);
  console.log("luôn sẵn sàng: đạt");
} catch (e) {
  await Promise.all([a.shot("e2e-fail-always-a"), b.shot("e2e-fail-always-b")]).catch(() => {});
  console.error(`luôn sẵn sàng, bước "${step}":`, e.message, a.problems, b.problems);
  process.exitCode = 1;
}
await Promise.all([a.close(), b.close()]);
