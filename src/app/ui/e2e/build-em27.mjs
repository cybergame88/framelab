// Dựng EM27 từ thiết bị trống, chỉ bằng thao tác trên giao diện, rồi so với dữ liệu ghi từ máy thật.
import { strict as assert } from "node:assert";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launch, sleep } from "./app.mjs";
import { client, cmd, expectReply, ok, until } from "./lib.mjs";

const examples = join(process.env.FRAMELAB_SOURCE, "examples");
const dir = mkdtempSync(join(tmpdir(), "framelab-"));
const file = join(dir, "moi.json");
writeFileSync(file, '{ "schemaVersion": 1 }');
const read = () => JSON.parse(readFileSync(file, "utf8"));
const a = await launch(file);
const p = a.page;
const side = p.locator(".side");
const inspector = p.locator(".inspector");
const tab = (n) => p.getByRole("tab", { name: n }).click();
const fill = async (label, v, root = p) => { const x = root.getByLabel(label, { exact: true }).first(); await x.fill(v); };
const rename = async (label, v) => { await fill(label, v); await p.keyboard.press("Enter"); };
const pick = (label, v, root = p) => root.getByLabel(label, { exact: true }).first().selectOption({ label: v });
const step = (s) => console.log("  -", s);

try {
  step("kết nối và khung");
  await p.getByRole("button", { name: "Thêm thiết bị" }).click();
  await p.getByRole("button", { name: /Thiết bị trống/ }).click();
  await rename("Tên thiết bị", "Newland EM27");
  await p.getByLabel("Địa chỉ lắng nghe").fill("127.0.0.1:9127");
  await pick("Cách chia khung", "Có phần đầu và phần cuối");
  await p.getByLabel("Phần đầu khi nhận").fill("7E 01 30 30 30 30");
  await p.getByLabel("Phần cuối khi nhận").fill("3B 03");
  await p.getByLabel("Phần đầu khi gửi").fill("02 01 30 30 30 30");

  step("bộ lệnh tham số");
  await tab("Bản tin và biến");
  await p.getByRole("button", { name: "Thêm bộ lệnh tham số" }).click();
  await rename("Tên bản tin", "Settings");
  await p.getByRole("button", { name: "Dán nhiều dòng" }).click();
  await p.getByLabel("Danh sách tham số").fill([
    "SCNMOD 2 0|2-4|7|15", "SCNENA\t1\t0-1", "SCNTCE 0 0-1", "SCNTCT 015404 hex 10", "SCNTCP 015004 hex 10", "SCNTQT hex 10", "SCNTQP hex 10", "SCNTRG 0 0-1",
    "ORTSET 10000 0-3600000", "GRBENA 1 0-1", "232BAD 3 0-8", "C11DEF chỉ đọc", "C11ENA 0 0-1", "C11MIN 4 1-127", "C11MAX 48 1-127", "C11CHK 0 0-5", "C11TCK 0 0-1",
    "CPRENA 0 0-1", "CPRSET hex 10", "CSUENA 0 0-1", "CSUSET hex 10", "TSUENA 1 0-1", "TSUSET 0D hex 7",
    "QRYFWV Firmware Version: UJ101.ST.H05.2\\r\\n chỉ đọc", "QRYPDN Product Name: NLS-EM27-01\\r\\n chỉ đọc", "FACDEF khôi phục",
  ].join("\n"));
  await p.getByRole("button", { name: "Thêm các tham số này" }).click();
  await p.getByLabel("Hiện SCNTRG khi hỏi cả nhóm").uncheck();

  step("biến và bản tin mã vạch");
  await p.locator(".sublist").getByText("Biến", { exact: true }).click();
  await p.getByRole("button", { name: "Thêm biến" }).first().click();
  await rename("Tên biến bien1", "barcode");
  await fill("Giá trị biến barcode", "QR-0001");
  await p.getByRole("button", { name: "Thêm bản tin" }).click();
  await rename("Tên bản tin", "Barcode");
  await p.getByLabel("Bọc trong khung của thiết bị khi gửi").uncheck();
  const fields = [["prefix", "Mảng byte", "$Settings.CPRSET", "$Settings.CPRENA"], ["data", "Chuỗi", "$barcode"], ["suffix", "Mảng byte", "$Settings.CSUSET", "$Settings.CSUENA"], ["terminator", "Mảng byte", "$Settings.TSUSET", "$Settings.TSUENA"]];
  for (const [i, [name, kind, value, when]] of fields.entries()) {
    await p.getByRole("button", { name: "Thêm trường" }).click();
    await pick(`Loại trường ${i + 1}`, kind);
    await fill(`Tên trường ${i + 1}`, name);
    await fill(`Giá trị khi gửi ${i + 1}`, value);
    if (!when) continue;
    const row = p.locator(".fields > li").nth(i);
    await row.getByLabel("Chỉ gửi khi").check();
    await fill("Vế trái", when, row);
  }
  await p.locator(".preview").getByText("51 52 2D 30 30 30 31 0D").waitFor();
  await p.getByLabel("Dữ liệu thử").fill(cmd("@SCNENA*").toString("hex"));
  await p.locator(".decoded").getByText(ok("@SCNENA1").toString("hex").toUpperCase().match(/../g).join(" ")).waitFor();
  await a.shot("e2e-messages");

  step("luồng");
  await tab("Luồng");
  await pick("Trạng thái thuộc về", "Cả thiết bị", inspector);
  await p.locator(".statename", { hasText: "Chờ" }).click();
  await rename("Tên trạng thái", "Bật");
  for (const s of ["Đang đọc", "Tắt"]) {
    await p.getByRole("button", { name: "Thêm trạng thái" }).click();
    await rename("Tên trạng thái", s);
  }
  await p.getByRole("button", { name: "Sắp xếp lại" }).click();
  await sleep(400);
  const add = async (state, event, goto, extra) => {
    await p.locator(".statename").getByText(state, { exact: true }).click();
    await inspector.getByRole("button", { name: "Thêm bước chuyển" }).click();
    const [kind, name, to] = event;
    await pick("Khi", kind, inspector);
    if (kind === "Tham số được đặt") { await pick("Tham số", name, inspector); if (to) await inspector.getByLabel(/^Thành giá trị/).fill(to); }
    if (kind === "Sau một khoảng thời gian") await inspector.getByLabel(/^Sau \(ms\)/).fill(name);
    if (kind === "Bấm nút") await inspector.getByLabel(/^Tên nút/).fill(name);
    if (extra === "send") {
      await inspector.getByRole("button", { name: "Thêm hành động" }).click();
      assert.equal(await inspector.getByLabel("Bản tin gửi").inputValue(), "Barcode");
    }
    if (extra === "off") {
      await inspector.getByRole("button", { name: "Thêm điều kiện" }).click();
      await fill("Vế trái", "$Settings.SCNENA", inspector);
      await fill("Vế phải", "0", inspector);
    }
    if (goto) await pick("Chuyển sang", goto, inspector);
  };
  const set = (n, to) => ["Tham số được đặt", n, to];
  await add("Bật", ["Thiết bị khởi động"], "Tắt", "off");
  await add("Bật", set("SCNENA", "0"), "Tắt");
  // Một bước chuyển tạo bằng cách kéo.
  const handle = p.locator(".react-flow__node", { hasText: "Bật" }).first().locator(".out");
  await handle.hover();
  await p.mouse.down();
  const to = await p.locator(".react-flow__node", { hasText: "Đang đọc" }).boundingBox();
  await p.mouse.move(to.x + 30, to.y + 12, { steps: 8 });
  await p.mouse.up();
  await inspector.getByRole("heading", { name: "Ở “Bật”" }).waitFor();
  assert.equal(await inspector.getByLabel("Chuyển sang").inputValue(), "Đang đọc", "kéo nối hai trạng thái");
  await pick("Khi", "Tham số được đặt", inspector);
  await pick("Tham số", "SCNENA", inspector);
  await inspector.getByLabel(/^Thành giá trị/).fill("1");
  await add("Bật", set("SCNTRG", "1"), "Đang đọc");
  await add("Bật", ["Bấm nút", "Quét"], null, "send");
  await add("Đang đọc", ["Sau một khoảng thời gian", "200"], "Bật", "send");
  await add("Đang đọc", set("SCNENA", "0"), "Tắt");
  await add("Đang đọc", set("SCNENA", "1"), "Đang đọc");
  await add("Đang đọc", set("SCNTRG", "1"), "Đang đọc");
  await add("Đang đọc", set("SCNTRG", "0"), "Bật");
  await add("Đang đọc", ["Bấm nút", "Quét"], null, "send");
  await add("Tắt", set("SCNENA", "1"), "Đang đọc");
  await add("Mọi trạng thái", set("FACDEF"), "Bật");
  await p.getByRole("button", { name: "Sắp xếp lại" }).click();
  await sleep(400);
  await a.shot("e2e-flow");
  await p.getByText("Cấu hình hợp lệ").waitFor();
  await p.keyboard.press("Control+s");
  await until(() => read().devices?.length, "file đã lưu");

  step("so với project mẫu viết tay");
  // Vị trí ô và ghi chú không ảnh hưởng hành vi.
  const plain = (d) => JSON.parse(JSON.stringify({ ...d, transport: null }), (k, v) => {
    if (["position", "anyPosition", "note"].includes(k) || (k === "default" && v === "")) return undefined;
    return v;
  });
  assert.deepEqual(plain(read().devices[0]), plain(JSON.parse(readFileSync(join(examples, "em27.json"), "utf8")).devices[0]));

  step("so với dữ liệu ghi từ EM27 thật");
  await tab("Kết nối");
  await p.getByLabel("Ghi lưu lượng ra file").fill("em27.jsonl");
  await p.getByRole("button", { name: "Chạy", exact: true }).click();
  await p.getByRole("button", { name: "Dừng", exact: true }).waitFor();
  const c = await client(9127);
  const engine = readFileSync(join(process.env.FRAMELAB_SOURCE, "crates/framelab-core/tests/engine.rs"), "utf8");
  const table = engine.slice(engine.indexOf("fn em27_matches_recorded_device"), engine.indexOf("s.data(1, &cmd(body))"));
  const text = (s) => s.replace(/\\x(..)|\\r|\\n/g, (m, h) => (h ? String.fromCharCode(parseInt(h, 16)) : m === "\\r" ? "\r" : "\n"));
  const pairs = [...table.matchAll(/\("(.*?)", "(.*?)"\)/g)].map((m) => [m[1], text(m[2])]);
  assert.ok(pairs.length >= 25, `đọc được ${pairs.length} cặp`);
  for (const [body, want] of pairs) await expectReply(c, cmd(body), Buffer.concat([Buffer.from("020130303030", "hex"), Buffer.from(want + ";\x03", "latin1")]), body);
  console.log(`    ${pairs.length} cặp giống hệt`);
  await expectReply(c, cmd("#SCNENA1"), Buffer.concat([ok("#SCNENA1"), Buffer.from("QR-0001\r")]), "bật rồi đọc mã");

  step("điều khiển và tạo lỗi");
  await tab("Điều khiển");
  await p.getByRole("button", { name: "Quét" }).click();
  assert.equal(String(await c.take(8)), "QR-0001\r");
  await p.getByLabel("Biến barcode").fill("X\\tY");
  await p.keyboard.press("Enter");
  await p.locator(".rows").getByText("barcode = X").first().waitFor();
  await p.getByRole("button", { name: "Quét" }).click();
  assert.equal(String(await c.take(4)), "X\tY\r");
  await p.getByLabel("Byte gửi tay").fill("de ad");
  await p.getByRole("button", { name: "Gửi byte" }).click();
  assert.equal((await c.take(2)).toString("hex"), "dead");
  await p.getByLabel("Số lần").fill("1");
  await p.getByRole("button", { name: "Bật lỗi này" }).click();
  await p.locator(".faulton").getByText("còn 1 lần").waitFor();
  c.send(cmd("@SCNENA*"));
  assert.equal((await c.take(1, 300)).length, 0, "không trả lời");
  await expectReply(c, cmd("@SCNENA*"), ok("@SCNENA1"), "hết số lần thì trả lời lại");
  await pick("Kiểu lỗi", "Trả lời chậm");
  await p.getByLabel("Chậm (ms)").fill("400");
  await p.getByLabel("Số lần").fill("");
  await p.getByRole("button", { name: "Bật lỗi này" }).click();
  await p.locator(".faulton").getByText("Trả lời chậm 400 ms").waitFor();
  const t = Date.now();
  await expectReply(c, cmd("@SCNENA*"), ok("@SCNENA1"), "trả lời chậm");
  assert.ok(Date.now() - t >= 390, `chậm ${Date.now() - t} ms`);
  await a.shot("e2e-control");
  await p.getByRole("button", { name: "Tắt lỗi" }).click();
  await p.getByRole("button", { name: "Rút dây" }).click();
  await until(() => c.closed(), "rút dây làm phần mềm mất kết nối");
  await p.getByRole("button", { name: "Cắm lại" }).click();
  await p.getByRole("button", { name: "Rút dây" }).waitFor();

  step("sửa lúc đang chạy");
  await tab("Luồng");
  await p.locator(".transition", { hasText: "sau 200 ms" }).click();
  await inspector.getByLabel(/^Sau \(ms\)/).fill("50");
  await p.getByRole("button", { name: "Chạy lại" }).click();
  await until(async () => !(await p.getByText("bản đang chạy chưa đổi").count()), "đã chạy bản mới");
  await p.getByRole("button", { name: "Dừng", exact: true }).click();
  await p.getByRole("button", { name: "Chạy", exact: true }).waitFor();

  step("ghi rồi phát lại");
  // Bản ghi có nhiều lượt; lượt cuối là lượt vừa chạy lại, nên ghi một lượt mới có nội dung.
  await p.getByRole("button", { name: "Chạy", exact: true }).click();
  await p.getByRole("button", { name: "Dừng", exact: true }).waitFor();
  const r = await client(9127);
  const talk = ["@SCNENA*", "#ORTSET5", "@QRYPDN"];
  const replies = [];
  for (const s of talk) { r.send(cmd(s)); await sleep(80); replies.push(await r.take(10)); }
  r.socket.destroy();
  await sleep(200);
  await p.getByRole("button", { name: "Dừng", exact: true }).click();
  await p.getByRole("button", { name: "Chạy", exact: true }).waitFor();
  await side.getByText("Phát lại").click();
  await p.getByLabel("File ghi").fill(join(dir, "em27.jsonl"));
  await p.getByLabel("Địa chỉ lắng nghe").fill("127.0.0.1:9128");
  await p.getByRole("button", { name: "Bắt đầu phát lại" }).click();
  await p.getByRole("button", { name: "Dừng phát lại" }).waitFor();
  const q = await client(9128);
  for (const [i, s] of talk.entries()) { q.send(cmd(s)); assert.deepEqual(await q.take(replies[i].length), replies[i], `phát lại ${s}`); }
  await p.getByText("Đã phát xong").waitFor();
  await p.getByText("giống bản ghi").waitFor();
  await a.shot("e2e-replay");
  await p.getByRole("button", { name: "Dừng phát lại" }).click();
  assert.deepEqual(a.problems, []);
  console.log("dựng EM27: đạt");
} catch (e) {
  await a.shot("e2e-fail-build").catch(() => {});
  console.error(e.message, a.problems);
  process.exitCode = 1;
}
await a.close();
