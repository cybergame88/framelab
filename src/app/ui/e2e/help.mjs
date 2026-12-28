// Hướng dẫn và trang Thông tin: làm đúng theo ví dụ trong hướng dẫn, mở đúng mục từ từng trang, tìm kiếm, đủ ba ngôn ngữ.
import { strict as assert } from "node:assert";
import { execFile } from "node:child_process";
import { readFileSync } from "node:fs";
import { userInfo } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import { launch, sleep } from "./app.mjs";
import { client, until } from "./lib.mjs";

const vietnamese = /[ăâđêôơưàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]/i;
const a = await launch(undefined);
const p = a.page;
const button = (name) => p.getByRole("button", { name, exact: true });
const nav = (name) => p.locator(".side > button", { hasText: name }).first().click();
const tab = (name) => p.getByRole("tab", { name, exact: true }).click();
const title = () => p.locator(".article h1").innerText();
let step = "";
try {
  step = "ví dụ nhiệt kế trong hướng dẫn";
  await button("Thêm thiết bị").click();
  await p.getByRole("button", { name: /Thiết bị trống/ }).click();
  await p.getByLabel("Địa chỉ lắng nghe").fill("127.0.0.1:9731"); // chỉ để không đụng các bài chạy song song
  await tab("Bản tin và biến");
  await p.locator(".sublist").getByText("Biến", { exact: true }).click();
  await button("Thêm biến").first().click();
  await p.getByLabel("Tên biến bien1").fill("temp");
  await p.keyboard.press("Enter");
  await p.getByLabel("Giá trị biến temp").fill("23.5");
  const message = async (name) => { await button("Thêm bản tin").click(); await p.getByLabel("Tên bản tin", { exact: true }).fill(name); await p.keyboard.press("Enter"); };
  await message("Ask");
  await button("Thêm trường").click();
  await p.getByLabel("Loại trường 1").selectOption({ label: "Hằng số" });
  await p.getByLabel("Byte hằng số").fill("54 45 4D 50 3F");
  await message("Answer");
  await button("Thêm trường").click();
  await p.getByLabel("Loại trường 1").selectOption({ label: "Hằng số" });
  await p.getByLabel("Byte hằng số").fill("54 45 4D 50 3D");
  await button("Thêm trường").click();
  await p.getByLabel("Loại trường 2").selectOption({ label: "Chuỗi" });
  await p.getByLabel("Giá trị khi gửi 2").fill("$temp");
  await tab("Luồng");
  await p.locator(".statehead").first().click();
  await button("Thêm bước chuyển").click();
  await p.getByLabel("Khi", { exact: true }).selectOption({ label: "Nhận bản tin" });
  await p.getByLabel("Bản tin nhận").selectOption("Ask");
  await button("Thêm hành động").click();
  await p.getByLabel("Bản tin gửi", { exact: true }).selectOption("Answer");
  await p.getByText("Cấu hình hợp lệ").waitFor();
  await button("Chạy").click();
  await button("Dừng").waitFor();
  const c = await client(9731);
  const ask = async (want) => { c.send(Buffer.from("TEMP?\r\n")); assert.equal((await c.take(want.length)).toString(), want); };
  await ask("TEMP=23.5\r\n");
  await tab("Điều khiển");
  await p.getByLabel("Biến temp").fill("30");
  await p.keyboard.press("Enter");
  await sleep(200);
  await ask("TEMP=30\r\n");
  const guide = readFileSync(join(process.env.FRAMELAB_SOURCE, "app/ui/src/help/vi.md"), "utf8").replace(/\r/g, "");
  const script = guide.match(/```\n(\$c = New-Object[\s\S]+?)\n```/)[1].replace("9100", "9731");
  const { stdout } = await promisify(execFile)("powershell", ["-NoProfile", "-Command", script], { timeout: 20000 });
  assert.match(stdout, /^TEMP=30/, "đoạn PowerShell trong hướng dẫn chạy được");
  c.socket.destroy();

  step = "F1 và nút mở đúng mục, rồi quay lại";
  const here = async (want) => {
    await p.keyboard.press("F1");
    assert.equal(await title(), want);
    await button("Quay lại trang trước").click();
    await until(async () => (await p.locator(".article").count()) === 0, "rời hướng dẫn");
  };
  for (const [t, want] of [["Kết nối", "Kết nối"], ["Bản tin và biến", "Bản tin và biến"], ["Luồng", "Luồng"], ["Điều khiển", "Điều khiển và tạo lỗi"]]) {
    await tab(t);
    await here(want);
    assert.equal(await p.getByRole("tab", { name: t, exact: true }).getAttribute("aria-selected"), "true", "về đúng tab");
  }
  for (const [page, want] of [["Sơ đồ", "Bắt đầu"], ["Phát lại", "Nhật ký, ghi và phát lại"], ["Từ xa", "Từ xa"], ["Cổng ảo", "Cổng COM ảo và driver"]]) { await nav(page); await here(want); }
  await nav("Thiết bị");
  await tab("Kết nối");
  await button("Hướng dẫn: Chia khung").click();
  assert.equal(await title(), "Chia khung");
  await button("Hướng dẫn: Nhật ký, ghi và phát lại").click();
  assert.equal(await title(), "Nhật ký, ghi và phát lại");
  await button("Quay lại trang trước").click();
  assert.equal(await p.getByRole("tab", { name: "Kết nối" }).getAttribute("aria-selected"), "true", "vẫn nhớ trang làm việc");
  await tab("Bản tin và biến");
  await button("Thêm bộ lệnh tham số").click();
  await button("Hướng dẫn: Bộ lệnh tham số").click();
  assert.equal(await title(), "Bộ lệnh tham số");

  step = "tìm kiếm";
  const find = p.getByLabel("Tìm trong hướng dẫn");
  await find.fill("khong tra loi"); // không dấu
  await p.locator(".hits button", { hasText: "Kết nối được nhưng thiết bị không trả lời" }).waitFor();
  await a.shot("help-search");
  await p.locator(".hits button", { hasText: "Kết nối được nhưng thiết bị không trả lời" }).click();
  assert.equal(await title(), "Khi gặp trục trặc");
  assert.ok(await p.getByRole("heading", { name: "Kết nối được nhưng thiết bị không trả lời" }).isVisible());
  await until(async () => (await p.locator(".page").evaluate((x) => x.scrollTop)) > 50, "cuộn tới mục đã chọn");
  await find.fill("zzzz");
  await p.getByText("Không tìm thấy “zzzz”").waitFor();
  await find.press("Escape");
  assert.equal(await title(), "Khi gặp trục trặc");

  step = "chọn baud từ danh sách";
  await button("Thêm thiết bị").click();
  await p.getByRole("button", { name: /Thiết bị trống/ }).click();
  await tab("Kết nối");
  await p.getByLabel("Kiểu kết nối").selectOption({ label: "Cổng COM có sẵn" });
  const baud = p.getByLabel("Baud", { exact: true });
  const leave = async () => { await tab("Luồng"); await tab("Kết nối"); };
  assert.equal(await baud.inputValue(), "9600");
  assert.equal(await p.getByLabel("Baud khác").count(), 0);
  await baud.selectOption("115200");
  await leave();
  assert.equal(await baud.inputValue(), "115200");
  await baud.selectOption({ label: "Khác…" });
  await p.getByLabel("Baud khác").fill("250000");
  await a.shot("baud");
  await leave();
  assert.equal(await p.getByLabel("Baud khác").inputValue(), "250000", "tốc độ riêng được giữ");
  await baud.selectOption("19200");
  assert.equal(await p.getByLabel("Baud khác").count(), 0);

  step = "thẻ và mục lục trong hướng dẫn";
  await button("Hướng dẫn").click();
  await p.locator(".picks button", { hasText: "Thử ngay cho biết" }).click();
  await until(async () => (await p.locator(".page").evaluate((x) => x.scrollTop)) > 50, "thẻ dẫn tới đúng mục");
  await p.locator(".picks button", { hasText: "Thiết bị nằm ở máy khác" }).click();
  assert.equal(await title(), "Từ xa");
  await p.locator(".toc button", { hasText: "Mã mời" }).click();
  await until(async () => (await p.locator(".page").evaluate((x) => x.scrollTop)) > 300, "mục lục cuộn tới mục");

  step = "mọi mục trong ba ngôn ngữ";
  const shape = {};
  for (const [lang, name] of [["vi", "Hướng dẫn"], ["en", "Help"], ["zh", "帮助"]]) {
    await p.locator(".prefs select").first().selectOption(lang);
    await button(name).click();
    const list = p.locator(".helplist > button");
    const ids = [];
    for (let i = 0; i < (await list.count()); i++) {
      await list.nth(i).click();
      const at = `${lang}, mục ${i + 1}`;
      await p.locator(".article").evaluate((x) => Promise.allSettled([...x.querySelectorAll(".shot img")].map((i) => i.decode())));
      const got = await p.locator(".article").evaluate((x) => ({
        text: x.innerText, missing: [...x.querySelectorAll(".missing")].map((e) => e.innerText), parts: x.querySelectorAll("section").length,
        shots: [...x.querySelectorAll(".shot img")].map((i) => i.complete && i.naturalWidth > 300), figures: x.querySelectorAll("figure, .picks, .strip span, .say, .node, .wire").length,
        links: [...x.querySelectorAll(".goto")].map((e) => e.dataset.topic), rows: x.querySelectorAll("tr, li, pre, p").length, wide: x.closest(".page").scrollWidth > x.closest(".page").clientWidth,
      }));
      assert.deepEqual(got.missing, [], `${at}: nhãn không có trên giao diện`);
      assert.ok(!/\{\{|\}\}|\[\[|\]\]|`|undefined/.test(got.text), `${at}: còn sót ký hiệu`);
      assert.ok(got.shots.every(Boolean), `${at}: ảnh không hiện`);
      assert.ok(!got.wide, `${at}: tràn ngang`);
      if (lang !== "vi") assert.ok(!vietnamese.test(got.text), `${at}: còn chữ Việt: ${got.text.split("\n").filter((l) => vietnamese.test(l))}`);
      ids.push([got.parts, got.rows, got.links, got.shots.length, got.figures]);
      if (i === 0 || i === 3 || i === 5) await a.shot(`help-${lang}-${i + 1}`);
    }
    shape[lang] = ids;
    assert.equal(ids.length, 18);
  }
  assert.deepEqual(shape.en, shape.vi, "bản tiếng Anh đủ như bản tiếng Việt");
  assert.deepEqual(shape.zh, shape.vi, "bản tiếng Trung đủ như bản tiếng Việt");

  step = "trang Thông tin";
  for (const [lang, name, copy] of [["zh", "关于", "复制系统信息"], ["en", "About", "Copy system information"], ["vi", "Thông tin", "Sao chép thông tin máy"]]) {
    await p.locator(".prefs select").first().selectOption(lang);
    await button(name).click();
    await button(copy).or(button({ zh: "已复制", en: "Copied", vi: "Đã sao chép" }[lang])).waitFor();
    await sleep(500);
    const text = await p.locator(".about").innerText();
    assert.match(text, /FrameLab \d+\.\d+\.\d+/);
    assert.ok(text.includes("Manh Nguyen") && text.includes("https://github.com/cybergame88/framelab"), `${lang}: tác giả và repo`);
    assert.match(text, /Windows (1[01]|Server) .*\(\d+\.\d+\)/);
    if (lang !== "vi") assert.ok(!vietnamese.test(text), `${lang}: ${text.split("\n").filter((l) => vietnamese.test(l))}`);
    await a.shot(`about-${lang}`);
  }
  // Tên trang lạ thì bị từ chối và lỗi liệt kê các trang hợp lệ; kiểm tra bằng cách này để không mở trình duyệt.
  const refused = await p.evaluate(() => window.__TAURI_INTERNALS__.invoke("open_page", { page: "x" }).then(() => "", String));
  assert.match(refused, /releases.*repository.*issues/);
  await p.evaluate(() => { navigator.clipboard.writeText = async (t) => void (window.copied = t); }); // không ghi đè clipboard của người đang dùng máy
  await button("Sao chép thông tin máy").click();
  await button("Đã sao chép").waitFor();
  const copied = await p.evaluate(() => window.copied);
  assert.match(copied, /^FrameLab \d/);
  assert.ok(!/[\\/]Users|:\\|127\.0/.test(copied) && !copied.toLowerCase().includes(userInfo().username.toLowerCase()), `không có đường dẫn hay tên người dùng: ${copied}`);
  if (await p.locator(".notices").count()) {
    assert.ok((await p.locator(".notices tbody tr").count()) > 100);
    await p.getByLabel("Tìm thành phần").fill("iroh ");
    await p.locator(".notices").getByText("crates.io/crates/iroh/").waitFor();
    await button("Xem toàn văn giấy phép").click();
    await p.locator("pre.notices").waitFor();
    console.log("  - có giấy phép của các thành phần");
  } else await p.getByText(/Không thấy file THIRD-PARTY/).waitFor();
  await p.keyboard.press("F1");
  assert.equal(await title(), "Dữ liệu và bảo mật");
  await p.locator(".prefs select").nth(1).selectOption("dark");
  await a.shot("help-dark");
  assert.deepEqual(a.problems, []);
  console.log("hướng dẫn và thông tin: đạt");
} catch (e) {
  await a.shot("e2e-fail-help").catch(() => {});
  console.error("hướng dẫn,", step, ":", e.message, a.problems);
  process.exitCode = 1;
}
await a.close();
