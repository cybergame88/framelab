// Mở ứng dụng thật và điều khiển qua cổng gỡ lỗi của WebView2.
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "playwright-core";

export const exe = process.env.FRAMELAB_EXE ?? "C:\\temp_build\\framelab\\release\\framelab-app.exe";
export const shots = "C:\\temp_build\\framelab-ui\\shots";
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let nextPort = 20000 + (process.pid % 20000);

export async function launch(project, { dark = false, lang = "vi", args = "", data = mkdtempSync(join(tmpdir(), "framelab-data-")), flags = [], env = {} } = {}) {
  if (!existsSync(exe)) throw new Error(`chưa có ${exe}, chạy cargo build --release -p framelab-app trước`);
  const port = nextPort++;
  const child = spawn(exe, [...flags, ...(project ? [project] : [])], {
    env: { ...process.env, ...(process.env.FRAMELAB_SOURCE && { FRAMELAB_PLUGINS: join(process.env.FRAMELAB_SOURCE, "../plugins") }), ...env, FRAMELAB_DATA: data, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} ${args}`, WEBVIEW2_USER_DATA_FOLDER: mkdtempSync(join(tmpdir(), "framelab-e2e-")) },
  });
  let browser;
  for (let i = 0; !browser; i++) {
    try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`); } catch (e) { if (i > 60) { child.kill(); throw e; } await sleep(150); }
  }
  const page = browser.contexts()[0].pages()[0];
  const problems = [];
  page.on("pageerror", (e) => problems.push(String(e)));
  page.on("console", (m) => ["error", "warning"].includes(m.type()) && problems.push(m.text()));
  await page.emulateMedia({ colorScheme: dark ? "dark" : "light" });
  const brand = page.getByText("FrameLab", { exact: true }).first();
  await brand.waitFor();
  await page.evaluate((l) => localStorage.setItem("lang", l), lang);
  await sleep(500); // tải lại lúc đang có lời gọi sang Rust thì Tauri báo lỗi giả
  await page.reload();
  await brand.waitFor();
  problems.length = 0;
  page.setDefaultTimeout(5000);
  mkdirSync(shots, { recursive: true });
  return {
    page, child, problems, port,
    shot: (name) => page.screenshot({ path: join(shots, `${name}.png`) }),
    close: async () => { await browser.close().catch(() => {}); child.kill(); },
  };
}
