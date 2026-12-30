// com0com 3.0.0.0 (GPL-2.0) cho cổng COM ảo trên Windows cũ hơn 1903: bộ cài có chữ ký, giữ nguyên, kèm mã nguồn
// do chính tác giả phát hành.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const base = "https://downloads.sourceforge.net/project/com0com/com0com/3.0.0.0/";
const files = {
  "com0com-3.0.0.0-i386-and-x64-signed.zip": "6e5d4359865277430d4ae88c73fb7e648a0ed8e81aea5002478179cfcb0bb0e1",
  "com0com-3.0.0.0.zip": "6751e911f73980b23cc878a456eb99d1dc6d0603c11c1d3ced109abe1c556380",
};
const setup = "Setup_com0com_v3.0.0.0_W7_x64_signed.exe";

/** SourceForge đưa tới một máy chủ khác nhau mỗi lần, nên hỏng thì thử lại. */
async function download(name) {
  for (let i = 1; ; i++) {
    try {
      const r = await fetch(base + name);
      if (!r.ok) throw new Error(`HTTP ${r.status}`);
      const b = Buffer.from(await r.arrayBuffer());
      if (createHash("sha256").update(b).digest("hex") !== files[name]) throw new Error("không đúng bản gốc");
      return b;
    } catch (e) {
      if (i === 5) throw new Error(`tải ${name}: ${e.message}`);
      await sleep(5000 * i);
    }
  }
}

/** Trả về thư mục có đủ file của `driver-com0com`. */
export async function com0com(cache) {
  const done = join(cache, "com0com-3.0.0.0");
  if (existsSync(done)) return done;
  const work = join(cache, "com0com-work");
  rmSync(work, { recursive: true, force: true });
  const made = join(work, "made");
  mkdirSync(made, { recursive: true });
  for (const f of Object.keys(files)) {
    writeFileSync(join(work, f), await download(f));
    execFileSync("C:\\Windows\\System32\\tar.exe", ["-xf", join(work, f), "-C", work]);
  }
  cpSync(join(work, setup), join(made, setup));
  cpSync(join(work, "com0com-3.0.0.0", "license.txt"), join(made, "LICENSE.txt"));
  cpSync(join(work, "com0com-3.0.0.0.zip"), join(made, "source.zip"));
  renameSync(made, done);
  rmSync(work, { recursive: true, force: true });
  return done;
}
