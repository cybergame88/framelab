// Chạy song song các bài kiểm tra trên ứng dụng thật.
import { spawn } from "node:child_process";
const codes = await Promise.all(["build-em27", "shell", "files", "language", "remote", "always", "desktop", "help", "plugins", "modbus", "usb", "usb-guard", "records"].map((n) => new Promise((r) => spawn(process.execPath, [`e2e/${n}.mjs`], { stdio: "inherit" }).on("exit", r))));
process.exit(codes.some(Boolean) ? 1 : 0);
