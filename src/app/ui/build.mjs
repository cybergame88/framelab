// Build giao diện ngoài OneDrive: chép nguồn sang C:\temp_build\framelab-ui, cài gói và build ở đó.
//   node build.mjs          -> C:\temp_build\framelab-ui\dist (Tauri nhúng thư mục này)
//   node build.mjs --e2e    -> build rồi chạy e2e/*.mjs trên ứng dụng thật
import { spawnSync } from "node:child_process";
import { cpSync, existsSync, readFileSync, rmSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const source = dirname(fileURLToPath(import.meta.url));
const root = process.env.FRAMELAB_UI_BUILD ?? "C:\\temp_build\\framelab-ui";
const work = join(root, "work");
const run = (command, env = {}) => {
  const r = spawnSync(command, { cwd: work, stdio: "inherit", shell: true, env: { ...process.env, ...env } });
  if (r.status !== 0) process.exit(r.status ?? 1);
};

mkdirSync(work, { recursive: true });
for (const d of ["src", "e2e"]) rmSync(join(work, d), { recursive: true, force: true });
for (const f of ["src", "e2e", "index.html", "package.json", "package-lock.json", "tsconfig.json", "vite.config.ts"])
  if (existsSync(join(source, f))) cpSync(join(source, f), join(work, f), { recursive: true });

// Chỉ cài lại khi danh sách gói đổi.
const wanted = readFileSync(join(work, "package.json"), "utf8") + (existsSync(join(work, "package-lock.json")) ? readFileSync(join(work, "package-lock.json"), "utf8") : "");
const stamp = join(work, "node_modules", ".framelab-stamp");
if (!existsSync(stamp) || readFileSync(stamp, "utf8") !== wanted) {
  run(existsSync(join(work, "package-lock.json")) ? "npm ci --no-audit --no-fund" : "npm install --no-audit --no-fund");
  cpSync(join(work, "package-lock.json"), join(source, "package-lock.json"));
  writeFileSync(stamp, readFileSync(join(work, "package.json"), "utf8") + readFileSync(join(work, "package-lock.json"), "utf8"));
}
run("npx tsc --noEmit");
run("npx vite build");
if (process.argv.includes("--e2e")) run("node e2e/run.mjs", { FRAMELAB_SOURCE: join(source, "..", "..") });
