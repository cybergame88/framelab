import { languages, tr, type Lang, type Theme } from "./i18n";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";
import { Connection, RecordForm, TransportForm } from "./Connection";
import { Control } from "./Control";
import { About } from "./About";
import { Flow } from "./Flow";
import { Help, helpHere } from "./Help";
import { LogPanel } from "./LogPanel";
import { Messages } from "./Messages";
import { newDevice, type Extra } from "./model";
import { Plugins } from "./Plugins";
import { Ports } from "./Ports";
import { Remote } from "./Remote";
import { Replay } from "./Replay";
import {
  addBridge, addDevice, call, edit, openHelp, editBridge, editDevice, get, guard, isDirty, newProject, openProject, redo, restartItem, quit, saveProject, set, setAutostart, setLanguage, setTheme, setTray, startAll, startItem, stopAll, stopItem, undo, useStore,
  type BridgeStatus, type RemoteStatus, type Tab, type View,
} from "./store";
import { Topology } from "./Topology";
import { Check, Errors, Icon, IconButton, Name, Row, Select, tone } from "./ui";

const names = () => [...(get().project.devices ?? []), ...(get().project.bridges ?? [])].map((i) => i.name);
function AddMenu() {
  const [open, setOpen] = useState(false);
  const here = useStore((s) => s.view.page === "plugins");
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: globalThis.Event) => { if (!(e instanceof KeyboardEvent ? e.key !== "Escape" : box.current?.contains(e.target as Node))) setOpen(false); };
    window.addEventListener("pointerdown", close);
    window.addEventListener("keydown", close);
    return () => { window.removeEventListener("pointerdown", close); window.removeEventListener("keydown", close); };
  }, [open]);
  const pick = (f: () => void) => () => { setOpen(false); f(); };
  return (
    <div className="addmenu" ref={box}>
      <button type="button" className={here ? "add current" : "add"} aria-expanded={open} onClick={() => setOpen(!open)}><Icon name="plus" /> {tr("Thêm thiết bị")}</button>
      {open && (
        <div className="menu">
          <button type="button" onClick={pick(() => addDevice((port) => newDevice(tr("Thiết bị"), port)))}><b>{tr("Thiết bị trống")}</b><span>{tr("Tự khai báo từ đầu")}</span></button>
          <button type="button" onClick={pick(() => addBridge(tr("Cầu nối"), { type: "tcpClient", connect: "192.168.1.50:4001" }))}><b>{tr("Cầu nối")}</b><span>{tr("Nghe lén hoặc nối hai cổng")}</span></button>
          <hr />
          <button type="button" onClick={pick(() => set({ view: { page: "plugins" } }))}><b>Plugins…</b><span>{tr("Thiết bị làm sẵn, theo hãng")}</span></button>
        </div>
      )}
    </div>
  );
}

function RunButtons({ kind, index }: { kind: "device" | "bridge"; index: number }) {
  const item = useStore((s) => (kind === "device" ? s.project.devices : s.project.bridges)?.[index]);
  const running = useStore((s) => !!item && !!s.running[item.name]);
  const busy = useStore((s) => !!item && !!s.busy[item.name]);
  const changed = useStore((s) => !!item && !!s.running[item.name] && !!s.started[item.name] && s.started[item.name] !== JSON.stringify(item));
  if (!item) return null;
  return (
    <>
      {changed && <><span className="changed">{tr("Đã sửa, bản đang chạy chưa đổi")}</span><button type="button" className="warn" disabled={busy} onClick={() => restartItem(kind, item)}>{tr("Chạy lại")}</button></>}
      {running ? <button type="button" className={tone("halt", busy)} disabled={busy} onClick={() => stopItem(item.name)}><Icon name="stop" /> {busy ? tr("Đang dừng…") : tr("Dừng")}</button>
        : <button type="button" className={tone("go", busy)} disabled={busy} onClick={() => startItem(kind, item)}><Icon name="play" /> {busy ? tr("Đang mở…") : tr("Chạy")}</button>}
    </>
  );
}

const tabs = (): [Tab, string][] => [["connection", tr("Kết nối")], ["messages", tr("Bản tin và biến")], ["flow", tr("Luồng")], ["control", tr("Điều khiển")]];
function DevicePage({ index, tab }: { index: number; tab: Tab }) {
  const device = useStore((s) => s.project.devices![index]);
  const running = useStore((s) => !!s.running[device.name] || !!s.busy[device.name]);
  return (
    <>
      <header className="pagehead">
        <span title={running ? tr("Dừng thiết bị để đổi tên") : undefined}>
          <Name className="title" label={tr("Tên thiết bị")} value={device.name} taken={names()} disabled={running} onChange={(to) => editDevice(index, (d) => void (d.name = to))} />
        </span>
        <div className="tabs" role="tablist">
          {tabs().map(([t, l]) => <button key={t} type="button" role="tab" aria-selected={t === tab} onClick={() => set({ view: { page: "device", index, tab: t } })}>{l}</button>)}
        </div>
        <span className="spring" />
        <RunButtons kind="device" index={index} />
        <IconButton icon="remove" label={tr("Xoá thiết bị")} disabled={running} onClick={() => { edit((p) => void p.devices!.splice(index, 1)); set({ view: { page: "topology" } }); }} />
      </header>
      {tab === "connection" && <Connection key={index} index={index} device={device} />}
      {tab === "messages" && <Messages key={index} index={index} device={device} />}
      {tab === "flow" && <Flow key={index} index={index} device={device} />}
      {tab === "control" && <Control key={index} device={device} />}
    </>
  );
}

function RemoteFacts({ name, side, remote: r }: { name: string; side: number; remote: RemoteStatus }) {
  const give = (ask: boolean) => call("remote_control", { name, side, ask });
  return (
    <>
      <dl className="facts">
        <div><dt>{tr("Đường đi")}</dt><dd>{r.direct === null ? "…" : r.direct ? tr("trực tiếp") : tr("qua relay")}{r.latencyMs !== null && `, ${r.latencyMs.toFixed(r.latencyMs < 10 ? 1 : 0)} ms`}</dd></div>
        <div><dt>{tr("Thiết bị thật")}</dt><dd>{r.open ? tr("đang mở") : tr("máy kia chưa mở được")}</dd></div>
        <div><dt>{tr("Điều khiển")}</dt><dd>{r.control ? tr("máy này") : r.controller ? tr("{0}, máy này chỉ xem", r.controller) : tr("chưa ai, máy này chỉ xem")}</dd></div>
        {r.asking.length > 0 && <div><dt>{tr("Đang xin quyền")}</dt><dd>{r.asking.join(", ")}</dd></div>}
      </dl>
      {r.slow && <p className="errors">{r.direct === false ? tr("Đường mạng quá chậm vì đi qua relay. Hãy tăng thời gian chờ của phần mềm, hoặc để hai máy cùng mạng hay cùng VPN.") : tr("Đường mạng quá chậm. Hãy tăng thời gian chờ của phần mềm, và kiểm tra Wi-Fi, VPN ở cả hai máy.")}</p>}
      {r.control ? <button type="button" className={r.asking.length ? "warn" : ""} onClick={() => give(false)}>{r.asking.length ? tr("Giao quyền cho {0}", r.asking[0]) : tr("Thôi điều khiển")}</button>
        : r.allowed && <button type="button" className="primary" onClick={() => give(true)}>{r.controller ? tr("Xin quyền điều khiển") : tr("Điều khiển")}</button>}
    </>
  );
}

type End = BridgeStatus["sides"][number];
function EndStatus({ bridge, side, status: s, view }: { bridge: string; side: number; status?: End; view?: boolean }) {
  if (!s) return null;
  return (
    <>
      <dl className="facts">
        <div><dt>{tr("Địa chỉ")}</dt><dd className="mono">{s.address}</dd></div>
        <div><dt>{tr("Kết nối")}</dt><dd>{!s.plugged ? tr("đã rút") : s.waiting ? tr("đóng, chờ máy ở xa") : s.connections.join(", ") || tr("chưa có")}</dd></div>
        <div><dt>{tr("Đã nhận từ đầu này")}</dt><dd>{tr("{0} byte", s.bytes)}</dd></div>
        {s.lost > 0 && <div><dt>{tr("Bị mất")}</dt><dd>{view ? tr("{0} byte, vì đầu này chỉ được xem", s.lost) : tr("{0} byte, vì đầu kia chưa kết nối", s.lost)}</dd></div>}
        {s.missed > 0 && <div><dt>{tr("Không nhận được")}</dt><dd>{tr("{0} byte, vì phần mềm đọc quá chậm", s.missed)}</dd></div>}
      </dl>
      {s.remote?.connected && <RemoteFacts name={bridge} side={side} remote={s.remote} />}
      <button type="button" className={s.plugged ? "" : "warn"} onClick={() => call("set_plugged", { name: bridge, side, plugged: !s.plugged })}>{s.plugged ? tr("Rút đầu này") : tr("Cắm lại đầu này")}</button>
    </>
  );
}

function BridgePage({ index }: { index: number }) {
  const bridge = useStore((s) => s.project.bridges![index]);
  const extra = bridge.extra ?? [];
  const status = useStore((s) => s.running[bridge.name]) as BridgeStatus | undefined;
  const running = useStore((s) => !!s.running[bridge.name] || !!s.busy[bridge.name]);
  return (
    <>
      <header className="pagehead">
        <Name className="title" label={tr("Tên cầu nối")} value={bridge.name} taken={names()} disabled={running} onChange={(to) => editBridge(index, (b) => void (b.name = to))} />
        <span className="spring" />
        <RunButtons kind="bridge" index={index} />
        <IconButton icon="remove" label={tr("Xoá cầu nối")} disabled={running} onClick={() => { edit((p) => void p.bridges!.splice(index, 1)); set({ view: { page: "topology" } }); }} />
      </header>
      <div className="page columns">
        {(["a", "b"] as const).map((side, k) => (
          <section key={side}>
            <h2>{side === "a" ? tr("Đầu a (phía phần mềm)") : tr("Đầu b (phía thiết bị)")}</h2>
            <TransportForm value={bridge[side]} onChange={(t, key) => editBridge(index, (b) => void (b[side] = t), key && `${side}.${key}`)} />
            <Errors item={bridge.name} prefix={`${side}:`} />
            <EndStatus bridge={bridge.name} side={k} status={status?.sides[k]} />
          </section>
        ))}
        {extra.map((x, i) => {
          const put = (change: Partial<Extra>, key = "") => editBridge(index, (b) => void Object.assign(b.extra![i], change), key && `x${i}.${key}`);
          return (
            <section key={i}>
              <div className="line">
                <h2>{tr("Phần mềm dùng chung")}</h2><span className="spring" />
                <IconButton icon="remove" label={tr("Bỏ {0}", x.name)} disabled={running} onClick={() => editBridge(index, (b) => { b.extra!.splice(i, 1); if (!b.extra!.length) delete b.extra; })} />
              </div>
              <Row label={tr("Tên")}><Name label={tr("Tên phần mềm dùng chung")} value={x.name} taken={["a", "b", ...extra.map((e) => e.name)]} disabled={running} onChange={(name) => put({ name })} /></Row>
              <Check checked={!!x.view} onChange={(v) => put({ view: v || undefined })}>{tr("Chỉ xem, không gửi được cho thiết bị")}</Check>
              <TransportForm near value={x.transport} onChange={(transport, key) => put({ transport }, key)} />
              <Errors item={bridge.name} prefix={`extra[${i}]`} />
              <EndStatus bridge={bridge.name} side={i + 2} view={x.view} status={status?.sides[i + 2]} />
            </section>
          );
        })}
        <section>
          <h2>{tr("Dùng chung thiết bị")}</h2>
          <p className="note">{tr("Thêm đầu nối để phần mềm khác cùng dùng thiết bị ở đầu b. Mọi phần mềm nhận đủ dữ liệu của thiết bị; baud, DTR và RTS theo phần mềm ở đầu a.")}</p>
          <button type="button" onClick={() => {
            let n = 2;
            while (extra.some((x) => x.name === tr("Phần mềm {0}", n))) n++;
            editBridge(index, (b) => void (b.extra = [...(b.extra ?? []), { name: tr("Phần mềm {0}", n), transport: { type: "serial", port: "virtual" } }]));
          }}><Icon name="plus" /> {tr("Thêm phần mềm dùng chung")}</button>
        </section>
        <section><h2>{tr("Ghi lại")}</h2><RecordForm value={bridge.record} onChange={(v) => editBridge(index, (b) => void (b.record = v), "record")} /><Errors item={bridge.name} prefix="record" /></section>
      </div>
    </>
  );
}

function Problems() {
  const errors = useStore((s) => s.errors);
  const devices = useStore((s) => s.project.devices);
  const bridges = useStore((s) => s.project.bridges);
  const [open, setOpen] = useState(false);
  if (!errors.length) return devices?.length || bridges?.length ? <span className="ok">{tr("Cấu hình hợp lệ")}</span> : null;
  const go = (e: string) => {
    const at = (list?: { name: string }[]) => (list ?? []).findIndex((x) => e.startsWith(`${x.name} > `) || e.startsWith(`${x.name}: `));
    const rest = e.slice(e.indexOf(" > ") + 3);
    const [d, b] = [at(devices), at(bridges)];
    if (d >= 0) set({ view: { page: "device", index: d, tab: rest.startsWith("flow") ? "flow" : /^(messages|variables|sessionVariables)/.test(rest) ? "messages" : "connection" } });
    else if (b >= 0) set({ view: { page: "bridge", index: b } });
    setOpen(false);
  };
  return (
    <div className="problems">
      <button type="button" className="danger" aria-expanded={open} onClick={() => setOpen(!open)}>{tr("{0} chỗ cần sửa", errors.length)}</button>
      {open && <div className="menu">{errors.map((e) => <button key={e} type="button" onClick={() => go(e)}>{e}</button>)}</div>}
    </div>
  );
}

function Guard() {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  const done = (next: boolean) => {
    const f = guard.ask;
    guard.ask = null;
    set({ closing: false });
    if (next) f?.();
  };
  return (
    <dialog ref={dialog} onCancel={(e) => { e.preventDefault(); done(false); }}>
      <h2>{tr("Lưu thay đổi trước khi tiếp tục?")}</h2>
      <p>{tr("Những gì bạn sửa từ lần lưu trước sẽ mất nếu không lưu.")}</p>
      <div className="line">
        <button type="button" className="primary" onClick={async () => (await saveProject()) && done(true)}>{tr("Lưu")}</button>
        <button type="button" className="danger" onClick={() => done(true)}>{tr("Không lưu")}</button>
        <button type="button" onClick={() => done(false)}>{tr("Ở lại")}</button>
      </div>
    </dialog>
  );
}

function RecordAsk({ path, answer }: { path: string; answer: (yes: boolean) => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog ref={dialog} onCancel={(e) => { e.preventDefault(); answer(false); }}>
      <h2>{tr("Ghi lưu lượng ra ngoài thư mục project?")}</h2>
      <p>{tr("Project này ghi vào file dưới đây. Nếu project do người khác gửi và bạn không chọn file này, đừng cho phép.")}</p>
      <p className="mono owned">{path}</p>
      <div className="line">
        <button type="button" className="warn" onClick={() => answer(true)}>{tr("Cho ghi vào file này")}</button>
        <button type="button" onClick={() => answer(false)}>{tr("Không chạy")}</button>
      </div>
    </dialog>
  );
}

function SideItem({ kind, index, name, view }: { kind: "device" | "bridge"; index: number; name: string; view: View }) {
  const status = useStore((s) => s.running[name]);
  const busy = useStore((s) => !!s.busy[name]);
  const bad = useStore((s) => s.errors.some((e) => e.startsWith(`${name} > `) || e.startsWith(`${name}: `)));
  const current = view.page === kind && view.index === index;
  const lamp = busy ? "busy" : !status ? "off" : status.kind === "device" && status.fault ? "fault" : "run";
  const says = { busy: tr("đang xử lý"), off: tr("chưa chạy"), fault: tr("đang tạo lỗi"), run: tr("đang chạy") }[lamp];
  return (
    <button type="button" className={current ? "current" : ""} aria-current={current} onClick={() => set({ view: kind === "device" ? { page: "device", index, tab: view.page === "device" ? view.tab : "connection" } : { page: "bridge", index } })}>
      <span className={`lamp ${lamp}`} role="img" aria-label={says} title={says} /><span className="name">{name}</span>{bad && <span className="badmark" title={tr("Có chỗ cần sửa")}>{tr("cần sửa")}</span>}
    </button>
  );
}

export function App() {
  const s = useStore((s) => s);
  const { view, project } = s;
  const dirty = isDirty(s);
  const anyRunning = Object.keys(s.running).length > 0;
  const allRunning = [...(project.devices ?? []), ...(project.bridges ?? [])].every((i) => s.running[i.name] || s.busy[i.name]);
  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      if (e.key === "F1") {
        e.preventDefault();
        if (!get().closing && !get().recording) helpHere();
        return;
      }
      if (!e.ctrlKey || e.altKey) return;
      const k = e.key.toLowerCase();
      const run = k === "s" ? () => { (document.activeElement as HTMLElement)?.blur(); saveProject(e.shiftKey); } : k === "o" ? openProject : k === "n" ? newProject : k === "y" || (k === "z" && e.shiftKey) ? redo : k === "z" ? undo : null;
      if (!run || get().closing || get().recording) return;
      e.preventDefault();
      run();
    };
    window.addEventListener("keydown", keys);
    const w = getCurrentWindow();
    const off = w.onCloseRequested((e) => {
      if (!get().tray && !isDirty(get())) return;
      e.preventDefault();
      void (get().tray ? call("hide_window") : quit());
    });
    return () => { window.removeEventListener("keydown", keys); off.then((f) => f()); };
  }, []);
  return (
    <div className="app">
      <header className="top">
        <strong className="brand">FrameLab</strong>
        <button type="button" onClick={newProject}>{tr("Mới")}</button>
        <button type="button" onClick={openProject}>{tr("Mở")}</button>
        <button type="button" className={dirty ? "warn soft" : ""} onClick={() => saveProject()}>{dirty ? tr("Lưu*") : tr("Lưu")}</button>
        <button type="button" onClick={() => saveProject(true)}>{tr("Lưu thành…")}</button>
        <IconButton icon="undo" label={tr("Hoàn tác (Ctrl+Z)")} disabled={!s.past.length} onClick={undo} />
        <IconButton icon="redo" label={tr("Làm lại (Ctrl+Y)")} disabled={!s.future.length} onClick={redo} />
        <span className="path" title={s.path ?? ""}>{s.path ? s.path.split(/[\\/]/).at(-1) : tr("chưa lưu")}</span>
        <span className="spring" />
        <Problems />
        <button type="button" className="go soft" disabled={allRunning} onClick={startAll}><Icon name="play" /> {tr("Chạy tất cả")}</button>
        <button type="button" className="halt soft" disabled={!anyRunning} onClick={stopAll}><Icon name="stop" /> {tr("Dừng tất cả")}</button>
        <IconButton icon="help" label={tr("Hướng dẫn cho trang này (F1)")} disabled={view.page === "help"} onClick={helpHere} />
      </header>
      <nav className="side" aria-label="Project">
        <button type="button" className={view.page === "topology" ? "current" : ""} onClick={() => set({ view: { page: "topology" } })}>{tr("Sơ đồ")}</button>
        <button type="button" className={view.page === "replay" ? "current" : ""} onClick={() => set({ view: { page: "replay" } })}>{tr("Phát lại")}{s.replay && <span className="lamp run" />}</button>
        <button type="button" className={view.page === "remote" ? "current" : ""} onClick={() => set({ view: { page: "remote" } })}>{tr("Từ xa")}{s.share && <span className="lamp run" title={tr("đang chia sẻ")} />}{!!s.share?.pending.length && <span className="badmark">{tr("{0} yêu cầu", s.share.pending.length)}</span>}</button>
        <button type="button" className={view.page === "ports" ? "current" : ""} onClick={() => set({ view: { page: "ports" } })}>{tr("Cổng ảo")}</button>
        <hr />
        {(project.devices ?? []).map((d, i) => <SideItem key={`d${i}`} kind="device" index={i} name={d.name} view={view} />)}
        {!!project.devices?.length && !!project.bridges?.length && <hr />}
        {(project.bridges ?? []).map((b, i) => <SideItem key={`b${i}`} kind="bridge" index={i} name={b.name} view={view} />)}
        <AddMenu />
        <div className="prefs">
          {s.update.release && <button type="button" className="go soft" onClick={() => set({ view: { page: "about" } })}>{tr("Có bản {0}", s.update.release.version)}</button>}
          <div className="helpnav">
            <button type="button" className={view.page === "help" ? "current" : ""} onClick={() => view.page !== "help" && openHelp("start")}>{tr("Hướng dẫn")}</button>
            <button type="button" className={view.page === "about" ? "current" : ""} onClick={() => set({ view: { page: "about" } })}>{tr("Thông tin")}</button>
          </div>
          <Select label={tr("Ngôn ngữ")} value={s.lang} options={languages} onChange={(l) => setLanguage(l as Lang)} />
          <Select label={tr("Nền")} value={s.theme} options={[["system", tr("Nền theo hệ thống")], ["light", tr("Nền sáng")], ["dark", tr("Nền tối")]]} onChange={(t) => setTheme(t as Theme)} />
          <Check checked={s.tray} onChange={setTray}>{tr("Đóng cửa sổ thì chạy tiếp ở khay")}</Check>
          <Check checked={!!s.autostart} onChange={(on) => setAutostart(on)}>{tr("Mở FrameLab khi đăng nhập Windows")}</Check>
          <span title={s.path ? undefined : tr("Lưu project trước")}><Check checked={!!s.path && s.autostart?.project === s.path} disabled={!s.path} onChange={(on) => setAutostart(true, on ? s.path : null)}>{tr("Chạy project này khi mở máy")}</Check></span>
        </div>
      </nav>
      <main>
        {view.page === "topology" && <Topology />}
        {view.page === "replay" && <Replay />}
        {view.page === "remote" && <Remote />}
        {view.page === "ports" && <Ports />}
        {view.page === "plugins" && <Plugins />}
        {view.page === "help" && <Help topic={view.topic} at={view.at} />}
        {view.page === "about" && <About />}
        {view.page === "bridge" && <BridgePage index={view.index} />}
        {view.page === "device" && <DevicePage index={view.index} tab={view.tab} />}
      </main>
      <LogPanel />
      {s.toast && <div className={`toast ${s.toast.kind}`} role={s.toast.kind === "error" ? "alert" : "status"}><Icon name={s.toast.kind} /><span>{s.toast.text}</span><IconButton icon="remove" label={tr("Đóng thông báo")} onClick={() => set({ toast: null })} /></div>}
      {s.closing && <Guard />}
      {s.recording && <RecordAsk key={s.recording.path} {...s.recording} />}
    </div>
  );
}
