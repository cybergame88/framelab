// Kiểm tra các plugin và ghi danh mục index.json mà ứng dụng tải về:  node plugins/index.mjs
// Thêm --check để chỉ kiểm tra danh mục có đúng với các plugin không (dùng trong GitHub Actions).
import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const dirs = (at) => readdirSync(at, { withFileTypes: true }).filter((e) => e.isDirectory()).map((e) => e.name).sort();
// Danh mục luôn tính theo LF, như file trên GitHub.
const text = (path) => readFileSync(path, "utf8").replaceAll("\r\n", "\n");
const errors = [];
const plugins = [];

for (const maker of dirs(here)) for (const device of dirs(join(here, maker))) {
  const id = `${maker}/${device}`;
  const bad = (why) => errors.push(`${id}: ${why}`);
  if (!/^[a-z0-9-]+\/[a-z0-9-]+$/.test(id)) bad("tên thư mục chỉ gồm chữ thường, số và dấu gạch ngang");
  const [info, project] = ["plugin.json", "device.json"].map((f) => join(here, maker, device, f));
  if (!existsSync(info) || !existsSync(project)) { bad("cần có plugin.json và device.json"); continue; }
  let p, d;
  try { p = JSON.parse(text(info)); d = JSON.parse(text(project)); } catch (e) { bad(e.message); continue; }
  const known = ["name", "manufacturer", "model", "version", "author", "kind", "description", "connection", "usb", "needs", "texts"];
  for (const k of Object.keys(p)) if (!known.includes(k)) bad(`không có mục '${k}'`);
  for (const k of ["name", "kind", "description"]) if (!p[k]?.en) bad(`${k} cần có ít nhất tiếng Anh (en)`);
  for (const k of ["manufacturer", "author"]) if (typeof p[k] !== "string" || !p[k].trim()) bad(`thiếu ${k}`);
  for (const k of ["version", ...(p.needs ? ["needs"] : [])]) if (!/^\d+\.\d+\.\d+$/.test(p[k] ?? "")) bad(`${k} phải có dạng 1.0.0`);
  if (p.usb && !(Array.isArray(p.usb) && p.model && p.usb.every((u) => /^[0-9A-F]{4}:[0-9A-F]{4}$/.test(u)))) bad("usb phải là danh sách mã như \"1EAB:1D06\", và cần có model");
  if (d.devices?.length !== 1 || d.bridges?.length) bad("device.json phải có đúng một thiết bị và không có cầu nối");
  if (d.devices?.[0]?.record) bad("bỏ 'record' khỏi device.json");
  for (const t of Object.keys(p.texts ?? {})) if (!text(project).includes(JSON.stringify(t))) bad(`texts: không có chữ '${t}' trong device.json`);
  const body = Buffer.from(text(project));
  plugins.push({ id, ...p, size: body.length, sha256: createHash("sha256").update(body).digest("hex") });
}
const makers = new Map();
for (const p of plugins) {
  const maker = p.id.split("/")[0];
  if (makers.has(maker) && makers.get(maker) !== p.manufacturer) errors.push(`${p.id}: cùng thư mục hãng nhưng ghi hãng khác nhau`);
  makers.set(maker, p.manufacturer);
}
const file = join(here, "index.json");
const index = `${JSON.stringify({ format: 1, plugins }, null, 2)}\n`;
if (!errors.length && process.argv.includes("--check") && (!existsSync(file) || text(file) !== index)) errors.push("index.json đã cũ, chạy: node plugins/index.mjs");
if (errors.length) { console.error(errors.join("\n")); process.exit(1); }
if (!process.argv.includes("--check")) writeFileSync(file, index);
console.log(`${plugins.length} plugin của ${makers.size} hãng`);
