// usbip-win 0.3.6 cho Windows cũ hơn 1903. Driver giữ nguyên bản đã được Microsoft ký; usbip.exe và attacher.exe
// build từ mã nguồn cùng commit với bản vá ở đây, vì file họ phát hành không khớp với mã nguồn công bố.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const commit = "0d93d7459ea79c07f06cf7bef7da0a595bad4219";
const release = {
  url: "https://github.com/cezanne/usbip-win/releases/download/v0.3.6-dev/usbip-win-0.3.6-dev.zip",
  sha256: "489daccb3ddffb1ec83ab6e0a4f56a8b13a9af34ca4f9bf445357053aad46dc2",
};
const signed = ["usbip_root.inf", "usbip_vhci.cat", "usbip_vhci.inf", "usbip_vhci.sys", "usbip_vhci_ude.cat", "usbip_vhci_ude.inf", "usbip_vhci_ude.sys"];
const sha256 = (b) => createHash("sha256").update(b).digest("hex");

function msbuild() {
  const where = join(process.env["ProgramFiles(x86)"], "Microsoft Visual Studio", "Installer", "vswhere.exe");
  const root = execFileSync(where, ["-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"], { encoding: "utf8" }).trim();
  if (!root) throw new Error("cần Visual Studio có công cụ C++");
  const vc = join(root, "MSBuild", "Microsoft", "VC");
  const sets = readdirSync(vc).flatMap((v) => { const d = join(vc, v, "Platforms", "x64", "PlatformToolsets"); return existsSync(d) ? readdirSync(d) : []; });
  const toolset = sets.filter((s) => /^v14\d$/.test(s)).sort().pop();
  return { exe: join(root, "MSBuild", "Current", "Bin", "MSBuild.exe"), toolset };
}

/** Trả về thư mục có đủ file của `driver-old`. Làm một lần cho mỗi bản vá. */
export async function oldDriver(cache) {
  const patch = join(here, "framelab.patch");
  const done = join(cache, `usbip-win-${sha256(readFileSync(patch)).slice(0, 12)}`);
  if (existsSync(done)) return done;
  const work = join(cache, "usbip-win-work");
  rmSync(work, { recursive: true, force: true });
  const [src, zip, made] = [join(work, "src"), join(work, "zip"), join(work, "made")];
  for (const d of [src, zip, made]) mkdirSync(d, { recursive: true });

  const r = await fetch(release.url);
  if (!r.ok) throw new Error(`tải usbip-win: HTTP ${r.status}`);
  const bytes = Buffer.from(await r.arrayBuffer());
  if (sha256(bytes) !== release.sha256) throw new Error("usbip-win tải về không đúng bản gốc");
  writeFileSync(join(work, "release.zip"), bytes);
  execFileSync("C:\\Windows\\System32\\tar.exe", ["-xf", join(work, "release.zip"), "-C", zip]);
  for (const f of signed) cpSync(join(zip, f), join(made, f));

  const git = (...a) => execFileSync("git", ["-C", src, "-c", "core.autocrlf=false", "-c", "core.safecrlf=false", ...a], { encoding: "utf8" }).trim();
  git("init", "-q");
  git("fetch", "-q", "--depth", "1", "https://github.com/cezanne/usbip-win.git", commit);
  git("checkout", "-q", "FETCH_HEAD");
  if (git("rev-parse", "HEAD") !== commit) throw new Error("mã nguồn usbip-win không đúng commit");
  git("apply", patch);
  cpSync(join(here, "README.md"), join(src, "FRAMELAB.md"));
  git("add", "-A");
  // Mã nguồn đi kèm phải đúng với thứ được build, kể cả bản vá.
  execFileSync("git", ["-C", src, "archive", "--format=zip", "-o", join(made, "source.zip"), git("write-tree")]);

  const { exe, toolset } = msbuild();
  // /MT: máy kia không cần cài thêm Visual C++.
  const env = { ...process.env, _CL_: "/MT" };
  for (const p of ["usbip", "attacher"]) execFileSync(exe, [join(src, "userspace", "src", p, `${p}.vcxproj`), "-nologo", "-v:q", "-p:Configuration=Release", "-p:Platform=x64", `-p:PlatformToolset=${toolset}`, "-p:WindowsTargetPlatformVersion=10.0", `-p:SolutionDir=${src}\\`], { stdio: "inherit", env });
  for (const f of ["usbip.exe", "attacher.exe"]) {
    const b = readFileSync(join(src, "Release", "x64", f));
    if (/vcruntime140/i.test(b.toString("latin1"))) throw new Error(`${f} còn cần Visual C++ Redistributable`);
    writeFileSync(join(made, f), b);
  }
  const version = execFileSync(join(made, "usbip.exe"), ["version"], { encoding: "utf8" });
  if (!version.includes("0.3.6")) throw new Error(`usbip-win báo phiên bản lạ: ${version}`);
  cpSync(join(src, "LICENSE"), join(made, "LICENSE.txt"));
  renameSync(made, done);
  rmSync(work, { recursive: true, force: true });
  return done;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) console.log(await oldDriver("C:\\temp_build\\framelab-release\\cache"));
