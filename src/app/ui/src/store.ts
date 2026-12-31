import { applyLanguage, language, tr, type Lang, type Theme } from "./i18n";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useSyncExternalStore } from "react";
import { newDevice, uniqueName, type Bridge, type Device, type Project, type Transport } from "./model";

export type Fault = { type: string; ms?: number; gapMs?: number };
export type DeviceStatus = {
  kind: "device"; name: string; address: string; connections: number; states: [string, string][]; variables: [string, string][];
  fault: [Fault, number | null] | null; received: number; sent: number; plugged: boolean;
};
export type BridgeStatus = {
  kind: "bridge"; name: string;
  /** a, b, rồi các phần mềm dùng chung. */
  sides: { name: string; address: string; missed: number; connections: string[]; bytes: number; lost: number; plugged: boolean; waiting: boolean; remote: RemoteStatus | null }[];
};
export type Access = "view" | "control";
export type Rights = Record<string, Access>;
/** Tình trạng một đầu cầu nối tới máy khác. */
export type RemoteStatus = {
  machine: string; device: string; connected: boolean; open: boolean; direct: boolean | null; latencyMs: number | null; slow: boolean;
  allowed: boolean; control: boolean; controller: string | null; asking: string[];
};
/** Cấu hình của thiết bị ở máy chia sẻ; thiếu mục nào thì là mặc định 8N1, thiếu hết là máy kia dùng bản cũ. */
export type Setup = { baud?: number; dataBits?: number; parity?: "none" | "odd" | "even"; stopBits?: number; usbId?: string; tcpPort?: number; simulated?: boolean; usb?: boolean };
export type Machine = { id: string; name: string; relay: string; devices: Rights; setups: Record<string, Setup> };
export type RemoteInfo = { key: string; machines: Machine[]; relayOnly: boolean; share: string; auto: boolean; knownUsb: [machine: string, device: string][] };
/** Loại thiết bị USB phải được đồng ý mới cắm vào máy này. */
export type Risk = "input" | "storage" | "network";
export type ShareStatus = {
  name: string; key: string; relayConnected: boolean | null; invites: number; fixed: Rights | null; fixedChanged: string[];
  devices: { name: string; open: boolean; controller: string | null; users: string[]; asking: string[]; usb: boolean }[];
  pending: { no: number; name: string; key: string; devices: Rights; again: boolean }[];
  trusted: { id: string; name: string; devices: Rights; added: number; fixed: boolean }[];
};
/** Thiết bị USB ở máy khác đang cắm, hoặc đang chờ để cắm, vào Windows của máy này. */
export type UsbStatus = { machine: string; device: string; plugged: boolean; direct: boolean | null; latencyMs: number | null; slow: boolean; problem: string | null; inUse: boolean; asking: string[]; needs: Risk[] };
export type Status = DeviceStatus | BridgeStatus;
export type ReplayStatus = {
  address: string; sent: number; total: number; received: number; firstDifference: number | null; done: boolean;
};
export type LogRow = {
  id: number; t: number; item: string; kind: string; who: string | null; message: string | null; text: string; hex: string | null;
  fired: [string | null, number] | null;
};
export type Port = { name: string; description: string; driver: string; reference: string | null };
export type Tab = "connection" | "messages" | "flow" | "control";
export type View = { page: "topology" } | { page: "replay" } | { page: "remote" } | { page: "ports" } | { page: "plugins" } | { page: "help"; topic: string; at?: number } | { page: "about" } | { page: "bridge"; index: number } | { page: "device"; index: number; tab: Tab };

/** ok: việc đã xong; info: gợi ý; error: có gì đó không làm được. */
export type Toast = { kind: "ok" | "info" | "error"; text: string };

export type Release = { version: string; notes: Record<string, string[]> };
/** `progress`: phần trăm đã tải, null khi không cài. `checked`: đã hỏi và biết chắc kết quả. `ready`: đã thay file, chỉ còn mở lại. */
export type Update = { release: Release | null; checking: boolean; checked: boolean; progress: number | null; ready: boolean; auto: boolean };

export type Autostart = { project: string | null };

type State = {
  project: Project; path: string | null; saved: string; past: Project[]; future: Project[]; view: View; errors: string[];
  running: Record<string, Status>; replay: ReplayStatus | null; busy: Record<string, boolean>;
  /** Cấu hình lúc bấm chạy, để biết đã sửa gì sau đó chưa. */
  started: Record<string, string>;
  /** Byte mỗi giây: [nhận, gửi], với cầu nối là từ mỗi đầu. */
  rates: Record<string, number[]>;
  remote: RemoteInfo | null; remoteError: string | null; share: ShareStatus | null; usb: UsbStatus[];
  ports: Port[]; toast: Toast | null; closing: boolean; lang: Lang; theme: Theme;
  update: Update;
  /** Trang đang làm việc trước khi mở hướng dẫn. */
  back: View | null;
  /** Đóng cửa sổ thì chạy tiếp ở khay. */
  tray: boolean;
  /** Tự mở khi đăng nhập Windows, kèm project được chạy luôn nếu có. */
  autostart: Autostart | null;
  /** Đang hỏi có cho ghi lưu lượng ra ngoài thư mục project không. */
  recording: { path: string; answer: (yes: boolean) => void } | null;
};
const empty: Project = { schemaVersion: 1, devices: [], bridges: [] };
let state: State = {
  project: empty, path: null, saved: JSON.stringify(empty), past: [], future: [], view: { page: "topology" }, errors: [],
  running: {}, replay: null, busy: {}, started: {}, rates: {}, remote: null, remoteError: null, share: null, usb: [], ports: [], toast: null, closing: false, lang: language(), theme: "system", back: null, update: { release: null, checking: false, checked: false, progress: null, ready: false, auto: localStorage.getItem("update") !== "0" }, tray: localStorage.getItem("tray") === "1", autostart: null, recording: null,
};
const listeners = new Set<() => void>();
export const get = () => state;
export function set(change: Partial<State>) {
  state = { ...state, ...change };
  listeners.forEach((l) => l());
}
const subscribe = (l: () => void) => (listeners.add(l), () => void listeners.delete(l));
export const useStore = <T,>(pick: (s: State) => T): T => useSyncExternalStore(subscribe, () => pick(state));

// --- Sửa project ---

let lastKey = "";
let lastEdit = 0;
/** `key`: các lần sửa liền nhau cùng key (gõ chữ) gộp thành một bước hoàn tác. */
export function edit(change: (p: Project) => void, key = "") {
  const next = structuredClone(state.project);
  change(next);
  const now = Date.now();
  const merge = key !== "" && key === lastKey && now - lastEdit < 1200 && state.past.length > 0;
  [lastKey, lastEdit] = [key, now];
  set({ project: next, past: merge ? state.past : [...state.past.slice(-199), state.project], future: [] });
  recheck();
}
export const editDevice = (i: number, change: (d: Device) => void, key = "") => edit((p) => change(p.devices![i]), key && `${i}:${key}`);
export const editBridge = (i: number, change: (b: Bridge) => void, key = "") => edit((p) => change(p.bridges![i]), key && `b${i}:${key}`);

const names = () => [...(state.project.devices ?? []), ...(state.project.bridges ?? [])].map((i) => i.name);
export function addDevice(make: (port: number) => Device) {
  const used = JSON.stringify(state.project);
  let port = 9100;
  while (used.includes(`:${port}"`)) port++;
  const d = make(port);
  d.name = uniqueName(d.name, names());
  const index = state.project.devices?.length ?? 0;
  edit((p) => void (p.devices = [...(p.devices ?? []), d]));
  set({ view: { page: "device", index, tab: "connection" } });
}
/** Cầu nối tới thiết bị ở máy khác, đầu phần mềm theo cấu hình mà máy đó gửi. Đã có thì mở lại, không tạo thêm. */
export const findRemote = (p: Project, m: Machine, device: string) =>
  (p.bridges ?? []).findIndex((x) => [x.a, x.b].some((t) => t.type === "remote" && t.machine === m.id && t.device === device));
export function openRemote(m: Machine, device: string) {
  const index = findRemote(state.project, m, device);
  if (index >= 0) return set({ view: { page: "bridge", index } });
  addBridge(device, { type: "remote", machine: m.id, device }, softwareEnd(m.setups[device]));
}
/** Đầu nối cho phần mềm, giống thiết bị ở máy kia. */
function softwareEnd({ tcpPort, simulated: _, usb: __, ...line }: Setup = {}): Transport {
  if (!tcpPort) return { type: "serial", port: "virtual", ...line };
  const used = JSON.stringify(state.project);
  let port = tcpPort;
  while (used.includes(`:${port}"`) && port < 65535) port++;
  return { type: "tcpServer", listen: `127.0.0.1:${port}` };
}
export const simulatedName = (device: string) => tr("{0} (giả lập)", device);
/** Lấy phần giả lập mà máy kia gửi kèm, để làm việc khi máy đó tắt. Đã có thì không tạo thêm. */
export async function addSimulated(m: Machine, device: string): Promise<number> {
  const name = simulatedName(device);
  const find = () => (state.project.devices ?? []).findIndex((d) => d.name === name);
  if (find() >= 0) return find();
  const definition = await call<Partial<Device>>("fetch_definition", { machine: m.id, device });
  if (!definition) return -1;
  edit((p) => void (p.devices = [...(p.devices ?? []), { ...newDevice(name, 0), ...definition, name, transport: softwareEnd(m.setups[device]) }]));
  return find();
}
export const setupText = (s?: Setup) =>
  !s ? "" : [s.baud && `${s.baud} ${s.dataBits ?? 8}${{ none: "N", odd: "O", even: "E" }[s.parity ?? "none"]}${s.stopBits ?? 1}`, s.tcpPort && `TCP ${s.tcpPort}`, s.usbId && `USB ${s.usbId}`, s.usb && tr("thiết bị USB")].filter(Boolean).join(", ");

export function addBridge(name: string, b: Transport, a: Transport = { type: "serial", port: "virtual" }) {
  const index = state.project.bridges?.length ?? 0;
  edit((p) => void (p.bridges = [...(p.bridges ?? []), { name: uniqueName(name, names()), a, b }]));
  set({ view: { page: "bridge", index } });
}

function validView(p: Project, v = state.view): View {
  const count = v.page === "device" ? p.devices?.length : v.page === "bridge" ? p.bridges?.length : Infinity;
  return "index" in v && v.index >= (count ?? 0) ? { page: "topology" } : v;
}
/** Mở hướng dẫn và nhớ trang đang làm việc để quay lại. */
export function openHelp(topic: string, at?: number) {
  const reading = state.view.page === "help";
  set({ view: { page: "help", topic, at }, back: reading ? state.back : state.view });
}
export const goBack = () => state.back && set({ view: validView(state.project, state.back), back: null });
export function undo() {
  const project = state.past.at(-1);
  if (!project) return;
  lastKey = "";
  set({ project, past: state.past.slice(0, -1), future: [state.project, ...state.future], view: validView(project) });
  recheck();
}
export function redo() {
  const [project, ...future] = state.future;
  if (!project) return;
  lastKey = "";
  set({ project, past: [...state.past, state.project], future, view: validView(project) });
  recheck();
}
export const isDirty = (s: State) => JSON.stringify(s.project) !== s.saved;

let checkTimer = 0;
export function recheck() {
  clearTimeout(checkTimer);
  checkTimer = window.setTimeout(async () => {
    const p = state.project;
    const blank = !p.devices?.length && !p.bridges?.length;
    const errors = blank ? [] : await invoke<string[]>("check", { text: JSON.stringify(p) });
    if (p === state.project) set({ errors });
  }, 200);
}

// --- Gọi phía Rust ---

let toastTimer = 0;
export function toast(kind: Toast["kind"], text: string, ms = 8000) {
  clearTimeout(toastTimer);
  set({ toast: { kind, text } });
  toastTimer = window.setTimeout(() => set({ toast: null }), ms);
}
/** Gọi lệnh; lỗi được hiện cho người dùng và trả về undefined. */
export async function call<T>(command: string, args?: Record<string, unknown>): Promise<T | undefined> {
  try {
    return await invoke<T>(command, args);
  } catch (e) {
    toast("error", String(e));
  }
}

type Opened = { path: string; text: string; run: boolean };
function load(opened: Opened) {
  let project: Project;
  try {
    project = JSON.parse(opened.text);
  } catch (e) {
    return toast("error", tr("{0} không phải JSON hợp lệ: {1}", opened.path, e));
  }
  if (!project || typeof project !== "object" || Array.isArray(project)) return toast("error", tr("{0} không phải project FrameLab", opened.path));
  // File sai cấu trúc sâu hơn vẫn được Rust báo lỗi kèm vị trí, nhưng phải có khung tối thiểu mới vẽ được.
  if ((project.devices ?? []).some((d) => !d?.flow?.states || !d.transport || !d.framing))
    return void invoke<string[]>("check", { text: opened.text }).then((e) => toast("error", tr("Không mở được {0}:\n{1}", opened.path, e.join("\n"))));
  set({ project, path: opened.path, saved: JSON.stringify(project), past: [], future: [], view: { page: "topology" } });
  recheck();
  if (opened.run) void startAll();
}
/** Chạy tiếp khi không còn thay đổi chưa lưu, hoặc người dùng đồng ý bỏ. */
export const guard: { ask: null | (() => void) } = { ask: null };
function ifSaved(next: () => void) {
  if (!isDirty(state)) return next();
  guard.ask = next;
  set({ closing: true });
}
export const openProject = () =>
  ifSaved(async () => {
    const o = await call<Opened | null>("open_project");
    if (!o) return;
    await stopAll();
    load(o);
  });
/** Đóng hẳn, hỏi lưu nếu cần. */
export async function quit() {
  if (isDirty(state)) await call("show_window");
  ifSaved(() => void getCurrentWindow().destroy());
}
export const newProject = () =>
  ifSaved(async () => {
    await stopAll();
    await call("new_project");
    set({ project: empty, path: null, saved: JSON.stringify(empty), past: [], future: [], view: { page: "topology" }, errors: [] });
  });
export async function saveProject(saveAs = false): Promise<boolean> {
  const project = state.project;
  const path = await call<string | null>("save_project", { text: JSON.stringify(project, null, 2) + "\n", saveAs });
  if (path) set({ path, saved: JSON.stringify(project) });
  return !!path;
}

const busy = (name: string, on: boolean) => set({ busy: { ...state.busy, [name]: on } });
let recordAsked: Promise<unknown> = Promise.resolve();
/** Project có thể do người khác gửi: file ghi nằm ngoài thư mục của nó thì hỏi một lần. Hỏi lần lượt khi chạy nhiều thứ. */
function mayRecord(record: string): Promise<boolean> {
  const next = recordAsked.then(async () => {
    const path = await call<string | null>("record_outside", { record });
    if (!path) return path !== undefined;
    await call("show_window");
    const yes = await new Promise<boolean>((answer) => set({ recording: { path, answer } }));
    set({ recording: null });
    return yes && (await call("allow_record", { path })) !== undefined;
  });
  recordAsked = next;
  return next;
}
export async function startItem(kind: "device" | "bridge", item: Device | Bridge) {
  busy(item.name, true);
  if (item.record && !(await mayRecord(item.record))) return busy(item.name, false);
  set({ started: { ...state.started, [item.name]: JSON.stringify(item) } });
  await call("start_item", { kind, item });
  busy(item.name, false);
}
export async function stopItem(name: string) {
  busy(name, true);
  await call("stop_item", { name });
  busy(name, false);
}
export async function restartItem(kind: "device" | "bridge", item: Device | Bridge) {
  await stopItem(item.name);
  await startItem(kind, item);
}
export const stopAll = () => call("stop_all");
export async function startAll() {
  const { devices = [], bridges = [] } = state.project;
  const idle = (x: { name: string }) => !state.running[x.name] && !state.busy[x.name];
  await Promise.all(devices.filter(idle).map((d) => startItem("device", d)));
  // Cầu nối chạy sau, vì nó có thể nối tới cổng ảo của thiết bị.
  await Promise.all(bridges.filter(idle).map((b) => startItem("bridge", b)));
}
export const control = (name: string, action: object) => call("control", { name, action });
/** Máy đã ghép nối. Chỉ hỏi khi cần, vì lần đầu hỏi sẽ tạo khoá cho máy này. */
export async function loadRemote() {
  try {
    set({ remote: await invoke<RemoteInfo>("remote_info"), remoteError: null });
  } catch (e) {
    set({ remoteError: String(e) });
  }
}
export const getPort = (name: string) => state.ports.find((p) => p.name === name);
export async function refreshPorts() {
  const ports = await call<Port[]>("list_ports");
  if (ports && JSON.stringify(ports) !== JSON.stringify(state.ports)) set({ ports });
}

// --- Ngôn ngữ và nền ---

export async function setLanguage(lang: Lang) {
  applyLanguage(lang);
  await call("set_language", { lang });
  set({ lang });
  recheck();
}
export function setTheme(theme: Theme) {
  localStorage.setItem("theme", theme);
  document.documentElement.dataset.theme = theme;
  set({ theme });
  // Thanh tiêu đề do Windows vẽ, nên phải báo riêng.
  getCurrentWindow().setTheme(theme === "system" ? null : theme).catch(() => {});
}

// --- Bản mới ---

const DAY = 24 * 3600 * 1000;
const putUpdate = (change: Partial<Update>) => set({ update: { ...state.update, ...change } });
/** `quiet`: tự hỏi, nên lỗi mạng không làm phiền người dùng. */
export async function checkUpdate(quiet = false) {
  if (state.update.checking || state.update.progress !== null || state.update.ready) return;
  putUpdate({ checking: true });
  try {
    putUpdate({ release: await invoke<Release | null>("check_update"), checked: true });
    localStorage.setItem("updateAsked", String(Date.now()));
  } catch (e) {
    if (!quiet) toast("error", String(e));
  }
  putUpdate({ checking: false });
}
export async function installUpdate() {
  if (!state.update.ready) {
    putUpdate({ progress: 0 });
    const done = await call<boolean>("install_update");
    putUpdate({ progress: null, ready: !!done, ...(done === false && { release: null }) });
    if (!done) return;
  }
  // Hỏi lưu sau khi tải, vì trong lúc đó vẫn sửa được project.
  ifSaved(async () => {
    await call("reopen");
    void getCurrentWindow().destroy();
  });
}
export function setAutoUpdate(auto: boolean) {
  localStorage.setItem("update", auto ? "1" : "0");
  putUpdate({ auto });
}
async function watchUpdates() {
  const about = await call<{ version: string; packaged: boolean; webview_old: boolean }>("about");
  if (!about) return;
  if (about.webview_old && Date.now() - Number(localStorage.getItem("webviewAsked")) > 7 * DAY) {
    localStorage.setItem("webviewAsked", String(Date.now()));
    toast("info", tr("WebView2 kèm trong gói đã hơn sáu tháng tuổi, thiếu các bản vá bảo mật. Xem cách thay ở trang Thông tin."), 15000);
  }
  const before = localStorage.getItem("version");
  localStorage.setItem("version", about.version);
  if (before && before !== about.version) toast("ok", tr("FrameLab đã được cập nhật lên {0}.", about.version));
  await listen<number>("update", ({ payload }) => state.update.progress !== null && putUpdate({ progress: payload }));
  if (!about.packaged) return;
  const ask = () => state.update.auto && void checkUpdate(true);
  setTimeout(ask, 3000);
  setInterval(() => Date.now() - Number(localStorage.getItem("updateAsked")) > DAY && ask(), DAY / 24);
}

// --- Khay hệ thống ---

export async function setTray(on: boolean) {
  if ((await call("set_tray", { on })) === undefined) return;
  localStorage.setItem("tray", on ? "1" : "0");
  set({ tray: on });
}
/** Mở FrameLab khi đăng nhập Windows, chạy luôn `project` nếu có. Lúc đó cửa sổ ẩn, nên cần có khay. */
export async function setAutostart(on: boolean, project: string | null = null) {
  await call("set_autostart", { on, project });
  set({ autostart: (await call<Autostart | null>("autostart")) ?? null });
  if (on && !state.tray) await setTray(true);
}

// --- Log ---

const LOG_KEEP = 5000;
let log: LogRow[] = [];
let nextId = 1;
const logListeners = new Set<() => void>();
const subscribeLog = (l: () => void) => (logListeners.add(l), () => void logListeners.delete(l));
export const useLog = () => useSyncExternalStore(subscribeLog, () => log);
export const allLog = () => log;
export function clearLog() {
  log = [];
  logListeners.forEach((l) => l());
}
/** Mũi tên chạy gần nhất của từng thiết bị; `id` đổi mỗi lần chạy. */
export type Fired = { state: string | null; index: number; id: number };
let fired: Record<string, Fired[]> = {};
const none: Fired[] = [];
export const useFired = (item: string) => useSyncExternalStore(subscribeLog, () => fired[item] ?? none);

/** Những đường mạng đang quá chậm: tên hiện ra và độ trễ. */
const slowPaths = (items: Status[], usb: UsbStatus[]) =>
  new Map([
    ...items.flatMap((s) => (s.kind === "bridge" ? s.sides.flatMap((x) => (x.remote?.slow ? [x.remote] : [])) : [])).map((r) => [`${r.machine}/${r.device}`, r.latencyMs] as const),
    ...usb.filter((u) => u.slow).map((u) => [u.device, u.latencyMs] as const),
  ]);

export async function connect() {
  const theme = localStorage.getItem("theme");
  setTheme(theme === "light" || theme === "dark" ? theme : "system");
  await setLanguage(language());
  await listen<Omit<LogRow, "id">[]>("log", ({ payload }) => {
    const rows = payload.map((r) => ({ ...r, id: nextId++ }));
    for (const r of rows)
      if (r.fired) fired = { ...fired, [r.item]: [...(fired[r.item] ?? []).slice(-7), { state: r.fired[0], index: r.fired[1], id: r.id }] };
    log = [...log, ...rows.filter((r) => r.kind !== "fired")].slice(-LOG_KEEP);
    logListeners.forEach((l) => l());
  });
  const totals: Record<string, { t: number; v: number[] }[]> = {};
  await listen<{ items: Status[]; replay: ReplayStatus | null; share: ShareStatus | null; usb: UsbStatus[] }>("status", ({ payload }) => {
    const t = performance.now();
    const before = slowPaths(Object.values(state.running), state.usb);
    for (const [place, ms] of slowPaths(payload.items, payload.usb))
      if (!before.has(place)) toast("info", tr("Đường mạng tới {0} quá chậm, trễ {1} ms. Phần mềm có thể báo hết thời gian chờ.", place, Math.round(ms ?? 0)), 15000);
    const running: Record<string, Status> = {};
    const rates: State["rates"] = {};
    for (const s of payload.items) {
      running[s.name] = s;
      const v = s.kind === "device" ? [s.received, s.sent] : s.sides.map((x) => x.bytes);
      // Trung bình trong một giây gần nhất.
      const h = (totals[s.name] = [...(totals[s.name] ?? []).filter((x) => t - x.t < 1100 && x.v.length === v.length && x.v.every((n, i) => n <= v[i])), { t, v }]);
      const dt = (t - h[0].t) / 1000;
      rates[s.name] = v.map((n, i) => (dt > 0.1 ? (n - h[0].v[i]) / dt : 0));
    }
    if (JSON.stringify([running, payload.replay, payload.share, payload.usb, rates]) !== JSON.stringify([state.running, state.replay, state.share, state.usb, state.rates]))
      set({ running, replay: payload.replay, share: payload.share, usb: payload.usb, rates });
  });
  await listen("quit", quit);
  await listen<string>("open", ({ payload: path }) => {
    if (path === state.path) return;
    ifSaved(async () => {
      const o = await call<Opened>("open_path", { path });
      if (!o) return;
      await stopAll();
      load(o);
    });
  });
  if (state.tray) await call("set_tray", { on: true });
  set({ autostart: (await call<Autostart | null>("autostart")) ?? null });
  void call("resume_share");
  const opened = await call<Opened | null>("startup");
  if (opened) load(opened);
  void watchUpdates();
  refreshPorts();
  setInterval(refreshPorts, 3000);
}
