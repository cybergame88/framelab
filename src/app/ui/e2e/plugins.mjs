// Kho plugin: xếp theo hãng, tìm, xem chi tiết, thêm thiết bị rồi chạy thật; bản kèm khi không có mạng.
import { strict as assert } from "node:assert";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { launch } from "./app.mjs";
import { client, cmd, expectReply, ok, until } from "./lib.mjs";

const listed = JSON.parse(readFileSync(join(process.env.FRAMELAB_SOURCE, "../plugins/index.json"), "utf8")).plugins;
let a, p, step = "";
const button = (n) => p.getByRole("button", { name: n, exact: true });
const store = async () => { await button("Thêm thiết bị").click(); await p.locator(".addmenu .menu").getByRole("button", { name: /^Plugins…/ }).click(); };
const cards = () => p.locator("[data-plugin]").evaluateAll((x) => x.map((e) => e.dataset.plugin));
try {
  a = await launch();
  p = a.page;
  step = "danh sách theo hãng";
  assert.equal(await p.locator(".side > button").filter({ hasText: "Plugins" }).count(), 0, "chỉ nằm trong Thêm thiết bị");
  await button("Thêm thiết bị").click();
  const menu = await p.locator(".addmenu .menu").innerText();
  assert.ok(!/EM27|Cân/.test(menu), menu);
  await p.locator(".addmenu .menu").getByRole("button", { name: /^Plugins…/ }).click();
  await p.locator("[data-plugin]").first().waitFor();
  assert.deepEqual((await cards()).sort(), listed.map((x) => x.id).sort());
  await p.getByRole("region", { name: "Newland", exact: true }).getByText("Máy quét EM27 (test)", { exact: true }).waitFor();
  await a.shot("plugins");

  step = "lọc và tìm";
  await p.locator(".shelves > nav").getByRole("button", { name: /^Newland/ }).click();
  assert.ok((await cards()).every((id) => id.startsWith("newland/")));
  await p.locator(".shelves > nav").getByRole("button", { name: /^Tất cả/ }).click();
  await p.getByLabel("Tìm thiết bị").fill("em27");
  assert.deepEqual(await cards(), ["newland/em27"]);
  await p.getByLabel("Tìm thiết bị").fill("khong co gi");
  await p.getByText("Không có thiết bị nào khớp.").waitFor();
  await p.getByLabel("Tìm thiết bị").fill("");

  step = "chi tiết, thêm hai lần, chạy";
  await p.locator("[data-plugin='newland/em27']").getByRole("button", { name: "Chi tiết" }).click();
  await p.locator(".plugininfo").getByText("Settings, Barcode").waitFor();
  await a.shot("plugin-details");
  await button("Thêm vào project").click();
  await p.locator(".side").getByText("Máy quét EM27 (test)", { exact: true }).waitFor();
  await store();
  await p.locator("[data-plugin='newland/em27']").getByRole("button", { name: "Thêm", exact: true }).click();
  await until(async () => (await p.locator(".side .lamp").count()) === 2, "hai thiết bị");
  assert.match(await p.getByLabel("Địa chỉ lắng nghe").inputValue(), /^127\.0\.0\.1:\d+$/);
  await p.getByLabel("Địa chỉ lắng nghe").fill("127.0.0.1:9733");
  await p.locator(".pagehead").getByRole("button", { name: "Chạy", exact: true }).click();
  await p.locator(".pagehead").getByRole("button", { name: "Dừng", exact: true }).waitFor();
  const c = await client(9733);
  await expectReply(c, cmd("@SCNENA*"), ok("@SCNENA1"), "thiết bị từ plugin");
  c.socket.destroy();
  assert.deepEqual(a.problems, []);
  await a.close();

  step = "không có mạng và không có bản kèm";
  a = await launch(undefined, { env: { FRAMELAB_PLUGINS: "http://127.0.0.1:9" } });
  p = a.page;
  await store();
  // Chạy từ gói phát hành thì có bản kèm; từ thư mục build thì báo lỗi.
  await p.getByText(/đang dùng bản kèm trong gói|Chưa tải được danh mục/).first().waitFor({ timeout: 20000 });
  await a.shot("plugins-offline");
  console.log("kho plugin: đạt");
} catch (e) {
  await a?.shot("e2e-fail-plugins").catch(() => {});
  console.error(`kho plugin, bước "${step}":`, e.message, a?.problems);
  process.exitCode = 1;
}
await a?.close();
