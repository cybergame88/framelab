// Khoá ký bản cập nhật. Ứng dụng chỉ nhận bản cập nhật có chữ ký khớp với khoá công khai trong framelab-io/src/update.rs.
//   node release/key.mjs     tạo khoá nếu chưa có, in khoá công khai và chỗ cất khoá riêng
// Không đưa khoá riêng vào repo. Mất nó thì các bản đã cài không cập nhật được nữa, nên hãy giữ một bản sao an toàn.
import { createPrivateKey, createPublicKey, generateKeyPairSync, sign } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

export const keyFile = join(homedir(), ".framelab", "update-key.pem");
const hex = (key) => createPublicKey(key).export({ type: "spki", format: "der" }).subarray(-32).toString("hex");

/** Khoá từ biến môi trường (GitHub Actions) hoặc từ máy này; null khi không có. */
export function signer() {
  const pem = process.env.FRAMELAB_SIGNING_KEY || (existsSync(keyFile) ? readFileSync(keyFile, "utf8") : "");
  if (!pem.trim()) return null;
  const key = createPrivateKey(pem);
  return { publicKey: hex(key), sign: (bytes) => sign(null, bytes, key).toString("hex") };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (!existsSync(keyFile)) {
    mkdirSync(dirname(keyFile), { recursive: true });
    writeFileSync(keyFile, generateKeyPairSync("ed25519").privateKey.export({ type: "pkcs8", format: "pem" }), { flag: "wx" });
  }
  console.log(`khoá công khai: ${hex(createPrivateKey(readFileSync(keyFile, "utf8")))}\nkhoá riêng:     ${keyFile}`);
}
