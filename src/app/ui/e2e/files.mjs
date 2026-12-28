// Mở, lưu, xuất log qua hộp thoại Windows; ghi lại từ nhật ký rồi chọn file để phát lại.
import { strict as assert } from "node:assert";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launch, sleep } from "./app.mjs";
import { client, cmd, expectReply, ok, until } from "./lib.mjs";

const dir = mkdtempSync(join(tmpdir(), "framelab-"));
const a = await launch();
const p = a.page;
const dialog = async (button, path) => {
  await p.getByRole("button", { name: button, exact: true }).click();
  const r = spawnSync("powershell.exe", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "e2e/dialog.ps1", String(a.child.pid), path], { encoding: "utf8" });
  assert.equal(r.status, 0, r.stderr);
};
const has = (path, test) => until(() => { try { return test(readFileSync(path, "utf8")); } catch { return false; } }, path);
try {
  await p.getByText("chưa lưu").waitFor();
  await p.getByRole("button", { name: "Thêm thiết bị" }).click();
  await p.getByRole("button", { name: /^Plugins…/ }).click();
  await p.locator("[data-plugin='newland/em27']").getByRole("button", { name: "Thêm", exact: true }).click();
  await p.locator(".side").getByText("Máy quét EM27 (test)").waitFor();
  await p.getByLabel("Địa chỉ lắng nghe").fill("127.0.0.1:9327");
  await dialog("Lưu*", join(dir, "một hai.json"));
  await has(join(dir, "một hai.json"), (t) => JSON.parse(t).devices.length === 1);
  await p.locator(".path", { hasText: "một hai.json" }).waitFor();
  await p.getByRole("button", { name: "Chạy", exact: true }).click();
  await p.getByRole("button", { name: "Dừng", exact: true }).waitFor();
  const c = await client(9327);
  for (const s of ["@SCNENA*", "@SCNMOD*"]) { await expectReply(c, cmd(s), ok(s === "@SCNENA*" ? "@SCNENA1" : "@SCNMOD2"), s); await sleep(100); }
  await sleep(200);
  await dialog("Xuất chữ", join(dir, "log.txt"));
  await has(join(dir, "log.txt"), (t) => t.includes("Máy quét EM27 (test)\tnhận\t") && t.includes("Đã kết nối"));
  await dialog("Xuất lưu lượng", join(dir, "x.jsonl"));
  await has(join(dir, "x.jsonl"), (t) => t.trim().split("\n").length === 5);
  c.socket.destroy();
  await p.locator(".side").getByText("Phát lại").click();
  await dialog("Chọn file…", join(dir, "x.jsonl"));
  await until(async () => (await p.getByLabel("File ghi").inputValue()) === join(dir, "x.jsonl"), "đã chọn file");
  await p.getByLabel("Địa chỉ lắng nghe").fill("127.0.0.1:9328");
  await p.getByRole("button", { name: "Bắt đầu phát lại" }).click();
  await p.getByRole("button", { name: "Dừng phát lại" }).waitFor();
  const r = await client(9328);
  await expectReply(r, cmd("@SCNENA*"), ok("@SCNENA1"), "phát lại bản xuất từ nhật ký");
  await p.getByRole("button", { name: "Mới", exact: true }).click();
  await p.getByText("chưa lưu").waitFor();
  await dialog("Mở", join(dir, "một hai.json"));
  await p.locator(".side").getByText("Máy quét EM27 (test)").waitFor();
  assert.deepEqual(a.problems, []);
  console.log("file và hộp thoại: đạt");
} catch (e) {
  await a.shot("e2e-fail-files").catch(() => {});
  console.error("file:", e.message, a.problems);
  process.exitCode = 1;
}
await a.close();
