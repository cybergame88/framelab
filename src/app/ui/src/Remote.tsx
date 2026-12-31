import { language, tr } from "./i18n";
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";
import { uniqueName, type Device, type Transport } from "./model";
import { PortNote } from "./Connection";
import { Finder, portText, readPorts } from "./Finder";
import { addSimulated, setAutostart, call, findRemote, get, getPort, set, simulatedName, loadRemote, openRemote, setupText, toast, useStore, type Access, type Machine, type Risk, type Rights, type Setup } from "./store";
import { QrCamera, QrImage, readQrImage } from "./Qr";
import { Baud, Icon, Part, Check, IconButton, Num, Row, Select, Text, tone } from "./ui";

const accessName = (a: Access) => (a === "control" ? tr("điều khiển") : tr("chỉ xem"));
const rightsText = (r: Rights, setups: Record<string, Setup> = {}) => Object.entries(r).map(([d, a]) => `${d} (${[accessName(a), setupText(setups[d])].filter(Boolean).join(", ")})`).join(", ");

type Preview = { name: string; devices: Rights; setups: Record<string, Setup>; expires: number | null; password: boolean };
/** `definition`: thiết bị giả lập gửi kèm, chụp lại từ project lúc bật chia sẻ. */
type Share = { name: string; transport: Transport; gapMs?: number; definition?: Partial<Device> };
type ShareConfig = { name: string; relay: string; devices: Share[]; usb: { name: string; instance: string }[] };

// Giữ phần đang nhập khi chuyển trang.
let keptCode = "";
let keptShare: ShareConfig | null = null;

function Pairing() {
  const [code, setCode] = useState(keptCode);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [problem, setProblem] = useState("");
  const [password, setPassword] = useState("");
  const [waiting, setWaiting] = useState(false);
  const [camera, setCamera] = useState(false);
  const [imageProblem, setImageProblem] = useState("");
  const file = useRef<HTMLInputElement>(null);
  const remote = useStore((s) => s.remote);
  useEffect(() => {
    keptCode = code;
    setPreview(null);
    setProblem("");
    if (!code.trim()) return;
    let live = true;
    invoke<Preview>("read_invite", { code }).then((p) => live && setPreview(p), (e) => live && setProblem(String(e)));
    return () => void (live = false);
  }, [code]);
  const fromImage = async (image: Blob) => {
    setImageProblem("");
    const found = await readQrImage(image).catch(() => null);
    if (found) setCode(found);
    else setImageProblem(tr("Không thấy mã QR trong ảnh này. Thử ảnh rõ hơn, chụp thẳng và đủ cả viền trắng."));
  };
  // Dán ảnh ở bất kỳ đâu trong trang.
  useEffect(() => {
    if (waiting) return;
    const paste = (e: ClipboardEvent) => {
      const image = [...(e.clipboardData?.files ?? [])].find((f) => f.type.startsWith("image/"));
      if (!image) return;
      e.preventDefault();
      void fromImage(image);
    };
    window.addEventListener("paste", paste);
    return () => window.removeEventListener("paste", paste);
  }, [waiting]);
  const pair = async () => {
    setWaiting(true);
    const m = await call<Machine>("pair", { code, password: preview?.password ? password : null });
    setWaiting(false);
    await loadRemote();
    if (!m) return;
    setCode("");
    setPassword("");
    keptCode = "";
    const invited = Object.keys(preview?.devices ?? {}).filter((d) => d in m.devices);
    const usb = invited.filter((d) => m.setups[d]?.usb);
    const made = invited.filter((d) => !usb.includes(d));
    made.forEach((d) => openRemote(m, d));
    const copies = invited.filter((d) => m.setups[d]?.simulated);
    for (const d of copies) await addSimulated(m, d);
    if (invited.length) toast("ok", [!made.length ? tr("Đã ghép nối với {0}.", m.name) : tr("Đã ghép nối với {0}. Thiết bị được tạo theo cấu hình của máy đó: {1}.", m.name, rightsText(Object.fromEntries(made.map((d) => [d, m.devices[d]])), m.setups)), copies.length ? tr("Kèm bản giả lập để dùng khi máy đó tắt: {0}.", copies.map(simulatedName).join(", ")) : "", usb.length ? tr("Thiết bị USB: bấm “Cắm vào máy này” ở mục Máy đã ghép nối.") : ""].filter(Boolean).join(" "), 15000);
  };
  return (
    <>
      <textarea className="mono" rows={3} spellCheck={false} disabled={waiting} aria-label={tr("Mã mời")} placeholder={tr("Dán mã mời bắt đầu bằng FRAMELAB1-")} value={code} onChange={(e) => { setImageProblem(""); setCode(e.target.value); }} />
      <div className="line">
        <button type="button" className={camera ? "halt" : ""} disabled={waiting} onClick={() => { setImageProblem(""); setCamera(!camera); }}>{camera ? tr("Tắt camera") : tr("Quét QR bằng camera")}</button>
        <button type="button" disabled={waiting} onClick={() => file.current?.click()}>{tr("Chọn ảnh QR")}</button>
        <input ref={file} type="file" accept="image/*" hidden onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ""; if (f) void fromImage(f); }} />
        <span className="note">{tr("hoặc dán ảnh bằng Ctrl+V")}</span>
      </div>
      {camera && !waiting && <QrCamera onFound={(text) => { setCode(text); setCamera(false); }} />}
      {imageProblem && <p className="errors">{imageProblem}</p>}
      {problem && <p className="errors">{problem}</p>}
      {preview && (
        <>
          <p>{tr("Máy {0} mời bạn dùng: {1}.", preview.name, rightsText(preview.devices, preview.setups))}</p>
          {preview.expires !== null && preview.expires * 1000 < Date.now() && <p className="errors">{tr("Mã này đã hết hạn.")}</p>}
          {preview.password && <Row label={tr("Mật khẩu")} hint={tr("Do người chia sẻ đặt và gửi riêng cho bạn.")}><input type="password" autoComplete="off" aria-label={tr("Mật khẩu")} disabled={waiting} value={password} onChange={(e) => setPassword(e.target.value)} /></Row>}
          <p className="note">{preview.password ? tr("Đúng mật khẩu thì vào được ngay, và lần sau không phải nhập lại.") : waiting ? tr("Đang chờ người ở máy kia đồng ý. Đọc cho họ khoá của máy này để so: {0}", remote?.key ?? "") : tr("Người ở máy kia sẽ được hỏi trước khi bạn vào được.")}</p>
        </>
      )}
      <button type="button" className={tone("primary", waiting)} disabled={!preview || waiting || (preview.password && !password.trim())} onClick={pair}>{waiting ? preview?.password ? tr("Đang nối…") : tr("Đang chờ đồng ý…") : tr("Ghép nối")}</button>
    </>
  );
}

/** Một thiết bị USB ở máy khác. Lần cắm đầu tiên thì nhắc trước. */
function UsbRow({ machine: m, device }: { machine: Machine; device: string }) {
  const s = useStore((s) => s.usb).find((u) => u.machine === m.id && u.device === device);
  const known = useStore((s) => s.remote?.knownUsb.some(([id, d]) => id === m.id && d === device));
  const [warning, setWarning] = useState(false);
  const [busy, setBusy] = useState(false);
  const act = async (command: string) => {
    setBusy(true);
    await call(command, { machine: m.id, device });
    setBusy(false);
    setWarning(false);
    await loadRemote();
  };
  return (
    <div>
      <div className="line"><span>{device}</span><span className="note">{tr("thiết bị USB")}</span><span className="spring" /><UsbUse machine={m.id} device={device} first={known || warning ? undefined : () => setWarning(true)} hidden={warning && !s} /></div>
      {warning && !s && (
        <div role="group" aria-label={tr("Trước khi cắm {0}", device)}>
          <p>{tr("Cắm thiết bị này cũng như cắm một USB lạ vào máy của bạn. Chỉ cắm khi bạn tin người ở {0}. Nếu nó là bàn phím, chuột, ổ đĩa hoặc mạng, FrameLab sẽ chặn lại và hỏi bạn trước.", m.name)}</p>
          <div className="line">
            <button type="button" className={tone("go", busy)} disabled={busy} onClick={() => act("plug_usb")}>{tr("Tôi tin, cắm vào")}</button>
            <button type="button" disabled={busy} onClick={() => setWarning(false)}>{tr("Thôi")}</button>
          </div>
        </div>
      )}
      {s && s.needs.length > 0 && (
        <div role="alert">
          {s.needs.map((r) => <p className="errors" key={r}>{needText(r)}</p>)}
          <div className="line"><button type="button" className={tone("warn", busy)} disabled={busy} onClick={() => act("agree_to_usb")}>{tr("Đồng ý và cắm lại")}</button></div>
        </div>
      )}
      <UsbNote machine={m.id} device={device} />
    </div>
  );
}
const needText = (r: Risk) => (r === "input" ? tr("Đã chặn: thiết bị này là bàn phím, chuột hoặc màn cảm ứng. Nếu cho cắm, máy kia gõ phím và bấm chuột được trên máy này.") : r === "storage" ? tr("Đã chặn: thiết bị này là ổ đĩa hoặc đầu đọc thẻ. File trên đó có thể chứa mã độc.") : tr("Đã chặn: thiết bị này là card mạng hoặc Bluetooth. Nó có thể đổi đường mạng của máy này."));

function UsbUse({ machine, device, first, hidden }: { machine: string; device: string; first?: () => void; hidden: boolean }) {
  const s = useStore((s) => s.usb).find((u) => u.machine === machine && u.device === device);
  const [busy, setBusy] = useState(false);
  const act = async (command: string) => {
    setBusy(true);
    const done = await call(command, { machine, device });
    if (command === "ask_usb" && done !== undefined) toast("ok", tr("Đã xin nhường {0}. Máy đó rút thì thiết bị tự cắm vào máy này.", device));
    setBusy(false);
  };
  if (hidden) return null;
  if (!s) return <button type="button" className={tone("go", busy)} disabled={busy} onClick={first ?? (() => act("plug_usb"))}>{tr("Cắm vào máy này")}</button>;
  return (
    <>
      <span className="note">{s.plugged ? [tr("đang cắm"), s.direct === null ? "" : s.direct ? tr("trực tiếp") : tr("qua relay"), s.latencyMs === null ? "" : `${s.latencyMs.toFixed(1)} ms`].filter(Boolean).join(", ") : s.problem ? "" : s.needs.length ? tr("đang chờ bạn đồng ý") : tr("đang cắm vào Windows…")}</span>
      {s.inUse && <button type="button" disabled={busy} onClick={() => act("ask_usb")}>{tr("Xin nhường")}</button>}
      <button type="button" className={tone("halt", busy)} disabled={busy} onClick={() => act("unplug_usb")}>{s.plugged ? tr("Rút") : tr("Thôi chờ")}</button>
    </>
  );
}

/** Dòng dưới thiết bị USB: lý do chưa cắm được, hoặc ai đang xin. */
function UsbNote({ machine, device }: { machine: string; device: string }) {
  const s = useStore((s) => s.usb).find((u) => u.machine === machine && u.device === device);
  if (s?.problem) return <p className={s.inUse ? "note" : "errors"}>{tr("Chưa cắm được, đang thử lại: {0}", s.problem)}</p>;
  if (s?.plugged && s.direct === false) return <p className="errors">{tr("Đang đi qua relay, chậm hơn nhiều. Camera và ổ đĩa có thể không chạy.")}</p>;
  // Mỗi lần đọc ổ đĩa cần vài lượt đi về, nên trễ cao thì mở ổ mất vài phút.
  if (s?.plugged && !s.asking.length && s.slow) return <p className="note">{tr("Độ trễ cao. Ổ đĩa có thể mất vài phút mới mở được, camera có thể không chạy.")}</p>;
  if (s?.asking.length) return <p><strong>{tr("{0} xin dùng thiết bị này. Bấm Rút để nhường.", s.asking.join(", "))}</strong></p>;
  return null;
}

function MachineCard({ machine: m }: { machine: Machine }) {
  const [state, setState] = useState("");
  const [asking, setAsking] = useState(false);
  const project = useStore((s) => s.project);
  const check = async () => {
    setAsking(true);
    setState("");
    const found = await call<Machine>("refresh_machine", { id: m.id });
    setState(found ? tr("Đang bật") : tr("Không dùng được"));
    setAsking(false);
    await loadRemote();
  };
  return (
    <li className="card">
      <div className="line">
        <strong>{m.name}</strong><span className="note mono">{m.id.slice(0, 10)}</span><span className="spring" />
        <span className="note">{state}</span>
        <button type="button" className={tone("", asking)} disabled={asking} onClick={check}>{asking ? tr("Đang hỏi…") : tr("Kiểm tra")}</button>
        <IconButton icon="remove" label={tr("Bỏ máy {0}", m.name)} onClick={async () => { await call("forget_machine", { id: m.id }); await loadRemote(); }} />
      </div>
      {Object.entries(m.devices).map(([d, a]) => m.setups[d]?.usb ? (
        <UsbRow key={d} machine={m} device={d} />
      ) : (
        <div className="line" key={d}>
          <span>{d}</span><span className="note">{[accessName(a), setupText(m.setups[d])].filter(Boolean).join(", ")}</span><span className="spring" />
          {m.setups[d]?.simulated && <button type="button" onClick={async () => { const index = await addSimulated(m, d); if (index >= 0) set({ view: { page: "device", index, tab: "messages" } }); }}>{(project.devices ?? []).some((x) => x.name === simulatedName(d)) ? tr("Mở bản giả lập") : tr("Lấy bản giả lập")}</button>}
          <button type="button" onClick={() => openRemote(m, d)}>{findRemote(project, m, d) >= 0 ? tr("Mở cầu nối") : tr("Tạo cầu nối")}</button>
        </div>
      ))}
    </li>
  );
}

/** Bỏ đầu nối và file ghi: chúng chỉ có nghĩa ở máy này. */
const snapshot = ({ transport: _, record: __, ...rest }: Device): Partial<Device> => structuredClone(rest);

type UsbDevice = { bus: string; name: string; label: string; driver: string; parts: string[]; id: string; instance: string; bound: boolean; risk: "input" | "storage" | "network" | null };
type UsbInfo = { installed: boolean; virtualbox: boolean; devices: UsbDevice[]; problem: string | null; exposed: "rule" | "firewall" | null };
/** Theo cách phía Rust kiểm tra tên. */
const usbText = (d: UsbDevice, all: UsbDevice[]) => {
  const parts = d.parts.length ? ` (${d.parts.join(", ")})` : "";
  const twin = all.some((x) => x !== d && x.id === d.id) ? `, ${tr("cổng USB {0}", d.bus)}` : "";
  return `${d.label}${parts} [${d.id}${twin}]${d.risk ? " ⚠" : ""}`;
};
/** Có '&' nghĩa là Windows tự đặt theo chỗ cắm, thiết bị không có số seri. */
const usbDetail = (d: UsbDevice) => {
  const serial = d.instance.split("\\").pop() ?? "";
  return [`${d.label}${d.parts.length ? ` (${d.parts.join(", ")})` : ""}`, d.id, tr("cổng USB {0}", d.bus), serial && !serial.includes("&") && tr("số seri {0}", serial), d.driver && !d.label.includes(d.driver) && tr("driver: {0}", d.driver)].filter(Boolean).join(" · ");
};
const usbName = (d: UsbDevice, taken: string[]) => uniqueName([...d.name.replace(/[^\p{L}\p{N} \-_.()]/gu, " ").replace(/ +/g, " ")].slice(0, 36).join("").trim() || "USB", taken);
const riskText = (r: UsbDevice["risk"]) => (r === "input" ? tr("Có thể là bàn phím hoặc chuột. Khi máy khác dùng, máy này mất nó.") : r === "storage" ? tr("Có thể là ổ đĩa hoặc đầu đọc thẻ. Đóng hết file trên đó trước, nếu không có thể mất dữ liệu.") : r === "network" ? tr("Có thể là mạng hoặc Bluetooth. Khi máy khác dùng, máy này mất kết nối đó.") : "");

/** Cổng 3240 của usbipd-win không được chặn, nên máy khác lấy được thiết bị mà không cần ghép nối. */
function UsbExposed({ exposed, onFixed }: { exposed: UsbInfo["exposed"]; onFixed: () => void }) {
  const [busy, setBusy] = useState(false);
  if (exposed === "firewall") return <p className="errors">{tr("Tường lửa của Windows đang tắt ở ít nhất một loại mạng. Máy khác trong mạng có thể lấy thiết bị USB qua cổng 3240 của usbipd-win mà không cần ghép nối. Hãy bật tường lửa.")}</p>;
  if (exposed !== "rule") return null;
  const fix = async () => {
    setBusy(true);
    if ((await call("allow_usb", { instances: [] })) !== undefined) onFixed();
    setBusy(false);
  };
  return (
    <>
      <p className="errors">{tr("Cổng 3240 của usbipd-win chưa được chặn. Máy khác trong mạng có thể lấy thiết bị USB mà không cần ghép nối.")}</p>
      <div className="line"><button type="button" className={tone("warn", busy)} disabled={busy} onClick={fix}>{tr("Chặn cổng 3240")}</button></div>
    </>
  );
}

function UsbShare({ config, put }: { config: ShareConfig; put: (c: Partial<ShareConfig>) => void }) {
  const [info, setInfo] = useState<UsbInfo>();
  const [busy, setBusy] = useState(false);
  const read = useCallback(async () => { const i = await call<UsbInfo>("usb_devices"); if (i) setInfo(i); return i; }, []);
  const items = useCallback(async () => (await read())?.devices.map((d) => ({ key: d.instance, label: d.label })), [read]);
  useEffect(() => void read(), [read]);
  if (!info) return null;
  const found = (instance: string) => info.devices.find((d) => d.instance === instance);
  const free = info.devices.filter((d) => !config.usb.some((u) => u.instance === d.instance));
  const taken = [...config.devices, ...config.usb].map((d) => d.name);
  const bound = info.devices.some((d) => d.bound);
  const add = (instance: string) => {
    const d = found(instance);
    if (d && free.includes(d)) put({ usb: [...config.usb, { name: usbName(d, taken), instance }] });
  };
  return (
    <Part title={tr("Thiết bị USB")}>
      <p className="note">{tr("Máy kia dùng được cả thiết bị bằng phần mềm của hãng: token, máy in, máy quét. Mỗi lúc chỉ một máy dùng.")}</p>
      {!info.installed && (
        <>
          <p>{tr("Cần cài usbipd-win trên máy này. Đây là chương trình mã nguồn mở khác (GPL-3.0), không kèm trong FrameLab.")}</p>
          <ul>
            <li>{tr("Cần Windows 10 bản 1809 trở lên.")}</li>
            <li>{tr("Có người báo driver của nó gây màn hình xanh trên Windows 11. Lưu mọi việc trước khi cài.")}</li>
            {info.virtualbox && <li><strong>{tr("Máy này có VirtualBox, dùng chung driver với usbipd-win. USB trong máy ảo có thể hỏng, phải cài lại VirtualBox. Tắt hẳn máy ảo trước.")}</strong></li>}
          </ul>
        </>
      )}
      {info.installed && info.virtualbox && <p className="errors">{tr("Máy này có VirtualBox, dùng chung driver với usbipd-win. Tắt hẳn máy ảo trước khi chia sẻ thiết bị USB.")}</p>}
      {info.problem && <p className="errors">{info.problem}</p>}
      {bound && <UsbExposed exposed={info.exposed} onFixed={read} />}
      {config.usb.map((u, i) => {
        const d = found(u.instance);
        return (
          <div className="card" key={u.instance}>
            <div className="line">
              <Text label={tr("Tên thiết bị USB")} value={u.name} onChange={(name) => put({ usb: config.usb.map((x, k) => (k === i ? { ...x, name: name ?? "" } : x)) })} /><span className="spring" />
              {d?.bound && <button type="button" className={tone("", busy)} disabled={busy} title={tr("Bỏ quyền chia sẻ đã cấp cho usbipd-win. Windows sẽ hỏi quyền quản trị.")} onClick={async () => { setBusy(true); await call("release_usb", { instance: u.instance }); await read(); setBusy(false); }}>{tr("Trả hẳn về Windows")}</button>}
              <IconButton icon="remove" label={tr("Bỏ {0}", u.name)} onClick={() => put({ usb: config.usb.filter((_, k) => k !== i) })} />
            </div>
            <span className="note owned">{d ? usbDetail(d) : info.installed ? tr("chưa cắm") : ""}</span>
            {d?.risk && <p className="errors">{riskText(d.risk)}</p>}
          </div>
        );
      })}
      <div className="line">
        {info.installed ? (
          <span className="owned"><Select label={tr("Thêm thiết bị USB")} value="" options={[["", free.length ? tr("Thêm thiết bị USB…") : tr("Không còn thiết bị USB nào")], ...free.map((d): [string, string] => [d.instance, usbText(d, info.devices)])]} onChange={add} /></span>
        ) : <button type="button" onClick={() => call("open_page", { page: "usbipd" })}>{tr("Mở trang tải usbipd-win")}</button>}
        <button type="button" onClick={read}>{info.installed ? tr("Tìm lại") : tr("Kiểm tra lại")}</button>
      </div>
      {info.installed && <Finder list={items} onFound={add} />}
      {config.usb.some((u) => found(u.instance)?.bound) && <p className="note">{tr("Thiết bị đã được phép chia sẻ thì usbipd-win giữ quyền đó cả khi FrameLab dừng chia sẻ. Không dùng nữa thì bấm “Trả hẳn về Windows”.")}</p>}
      {config.usb.some((u) => found(u.instance)?.bound === false) && <p className="note">{tr("Khi bắt đầu chia sẻ, Windows sẽ hỏi quyền quản trị một lần. FrameLab cũng chặn cổng 3240 của usbipd-win với mạng, nên WSL không dùng được usbipd-win; trả hết thiết bị về Windows thì FrameLab bỏ chặn.")}</p>}
    </Part>
  );
}

function ShareSetup({ config, put }: { config: ShareConfig; put: (c: Partial<ShareConfig>) => void }) {
  const ports = useStore((s) => s.ports);
  const devices = useStore((s) => s.project.devices) ?? [];
  const custom = config.relay !== "public" && config.relay !== "none";
  const device = (i: number, change: Partial<Share>) => put({ devices: config.devices.map((d, k) => (k === i ? { ...d, ...change } : d)) });
  const add = () => {
    let n = 1;
    while (config.devices.some((d) => d.name === `device${n}`)) n++;
    const p = ports.find((p) => p.reference) ?? ports[0];
    put({ devices: [...config.devices, { name: `device${n}`, transport: { type: "serial", port: p?.reference ?? p?.name ?? "COM1", baud: 9600 } }] });
  };
  return (
    <>
      <Part title={tr("Thiết bị cho máy khác dùng")}>
      {!config.devices.length && <p className="note">{tr("Chưa có. Máy khác chỉ dùng được những thiết bị bạn thêm ở đây.")}</p>}
      {config.devices.map((d, i) => {
        const t = d.transport;
        return (
          <div className="card" key={i}>
            <div className="line">
              <Text label={tr("Tên thiết bị")} value={d.name} onChange={(name) => device(i, { name: name ?? "" })} /><span className="spring" />
              <IconButton icon="remove" label={tr("Bỏ {0}", d.name)} onClick={() => put({ devices: config.devices.filter((_, k) => k !== i) })} />
            </div>
            <Row label={tr("Kiểu kết nối")}>
              <Select label={tr("Kiểu kết nối")} value={t.type} options={[["serial", tr("Cổng COM có sẵn")], ["tcpClient", tr("Thiết bị TCP")]]} onChange={(k) => device(i, { transport: k === "serial" ? { type: "serial", port: ports[0]?.reference ?? ports[0]?.name ?? "COM1", baud: 9600 } : { type: "tcpClient", connect: "192.168.1.50:4001" } })} />
            </Row>
            {t.type === "serial" && (
              <>
                <Row label={tr("Cổng")}><Select label={tr("Cổng")} value={t.port} options={ports.map((p): [string, string] => [p.reference ?? p.name, portText(p)])} onChange={(port) => device(i, { transport: { ...t, port } })} /></Row>
                <PortNote port={t.port} />
                <Finder list={readPorts} onFound={(name) => { const p = getPort(name); if (p) device(i, { transport: { ...t, port: p.reference ?? p.name } }); }} />
                <Row label="Baud" hint={tr("Phần mềm ở máy kia đổi được baud qua cổng COM ảo.")}><Baud value={t.baud} onChange={(baud) => device(i, { transport: { ...t, baud } })} /></Row>
              </>
            )}
            {t.type === "tcpClient" && <Row label={tr("Địa chỉ")}><Text className="mono" value={t.connect} onChange={(connect) => device(i, { transport: { ...t, connect: connect ?? "" } })} /></Row>}
            <Row label={tr("Gom khung (ms)")} hint={tr("Với giao thức chia khung theo khoảng lặng như Modbus RTU, đặt bằng khoảng lặng đó. Để trống nếu không cần.")}><Num value={d.gapMs} fallback={0} onChange={(gapMs) => device(i, { gapMs })} /></Row>
            <Row label={tr("Gửi kèm bản giả lập")} hint={tr("Máy được mời nhận bản tin và luồng của thiết bị này trong project, để làm việc cả khi máy bạn tắt.")}>
              <Select label={tr("Gửi kèm bản giả lập")} value={d.definition?.name ?? ""} options={[["", tr("Không gửi")], ...devices.map((x): [string, string] => [x.name, x.name])]} onChange={(name) => { const found = devices.find((x) => x.name === name); device(i, { definition: found && snapshot(found) }); }} />
            </Row>
          </div>
        );
      })}
      <button type="button" onClick={add}><Icon name="plus" /> {tr("Thêm thiết bị chia sẻ")}</button>
      </Part>
      <UsbShare config={config} put={put} />
      <Part title={tr("Máy này")}>
      <Row label={tr("Tên máy này")}><Text value={config.name} placeholder={tr("tên máy tính")} onChange={(name) => put({ name: name ?? "" })} /></Row>
      <Row label="Relay" hint={config.relay === "public" ? tr("Relay công cộng của dự án iroh, dùng khi không đi trực tiếp được. Hợp với thử nghiệm; dùng lâu dài nên có relay riêng.") : config.relay === "none" ? tr("Chỉ dùng được trong cùng mạng LAN hoặc VPN.") : tr("Ví dụ https://relay.congty.vn. Máy kia tự biết địa chỉ này từ mã mời.")}>
        <Select label="Relay" value={custom ? "custom" : config.relay} options={[["public", tr("Công cộng")], ["custom", tr("Riêng")], ["none", tr("Không dùng")]]} onChange={(v) => put({ relay: v === "custom" ? "https://" : v })} />
      </Row>
      {custom && <Row label={tr("Địa chỉ relay")}><Text className="mono" value={config.relay} onChange={(relay) => put({ relay: relay ?? "" })} /></Row>}
      </Part>
    </>
  );
}

function Requests() {
  const pending = useStore((s) => s.share?.pending) ?? [];
  return pending.map((p) => (
    <div className="card asking" key={p.no} role="alert">
      <p><strong>{p.again ? tr("Cho phép lại {0} dùng: {1}?", p.name, rightsText(p.devices)) : tr("{0} xin dùng: {1}", p.name, rightsText(p.devices))}</strong></p>
      {p.again ? <p>{tr("Máy này đã được tin từ trước, nhưng tên đó nay là thiết bị khác, hoặc quyền do bản FrameLab cũ lưu. Từ chối thì máy đó mất quyền.")}</p> : <p>{tr("Khoá của máy đó: {0}. Hỏi người kia để chắc là đúng máy.", p.key)}</p>}
      <div className="line">
        <button type="button" className="go" onClick={() => call("answer_request", { no: p.no, yes: true })}>{tr("Cho phép")}</button>
        <button type="button" className="danger" onClick={() => call("answer_request", { no: p.no, yes: false })}>{tr("Từ chối")}</button>
      </div>
    </div>
  ));
}

function Invite({ devices }: { devices: string[] }) {
  const [chosen, setChosen] = useState<string[]>(devices.slice(0, 1));
  const [access, setAccess] = useState<Access>("control");
  const [minutes, setMinutes] = useState("10");
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState(false);
  const count = useStore((s) => s.share?.invites ?? 0);
  const make = async () => {
    setBusy(true);
    setCopied(false);
    setCode((await call<string>("create_invite", { devices: chosen, access, minutes: minutes === "always" ? null : Number(minutes) })) ?? "");
    setBusy(false);
  };
  return (
    <Part title={tr("Mời một máy")}>
      <div className="line">{devices.map((d) => <Check key={d} checked={chosen.includes(d)} onChange={(on) => setChosen(on ? [...chosen, d] : chosen.filter((c) => c !== d))}>{d}</Check>)}</div>
      <Row label={tr("Quyền")}><Select label={tr("Quyền")} value={access} options={[["control", tr("điều khiển")], ["view", tr("chỉ xem")]]} onChange={(a) => setAccess(a as Access)} /></Row>
      <Row label={tr("Hết hạn sau")}><Select label={tr("Hết hạn sau")} value={minutes} options={[["10", tr("10 phút")], ["60", tr("1 giờ")], ["1440", tr("1 ngày")], ["always", tr("Không giới hạn")]]} onChange={setMinutes} /></Row>
      {minutes === "always" && <p className="note">{tr("Mã còn hiệu lực tới khi có máy dùng hoặc bạn huỷ, kể cả sau khi mở lại FrameLab. Máy dùng mã vẫn cần bạn cho phép.")}</p>}
      <div className="line">
        <button type="button" className={tone("primary", busy)} disabled={!chosen.length || busy} onClick={make}>{busy ? tr("Đang tạo…") : tr("Tạo mã mời")}</button>
        {count > 0 && <button type="button" className="danger" onClick={() => { setCode(""); call("cancel_invites"); }}>{tr("Huỷ {0} mã chưa dùng", count)}</button>}
      </div>
      {code && count > 0 && (
        <>
          <QrImage code={code} />
          <textarea className="mono" rows={5} readOnly aria-label={tr("Mã mời vừa tạo")} value={code} onFocus={(e) => e.target.select()} />
          <div className="line">
            <button type="button" className={copied ? "go soft" : ""} onClick={async () => { await navigator.clipboard.writeText(code); setCopied(true); }}>{copied ? tr("Đã sao chép") : tr("Sao chép mã")}</button>
            <span className="note">{tr("Mã chỉ dùng được một lần. Gửi qua kênh bạn tin tưởng.")}</span>
          </div>
        </>
      )}
    </Part>
  );
}

/** 16 ký tự ngẫu nhiên, bỏ những chữ dễ đọc nhầm. */
const randomPassword = () => {
  const letters = "abcdefghjkmnpqrstuvwxyz23456789"; // 31 ký tự
  const picked: string[] = [];
  while (picked.length < 16) for (const b of crypto.getRandomValues(new Uint8Array(32))) if (b < 248 && picked.length < 16) picked.push(letters[b % 31]);
  return picked.join("").replace(/(.{4})(?=.)/g, "$1-");
};

/** Mã dùng lâu dài: máy biết mật khẩu vào được ngay, kể cả khi không ai ngồi ở máy này. */
function FixedCode({ devices }: { devices: string[] }) {
  const fixed = useStore((s) => s.share?.fixed ?? null);
  const changed = useStore((s) => s.share?.fixedChanged);
  const relay = useStore((s) => s.share?.relayConnected);
  const [editing, setEditing] = useState(false);
  const [chosen, setChosen] = useState<string[]>([]);
  const [access, setAccess] = useState<Access>("control");
  const [password, setPassword] = useState("");
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState(false);
  const rights = JSON.stringify(fixed);
  useEffect(() => {
    setCode("");
    setCopied(false);
    if (rights === "null") return;
    let live = true;
    void call<string | null>("fixed_code").then((c) => live && setCode(c ?? ""));
    return () => void (live = false);
  }, [rights, relay]);
  const edit = () => {
    const kept = Object.entries(fixed ?? {}).filter(([d]) => devices.includes(d));
    setChosen(kept.length ? kept.map(([d]) => d) : devices.slice(0, 1));
    setAccess(kept[0]?.[1] ?? "control");
    setPassword("");
    setEditing(true);
  };
  const save = async () => {
    setBusy(true);
    const done = await call("set_fixed_code", { password: password.trim() || null, devices: chosen, access });
    setBusy(false);
    if (done !== undefined) setEditing(false);
  };
  return (
    <Part title={tr("Mã cố định")}>
      <p className="note">{tr("Dùng được nhiều lần, kể cả khi không có ai ở máy này. Ai có cả mã và mật khẩu đều vào được mà bạn không phải cho phép.")}</p>
      {editing ? (
        <>
          <div className="line">{devices.map((d) => <Check key={d} checked={chosen.includes(d)} onChange={(on) => setChosen(on ? [...chosen, d] : chosen.filter((c) => c !== d))}>{d}</Check>)}</div>
          <Row label={tr("Quyền")}><Select label={tr("Quyền của mã cố định")} value={access} options={[["control", tr("điều khiển")], ["view", tr("chỉ xem")]]} onChange={(a) => setAccess(a as Access)} /></Row>
          <Row label={tr("Mật khẩu")} hint={fixed ? tr("Để trống thì giữ mật khẩu cũ. FrameLab không lưu mật khẩu nên không hiện lại được.") : tr("Từ 10 ký tự. Hãy ghi lại: FrameLab không lưu mật khẩu nên không hiện lại được.")}>
            <input type="text" className="mono" autoComplete="off" spellCheck={false} aria-label={tr("Đặt mật khẩu")} value={password} onChange={(e) => setPassword(e.target.value)} />
          </Row>
          <div className="line">
            <button type="button" onClick={() => setPassword(randomPassword())}>{tr("Tạo mật khẩu ngẫu nhiên")}</button>
            <button type="button" className={tone("primary", busy)} disabled={busy || !chosen.length || (!fixed && !password.trim())} onClick={save}>{fixed ? tr("Lưu mã cố định") : tr("Bật mã cố định")}</button>
            <button type="button" disabled={busy} onClick={() => setEditing(false)}>{tr("Thôi")}</button>
          </div>
        </>
      ) : !fixed ? (
        <button type="button" onClick={edit}>{tr("Đặt mã cố định…")}</button>
      ) : (
        <>
          {Object.keys(fixed).length > 0 && <p>{tr("Đang bật: {0}", rightsText(fixed))}</p>}
          {!!changed?.length && <p className="errors">{tr("Thiết bị đã đổi từ lúc đặt mã nên không dùng được: {0}. Bấm Đổi… rồi Lưu mã cố định nếu vẫn muốn chia sẻ.", changed.join(", "))}</p>}
          {code ? <textarea className="mono" rows={4} readOnly aria-label={tr("Mã cố định")} value={code} onFocus={(e) => e.target.select()} /> : <p className="note">{tr("Đang tạo…")}</p>}
          <div className="line">
            <button type="button" className={copied ? "go soft" : ""} disabled={!code} onClick={async () => { await navigator.clipboard.writeText(code); setCopied(true); }}>{copied ? tr("Đã sao chép") : tr("Sao chép mã cố định")}</button>
            <button type="button" onClick={edit}>{tr("Đổi…")}</button>
            <button type="button" className="danger" onClick={() => call("clear_fixed_code")}>{tr("Tắt mã cố định")}</button>
          </div>
          <p className="note">{tr("Mật khẩu không nằm trong mã. Gửi nó qua một kênh khác. Tắt mã hoặc đổi mật khẩu không ngắt những máy đã vào; muốn ngắt thì bấm Thu hồi.")}</p>
        </>
      )}
    </Part>
  );
}

/** Để máy khác dùng được mà không cần ai mở FrameLab bằng tay. */
function AlwaysOn() {
  const remote = useStore((s) => s.remote);
  const autostart = useStore((s) => s.autostart);
  return (
    <Part title={tr("Luôn sẵn sàng")}>
      <Check checked={!!remote?.auto} onChange={async (on) => { await call("set_auto_share", { on }); await loadRemote(); }}>{tr("Tự chia sẻ lại khi mở FrameLab")}</Check>
      <Check checked={!!autostart} onChange={(on) => setAutostart(on)}>{tr("Mở FrameLab khi đăng nhập Windows")}</Check>
      <p className="note">{tr("Bật cả hai thì các máy đã được tin dùng được thiết bị sau khi máy này khởi động và có người đăng nhập Windows. Máy đang ngủ thì không dùng được.")}</p>
    </Part>
  );
}

function ShareRunning() {
  const s = useStore((s) => s.share)!;
  const [exposed, setExposed] = useState<UsbInfo["exposed"]>(null);
  const usb = s.devices.some((d) => d.usb);
  const check = useCallback(async () => setExposed((await call<UsbInfo>("usb_devices"))?.exposed ?? null), []);
  useEffect(() => void (usb && check()), [usb, check]);
  return (
    <>
      <dl className="facts">
        <div><dt>{tr("Tên máy này")}</dt><dd>{s.name}</dd></div>
        <div><dt>Relay</dt><dd>{s.relayConnected === null ? tr("Không dùng") : s.relayConnected ? tr("đã kết nối") : tr("chưa kết nối")}</dd></div>
        {s.devices.map((d) => (
          <div key={d.name}><dt>{d.name}</dt><dd>{!d.users.length ? tr("chưa ai dùng") : <>
            {d.usb ? tr("{0} đang giữ", d.users[0]) + (d.asking.length ? `; ${tr("đang xin: {0}", d.asking.join(", "))}` : "") : d.open ? "" : tr("chưa mở được thiết bị.") + " "}{d.usb ? "" : d.controller ? tr("{0} đang điều khiển", d.controller) : tr("chưa ai điều khiển")}{d.users.length > 1 && `; ${tr("đang dùng: {0}", d.users.join(", "))}`}
          </>}</dd></div>
        ))}
      </dl>
      {usb && <UsbExposed exposed={exposed} onFixed={check} />}
    </>
  );
}

function Trusted() {
  const s = useStore((s) => s.share)!;
  const revoke = async (id: string) => {
    const had = !!s.fixed;
    if ((await call("revoke_machine", { id })) !== undefined && had) toast("info", tr("Đã thu hồi và tắt mã cố định, vì máy đó có thể biết mật khẩu. Các máy khác vẫn dùng được; đặt mật khẩu mới nếu cần mời thêm."), 15000);
  };
  return (
    <Part title={tr("Máy được tin")}>
      {!s.trusted.length && <p className="note">{tr("Chưa có. Máy khác vào danh sách này sau khi bạn cho phép, hoặc khi vào bằng mã cố định.")}</p>}
      <ul className="cards">
        {s.trusted.map((t) => (
          <li className="card" key={t.id}>
            <div className="line">
              <strong>{t.name}</strong><span className="note mono">{t.id.slice(0, 10)}</span>{t.fixed && <span className="note">{tr("vào bằng mã cố định")}</span>}<span className="spring" />
              <button type="button" className="danger" onClick={() => revoke(t.id)}>{tr("Thu hồi")}</button>
            </div>
            <span>{rightsText(t.devices)}</span>
            <span className="note">{tr("từ {0}", new Date(t.added * 1000).toLocaleString(language() === "zh" ? "zh-CN" : language()))}</span>
          </li>
        ))}
      </ul>
    </Part>
  );
}

const parseShare = (text: string): ShareConfig => {
  try {
    return { name: "", relay: "public", devices: [], usb: [], ...JSON.parse(text) };
  } catch {
    return { name: "", relay: "public", devices: [], usb: [] };
  }
};

export function Remote() {
  const remote = useStore((s) => s.remote);
  const error = useStore((s) => s.remoteError);
  const share = useStore((s) => s.share);
  const [config, setConfig] = useState<ShareConfig | null>(keptShare);
  const [busy, setBusy] = useState(false);
  useEffect(() => void loadRemote(), []);
  useEffect(() => {
    if (remote && !config) setConfig(parseShare(remote.share));
  }, [remote, config]);
  const put = (c: Partial<ShareConfig>) => setConfig((keptShare = { ...config!, ...c }));
  const toggle = async () => {
    setBusy(true);
    // Gửi bản mới nhất nếu thiết bị đó đã được sửa sau khi chọn.
    const latest = (d: Share) => { const now = get().project.devices?.find((x) => x.name === d.definition?.name); return now ? { ...d, definition: snapshot(now) } : d; };
    if (!share && config!.usb.length && (await call("allow_usb", { instances: config!.usb.map((u) => u.instance) })) === undefined) return setBusy(false);
    const stopped = !!share;
    const done = await (share ? call("stop_share") : call("start_share", { config: JSON.stringify({ ...config!, devices: config!.devices.map(latest) }, null, 2) }));
    if (stopped && done !== undefined && config!.usb.length) {
      const now = await call<UsbInfo>("usb_devices");
      if (now?.devices.some((d) => d.bound && config!.usb.some((u) => u.instance === d.instance))) toast("info", tr("Đã dừng chia sẻ, nhưng usbipd-win vẫn giữ quyền dùng thiết bị USB. Không dùng nữa thì bấm “Trả hẳn về Windows”."), 15000);
    }
    setBusy(false);
  };
  if (error) return <div className="page"><p className="errors">{tr("Chưa dùng được kết nối từ xa: {0}", error)}</p></div>;
  if (!remote || !config) return <div className="page" />;
  return (
    <div className="page columns two">
      <section>
        <h2 className="feature"><Icon name="use" />{tr("Dùng thiết bị ở máy khác")}</h2>
        <p className="note">{tr("Người ở máy có thiết bị bật chia sẻ rồi gửi cho bạn mã mời hoặc ảnh mã QR. Kết nối được mã hoá giữa hai máy.")}</p>
        <Part title={tr("Nhập mã mời")}><Pairing /></Part>
        {remote.machines.length > 0 && <Part title={tr("Máy đã ghép nối")}><ul className="cards">{remote.machines.map((m) => <MachineCard key={m.id} machine={m} />)}</ul></Part>}
        <Part title={tr("Kết nối")}>
          <Check checked={remote.relayOnly} onChange={async (on) => { await call("set_relay_only", { on }); await loadRemote(); }}>{tr("Luôn đi qua relay (để kiểm tra khi không đi trực tiếp được)")}</Check>
          <p className="note">{tr("Khoá của máy này: {0}", remote.key)}</p>
        </Part>
      </section>
      <section>
        <h2 className="feature"><Icon name="share" />{tr("Chia sẻ thiết bị ở máy này")}</h2>
        <p className="note">{tr("Máy khác dùng được thiết bị cắm ở đây, sau khi có mã mời và được bạn cho phép.")}</p>
        <Requests />
        {share ? <ShareRunning /> : <ShareSetup config={config} put={put} />}
        <button type="button" className={tone(share ? "halt" : "go", busy)} disabled={busy || (!share && !config.devices.length && !config.usb.length)} onClick={toggle}>{share ? (busy ? tr("Đang dừng…") : tr("Dừng chia sẻ")) : busy ? tr("Đang mở…") : tr("Bắt đầu chia sẻ")}</button>
        <AlwaysOn />
        {share && <Invite devices={share.devices.map((d) => d.name)} />}
        {share && <FixedCode devices={share.devices.map((d) => d.name)} />}
        {share && <Trusted />}
      </section>
    </div>
  );
}
