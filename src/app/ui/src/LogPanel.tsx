import { tr } from "./i18n";
import { useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Options } from "./model";
import { allLog, call, clearLog, useLog, type LogRow } from "./store";
import { HelpButton } from "./Help";
import { ascii, Select } from "./ui";

const labels = (): Record<string, string> => ({
  rx: tr("nhận"), tx: tr("gửi"), decoded: tr("bản tin"), unmatched: tr("lạ"), state: tr("trạng thái"), link: tr("kết nối"), fault: tr("tạo lỗi"), error: tr("lỗi"), note: tr("ghi chú"),
});
const views = (): Options => [["", tr("Tất cả")], ["bytes", tr("Byte nhận và gửi")], ["messages", tr("Bản tin và trạng thái")], ["problems", tr("Lỗi và khung lạ")]];
const shown: Record<string, string[]> = { bytes: ["rx", "tx"], messages: ["decoded", "state", "tx"], problems: ["error", "unmatched", "fault"] };
const SHOW = 400;
const clock = (t: number) => {
  const d = new Date(t);
  return `${d.toLocaleTimeString("en-GB")}.${String(d.getMilliseconds()).padStart(3, "0")}`;
};
const content = (r: LogRow) => [r.message, r.text, r.hex].filter(Boolean).join("  ");

export function LogPanel() {
  const live = useLog();
  const names = useMemo(labels, []);
  const [paused, setPaused] = useState<LogRow[] | null>(null);
  const [item, setItem] = useState("");
  const [view, setView] = useState("");
  const [text, setText] = useState("");
  const [height, setHeight] = useState(200);
  const box = useRef<HTMLDivElement>(null);
  const stick = useRef(true);
  const rows = paused ?? live;
  const items = useMemo(() => [...new Set(rows.map((r) => r.item).filter(Boolean))], [rows]);
  const filtered = useMemo(() => {
    const t = text.trim().toLowerCase();
    return rows.filter((r) => (!item || r.item === item) && (!view || shown[view].includes(r.kind)) && (!t || `${content(r)} ${r.hex ? ascii(r.hex) : ""} ${r.who ?? ""}`.toLowerCase().includes(t)));
  }, [rows, item, view, text]);
  const visible = filtered.slice(-SHOW);
  useLayoutEffect(() => {
    if (stick.current && box.current) box.current.scrollTop = box.current.scrollHeight;
  }, [visible.at(-1)?.id, height]);

  const fresh = paused ? (live.at(-1)?.id ?? 0) - (paused.at(-1)?.id ?? 0) : 0;
  const exportText = () => call("export_text", { name: "log.txt", text: filtered.map((r) => `${new Date(r.t).toISOString()}\t${r.item}\t${names[r.kind] ?? r.kind}\t${r.who ?? ""}\t${content(r)}`).join("\n") + "\n" });
  const traffic = filtered.filter((r) => r.hex && (r.kind === "rx" || r.kind === "tx"));
  const oneItem = new Set(traffic.map((r) => r.item)).size === 1;
  // Cùng dạng với file ghi lưu lượng, nên mở được ở trang Phát lại.
  const exportCapture = () => call("export_text", { name: "luu-luong.jsonl", text: ['{"framelabCapture":1}', ...traffic.map((r) => JSON.stringify({ ms: Math.round(r.t - traffic[0].t), from: r.kind === "rx" ? "a" : "b", hex: r.hex }))].join("\n") + "\n" });

  return (
    <section className="log" style={{ height }} aria-label={tr("Nhật ký")}>
      <div className="grip" onPointerDown={(e) => {
        const [y, h, el] = [e.clientY, height, e.currentTarget];
        el.setPointerCapture(e.pointerId);
        el.onpointermove = (m) => setHeight(Math.min(window.innerHeight - 260, Math.max(90, h + y - m.clientY)));
        el.onpointerup = () => (el.onpointermove = null);
      }} />
      <div className="logbar">
        <strong>{tr("Nhật ký")}</strong>
        <Select label={tr("Lọc thiết bị")} value={item} options={[["", tr("Mọi thiết bị")], ...items.map((i): [string, string] => [i, i])]} onChange={setItem} />
        <Select label={tr("Lọc loại")} value={view} options={views()} onChange={setView} />
        <input type="search" aria-label={tr("Tìm trong nhật ký")} placeholder={tr("Tìm chữ hoặc hex")} value={text} onChange={(e) => setText(e.target.value)} />
        <span className="spring" />
        {filtered.length > SHOW && <span className="hint">{tr("Hiện {0} dòng cuối trong {1}", SHOW, filtered.length)}</span>}
        <button type="button" className={paused ? "warn" : ""} aria-pressed={!!paused} onClick={() => setPaused(paused ? null : allLog())}>{!paused ? tr("Tạm dừng") : fresh > 0 ? tr("Xem tiếp ({0} dòng mới)", fresh) : tr("Xem tiếp")}</button>
        <button type="button" onClick={() => { clearLog(); setPaused(null); }}>{tr("Xoá")}</button>
        <button type="button" disabled={!filtered.length} onClick={exportText}>{tr("Xuất chữ")}</button>
        <button type="button" disabled={!oneItem} title={traffic.length && !oneItem ? tr("Lọc còn một thiết bị rồi xuất") : tr("Dùng được ở trang Phát lại")} onClick={exportCapture}>{tr("Xuất lưu lượng")}</button>
        <HelpButton topic="log" />
      </div>
      <div className="rows" ref={box} tabIndex={0} onScroll={(e) => { const b = e.currentTarget; stick.current = b.scrollHeight - b.scrollTop - b.clientHeight < 24; }}>
        {!visible.length && <p className="note">{rows.length ? tr("Không có dòng nào khớp bộ lọc.") : tr("Chạy một thiết bị rồi kết nối phần mềm của bạn. Mọi byte qua lại sẽ hiện ở đây.")}</p>}
        {visible.map((r) => (
          <div key={r.id} className={`logrow log-${r.kind}`}>
            <time>{clock(r.t)}</time><span className="item">{r.item}</span><span className="kind">{names[r.kind] ?? r.kind}</span>
            <span className="content">
              {r.message && <b>{r.message}</b>}{r.text && <span>{r.text}</span>}
              {r.hex && <><code>{r.hex}</code><code className="ascii">{ascii(r.hex)}</code></>}
              {r.who && items.length > 0 && <span className="who">{r.who}</span>}
            </span>
          </div>
        ))}
      </div>
    </section>
  );
}
