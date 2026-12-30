import { useCallback, useEffect, useState } from "react";
import { tr } from "./i18n";
import type { Project, Transport } from "./model";
import { call, set, toast, useStore, type View } from "./store";
import { IconButton, tone } from "./ui";

type Driver = { old: boolean | null; com0com: Com0com | null; canInstallCom0com: boolean } & ({ state: "ready"; version: string; canInstall: boolean } | { state: "missing"; canInstall: boolean } | { state: "broken"; why: string; canInstall: boolean } | { state: "unsupported"; why: string; canInstall: boolean });
export type Com0com = { installed: boolean; version: string | null; problem: string | null; secureBoot: boolean | null };
type Known = { instance: string; com: string; owner: string; present: boolean };
type Virtual = { ports: Known[]; instances: string[]; taken: Record<string, string>; pairs: boolean };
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

/** Chỉ hiện khi Windows quá cũ cho usbip-win2. */
function Com0comPart({ state, old, canInstall, busy, install }: { state: Com0com; old: boolean; canInstall: boolean; busy: boolean; install: () => void }) {
  const works = state.installed && !state.problem;
  return (
    <>
      <h3>{tr("Cổng COM ảo: com0com")}</h3>
      {works && (
        <>
          <p className="ok">{tr("Máy này dùng com0com {0} để tạo cổng COM ảo.", state.version ?? "")}</p>
          <ul>
            <li>{tr("Bấm “Tạo cổng” cho từng thiết bị trước khi chạy lần đầu. Windows sẽ hỏi quyền quản trị.")}</li>
            <li>{tr("Cổng COM có mặt cả khi thiết bị không chạy. Lúc đó phần mềm mở được cổng nhưng không nhận được trả lời.")}</li>
            <li>{tr("FrameLab không thấy baud và parity mà phần mềm đặt, nên không báo được khi đặt sai.")}</li>
            <li>{tr("VID:PID không có tác dụng. “Truyền chậm” chạy theo baud ghi trong project.")}</li>
          </ul>
        </>
      )}
      {state.problem && <p className="errors">{state.problem}</p>}
      {!works && (
        <>
          {!state.installed && <p>{tr("com0com 3.0.0.0 là chương trình mã nguồn mở khác (GPL-2.0), kèm trong gói. Cài xong thì FrameLab tự dùng nó để tạo cổng COM ảo.")}</p>}
          {!state.installed && old && <p className="note">{tr("Chưa có com0com nên cổng COM ảo đang dùng tạm driver usbip-win. Cài com0com xong, hãy tạo lại cổng; số COM có thể khác trước.")}</p>}
          {state.secureBoot && <p className="errors">{tr("Secure Boot đang bật trên máy này, nên Windows có thể chặn driver com0com (Code 52).")}</p>}
          <ul>
            <li>{tr("Driver này có từ năm 2012 và không còn được cập nhật. Máy của công ty: hỏi bộ phận IT trước khi cài driver hoặc đổi Secure Boot.")}</li>
            <li>{tr("Tắt Secure Boot làm máy kém an toàn hơn. Nếu ổ đĩa dùng BitLocker, lưu khoá khôi phục trước, nếu không có thể không mở được máy.")}</li>
            <li>{tr("Không bật chế độ TESTSIGNING để cài driver này.")}</li>
            <li>{tr("Hai bộ chuyển USB-COM nối chéo là cách an toàn hơn, không cần driver này.")}</li>
          </ul>
          {!state.installed && (canInstall ? (
            <>
              <button type="button" className={tone("go", busy)} disabled={busy} onClick={install}>{busy ? tr("Đang làm…") : tr("Cài com0com")}</button>
              <p className="note">{tr("Windows sẽ hỏi quyền quản trị, rồi hỏi có cài driver của CyberCircuits không: chọn “Install”.")}</p>
            </>
          ) : <p className="note">{tr("Không thấy bộ cài com0com cạnh ứng dụng. Giải nén lại cả gói FrameLab.")}</p>)}
        </>
      )}
    </>
  );
}

/** Driver usbip-win kèm trong gói, chỉ có ở Windows quá cũ cho usbip-win2. */
function OldDriver({ installed, ready, why, busy, change }: { installed: boolean; ready: boolean; why: string; busy: boolean; change: (install: boolean) => void }) {
  return (
    <>
      <h3>{tr("Thiết bị USB ở máy khác: usbip-win (thử nghiệm)")}</h3>
      {ready && <p className="ok">{tr("Driver cũ usbip-win đang chạy.")}</p>}
      {why && <p className="errors">{why}</p>}
      <p>{tr("usbip-win 0.3.6 là chương trình mã nguồn mở khác (GPL-3.0), kèm trong gói, driver do Microsoft ký. Chỉ cần cài khi muốn cắm thiết bị USB của máy khác vào máy này.")}</p>
      <ul>
        <li>{tr("Có người từng báo driver này gây màn hình xanh. Sao lưu máy, lưu mọi việc và dừng máy móc trước khi cài.")}</li>
        <li>{tr("Nếu Windows không khởi động được sau khi cài thì gỡ driver trong Safe Mode. Đọc cách làm trong Hướng dẫn trước khi cài.")}</li>
        <li>{tr("Không nên ghi dữ liệu quan trọng lên ổ USB qua driver này.")}</li>
      </ul>
      <button type="button" className={tone(installed ? "danger" : "go", busy)} disabled={busy} onClick={() => change(!installed)}>{busy ? tr("Đang làm…") : installed ? tr("Gỡ driver cũ") : tr("Cài driver cũ")}</button>
      <p className="note">{installed ? tr("Rút các thiết bị USB và dừng cổng ảo trước khi gỡ.") : tr("Windows sẽ hỏi quyền quản trị, và có thể hỏi thêm có cài phần mềm thiết bị không.")}</p>
    </>
  );
}

function DriverSection({ stamp }: { stamp: number }) {
  const [driver, setDriver] = useState<Driver>();
  const [busy, setBusy] = useState(false);
  const [restart, setRestart] = useState(false);
  const read = useCallback(async () => setDriver(await call<Driver>("driver")), []);
  useEffect(() => void read(), [read, stamp]);
  const install = async () => {
    setBusy(true);
    const again = await call<boolean>("install_driver");
    if (again !== undefined) setRestart(again);
    await read();
    setBusy(false);
  };
  const changeOld = async (install: boolean) => {
    setBusy(true);
    await call("change_old_driver", { install });
    await read();
    setBusy(false);
  };
  const installCom0com = async () => {
    setBusy(true);
    await call("install_com0com");
    await read();
    setBusy(false);
  };
  if (!driver) return <p className="note">{tr("Đang kiểm tra driver…")}</p>;
  if (driver.com0com) {
    const old = driver.old ?? false;
    return (
      <>
        <p className="note">{tr("Windows của máy này quá cũ cho usbip-win2, nên FrameLab dùng hai driver riêng. Chỉ cài phần bạn cần. TCP, cổng COM có sẵn và việc chia sẻ thiết bị của máy này không cần driver nào.")}</p>
        <Com0comPart state={driver.com0com} old={old} canInstall={driver.canInstallCom0com} busy={busy} install={installCom0com} />
        {driver.old !== null && <OldDriver installed={old} ready={driver.state === "ready"} why={driver.state === "broken" ? driver.why : ""} busy={busy} change={changeOld} />}
        <button type="button" disabled={busy} onClick={read}>{tr("Kiểm tra lại")}</button>
      </>
    );
  }
  return (
    <>
      {driver.state === "ready" && <p className="ok">{tr("Driver usbip-win2 {0} đang chạy tốt.", driver.version)}</p>}
      {driver.state === "missing" && <p className="errors">{tr("Máy này chưa có driver usbip-win2, nên chưa tạo được cổng COM ảo. TCP và cổng COM có sẵn vẫn dùng được.")}</p>}
      {driver.state === "broken" && <p className="errors">{driver.why}</p>}
      {restart && driver.state !== "ready" && <p className="errors">{tr("Đã cài driver. Khởi động lại Windows để dùng.")}</p>}
      {driver.state !== "ready" && (driver.canInstall ? (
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
  const [stamp, setStamp] = useState(0);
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
    setStamp((n) => n + 1);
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
  const ownerOf = new Map(mine.map((o) => [o.instance, o.owner]));
  const label = new Map(data.ports.map((k) => [number(k.com), `FrameLab: ${ownerOf.get(k.instance) || k.owner || "?"}`]));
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
        <DriverSection stamp={stamp} />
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
              <span className="note">{!o.known ? (data.pairs ? tr("Chưa có cổng. Bấm “Tạo cổng” trước khi chạy.") : tr("Chưa có số COM. Windows cấp số khi tạo cổng hoặc khi chạy lần đầu.")) : o.known.present ? tr("đang cắm") : data.pairs ? tr("có mặt, thiết bị chưa chạy") : tr("chưa cắm, có mặt khi chạy")}</span>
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
