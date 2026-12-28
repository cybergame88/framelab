import { useCallback, useEffect, useState } from "react";
import { tr } from "./i18n";
import type { Project, Transport } from "./model";
import { call, set, toast, useStore, type View } from "./store";
import { IconButton, tone } from "./ui";

type Driver = { state: "ready"; version: string; canInstall: boolean } | { state: "missing"; canInstall: boolean } | { state: "broken" | "unsupported"; why: string; canInstall: boolean };
type Known = { instance: string; com: string; owner: string; present: boolean };
type Virtual = { ports: Known[]; instances: string[]; taken: Record<string, string> };
type Owner = { owner: string; usbId?: string; view: View };

/** Mỗi cổng ảo trong project và tên mà phía Rust dùng để đặt số seri cho nó. */
function ownersOf(p: Project): Owner[] {
  const one = (owner: string, t: Transport, view: View): Owner[] => (t.type === "serial" && t.port === "virtual" ? [{ owner, usbId: t.usbId, view }] : []);
  return [
    ...(p.devices ?? []).flatMap((d, index) => one(d.name, d.transport, { page: "device", index, tab: "connection" })),
    ...(p.bridges ?? []).flatMap((b, index) => {
      const view: View = { page: "bridge", index };
      return [...one(`${b.name} a`, b.a, view), ...one(`${b.name} b`, b.b, view), ...(b.extra ?? []).flatMap((x) => one(`${b.name} ${x.name}`, x.transport, view))];
    }),
  ];
}
const number = (com: string) => Number(com.slice(3));

function DriverSection() {
  const [driver, setDriver] = useState<Driver>();
  const [busy, setBusy] = useState(false);
  const [restart, setRestart] = useState(false);
  const read = useCallback(async () => setDriver(await call<Driver>("driver")), []);
  useEffect(() => void read(), [read]);
  const install = async () => {
    setBusy(true);
    const again = await call<boolean>("install_driver");
    if (again !== undefined) setRestart(again);
    await read();
    setBusy(false);
  };
  if (!driver) return <p className="note">{tr("Đang kiểm tra driver…")}</p>;
  return (
    <>
      {driver.state === "ready" && <p className="ok">{tr("Driver usbip-win2 {0} đang chạy tốt.", driver.version)}</p>}
      {driver.state === "missing" && <p className="errors">{tr("Máy này chưa có driver usbip-win2, nên chưa tạo được cổng COM ảo. TCP và cổng COM có sẵn vẫn dùng được.")}</p>}
      {(driver.state === "broken" || driver.state === "unsupported") && <p className="errors">{driver.why}</p>}
      {restart && driver.state !== "ready" && <p className="errors">{tr("Đã cài driver. Khởi động lại Windows để dùng.")}</p>}
      {driver.state === "unsupported" && (
        <>
          <p>{tr("Trên máy này vẫn dùng được:")}</p>
          <ul>
            <li>{tr("TCP server, TCP client và cầu nối, nếu phần mềm nói chuyện được qua TCP.")}</li>
            <li>{tr("Cổng COM có sẵn: cắm hai bộ chuyển USB-COM nối chéo TX với RX. FrameLab mở một cổng, phần mềm mở cổng kia.")}</li>
            <li>{tr("Chia sẻ thiết bị thật đang cắm ở máy này cho máy khác.")}</li>
          </ul>
        </>
      )}
      {driver.state !== "ready" && driver.state !== "unsupported" && (driver.canInstall ? (
        <>
          <button type="button" className={tone("go", busy)} disabled={busy} onClick={install}>{busy ? tr("Đang cài…") : driver.state === "missing" ? tr("Cài driver") : tr("Cài lại driver")}</button>
          <p className="note">{tr("Windows sẽ hỏi quyền quản trị. Trong lúc cài, các thiết bị USB mất kết nối vài giây, nên hãy dừng việc đang chạy qua USB trước.")}</p>
        </>
      ) : <p className="note">{tr("Gói này không kèm bộ cài driver. Tải USBip-0.9.8.1-x64.exe tại {0} rồi chạy bằng quyền quản trị.", "github.com/vadimgrn/usbip-win2/releases")}</p>)}
      <button type="button" disabled={busy} onClick={read}>{tr("Kiểm tra lại")}</button>
    </>
  );
}

export function Ports() {
  const project = useStore((s) => s.project);
  const [data, setData] = useState<Virtual>();
  const [wanted, setWanted] = useState<Record<string, number>>({});
  const [busy, setBusy] = useState("");
  const owners = ownersOf(project);
  const key = JSON.stringify(owners.map((o) => [o.owner, o.usbId ?? null]));
  const read = useCallback(async () => {
    const v = await call<Virtual>("virtual_ports", { owners: JSON.parse(key) });
    if (v) setData(v);
  }, [key]);
  useEffect(() => {
    void read();
    const timer = setInterval(read, 3000);
    return () => clearInterval(timer);
  }, [read]);
  const act = async (name: string, f: () => Promise<unknown>) => {
    setBusy(name);
    await f();
    await read();
    setBusy("");
  };
  const change = (renumber: [string, number][], forget: string[]) => act("change", async () => {
    if ((await call("change_ports", { renumber, forget })) !== undefined) setWanted({});
  });
  if (!data) return <div className="page" />;
  const byInstance = new Map(data.ports.map((k) => [k.instance, k]));
  const mine = owners.map((o, i) => ({ ...o, instance: data.instances[i], known: byInstance.get(data.instances[i]) }));
  const others = data.ports.filter((k) => !data.instances.includes(k.instance));
  const idle = others.filter((k) => !k.present);
  const label = new Map(data.ports.map((k) => [number(k.com), `FrameLab: ${k.owner || "?"}`]));
  const changes = Object.entries(wanted).filter(([i, n]) => byInstance.has(i) && !byInstance.get(i)!.present && number(byInstance.get(i)!.com) !== n);
  const chosen = new Set(changes.map(([, n]) => n));
  const picker = (k: Known, owner: string) => {
    const now = wanted[k.instance] ?? number(k.com);
    return (
      <select className="owned" aria-label={tr("Số COM của {0}", owner)} value={now} disabled={k.present || !!busy} title={k.present ? tr("Dừng thiết bị trước khi đổi số") : undefined} onChange={(e) => setWanted({ ...wanted, [k.instance]: Number(e.target.value) })}>
        {Array.from({ length: 256 }, (_, i) => i + 1).map((n) => {
          const who = n === number(k.com) ? "" : (label.get(n) ?? (n in data.taken ? data.taken[n] || "?" : undefined));
          const off = who !== "" && (who !== undefined || (chosen.has(n) && n !== now));
          return <option key={n} value={n} disabled={off}>{who ? `COM${n}  ${who}` : `COM${n}`}</option>;
        })}
      </select>
    );
  };
  return (
    <div className="page columns">
      <section>
        <h2>{tr("Driver")}</h2>
        <DriverSection />
      </section>
      <section>
        <h2>{tr("Cổng ảo của project này")}</h2>
        {!mine.length && <p className="note">{tr("Chưa có. Đổi kiểu kết nối của thiết bị hoặc cầu nối sang “Cổng COM ảo”.")}</p>}
        <ul className="cards">
          {mine.map((o) => (
            <li className="card" key={o.owner}>
              <div className="line">
                <button type="button" className="link" onClick={() => set({ view: o.view })}>{o.owner}</button><span className="spring" />
                {o.known ? picker(o.known, o.owner) : (
                  <button type="button" className={tone("", busy === o.owner)} disabled={!!busy} onClick={() => act(o.owner, async () => { const com = await call<string>("create_port", { owner: o.owner, usbId: o.usbId ?? null }); if (com) toast("ok", tr("Đã tạo {0} cho {1}.", com, o.owner)); })}>{busy === o.owner ? tr("Đang tạo…") : tr("Tạo cổng")}</button>
                )}
              </div>
              <span className="note">{!o.known ? tr("Chưa có số COM. Windows cấp số khi tạo cổng hoặc khi chạy lần đầu.") : o.known.present ? tr("đang cắm") : tr("chưa cắm, có mặt khi chạy")}</span>
            </li>
          ))}
        </ul>
        {changes.length > 0 && (
          <div className="line">
            <button type="button" className={tone("primary", busy === "change")} disabled={!!busy} onClick={() => change(changes, [])}>{busy === "change" ? tr("Đang đổi…") : tr("Đổi {0} số COM", changes.length)}</button>
            <button type="button" disabled={!!busy} onClick={() => setWanted({})}>{tr("Thôi")}</button>
          </div>
        )}
        <p className="note">{tr("Windows giữ nguyên số COM của mỗi cổng theo tên thiết bị. Đổi số cần quyền quản trị; số đang có thiết bị khác giữ thì không chọn được.")}</p>
      </section>
      <section>
        <h2>{tr("Cổng ảo khác của FrameLab")}</h2>
        {!others.length ? <p className="note">{tr("Không có.")}</p> : <p className="note">{tr("Windows còn nhớ những cổng này từ lần chạy trước, có thể thuộc về project khác. Xoá thì số COM được trả lại; khi chạy lại project đó, Windows có thể cấp số khác.")}</p>}
        <ul className="cards">
          {others.map((k) => (
            <li className="line" key={k.instance}>
              <span className="mono">{k.com}</span><span className="owned">{k.owner || "?"}</span><span className="spring" />
              {k.present ? <span className="note">{tr("đang cắm")}</span> : <IconButton icon="remove" label={tr("Xoá {0}", k.com)} disabled={!!busy} onClick={() => change([], [k.instance])} />}
            </li>
          ))}
        </ul>
        {idle.length > 1 && <button type="button" className={tone("danger", !!busy)} disabled={!!busy} onClick={() => change([], idle.map((k) => k.instance))}>{busy === "change" ? tr("Đang xoá…") : tr("Xoá cả {0} cổng không cắm", idle.length)}</button>}
      </section>
    </div>
  );
}
