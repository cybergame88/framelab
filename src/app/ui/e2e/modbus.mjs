// Dựng bảng thanh ghi Modbus chỉ bằng giao diện, rồi hỏi thiết bị như một phần mềm thật.
import { strict as assert } from "node:assert";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launch, sleep } from "./app.mjs";
import { client, until } from "./lib.mjs";

const file = join(mkdtempSync(join(tmpdir(), "framelab-")), "modbus.json");
writeFileSync(file, '{ "schemaVersion": 1 }');
const device = () => JSON.parse(readFileSync(file, "utf8")).devices[0];
const hex = (s) => Buffer.from(s.replace(/\s/g, ""), "hex");
const rtu = (s) => {
  const b = hex(s);
  let c = 0xffff;
  for (const x of b) { c ^= x; for (let i = 0; i < 8; i++) c = c & 1 ? (c >> 1) ^ 0xa001 : c >> 1; }
  return Buffer.concat([b, Buffer.from([c & 255, c >> 8])]);
};
const ask = async (c, request, want, label) => {
  c.send(request);
  const got = await c.take(want.length, 3000);
  assert.equal(got.toString("hex"), want.toString("hex"), label);
  await sleep(60);
};
let step = "";
const a = await launch(file);
const p = a.page;
const button = (n) => p.getByRole("button", { name: n, exact: true });
const box = (n) => p.getByLabel(n, { exact: true });
const tab = (n) => p.getByRole("tab", { name: n }).click();
const run = async () => { await p.locator(".pagehead").getByRole("button", { name: "Chạy", exact: true }).click(); await p.locator(".pagehead").getByRole("button", { name: "Dừng", exact: true }).waitFor(); };
const stop = async () => { await p.locator(".pagehead").getByRole("button", { name: "Dừng", exact: true }).click(); await p.locator(".pagehead").getByRole("button", { name: "Chạy", exact: true }).waitFor(); };
const save = async (test, what) => { await p.keyboard.press("Control+s"); await until(() => { try { return test(device()); } catch { return false; } }, what); };
try {
  step = "thêm bảng vào thiết bị trống";
  await button("Thêm thiết bị").click();
  await p.getByRole("button", { name: /Thiết bị trống/ }).click();
  await p.getByLabel("Địa chỉ lắng nghe").fill("127.0.0.1:9741");
  await tab("Bản tin và biến");
  await button("Thêm bảng Modbus").click();
  assert.equal(await button("Sửa cách chia khung").count(), 0, "thiết bị trống thì khung được đặt sẵn");
  await button("Thêm thanh ghi").click();
  await box("Địa chỉ của dòng 1").fill("0x48");
  await p.getByText("0x0048", { exact: true }).waitFor();
  await box("Giá trị của holding 72").fill("$dien_ap");
  await button("Tạo biến dien_ap").click();
  await until(async () => (await button("Tạo biến dien_ap").count()) === 0, "đã tạo biến");
  await box("Hệ số của holding 72").fill("0.1");
  await button("Tuỳ chọn của holding 72").click();
  await box("Nhỏ nhất").fill("0");
  await box("Lớn nhất").fill("300");
  await button("Thêm thanh ghi").click();
  assert.equal(await box("Địa chỉ của dòng 2").inputValue(), "73", "địa chỉ kế tiếp");

  step = "dán nhiều dòng";
  await button("Dán nhiều dòng").click();
  await box("Danh sách thanh ghi").fill("input 0 float32 voltage 230.2\ninput\t0x0006\tfloat32/CDAB\tcurrent\t1.5\t\tA\n40021 int16 offset -5\ncoil 0 relay\nhàng này sai\ndiscrete 3 1\ninput 100 string:3 model AB12");
  await button("Thêm các thanh ghi này").click();
  await p.getByText("Còn 1 dòng chưa hiểu, sửa rồi thêm lại.").waitFor();
  assert.equal(await box("Danh sách thanh ghi").inputValue(), "hàng này sai");
  await button("Dán nhiều dòng").click();
  await a.shot("modbus");
  await save((d) => d.messages["Thanh ghi"].registers.length === 8, "đã lưu 8 thanh ghi");
  const d = device();
  assert.deepEqual(d.framing, { type: "idle", gapMs: 20, maxLength: 260 });
  assert.deepEqual(d.messages["Thanh ghi"].registers.slice(3, 5), [
    { table: "input", address: 6, type: "float32", order: "CDAB", value: "$current", note: "A" }, { table: "holding", address: 20, type: "int16", value: "$offset" }]);
  assert.equal(d.variables.offset, -5);

  step = "chạy RTU";
  await run();
  let c = await client(9741);
  await ask(c, rtu("01 04 0000 0002"), rtu("01 04 04 43663333"), "đọc float");
  await ask(c, rtu("01 04 0006 0002"), rtu("01 04 04 00003FC0"), "đọc float CDAB");
  await ask(c, rtu("01 04 0064 0003"), rtu("01 04 06 414231320000"), "đọc chuỗi");
  await ask(c, rtu("01 03 0014 0001"), rtu("01 03 02 FFFB"), "đọc số âm");
  await ask(c, rtu("01 06 0048 08FE"), rtu("01 06 0048 08FE"), "ghi 230.2");
  await ask(c, rtu("01 06 0048 0FA0"), rtu("01 86 03"), "ghi ngoài khoảng");
  await ask(c, rtu("01 05 0000 FF00"), rtu("01 05 0000 FF00"), "bật coil");
  await ask(c, rtu("01 02 0003 0001"), rtu("01 02 01 01"), "đọc discrete");
  await ask(c, rtu("01 04 0190 0001"), rtu("01 84 02"), "thanh ghi không có");
  c.send(rtu("07 04 0000 0002"));
  assert.equal((await c.take(1, 300)).length, 0, "địa chỉ khác thì im lặng");
  await tab("Điều khiển");
  await until(async () => (await p.locator("input").evaluateAll((x) => x.map((e) => e.value))).includes("230.2"), "biến đổi theo thanh ghi");
  await a.shot("modbus-control");
  c.socket.destroy();
  await stop();

  step = "đổi sang TCP";
  await tab("Bản tin và biến");
  await p.locator(".sublist").getByText("Thanh ghi", { exact: true }).click();
  await box("Kiểu truyền").selectOption("tcp");
  assert.equal(await button("Sửa cách chia khung").count(), 0, "khung đổi theo kiểu truyền");
  await tab("Kết nối");
  await p.getByLabel("Cách chia khung").selectOption({ index: 1 });
  await tab("Bản tin và biến");
  await p.locator(".sublist").getByText("Thanh ghi", { exact: true }).click();
  await button("Sửa cách chia khung").waitFor();
  await a.shot("modbus-warning");
  await button("Sửa cách chia khung").click();
  await until(async () => (await button("Sửa cách chia khung").count()) === 0, "hết cảnh báo");
  await run();
  c = await client(9741);
  await ask(c, hex("0007 0000 0006 01 04 0000 0002"), hex("0007 0000 0007 01 04 04 43663333"), "Modbus TCP");
  c.socket.destroy();
  await stop();

  step = "đổi tên biến và ngôn ngữ";
  await p.locator(".sublist").getByText("Biến", { exact: true }).click();
  await box("Tên biến voltage").fill("u1");
  await p.keyboard.press("Enter");
  await save((d) => d.messages["Thanh ghi"].registers[2].value === "$u1", "thanh ghi theo tên biến mới");
  await p.locator(".sublist").getByText("Thanh ghi", { exact: true }).click();
  await p.emulateMedia({ colorScheme: "dark" });
  for (const [lang, label] of [["en", "Options of holding 72"], ["zh", "holding 72 的选项"]]) {
    await p.locator(".prefs select").first().selectOption(lang);
    await button(label).waitFor();
    await button(label).click();
    await a.shot(`modbus-dark-${lang}`);
    const text = await p.locator(".editor").innerText();
    assert.ok(!/[ăâđêôơưạảấầẩậắằẵặẹẻẽếềểễệỉịọỏốồổỗộớờởỡợụủứừửữựỳỵỷỹ]/i.test(text.replaceAll("Thanh ghi", "").replaceAll("dien_ap", "")), `${lang}: ${text}`);
    assert.ok(await p.locator(".page").evaluate((x) => x.scrollWidth <= x.clientWidth), `${lang}: tràn ngang`);
  }
  assert.deepEqual(a.problems, []);
  console.log("bảng thanh ghi Modbus: đạt");
} catch (e) {
  await a.shot("e2e-fail-modbus").catch(() => {});
  console.error("modbus:", step, e.message, a.problems);
  process.exitCode = 1;
}
await a.close();
