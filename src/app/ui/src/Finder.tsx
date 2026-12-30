import { useEffect, useRef, useState } from "react";
import { tr } from "./i18n";
import { call, set, type Port } from "./store";
import { tone } from "./ui";

export type Item = { key: string; label: string };

export const readPorts = async (): Promise<Item[] | undefined> => {
  const ports = await call<Port[]>("list_ports");
  if (ports) set({ ports });
  return ports?.map((p) => ({ key: p.name, label: portText(p) }));
};
export const portText = (p: Port) => [p.name, p.description].filter(Boolean).join("  ");

/** Nhận ra thiết bị bằng cách rút rồi cắm lại, không cần biết tên. `list` phải là hàm cố định. */
export function Finder({ list, onFound }: { list: () => Promise<Item[] | undefined>; onFound: (key: string) => void }) {
  const [on, setOn] = useState(false);
  const [text, setText] = useState("");
  const found = useRef(onFound);
  found.current = onFound;
  useEffect(() => {
    if (!on) return;
    let alive = true;
    setText(tr("Rút thiết bị ra rồi cắm lại. Đang chờ…"));
    void (async () => {
      let before = await list();
      let fresh: Item[] = [];
      const end = Date.now() + 90_000;
      while (alive && before && Date.now() < end) {
        await new Promise((r) => setTimeout(r, 700));
        const now = await list();
        if (!alive) return;
        if (!now) break;
        const known = new Set(before.map((x) => x.key));
        const gone = before.filter((x) => !now.some((y) => y.key === x.key));
        const added = now.filter((x) => !known.has(x.key));
        // Thiết bị nhiều cổng hiện dần, nên chờ tới khi danh sách đứng yên.
        fresh = [...fresh.filter((x) => now.some((y) => y.key === x.key)), ...added];
        before = now;
        if (gone.length) setText(tr("Vừa rút: {0}. Cắm lại đi.", gone.map((x) => x.label).join(", ")));
        if (added.length || !fresh.length) continue;
        setOn(false);
        if (fresh.length === 1) {
          setText(tr("Đã tìm thấy: {0}", fresh[0].label));
          found.current(fresh[0].key);
        } else setText(tr("Thiết bị này có nhiều mục, hãy chọn trong danh sách: {0}", fresh.map((x) => x.label).join(", ")));
        return;
      }
      if (alive) { setOn(false); setText(tr("Chưa thấy thiết bị nào được cắm vào.")); }
    })();
    return () => { alive = false; };
  }, [on, list]);
  return (
    <div className="line">
      <button type="button" className={tone("", on)} title={tr("Rút thiết bị rồi cắm lại, FrameLab chọn đúng thiết bị vừa cắm.")} onClick={() => { setOn(!on); setText(""); }}>{on ? tr("Thôi tìm") : tr("Tìm bằng cách rút/cắm")}</button>
      {text && <span className="note" role="status">{text}</span>}
    </div>
  );
}
