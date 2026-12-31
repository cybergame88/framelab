// File ghi lưu lượng nằm ngoài thư mục project: hỏi một lần rồi nhớ. Đường dẫn mạng: không chạy.
import { strict as assert } from "node:assert";
import { existsSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launch, sleep } from "./app.mjs";
import { until } from "./lib.mjs";

const dir = mkdtempSync(join(tmpdir(), "framelab-rec-"));
mkdirSync(join(dir, "project"));
const device = (name, record) => ({ name, transport: { type: "tcpServer", listen: "127.0.0.1:0" }, framing: { type: "raw" }, messages: {}, flow: { initial: "a", states: { a: { on: [] } } }, record });
const path = join(dir, "project", "p.json");
writeFileSync(path, JSON.stringify({ schemaVersion: 1, devices: [device("Trong", "trong.jsonl"), device("Ngoài", "..\\ngoai.jsonl"), device("Mạng", "\\\\127.0.0.1\\khong-co\\a.jsonl")], bridges: [] }));
const outside = join(dir, "ngoai.jsonl");
const a = await launch(path);
const p = a.page;
const button = (name) => p.getByRole("button", { name, exact: true });
const open = (name) => p.locator(".side").getByText(name, { exact: true }).click();
try {
  await open("Trong");
  await button("Chạy").click();
  await button("Dừng").waitFor();
  assert.ok(existsSync(join(dir, "project", "trong.jsonl")));

  await open("Ngoài");
  await button("Chạy").click();
  await p.getByRole("heading", { name: "Ghi lưu lượng ra ngoài thư mục project?" }).waitFor();
  await p.getByText(outside, { exact: true }).waitFor();
  await a.shot("record-outside");
  await button("Không chạy").click();
  await sleep(500);
  assert.ok(!existsSync(outside), "chưa đồng ý thì không tạo file");
  await button("Chạy").click();
  await button("Cho ghi vào file này").click();
  await button("Dừng").waitFor();
  await until(() => existsSync(outside), "file ghi ở ngoài");
  await button("Dừng").click();
  await button("Chạy").click();
  await button("Dừng").waitFor(); // không hỏi lại

  await open("Mạng");
  await p.getByText(/không ghi vào đường dẫn mạng được/).first().waitFor();
  assert.deepEqual(a.problems, []);
  console.log("file ghi ngoài thư mục: đạt");
} catch (e) {
  await a.shot("e2e-fail-records").catch(() => {});
  console.error("records:", e.message, a.problems);
  process.exitCode = 1;
}
await a.close();
