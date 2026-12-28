import { useCallback, useEffect, useRef, useState } from "react";
import { language, tr } from "./i18n";
import { buttons, type Device } from "./model";
import { addDevice, call, toast, useStore } from "./store";
import { Icon, IconButton } from "./ui";

type Text = Record<string, string>;
type Plugin = {
  id: string; name: Text; manufacturer: string; model: string | null; version: string; author: string; kind: Text; description: Text;
  connection: string | null; needs: string | null; texts: Record<string, Text>;
};
type Catalog = { offline: string | null; plugins: Plugin[] };

const say = (t: Text) => t[language()] ?? t.en ?? Object.values(t)[0] ?? "";
/** Chữ trong thiết bị (tên trạng thái, nút, ghi chú) theo ngôn ngữ đang dùng. */
const translate = (json: string, texts: Plugin["texts"]) =>
  Object.entries(texts).reduce((all, [from, to]) => (to[language()] ? all.replaceAll(JSON.stringify(from), JSON.stringify(to[language()])) : all), json);
const newer = (a: string, b: string) => {
  const [x, y] = [a, b].map((v) => v.split(".").map(Number));
  const i = x.findIndex((n, k) => n !== y[k]);
  return i >= 0 && x[i] > y[i];
};
const fetchDevice = async (p: Plugin): Promise<Device | undefined> => {
  const json = await call<string>("plugin", { id: p.id });
  return json === undefined ? undefined : JSON.parse(translate(json, p.texts));
};
function add(p: Plugin, d: Device) {
  // Địa chỉ luôn do FrameLab chọn và chỉ nhận từ máy này, plugin không quyết định được.
  addDevice((port) => ({ ...d, transport: { type: "tcpServer", listen: `127.0.0.1:${port}` } }));
  toast("ok", tr("Đã thêm {0}. Chọn kiểu kết nối rồi bấm Chạy.", say(p.name)));
}

function Details({ plugin: p, blocked, close }: { plugin: Plugin; blocked: boolean; close: () => void }) {
  const box = useRef<HTMLDialogElement>(null);
  const [device, setDevice] = useState<Device>();
  const lang = useStore((s) => s.lang);
  useEffect(() => box.current?.showModal(), []);
  useEffect(() => {
    let live = true;
    void fetchDevice(p).then((d) => live && (d ? setDevice(d) : close()));
    return () => { live = false; };
  }, [p, lang]);
  const list = (names: string[]) => names.join(", ") || tr("không có");
  return (
    <dialog ref={box} className="plugininfo" aria-label={say(p.name)} onClose={close} onClick={(e) => e.target === box.current && close()}>
      <div className="line"><h2>{say(p.name)}</h2><span className="spring" /><IconButton icon="remove" label={tr("Đóng")} onClick={close} /></div>
      <p>{say(p.description)}</p>
      <dl className="facts">
        <div><dt>{tr("Hãng")}</dt><dd>{p.manufacturer}</dd></div>
        {p.model && <div><dt>{tr("Mẫu máy")}</dt><dd>{p.model}</dd></div>}
        {p.connection && <div><dt>{tr("Kết nối của máy thật")}</dt><dd>{p.connection}</dd></div>}
        <div><dt>{tr("Bản tin")}</dt><dd>{device ? list(Object.keys(device.messages ?? {})) : "…"}</dd></div>
        <div><dt>{tr("Trạng thái")}</dt><dd>{device ? list(Object.keys(device.flow?.states ?? {})) : "…"}</dd></div>
        <div><dt>{tr("Nút bấm")}</dt><dd>{device ? list(buttons(device)) : "…"}</dd></div>
        <div><dt>{tr("Biến")}</dt><dd>{device ? list(Object.keys({ ...device.variables, ...device.sessionVariables })) : "…"}</dd></div>
        <div><dt>{tr("Người làm")}</dt><dd>{p.author}</dd></div>
        <div><dt>{tr("Phiên bản")}</dt><dd>{p.version}</dd></div>
      </dl>
      <div className="line">
        <button type="button" className="primary" disabled={!device || blocked} onClick={() => { if (device) add(p, device); }}>{tr("Thêm vào project")}</button>
        {blocked && <span className="note">{tr("Cần FrameLab {0} trở lên", p.needs)}</span>}
      </div>
    </dialog>
  );
}

export function Plugins() {
  const [catalog, setCatalog] = useState<Catalog | null>();
  const [busy, setBusy] = useState("");
  const [filter, setFilter] = useState("");
  const [maker, setMaker] = useState("");
  const [open, setOpen] = useState<Plugin | null>(null);
  const [version, setVersion] = useState("0.0.0");
  const read = useCallback(async () => {
    setBusy("list");
    setCatalog((await call<Catalog>("plugins")) ?? null);
    setBusy("");
  }, []);
  useEffect(() => { void read(); void call<{ version: string }>("about").then((a) => a && setVersion(a.version)); }, [read]);

  const all = catalog?.plugins ?? [];
  const makers = [...new Set(all.map((p) => p.manufacturer))].sort((a, b) => a.localeCompare(b));
  const words = filter.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const found = all.filter((p) => {
    const text = [p.id, p.manufacturer, p.model, ...[p.name, p.kind, p.description].flatMap((t) => Object.values(t))].join(" ").toLowerCase();
    return words.every((w) => text.includes(w));
  });
  const shown = found.filter((p) => !maker || p.manufacturer === maker);
  const blocked = (p: Plugin) => !!p.needs && newer(p.needs, version);
  const quick = async (p: Plugin) => {
    setBusy(p.id);
    const d = await fetchDevice(p);
    setBusy("");
    if (d) add(p, d);
  };
  const makerButton = (name: string, label: string, n: number) => (
    <button key={name} type="button" className={maker === name ? "current" : ""} aria-pressed={maker === name} onClick={() => setMaker(name)}><span>{label}</span><span className="count">{n}</span></button>
  );
  return (
    <div className="page store">
      <header>
        <div>
          <h1>Plugins</h1>
          <p className="note">{tr("Thiết bị giả lập làm sẵn, xếp theo hãng sản xuất. Thêm vào project rồi sửa tuỳ ý.")}</p>
          <p className="note">{tr("Mọi thiết bị ở đây chỉ để thử phần mềm, không phải sản phẩm của hãng. Bấm Chi tiết để biết thiết bị đã được so với máy thật chưa.")}</p>
        </div>
        <span className="spring" />
        <input type="search" aria-label={tr("Tìm thiết bị")} placeholder={tr("Tìm thiết bị, hãng, mẫu máy")} value={filter} onChange={(e) => setFilter(e.target.value)} />
        <button type="button" disabled={busy === "list"} onClick={read}>{busy === "list" ? tr("Đang tải…") : tr("Tải lại")}</button>
      </header>
      {catalog?.offline && <p className="errors">{tr("Không lấy được danh mục mới từ GitHub, đang dùng bản kèm trong gói. Lý do: {0}", catalog.offline)}</p>}
      {catalog === undefined ? <p className="note">{tr("Đang tải…")}</p> : catalog === null ? <p className="errors">{tr("Chưa tải được danh mục. Kiểm tra mạng rồi bấm Tải lại.")}</p> : (
        <div className="shelves">
          <nav aria-label={tr("Hãng")}>
            <h2>{tr("Hãng")}</h2>
            {makerButton("", tr("Tất cả"), found.length)}
            {makers.map((m) => makerButton(m, m, found.filter((p) => p.manufacturer === m).length))}
          </nav>
          <div>
            {!shown.length && <p className="note">{tr("Không có thiết bị nào khớp.")}</p>}
            {makers.filter((m) => shown.some((p) => p.manufacturer === m)).map((m) => (
              <section key={m} aria-label={m}>
                <h2>{m}</h2>
                <div className="cards">
                  {shown.filter((p) => p.manufacturer === m).map((p) => (
                    <article key={p.id} data-plugin={p.id}>
                      <h3>{say(p.name)}</h3>
                      <span className="kind">{[say(p.kind), p.model].filter(Boolean).join(", ")}</span>
                      <p>{say(p.description)}</p>
                      <div className="line">
                        <button type="button" className="primary" disabled={!!busy || blocked(p)} onClick={() => quick(p)}><Icon name="plus" /> {busy === p.id ? tr("Đang tải…") : tr("Thêm")}</button>
                        <button type="button" onClick={() => setOpen(p)}>{tr("Chi tiết")}</button>
                        <span className="spring" /><span className="count">{p.version}</span>
                      </div>
                      {blocked(p) && <span className="note">{tr("Cần FrameLab {0} trở lên", p.needs)}</span>}
                    </article>
                  ))}
                </div>
              </section>
            ))}
            <section className="share">
              <h2>{tr("Bạn đã làm một thiết bị?")}</h2>
              <p className="note">{tr("Gửi nó vào kho để người khác dùng. Trang GitHub có hướng dẫn từng bước.")}</p>
              <button type="button" onClick={() => call("open_page", { page: "plugins" })}>{tr("Đóng góp thiết bị")}</button>
            </section>
          </div>
        </div>
      )}
      {open && <Details plugin={open} blocked={blocked(open)} close={() => setOpen(null)} />}
    </div>
  );
}
