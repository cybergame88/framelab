// Tiếng Anh và tiếng Trung: đi qua mọi trang, không được sót chữ Việt; đổi nền và nhớ lựa chọn.
import { strict as assert } from "node:assert";
import { launch, sleep } from "./app.mjs";
import { client, cmd, until } from "./lib.mjs";

const vietnamese = /[ăâđêôơưàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]/i;
const a = await launch(undefined, { lang: "en" });
const p = a.page;
const seen = new Set();
const scan = async (where) => {
  await sleep(250);
  const texts = await p.evaluate(() => {
    const out = [];
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (walk.nextNode()) if (!walk.currentNode.parentElement.closest(".prefs select, .owned")) out.push(walk.currentNode.data);
    for (const e of document.querySelectorAll("*")) for (const k of ["aria-label", "title", "placeholder"]) if (e.hasAttribute(k)) out.push(e.getAttribute(k));
    for (const e of document.querySelectorAll("input")) out.push(e.value);
    return out;
  });
  texts.forEach((t) => seen.add(t));
  assert.deepEqual(texts.filter((t) => vietnamese.test(t)), [], where);
  // Chữ dài hơn không được đẩy thanh công cụ tràn ra ngoài.
  assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth && document.querySelector(".top").scrollWidth <= innerWidth), `${where}: tràn ngang`);
};

try {
  let port = 9427;
  for (const [lang, w] of [
    ["en", { add: "Add device", plugin: "Add", detail: "Details", scanner: "EM27 scanner (test)", blank: /^Blank/, bridge: /^Bridge/, tabs: ["Connection", "Messages and variables", "Flow", "Control"], run: "Run", stop: "Stop", topology: "Topology", replay: "Replay", remote: "Remote", ports: "Virtual ports", shareEnd: "Add sharing software", share: "Add shared device", startShare: "Start sharing", stopShare: "Stop sharing", invite: "Create invite code", vars: "Variables", newer: "New", drop: "Don't save", addField: "Add field", addMessage: "Add message", type: "Field type 1", listen: "Listen address", scan: "Scan" }],
    ["zh", { add: "添加设备", plugin: "添加", detail: "详情", scanner: "EM27 扫码器（测试）", blank: /^空白设备/, bridge: /^桥接/, tabs: ["连接", "报文与变量", "流程", "控制"], run: "运行", stop: "停止", topology: "拓扑图", replay: "回放", remote: "远程", ports: "虚拟串口", shareEnd: "添加共用软件", share: "添加共享设备", startShare: "开始共享", stopShare: "停止共享", invite: "创建邀请码", vars: "变量", newer: "新建", drop: "不保存", addField: "添加字段", addMessage: "添加报文", type: "字段类型 1", listen: "监听地址", scan: "扫描" }],
  ]) {
    if (lang === "zh") await p.locator(".prefs select").first().selectOption("zh");
    await p.getByRole("button", { name: w.add }).waitFor();
    assert.equal(await p.evaluate(() => document.documentElement.lang), lang === "zh" ? "zh-CN" : "en");
    const add = async (n) => { await p.getByRole("button", { name: w.add }).click(); await scan("menu"); await p.locator(".addmenu .menu").getByRole("button", { name: n }).click(); };
    const store = async (id) => { await add(/^Plugins/); await p.locator(`[data-plugin="${id}"]`).getByRole("button", { name: w.plugin, exact: true }).click(); await p.locator(".pagehead").waitFor(); };
    await add(/^Plugins/);
    await p.locator("[data-plugin='newland/em27']").getByRole("button", { name: w.detail, exact: true }).click();
    await p.locator(".plugininfo .primary:not(:disabled)").waitFor();
    await scan("plugin details");
    await p.keyboard.press("Escape");
    await scan("plugins");
    await a.shot(`${lang}-plugins`);
    await store("framelab/scale");
    await add(w.blank);
    await add(w.bridge);
    await scan("bridge");
    await p.getByRole("button", { name: w.shareEnd }).click();
    await scan("bridge shared");
    await p.locator(".side").getByText(w.ports, { exact: true }).click();
    await p.locator(".page .ok, .page .errors").first().waitFor({ timeout: 10000 });
    await scan("ports");
    await a.shot(`${lang}-ports`);
    await store("newland/em27");
    await p.getByLabel(w.listen).fill(`127.0.0.1:${++port}`);
    await scan("connection");
    // Mọi cách chia khung và mọi kiểu kết nối.
    const selects = p.locator(".page select");
    for (const i of [0, 1]) {
      const was = await selects.nth(i).inputValue();
      for (const o of await selects.nth(i).locator("option").evaluateAll((x) => x.map((e) => e.value))) { await selects.nth(i).selectOption(o); await scan(`connection ${o}`); }
      await selects.nth(i).selectOption(was);
      if (i === 0) { await p.getByLabel(w.listen).fill(`127.0.0.1:${port}`); }
    }
    for (let i = 0; i < 40 && (await p.locator(".pagehead").count()) && (await p.locator(".page input").nth(1).inputValue()) !== "7E 01 30 30 30 30"; i++) await p.keyboard.press("Control+z");
    await p.getByRole("tab", { name: w.tabs[0] }).click();
    await p.getByLabel(w.listen).fill(`127.0.0.1:${port}`);
    await p.getByRole("tab", { name: w.tabs[1] }).click();
    await scan("commands");
    await p.locator(".sublist").getByText(w.vars, { exact: true }).click();
    await scan("variables");
    await p.locator(".sublist").getByText(w.addMessage, { exact: true }).click();
    await p.getByRole("button", { name: w.addField }).click();
    for (const o of await p.getByLabel(w.type).locator("option").evaluateAll((x) => x.map((e) => e.value))) { await p.getByLabel(w.type).selectOption(o); await scan(`field ${o}`); }
    await p.getByRole("tab", { name: w.tabs[2] }).click();
    await scan("flow");
    await a.shot(`${lang}-flow`);
    await p.locator(".transition").first().click();
    await scan("transition");
    await p.keyboard.press("Control+z"); // bỏ trường vừa thử
    for (let i = 0; i < 20; i++) await p.keyboard.press("Control+z");
    await p.locator(".side button", { hasText: w.scanner }).last().click();
    await p.getByRole("tab", { name: w.tabs[0] }).click();
    await p.getByLabel(w.listen).fill(`127.0.0.1:${port}`);
    await p.getByRole("tab", { name: w.tabs[3] }).click();
    await scan("control stopped");
    await p.locator(".pagehead").getByRole("button", { name: w.run, exact: true }).click();
    await p.locator(".pagehead").getByRole("button", { name: w.stop, exact: true }).waitFor();
    const c = await client(port);
    for (const s of ["@SCNENA*", "#SCNENA5", "bad"]) c.send(cmd(s));
    c.send(Buffer.from("rác"));
    await p.getByRole("button", { name: w.scan, exact: true }).click();
    await p.locator(".faulton, .press").first().waitFor();
    await until(async () => (await p.locator(".logrow").count()) > 6, "log");
    await scan("control");
    await a.shot(`${lang}-control`);
    await p.locator(".side").getByText(w.topology).click();
    await scan("topology");
    await p.locator(".side").getByText(w.replay).click();
    await scan("replay");
    await p.locator(".side").getByText(w.remote, { exact: true }).click();
    await p.getByRole("button", { name: w.share }).click();
    for (const o of ["public", "custom", "none"]) { await p.getByLabel("Relay", { exact: true }).selectOption(o); await scan(`remote ${o}`); }
    await a.shot(`${lang}-remote`);
    await p.getByRole("button", { name: w.startShare }).click();
    await p.getByRole("button", { name: w.invite }).click();
    const invite = await p.locator("textarea[readonly]").inputValue();
    await p.locator("textarea").first().fill("x");
    await scan("remote wrong code");
    await p.locator("textarea").first().fill(invite);
    await scan("remote sharing");
    await a.shot(`${lang}-sharing`);
    await p.getByRole("button", { name: w.stopShare }).click();
    await p.getByRole("button", { name: w.startShare }).waitFor();
    c.socket.destroy();
    await p.getByRole("button", { name: w.newer, exact: true }).click();
    await scan("guard");
    await p.getByRole("button", { name: w.drop }).click();
    await until(async () => (await p.locator(".side .lamp").count()) === 0, "project mới");
    await p.locator(".logbar button").nth(1).click();
  }
  const background = () => p.evaluate(() => getComputedStyle(document.querySelector(".top")).backgroundColor);
  const theme = p.locator(".prefs select").nth(1);
  await theme.selectOption("dark");
  const dark = await background();
  await a.shot("zh-dark");
  await theme.selectOption("light");
  assert.notEqual(await background(), dark);
  await theme.selectOption("dark");
  await p.reload();
  await p.getByRole("button", { name: "添加设备" }).waitFor();
  assert.equal(await background(), dark, "nhớ nền tối");
  assert.deepEqual(a.problems, []);
  console.log(`ngôn ngữ và nền: đạt (${seen.size} đoạn chữ khác nhau)`);
} catch (e) {
  await a.shot("e2e-fail-language").catch(() => {});
  console.error("ngôn ngữ:", e.message, a.problems);
  process.exitCode = 1;
}
await a.close();
