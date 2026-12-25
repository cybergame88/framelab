import { localizeSample, tr } from "./i18n";
// Dạng của file project, khớp với crates/framelab-core/src/config.rs.
export type Value = string | number | boolean;
export type Transport =
  | { type: "tcpServer"; listen: string }
  | { type: "tcpClient"; connect: string; reconnectMs?: number }
  | { type: "remote"; machine: string; device: string; view?: boolean; reconnectMs?: number }
  | { type: "rfc2217"; connect: string; baud?: number; dataBits?: number; parity?: string; stopBits?: number; dtr?: boolean; rts?: boolean; reconnectMs?: number }
  | {
      type: "serial"; port: string; baud?: number; dataBits?: number; parity?: string; stopBits?: number;
      flowControl?: string; dtr?: boolean; rts?: boolean; reconnectMs?: number; simulateBaud?: boolean; usbId?: string;
    };
export type Framing = { type: string } & Record<string, any>;
export type Condition = { left: Value; op: string; right: Value };
export type Field = {
  name?: string; type?: string; const?: string; value?: Value; size?: number; endian?: string; width?: number;
  decimals?: number; length?: number; pad?: string; values?: Record<string, number>;
  parts?: { name: string; bits: number; value?: Value }[]; algorithm?: string;
  crc?: { width: number; poly: string; init: string; reflect?: boolean; xorout?: string };
  from?: string; to?: string; prefix?: string; suffix?: string; adjust?: number; asciiHex?: boolean; if?: Condition;
};
export type Parameter = {
  default?: string; range?: string; hexMax?: number; info?: boolean; reset?: boolean; listed?: boolean; note?: string;
};
export type Message = {
  type?: "fields" | "commandList"; framed?: boolean; fields?: Field[]; syntax?: Record<string, any>;
  reply?: Record<string, string>; parameters?: Record<string, Parameter>;
};
export type Event = {
  received?: string; set?: string; to?: string; afterMs?: number; everyMs?: number; button?: string;
  unmatched?: boolean; connected?: boolean; disconnected?: boolean; start?: boolean;
};
export type Action = {
  send?: string; with?: Record<string, Value>; sendRaw?: string; toAll?: boolean; delayMs?: number;
  assign?: Record<string, Value>; increment?: Record<string, Value>; disconnect?: boolean; log?: string;
};
export type Transition = { event: Event; if?: Condition[]; do?: Action[]; goto?: string };
export type State = { on?: Transition[]; position?: [number, number] };
export type Flow = {
  scope?: "connection" | "device"; initial: string; states: Record<string, State>; any?: Transition[]; anyPosition?: [number, number];
};
export type Device = {
  name: string; transport: Transport; framing: Framing; record?: string; variables?: Record<string, Value>;
  sessionVariables?: Record<string, Value>; messages?: Record<string, Message>; flow: Flow;
};
/** Phần mềm khác dùng chung thiết bị ở đầu b với phần mềm ở đầu a. */
export type Extra = { name: string; transport: Transport; view?: boolean };
export type Bridge = { name: string; a: Transport; b: Transport; extra?: Extra[]; record?: string };
export type Project = { schemaVersion: 1; devices?: Device[]; bridges?: Bridge[] };

/** Ô nhập một dòng làm mất ký tự điều khiển, nên chúng được viết thành \\r, \\n, \\t, \\x1B. */
export const escapeText = (s: string) =>
  s.replace(/[\\\x00-\x1f\x7f]/g, (c) => ({ "\\": "\\\\", "\r": "\\r", "\n": "\\n", "\t": "\\t" })[c] ?? `\\x${c.charCodeAt(0).toString(16).toUpperCase().padStart(2, "0")}`);
/** Dấu \\ không đứng trước mã hợp lệ thì giữ nguyên. */
export const unescapeText = (s: string) =>
  s.replace(/\\(\\|r|n|t|x[0-9A-Fa-f]{2})/g, (_, c: string) => ({ "\\": "\\", r: "\r", n: "\n", t: "\t" })[c] ?? String.fromCharCode(parseInt(c.slice(1), 16)));

export type Options = [value: string, label: string][];

export const fieldKinds = (): Options => [
  ["const", tr("Hằng số")], ["string", tr("Chuỗi")], ["asciiNumber", tr("Số viết bằng chữ")], ["uint", tr("Số nguyên không dấu")],
  ["int", tr("Số nguyên có dấu")], ["float", tr("Số thực")], ["bytes", tr("Mảng byte")], ["bits", tr("Các bit")], ["enum", tr("Danh sách mã")],
  ["bcd", "BCD"], ["length", tr("Độ dài (tự tính)")], ["checksum", tr("Checksum (tự tính)")],
];
export const checksums = ["sum8", "sum16", "xor8", "lrc8", "crc8", "crc16Modbus", "crc16Ccitt", "crc16Xmodem", "crc32"];

export const eventKinds = (): Options => [
  ["received", tr("Nhận bản tin")], ["set", tr("Tham số được đặt")], ["afterMs", tr("Sau một khoảng thời gian")], ["everyMs", tr("Lặp theo chu kỳ")],
  ["button", tr("Bấm nút")], ["connected", tr("Phần mềm kết nối")], ["disconnected", tr("Phần mềm ngắt")],
  ["unmatched", tr("Nhận khung lạ")], ["start", tr("Thiết bị khởi động")],
];
export const actionKinds = (): Options => [
  ["send", tr("Gửi bản tin")], ["sendRaw", tr("Gửi byte hex")], ["delayMs", tr("Chờ")], ["assign", tr("Gán biến")],
  ["increment", tr("Cộng vào biến")], ["log", tr("Ghi log")], ["disconnect", tr("Ngắt kết nối")],
];
export const kindOf = (x: object, kinds: Options) => kinds.find(([k]) => (x as any)[k] !== undefined && (x as any)[k] !== false)?.[0] ?? kinds[0][0];

const ms = (n: number) => (n >= 1000 && n % 100 === 0 ? tr("{0} giây", n / 1000) : `${n} ms`);
export function eventLabel(e: Event): string {
  switch (kindOf(e, eventKinds())) {
    case "received": return tr("nhận {0}", e.received || "?");
    case "set": return e.to !== undefined ? `${e.set} = ${e.to}` : tr("đặt {0}", e.set || "?");
    case "afterMs": return tr("sau {0}", ms(e.afterMs!));
    case "everyMs": return tr("mỗi {0}", ms(e.everyMs!));
    case "button": return tr("nút {0}", e.button || "?");
    case "connected": return tr("khi kết nối");
    case "disconnected": return tr("khi ngắt");
    case "unmatched": return tr("khung lạ");
    default: return tr("khởi động");
  }
}
export function actionLabel(a: Action): string {
  const pairs = (o: object, op: string) => Object.entries(o).map(([k, v]) => `${k} ${op} ${v}`).join(", ");
  switch (kindOf(a, actionKinds())) {
    case "send": return tr("gửi {0}", a.send || "?");
    case "sendRaw": return tr("gửi {0}", a.sendRaw || "?");
    case "delayMs": return tr("chờ {0}", ms(a.delayMs!));
    case "assign": return pairs(a.assign!, "=");
    case "increment": return pairs(a.increment!, "+");
    case "disconnect": return tr("ngắt kết nối");
    default: return tr("ghi log");
  }
}

export function transportLabel(t: Transport): string {
  if (t.type === "tcpServer") return `TCP ${t.listen}`;
  if (t.type === "tcpClient") return tr("TCP tới {0}", t.connect);
  if (t.type === "remote") return tr("{0} ở máy khác", t.device || "?");
  if (t.type === "rfc2217") return `RFC 2217 ${t.connect}`;
  return t.port === "virtual" ? tr("COM ảo") : t.port;
}

export function uniqueName(base: string, taken: Iterable<string>): string {
  const used = new Set(taken);
  if (!used.has(base)) return base;
  for (let i = 2; ; i++) if (!used.has(`${base} ${i}`)) return `${base} ${i}`;
}

/** Đổi tên khoá mà giữ nguyên thứ tự. */
export function renameKey<T>(o: Record<string, T>, from: string, to: string): Record<string, T> {
  return Object.fromEntries(Object.entries(o).map(([k, v]) => [k === from ? to : k, v]));
}
export function moveItem<T>(list: T[], i: number, by: number) {
  const j = i + by;
  if (j < 0 || j >= list.length) return;
  [list[i], list[j]] = [list[j], list[i]];
}

const transitionsOf = (d: Device) => [...Object.values(d.flow.states).flatMap((s) => s.on ?? []), ...(d.flow.any ?? [])];

/** Sửa mọi "$tên" trong thiết bị. */
function replaceRefs(node: any, change: (ref: string) => string) {
  if (!node || typeof node !== "object") return;
  for (const [k, v] of Object.entries(node)) {
    if (typeof v === "string") {
      if (v.startsWith("$") && !v.startsWith("$$")) node[k] = "$" + change(v.slice(1));
      else if (k === "log") node[k] = v.replace(/\$([\p{L}\p{N}_]+(?:\.[\p{L}\p{N}_]+)*)/gu, (_, r) => "$" + change(r));
    } else replaceRefs(v, change);
  }
}
export function renameState(d: Device, from: string, to: string) {
  d.flow.states = renameKey(d.flow.states, from, to);
  if (d.flow.initial === from) d.flow.initial = to;
  for (const t of transitionsOf(d)) if (t.goto === from) t.goto = to;
}
export function renameMessage(d: Device, from: string, to: string) {
  d.messages = renameKey(d.messages ?? {}, from, to);
  for (const t of transitionsOf(d)) {
    if (t.event.received === from) t.event.received = to;
    for (const a of t.do ?? []) if (a.send === from) a.send = to;
  }
  replaceRefs(d, (r) => (r.startsWith(from + ".") ? to + r.slice(from.length) : r));
}
export function renameParameter(d: Device, message: string, from: string, to: string) {
  const m = d.messages![message];
  m.parameters = renameKey(m.parameters ?? {}, from, to);
  for (const t of transitionsOf(d)) if (t.event.set === from) t.event.set = to;
  replaceRefs(d, (r) => (r === `${message}.${from}` ? `${message}.${to}` : r));
}
export function renameVariable(d: Device, group: "variables" | "sessionVariables", from: string, to: string) {
  d[group] = renameKey(d[group] ?? {}, from, to);
  for (const t of transitionsOf(d))
    for (const a of t.do ?? [])
      for (const k of ["assign", "increment"] as const) if (a[k]) a[k] = renameKey(a[k]!, from, to);
  replaceRefs(d, (r) => (r === from ? to : r));
}

/** Những gì ô giá trị có thể tham chiếu. */
export function references(d: Device, received?: string): string[] {
  const vars = [...Object.keys(d.variables ?? {}), ...Object.keys(d.sessionVariables ?? {})].map((v) => "$" + v);
  const messages = Object.entries(d.messages ?? {});
  const params = messages.flatMap(([n, m]) => Object.keys(m.parameters ?? {}).map((p) => `$${n}.${p}`));
  const from = received ? messages.filter(([n]) => n === received) : [];
  const fields = from.flatMap(([, m]) => (m.fields ?? []).flatMap((f) => [f.name, ...(f.parts ?? []).map((p) => p.name)]));
  return [...fields.filter(Boolean).map((f) => `$msg.${f}`), ...vars, ...params];
}
export const buttons = (d: Device) => [...new Set(transitionsOf(d).map((t) => t.event.button).filter((b): b is string => !!b))];
export const parameterNames = (d: Device) => Object.values(d.messages ?? {}).flatMap((m) => Object.keys(m.parameters ?? {}));

/** Các trường cần giá trị khi gửi một bản tin. */
export const valueFields = (m?: Message): { name: string; value?: Value }[] =>
  (m?.fields ?? []).flatMap((f): { name: string; value?: Value }[] =>
    f.type === "bits" ? (f.parts ?? []) : f.const !== undefined || f.type === "length" || f.type === "checksum" ? [] : [{ name: f.name ?? "", value: f.value }],
  );

const initialName = () => JSON.parse(localizeSample('"Chờ"')) as string;
export const newDevice = (name: string, port: number, start = initialName()): Device => ({
  name,
  transport: { type: "tcpServer", listen: `127.0.0.1:${port}` },
  framing: { type: "delimiter", end: "0D 0A" },
  variables: {},
  messages: {},
  flow: { initial: start, states: { [start]: { on: [] } }, any: [] },
});
/** Cú pháp Newland làm điểm xuất phát, vì bản tin loại này khó điền từ trang trắng. */
export const newCommandList = (): Message => ({
  type: "commandList",
  syntax: {
    permanent: "@", temporary: "#", groupSeparator: ";", itemSeparator: ",", tagLength: 3, nameLength: 3,
    queryCurrent: "*", queryDefault: "&", queryRange: "^",
  },
  reply: { ok: "06", badValue: "15", unknown: "05" },
  parameters: {},
});

/** Mỗi dòng: TÊN  mặc-định  khoảng. Khoảng là "0-1", "hex 10", "chỉ đọc" hoặc "khôi phục". */
export function parseParameters(text: string): { parameters: Record<string, Parameter>; bad: string[] } {
  const parameters: Record<string, Parameter> = {};
  const bad: string[] = [];
  for (const line of text.split(/\r?\n/).map((l) => l.trim()).filter(Boolean)) {
    const cells = line.includes("\t") ? line.split("\t").map((c) => c.trim()) : line.split(/\s+/);
    const name = cells[0];
    const rest = cells.slice(1).join(" ").trim();
    let m: RegExpMatchArray | null;
    if (/^(khôi phục|reset|恢复默认)$/i.test(rest)) parameters[name] = { reset: true, listed: false };
    else if ((m = rest.match(/^(.*?)\s*(chỉ đọc|info|read-only|只读)$/i))) parameters[name] = { default: unescapeText(m[1]), info: true };
    else if ((m = rest.match(/^([0-9A-Fa-f]*)\s*hex\s*(\d+)$/i))) parameters[name] = { ...(m[1] && { default: m[1] }), hexMax: +m[2] };
    else if ((m = rest.match(/^(\S+)\s+(\d+(?:-\d+)?(?:\|\d+(?:-\d+)?)*)$/))) parameters[name] = { default: unescapeText(m[1]), range: m[2] };
    else bad.push(line);
  }
  return { parameters, bad };
}
