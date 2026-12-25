// Hai ứng dụng: máy B chia sẻ một EM27 giả lập, máy A ghép nối bằng mã mời và dùng nó qua cầu nối.
import { strict as assert } from "node:assert";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launch, sleep } from "./app.mjs";
import { client, cmd, expectReply, ok, until } from "./lib.mjs";

const dir = mkdtempSync(join(tmpdir(), "framelab-remote-"));
const project = JSON.parse(readFileSync(join(process.env.FRAMELAB_SOURCE, "examples/em27.json"), "utf8"));
project.devices[0].transport.listen = "127.0.0.1:9527";
writeFileSync(join(dir, "b.json"), JSON.stringify(project));
const capture = join(dir, "ghi.jsonl");
writeFileSync(join(dir, "a.json"), JSON.stringify({ schemaVersion: 1, devices: [], bridges: [] }));

// Camera giả của máy A phát file này; nội dung được ghi khi đã có mã mời.
const video = join(dir, "camera.y4m");
const camera = `--use-fake-ui-for-media-stream --use-fake-device-for-media-stream --use-file-for-fake-video-capture=${video}`;
const [b, a] = await Promise.all([launch(join(dir, "b.json")), launch(join(dir, "a.json"), { args: camera })]);
const button = (x, name) => x.page.getByRole("button", { name, exact: true });
const nav = (x, name) => x.page.locator(".side > button", { hasText: name }).first().click();
let step = "";
try {
  step = "B chia sẻ";
  await button(b, "Chạy tất cả").click();
  await nav(b, "Từ xa");
  await b.page.getByLabel("Tên máy này").fill("Máy B");
  await b.page.getByLabel("Relay", { exact: true }).selectOption("none");
  await button(b, "Thêm thiết bị chia sẻ").click();
  await b.page.getByLabel("Tên thiết bị").fill("em27");
  await b.page.getByLabel("Kiểu kết nối").selectOption("tcpClient");
  await b.page.getByLabel("Địa chỉ").fill("127.0.0.1:9527");
  await b.page.getByLabel("Gửi kèm bản giả lập").selectOption("Newland EM27");
  await b.shot("remote-setup");
  await button(b, "Bắt đầu chia sẻ").click();
  await b.page.getByLabel("Hết hạn sau").selectOption("always");
  await b.page.getByText(/Mã còn hiệu lực tới khi/).waitFor();
  await button(b, "Tạo mã mời").click();
  const code = await b.page.getByLabel("Mã mời vừa tạo").inputValue();
  assert.match(code, /^FRAMELAB1-/);

  step = "A ghép nối";
  await nav(a, "Từ xa");
  await a.page.getByLabel("Mã mời").fill(code.slice(0, 100));
  await a.page.locator(".errors").waitFor();
  const input = a.page.getByLabel("Mã mời");

  step = "mã QR";
  const canvas = b.page.getByRole("img", { name: "Mã QR của mã mời" });
  await canvas.waitFor();
  await until(() => canvas.evaluate((c) => c.width > 400), "vẽ xong mã QR");
  await b.shot("remote-qr");
  const png = Buffer.from(await canvas.evaluate((c) => c.toDataURL("image/png").split(",")[1]), "base64");
  const choose = (name, buffer) => a.page.locator("input[type=file]").setInputFiles({ name, mimeType: "image/png", buffer });
  const read = async (what) => { await until(async () => (await input.inputValue()) === code, what); await input.fill(""); };
  const blank = await a.page.evaluate(() => { const c = document.createElement("canvas"); c.width = c.height = 300; return c.toDataURL("image/png").split(",")[1]; });
  await choose("trong.png", Buffer.from(blank, "base64"));
  await a.page.getByText(/Không thấy mã QR/).waitFor();
  await choose("qr.png", png);
  await read("đọc mã QR từ file ảnh");
  await choose("man-hinh.png", await b.page.screenshot());
  await read("đọc mã QR từ ảnh chụp cả màn hình");
  await b.page.bringToFront();
  await button(b, "Sao chép ảnh QR").click();
  await b.page.getByText("Đã sao chép ảnh").waitFor();
  await a.page.evaluate(async (data) => {
    const t = new DataTransfer();
    t.items.add(new File([Uint8Array.from(atob(data), (c) => c.charCodeAt(0))], "x.png", { type: "image/png" }));
    document.body.dispatchEvent(new ClipboardEvent("paste", { clipboardData: t, bubbles: true, cancelable: true }));
  }, png.toString("base64"));
  await read("đọc mã QR từ ảnh dán vào");
  const luma = Buffer.from(await b.page.evaluate(async (data) => {
    const i = new Image(); i.src = `data:image/png;base64,${data}`; await i.decode();
    const c = document.createElement("canvas"); c.width = 1280; c.height = 720;
    const g = c.getContext("2d"); g.fillStyle = "#888"; g.fillRect(0, 0, 1280, 720);
    g.translate(640, 360); g.rotate(0.12); g.drawImage(i, -300, -300, 600, 600); // cầm hơi nghiêng
    return Array.from(g.getImageData(0, 0, 1280, 720).data.filter((_, k) => k % 4 === 0));
  }, png.toString("base64")));
  const frame = Buffer.concat([Buffer.from("FRAME\n"), luma, Buffer.alloc(1280 * 720 / 2, 128)]);
  writeFileSync(video, Buffer.concat([Buffer.from("YUV4MPEG2 W1280 H720 F30:1 Ip A1:1 C420jpeg\n"), frame, frame, frame]));
  await button(a, "Quét QR bằng camera").click();
  await read("đọc mã QR từ camera");
  assert.equal(await a.page.locator("video").count(), 0, "đọc xong thì tắt camera");

  step = "A ghép nối bằng mã";
  await input.fill(code);
  await a.page.getByText("Máy B mời bạn dùng: em27 (điều khiển, TCP 9527).").waitFor();
  await button(a, "Ghép nối").click();
  await b.page.getByRole("alert").getByText("em27 (điều khiển)").waitFor();
  await nav(b, "Sơ đồ");
  await b.page.locator(".side").getByText("1 yêu cầu").waitFor(); // thấy được từ trang khác
  await nav(b, "Từ xa");
  await b.shot("remote-request");
  await button(b, "Cho phép").click();
  // Ghép nối xong thì thiết bị được tạo sẵn theo cấu hình của máy B.
  await a.page.locator(".toast.ok").getByText(/theo cấu hình của máy đó: em27 \(điều khiển, TCP 9527\)/).waitFor();
  await a.page.locator(".toast.ok").getByText(/bản giả lập để dùng khi máy đó tắt: em27 \(giả lập\)/).waitFor();
  await a.shot("toast-ok");
  assert.equal(await a.page.getByLabel("Địa chỉ lắng nghe").inputValue(), "127.0.0.1:9527");
  const copy = a.page.locator(".side button", { hasText: "em27 (giả lập)" });
  await copy.click();
  await a.page.getByRole("tab", { name: "Kết nối" }).click();
  await a.page.getByLabel("Địa chỉ lắng nghe").fill("127.0.0.1:9530");
  await a.page.getByText("Cấu hình hợp lệ").waitFor();
  await a.page.locator(".side button", { hasText: /^em27$/ }).click();
  await a.page.getByText("TCP 9527", { exact: true }).waitFor();
  await a.shot("remote-created");
  await nav(a, "Từ xa");
  await a.page.locator(".card").getByText("Máy B").waitFor();
  await button(a, "Kiểm tra").click();
  await a.page.getByText("Đang bật").waitFor();
  await a.shot("remote-paired");

  step = "A dùng thiết bị";
  await button(a, "Mở cầu nối").click();
  assert.equal(await a.page.locator(".side button", { hasText: "em27" }).count(), 2, "không tạo trùng");
  await a.page.getByLabel("Địa chỉ lắng nghe").fill("127.0.0.1:9528");
  await a.page.getByLabel(/Ghi lưu lượng/).fill(capture);
  await a.page.locator(".pagehead").getByRole("button", { name: "Chạy", exact: true }).click();
  await a.page.getByText(/^trực tiếp, /).waitFor({ timeout: 15000 });
  await a.page.getByText("máy này", { exact: true }).waitFor();
  await until(() => a.page.locator("dd", { hasText: "tcp://127.0.0.1:9528" }).count(), "đầu a mở");
  const c = await client(9528);
  for (const [q, r] of [["@SCNENA*", "@SCNENA1"], ["#SCNENA0", "#SCNENA0"], ["@SCNENA*", "@SCNENA0"], ["#SCNENA1", "#SCNENA1"]]) await expectReply(c, cmd(q), ok(r), q);
  await a.shot("remote-bridge");
  await nav(a, "Sơ đồ");
  await a.page.locator(".wirelabel.live", { hasText: "trực tiếp" }).waitFor();
  await a.shot("remote-topology");
  await b.page.getByText(/đang điều khiển/).first().waitFor();
  await b.shot("remote-sharing");

  step = "nhường quyền";
  await a.page.locator(".side button", { hasText: /^em27$/ }).click();
  await button(a, "Thôi điều khiển").click();
  await a.page.getByText("chưa ai, máy này chỉ xem").waitFor();
  await c.take(1e9, 300); // mã vạch mà EM27 tự gửi sau khi bật quét
  c.send(cmd("@SCNENA*"));
  assert.equal((await c.take(1, 500)).length, 0, "chỉ xem thì không gửi được");
  await a.page.locator(".page").getByRole("button", { name: "Điều khiển", exact: true }).click();
  await a.page.getByText("máy này", { exact: true }).waitFor();
  await expectReply(c, cmd("@SCNENA*"), ok("@SCNENA1"), "điều khiển lại");

  step = "thu hồi";
  await button(b, "Thu hồi").click();
  await until(() => c.closed(), "phần mềm thấy mất kết nối");
  await a.page.getByText("đóng, chờ máy ở xa").waitFor();
  await until(async () => (await a.page.locator(".rows").innerText()).includes("không tin máy này"), "lý do trong log");
  await button(a, "Dừng tất cả").click();
  await button(b, "Dừng chia sẻ").click();
  await button(b, "Bắt đầu chia sẻ").waitFor();

  step = "bản giả lập chạy khi máy B đã tắt chia sẻ";
  await copy.click();
  await a.page.locator(".pagehead").getByRole("button", { name: "Chạy", exact: true }).click();
  await a.page.locator(".pagehead").getByRole("button", { name: "Dừng", exact: true }).waitFor();
  const e = await client(9530);
  for (const [q, r] of [["@SCNENA*", "@SCNENA1"], ["#SCNENA0", "#SCNENA0"], ["@SCNENA*", "@SCNENA0"]]) await expectReply(e, cmd(q), ok(r), `bản gửi kèm: ${q}`);
  await a.shot("remote-copy");
  await button(a, "Dừng tất cả").click();

  step = "tạo thiết bị từ bản ghi";
  await nav(a, "Phát lại");
  await a.page.getByLabel("File ghi").fill(capture);
  await button(a, "Tạo thiết bị giả lập từ file này").click();
  await a.page.locator(".toast").getByText(/3 lệnh khác nhau/).waitFor();
  await a.page.getByLabel("Địa chỉ lắng nghe").fill("127.0.0.1:9529");
  await a.page.getByRole("tab", { name: "Luồng" }).click();
  await sleep(300);
  await a.shot("learned-flow");
  await a.page.getByRole("tab", { name: "Kết nối" }).click();
  await a.page.locator(".pagehead").getByRole("button", { name: "Chạy", exact: true }).click();
  await a.page.locator(".pagehead").getByRole("button", { name: "Dừng", exact: true }).waitFor();
  const d = await client(9529);
  for (const [q, r] of [["@SCNENA*", "@SCNENA1"], ["@SCNENA*", "@SCNENA0"], ["#SCNENA1", "#SCNENA1"]]) await expectReply(d, cmd(q), ok(r), `bản sao: ${q}`);
  assert.deepEqual([...a.problems, ...b.problems], []);
  console.log("từ xa: đạt");
} catch (e) {
  await Promise.all([a.shot("e2e-fail-remote-a"), b.shot("e2e-fail-remote-b")]).catch(() => {});
  console.error(`từ xa, bước "${step}":`, e.message, a.problems, b.problems);
  process.exitCode = 1;
}
await Promise.all([a.close(), b.close()]);
