// Ký thông tin cập nhật cho gói đã đóng xong:  node src/release/sign.mjs [thư mục có file zip]
// Chạy riêng, sau make.mjs, và không dùng gói ngoài nào: mã của bên thứ ba chạy lúc build không được thấy khoá ký.
// Trên GitHub Actions việc này nằm ở một job khác, chỉ nhận file zip từ job build.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { signer } from "./key.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const out = process.argv[2] ?? "C:\\temp_build\\framelab-release";
const { version, ...notes } = JSON.parse(readFileSync(join(here, "notes.json"), "utf8"));
if (!readFileSync(join(here, "../Cargo.toml"), "utf8").split(/\r?\n/).includes(`version = "${version}"`)) throw new Error(`notes.json đang viết cho bản ${version}, khác với Cargo.toml`);

const key = signer();
if (!key) throw new Error("thiếu khoá ký: xem key.mjs, trên GitHub thì thêm secret FRAMELAB_SIGNING_KEY");
if (!readFileSync(join(here, "../crates/framelab-io/src/update.rs"), "utf8").includes(`"${key.publicKey}"`)) throw new Error("khoá ký không khớp với khoá công khai trong update.rs");

const file = `FrameLab-${version}-x64.zip`;
const zip = readFileSync(join(out, file));
const manifest = Buffer.from(JSON.stringify({ version, file, size: zip.length, sha256: createHash("sha256").update(zip).digest("hex"), notes }, null, 2));
writeFileSync(join(out, "update.json"), manifest);
writeFileSync(join(out, "update.json.sig"), key.sign(manifest));
console.log(`đã ký thông tin cập nhật cho ${version}`);
