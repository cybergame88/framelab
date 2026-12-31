import { tr } from "./i18n";
import { useEffect } from "react";
import type { Device, Framing, Options, Transport } from "./model";
import { Finder, portText, readPorts } from "./Finder";
import { HelpButton } from "./Help";
import { editDevice, getPort, loadRemote, set, setupText, useStore } from "./store";
import { Baud, Check, Errors, Hex, Num, Row, Select, Text } from "./ui";

const kinds = (): Options => [
  ["tcpServer", "TCP server"], ["tcpClient", "TCP client"],
  ["virtual", tr("Cổng COM ảo")], ["serial", tr("Cổng COM có sẵn")],
];
const distant = (): Options => [["remote", tr("Thiết bị ở máy khác")], ["rfc2217", "RFC 2217"]];

type Serial = Extract<Transport, { type: "serial" }>;
type RemoteEnd = Extract<Transport, { type: "remote" }>;
type Rfc2217 = Extract<Transport, { type: "rfc2217" }>;

function RemoteForm({ value, onChange }: { value: RemoteEnd; onChange: (t: Transport) => void }) {
  const remote = useStore((s) => s.remote);
  const error = useStore((s) => s.remoteError);
  useEffect(() => void loadRemote(), []);
  const machines = remote?.machines ?? [];
  const machine = machines.find((m) => m.id === value.machine);
  const devices = machine?.devices ?? {};
  const setup = setupText(machine?.setups[value.device]);
  // Chọn sẵn khi chỉ có một khả năng.
  useEffect(() => {
    if (!value.machine && machines.length) onChange({ ...value, machine: machines[0].id, device: Object.keys(machines[0].devices)[0] ?? "" });
  }, [remote]);
  return (
    <>
      {error && <p className="errors">{error}</p>}
      {remote && !machines.length && <p className="note">{tr("Chưa ghép nối với máy nào.")}</p>}
      {machines.length > 0 && (
        <>
          <Row label={tr("Máy")}><Select label={tr("Máy")} value={value.machine} options={machines.map((m): [string, string] => [m.id, m.name])} onChange={(machine) => onChange({ ...value, machine, device: Object.keys(machines.find((m) => m.id === machine)!.devices)[0] ?? "" })} /></Row>
          <Row label={tr("Thiết bị")}><Select label={tr("Thiết bị")} value={value.device} options={Object.keys(devices)} onChange={(device) => onChange({ ...value, device })} /></Row>
          {setup && <Row label={tr("Cấu hình ở máy kia")}><span className="mono">{setup}</span></Row>}
          <Check checked={!!value.view} onChange={(v) => onChange({ ...value, view: v || undefined })}>{tr("Chỉ xem, không điều khiển")}</Check>
        </>
      )}
      <button type="button" onClick={() => set({ view: { page: "remote" } })}>{tr("Ghép nối máy khác…")}</button>
    </>
  );
}

/** Baud, bit dữ liệu, parity, bit dừng, DTR và RTS. */
function LineForm({ value: s, put }: { value: Serial | Rfc2217; put: (change: Partial<Serial>, key?: string) => void }) {
  return (
    <>
      <Row label="Baud"><Baud value={s.baud} onChange={(baud) => put({ baud }, "baud")} /></Row>
      <Row label={tr("Bit dữ liệu")}><Select label={tr("Bit dữ liệu")} value={String(s.dataBits ?? 8)} options={["5", "6", "7", "8"]} onChange={(v) => put({ dataBits: Number(v) })} /></Row>
      <Row label={tr("Parity")}><Select label={tr("Parity")} value={s.parity ?? "none"} options={[["none", tr("Không")], ["odd", tr("Lẻ")], ["even", tr("Chẵn")]]} onChange={(parity) => put({ parity })} /></Row>
      <Row label={tr("Bit dừng")}><Select label={tr("Bit dừng")} value={String(s.stopBits ?? 1)} options={["1", "2"]} onChange={(v) => put({ stopBits: Number(v) })} /></Row>
      {s.type === "serial" && <Row label={tr("Điều khiển luồng")}><Select label={tr("Điều khiển luồng")} value={s.flowControl ?? "none"} options={[["none", tr("Không")], ["rtsCts", "RTS/CTS"], ["xonXoff", "XON/XOFF"]]} onChange={(flowControl) => put({ flowControl })} /></Row>}
      <div className="line">
        <Check checked={s.dtr ?? true} onChange={(dtr) => put({ dtr })}>{tr("Bật DTR")}</Check>
        <Check checked={s.rts ?? true} onChange={(rts) => put({ rts })}>{tr("Bật RTS")}</Check>
      </div>
    </>
  );
}

/** Chi tiết của cổng đang chọn, để phân biệt hai thiết bị giống nhau. */
export function PortNote({ port }: { port: string }) {
  const p = useStore((s) => s.ports).find((p) => p.reference === port || p.name === port);
  const text = p && [p.description, p.reference, p.driver && !p.description.includes(p.driver) && tr("driver: {0}", p.driver)].filter(Boolean).join(" · ");
  return text ? <p className="note">{text}</p> : null;
}

/** `near`: chỉ những kiểu mà phần mềm ở máy này mở được. */
export function TransportForm({ value, onChange, disabled, near }: { near?: boolean; value: Transport; onChange: (t: Transport, key?: string) => void; disabled?: boolean }) {
  const ports = useStore((s) => s.ports);
  const kind = value.type === "serial" && value.port === "virtual" ? "virtual" : value.type;
  const setKind = (k: string) => {
    if (k === "tcpServer") onChange({ type: "tcpServer", listen: value.type === "tcpClient" ? value.connect : "127.0.0.1:9100" });
    else if (k === "remote") onChange({ type: "remote", machine: "", device: "" });
    else if (k === "rfc2217") onChange({ type: "rfc2217", connect: value.type === "tcpClient" ? value.connect : "192.168.1.50:4000", baud: value.type === "serial" ? value.baud : 9600 });
    else if (k === "tcpClient") onChange({ type: "tcpClient", connect: value.type === "tcpServer" ? value.listen : "127.0.0.1:9100" });
    else {
      const { simulateBaud: _, usbId: __, ...rest } = value.type === "serial" ? value : ({ type: "serial", port: "", baud: 9600 } as Serial);
      onChange({ ...rest, port: k === "virtual" ? "virtual" : (ports[0]?.reference ?? ports[0]?.name ?? "COM1") });
    }
  };
  const s = value as Serial;
  const put = (change: Partial<Serial>, key = "") => onChange({ ...s, ...change }, key);
  const portOptions: Options = ports.flatMap((p) => {
    const text = portText(p);
    const byName: [string, string] = [p.name, text];
    return p.reference ? [[p.reference, tr("{0} (nhận theo thiết bị USB)", text)] as [string, string], byName] : [byName];
  });
  return (
    <fieldset disabled={disabled}>
      <Row label={tr("Kiểu kết nối")}><Select label={tr("Kiểu kết nối")} value={kind} options={near ? kinds() : [...kinds(), ...distant()]} onChange={setKind} /></Row>
      {value.type === "tcpServer" && (
        <Row label={tr("Địa chỉ lắng nghe")} hint={tr("127.0.0.1 chỉ nhận từ máy này. Dùng 0.0.0.0 để nhận từ máy khác trong mạng.")}>
          <Text className="mono" value={value.listen} onChange={(v) => onChange({ ...value, listen: v ?? "" }, "listen")} />
        </Row>
      )}
      {value.type === "tcpClient" && (
        <>
          <Row label={tr("Kết nối tới")}><Text className="mono" value={value.connect} onChange={(v) => onChange({ ...value, connect: v ?? "" }, "connect")} /></Row>
          <Row label={tr("Thử lại sau (ms)")}><Num value={value.reconnectMs} fallback={1000} onChange={(reconnectMs) => onChange({ ...value, reconnectMs }, "reconnect")} /></Row>
        </>
      )}
      {value.type === "remote" && <RemoteForm value={value} onChange={onChange} />}
      {value.type === "rfc2217" && (
        <>
          <p className="note">{tr("Cổng COM ở máy khác do hub4com hoặc ser2net chia sẻ. Không mã hoá, không mật khẩu: chỉ dùng trong mạng nội bộ hoặc VPN.")}</p>
          <Row label={tr("Kết nối tới")}><Text className="mono" value={value.connect} onChange={(v) => onChange({ ...value, connect: v ?? "" }, "connect")} /></Row>
          <LineForm value={value} put={(change, key = "") => onChange({ ...value, ...change } as Rfc2217, key)} />
        </>
      )}
      {kind === "virtual" && (
        <>
          <p className="note">{tr("Khi chạy, Windows có thêm một cổng COM. Mở cổng đó trong phần mềm của bạn như mở thiết bị thật.")}</p>
          <button type="button" onClick={() => set({ view: { page: "ports" } })}>{tr("Chọn số COM hoặc cài driver…")}</button>
          <Row label="VID:PID" hint={tr("Để trống nếu phần mềm không tìm cổng theo VID:PID.")}><Text className="mono" placeholder="1EAB:1D06" value={s.usbId} onChange={(usbId) => put({ usbId }, "usb")} /></Row>
          <Check checked={!!s.simulateBaud} onChange={(v) => put({ simulateBaud: v || undefined })}>{tr("Truyền chậm đúng theo baud mà phần mềm đặt")}</Check>
        </>
      )}
      {kind === "serial" && (
        <>
          <Row label={tr("Cổng")}><Select label={tr("Cổng")} value={s.port} options={portOptions} onChange={(port) => put({ port })} /></Row>
          <PortNote port={s.port} />
          {!disabled && <Finder list={readPorts} onFound={(name) => { const p = getPort(name); if (p) put({ port: p.reference ?? p.name }); }} />}
          <LineForm value={s} put={put} />
        </>
      )}
    </fieldset>
  );
}

const framings = (): Options => [
  ["delimiter", tr("Kết thúc bằng ký tự cố định")], ["startEnd", tr("Có phần đầu và phần cuối")], ["fixed", tr("Độ dài cố định")],
  ["lengthField", tr("Có trường độ dài")], ["idle", tr("Ngắt khi im lặng")], ["raw", tr("Không chia khung")],
];
const blank: Record<string, Framing> = {
  delimiter: { type: "delimiter", end: "0D 0A" }, startEnd: { type: "startEnd", start: "02", end: "03" }, fixed: { type: "fixed", length: 8 },
  lengthField: { type: "lengthField", offset: 0, size: 1 }, idle: { type: "idle", gapMs: 20 }, raw: { type: "raw" },
};
function FramingForm({ value: f, onChange, disabled }: { value: Framing; onChange: (f: Framing, key?: string) => void; disabled?: boolean }) {
  const put = (k: string, v: unknown) => onChange({ ...f, [k]: v }, k);
  const hex = (k: string, label: string, hint?: string) => <Row label={label} hint={hint}><Hex value={f[k]} onChange={(v) => put(k, v)} /></Row>;
  const required = (k: string, label: string, hint?: string) => <Row label={label} hint={hint}><Hex value={f[k]} onChange={(v) => put(k, v ?? "")} /></Row>;
  const num = (k: string, label: string, fallback?: number, hint?: string) => (
    <Row label={label} hint={hint}><Num value={f[k]} fallback={fallback} onChange={(v) => put(k, fallback === undefined ? (v ?? 0) : v)} /></Row>
  );
  const optional = (k: string, label: string, hint?: string) => <Row label={label} hint={hint}><Num value={f[k]} onChange={(v) => put(k, v)} /></Row>;
  return (
    <fieldset disabled={disabled}>
      <Row label={tr("Cách chia khung")}><Select label={tr("Cách chia khung")} value={f.type} options={framings()} onChange={(t) => onChange(blank[t])} /></Row>
      {f.type === "delimiter" && required("end", tr("Byte kết thúc"))}
      {f.type === "startEnd" && (
        <>
          {required("start", tr("Phần đầu khi nhận"))}
          {required("end", tr("Phần cuối khi nhận"))}
          {hex("sendStart", tr("Phần đầu khi gửi"), tr("Để trống nếu giống lúc nhận."))}
          {hex("sendEnd", tr("Phần cuối khi gửi"), tr("Để trống nếu giống lúc nhận."))}
          {num("trailer", tr("Số byte sau phần cuối"), 0, tr("Ví dụ 1 nếu checksum đứng sau ETX."))}
          <Row label={tr("Byte thoát")}><Hex placeholder={tr("không dùng")} value={f.escape?.byte} onChange={(byte) => put("escape", byte && { ...f.escape, byte })} /></Row>
          {f.escape && <Row label={tr("XOR byte sau với")}><Hex placeholder={tr("không XOR")} value={f.escape.xor} onChange={(xor) => put("escape", { ...f.escape, xor })} /></Row>}
        </>
      )}
      {f.type === "fixed" && num("length", tr("Số byte mỗi khung"))}
      {f.type === "lengthField" && (
        <>
          {hex("start", tr("Byte đồng bộ"), tr("Để trống nếu không có."))}
          {num("offset", tr("Vị trí trường độ dài"), undefined, tr("Tính từ byte đầu khung, bắt đầu từ 0."))}
          {num("size", tr("Số byte của trường độ dài"))}
          <Row label={tr("Thứ tự byte")}><Select label={tr("Thứ tự byte")} value={f.endian ?? "big"} options={[["big", tr("Byte cao trước")], ["little", tr("Byte thấp trước")]]} onChange={(v) => put("endian", v)} /></Row>
          {num("adjust", tr("Cộng thêm"), 0, tr("Độ dài cả khung = giá trị trường này + số cộng thêm."))}
        </>
      )}
      {f.type === "idle" && num("gapMs", tr("Khoảng im lặng (ms)"))}
      {f.type !== "raw" && f.type !== "fixed" && optional("maxLength", tr("Độ dài tối đa (byte)"))}
      {f.type !== "raw" && f.type !== "idle" && optional("timeoutMs", tr("Bỏ khung dở sau (ms)"))}
    </fieldset>
  );
}

export function RecordForm({ value, onChange, disabled }: { value?: string; onChange: (v?: string) => void; disabled?: boolean }) {
  return (
    <fieldset disabled={disabled}>
      <Row label={tr("Ghi lưu lượng ra file")} hint={tr("Để trống thì không ghi. Đường dẫn tính từ thư mục chứa project. File này dùng được ở trang Phát lại.")}>
        <Text className="mono" placeholder="em27.jsonl" value={value} onChange={onChange} />
      </Row>
    </fieldset>
  );
}

export function Connection({ index, device }: { index: number; device: Device }) {
  return (
    <div className="page columns">
      <section>
        <h2>{tr("Kết nối")}</h2>
        <TransportForm value={device.transport} onChange={(t, key) => editDevice(index, (d) => void (d.transport = t), key && `t.${key}`)} />
        <Errors item={device.name} prefix="transport" />
      </section>
      <section>
        <div className="line"><h2>{tr("Khung dữ liệu")}</h2><HelpButton topic="framing" /></div>
        <p className="note">{tr("Khung cho biết một bản tin bắt đầu và kết thúc ở đâu trong dòng byte.")}</p>
        <FramingForm value={device.framing} onChange={(f, key) => editDevice(index, (d) => void (d.framing = f), key && `f.${key}`)} />
        <Errors item={device.name} prefix="framing" />
      </section>
      <section>
        <h2>{tr("Ghi lại")}</h2>
        <RecordForm value={device.record} onChange={(v) => editDevice(index, (d) => void (d.record = v), "record")} />
        <Errors item={device.name} prefix="record" />
      </section>
    </div>
  );
}
