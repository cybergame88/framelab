import { tr } from "./i18n";
import { useState } from "react";
import { buttons, escapeText, unescapeText, valueFields, type Device, type Options } from "./model";
import { call, control, startItem, useStore, type DeviceStatus, type Fault } from "./store";
import { Hex, Num, Select, tone } from "./ui";

const faults = (): Options => [
  ["noReply", tr("Không trả lời")], ["delay", tr("Trả lời chậm")], ["corrupt", tr("Sai một bit")], ["badChecksum", tr("Sai checksum")],
  ["truncate", tr("Chỉ gửi nửa đầu")], ["fragment", tr("Gửi rời từng byte")], ["duplicate", tr("Gửi hai lần")], ["drop", tr("Ngắt kết nối giữa chừng")],
];
const faultLabel = (f: Fault) => {
  const label = faults().find(([k]) => k === f.type)?.[1] ?? f.type;
  return f.type === "delay" ? `${label} ${f.ms} ms` : f.type === "fragment" ? tr("{0}, cách {1} ms", label, f.gapMs) : label;
};

function Variable({ item, name, value }: { item: string; name: string; value: string }) {
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    if (draft !== null && unescapeText(draft) !== value) control(item, { type: "set", variable: name, value: unescapeText(draft) });
    setDraft(null);
  };
  return (
    <label className="row">
      <span className="label mono">{name}</span>
      <input type="text" aria-label={tr("Biến {0}", name)} spellCheck={false} value={draft ?? escapeText(value)} onFocus={() => setDraft(escapeText(value))} onChange={(e) => setDraft(e.target.value)} onBlur={commit}
        onKeyDown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); if (e.key === "Escape") setDraft(null); }} />
    </label>
  );
}

export function Control({ device }: { device: Device }) {
  const s = useStore((st) => st.running[device.name]) as DeviceStatus | undefined;
  const busy = useStore((st) => !!st.busy[device.name]);
  const started = useStore((st) => st.started[device.name]);
  const [message, setMessage] = useState<string>();
  const [values, setValues] = useState<Record<string, string>>({});
  const [raw, setRaw] = useState("");
  const [kind, setKind] = useState("noReply");
  const [ms, setMs] = useState<number | undefined>(500);
  const [times, setTimes] = useState<number | undefined>();
  if (!s)
    return (
      <div className="empty">
        <h2>{tr("Thiết bị chưa chạy")}</h2>
        <p>{tr("Chạy thiết bị để bấm nút, đổi biến, gửi tay và tạo lỗi.")}</p>
        <button type="button" className={tone("go", busy)} disabled={busy} onClick={() => startItem("device", device)}>{busy ? tr("Đang mở…") : tr("Chạy thiết bị")}</button>
      </div>
    );
  // Bản đang chạy có thể khác bản đang sửa.
  const live: Device = started ? JSON.parse(started) : device;
  const sendable = Object.entries(live.messages ?? {}).filter(([, m]) => m.type !== "commandList").map(([n]) => n);
  const chosen = message && sendable.includes(message) ? message : sendable[0];
  const presses = buttons(live);
  const act = (action: object) => control(device.name, action);
  return (
    <div className="page columns">
      <section>
        <h2>{tr("Trạng thái")}</h2>
        <dl className="facts">
          <div><dt>{tr("Địa chỉ")}</dt><dd className="mono">{s.address}</dd></div>
          <div><dt>{tr("Kết nối")}</dt><dd>{!s.plugged ? tr("đã rút") : s.connections || tr("chưa có")}</dd></div>
          {s.states.map(([who, state]) => <div key={who}><dt>{live.flow.scope === "device" ? tr("Trạng thái") : who}</dt><dd>{state}</dd></div>)}
          <div><dt>{tr("Đã nhận")}</dt><dd>{tr("{0} byte", s.received)}</dd></div>
          <div><dt>{tr("Đã gửi")}</dt><dd>{tr("{0} byte", s.sent)}</dd></div>
        </dl>
        <div className="line">
          <button type="button" className={s.plugged ? "" : "warn"} onClick={() => call("set_plugged", { name: device.name, side: 0, plugged: !s.plugged })}>{s.plugged ? tr("Rút dây") : tr("Cắm lại")}</button>
          <button type="button" onClick={() => act({ type: "restart" })}>{tr("Tắt rồi bật thiết bị")}</button>
        </div>
      </section>
      {presses.length > 0 && (
        <section>
          <h2>{tr("Nút bấm")}</h2>
          <div className="line">{presses.map((b) => <button key={b} type="button" className="press" onClick={() => act({ type: "press", button: b })}>{b}</button>)}</div>
        </section>
      )}
      {s.variables.length > 0 && <section><h2>{tr("Biến")}</h2>{s.variables.map(([n, v]) => <Variable key={n} item={device.name} name={n} value={v} />)}</section>}
      <section>
        <h2>{tr("Gửi tay")}</h2>
        {chosen && (
          <>
            <Select label={tr("Bản tin gửi tay")} value={chosen} options={sendable} onChange={(m) => { setMessage(m); setValues({}); }} />
            {valueFields(live.messages![chosen]).map((f) => (
              <label className="row" key={f.name}>
                <span className="label">{f.name}</span>
                <input type="text" value={values[f.name] ?? ""} placeholder={f.value === undefined ? tr("cần giá trị") : tr("mặc định {0}", f.value)} onChange={(e) => setValues({ ...values, [f.name]: e.target.value })} />
              </label>
            ))}
            <button type="button" onClick={() => act({ type: "send", message: chosen, with: Object.entries(values).filter(([, v]) => v !== "").map(([k, v]) => [k, unescapeText(v)]) })}>{tr("Gửi {0}", chosen)}</button>
          </>
        )}
        <div className="line">
          <Hex label={tr("Byte gửi tay")} placeholder={tr("byte hex bất kỳ")} value={raw} onChange={(v) => setRaw(v ?? "")} />
          <button type="button" disabled={!raw.trim()} onClick={() => act({ type: "sendRaw", hex: raw })}>{tr("Gửi byte")}</button>
        </div>
      </section>
      <section>
        <h2>{tr("Tạo lỗi")}</h2>
        <p className="note">{tr("Áp dụng cho những gì thiết bị gửi sau đó, để thử cách phần mềm xử lý.")}</p>
        <div className="line">
          <Select label={tr("Kiểu lỗi")} value={kind} options={faults()} onChange={(k) => { setKind(k); setMs(k === "fragment" ? 20 : 500); }} />
          {(kind === "delay" || kind === "fragment") && <label className="mini"><span>{kind === "delay" ? tr("Chậm (ms)") : tr("Cách nhau (ms)")}</span><Num value={ms} onChange={setMs} /></label>}
          <label className="mini"><span>{tr("Số lần")}</span><Num value={times} onChange={setTimes} placeholder={tr("tới khi tắt")} /></label>
        </div>
        <div className="line">
          <button type="button" onClick={() => act({ type: "fault", times: times ?? null, fault: { type: kind, ...(kind === "delay" && { ms: ms ?? 0 }), ...(kind === "fragment" && { gapMs: ms ?? 0 }) } })}>{tr("Bật lỗi này")}</button>
          {s.fault && <button type="button" className="warn" onClick={() => act({ type: "fault", fault: null, times: null })}>{tr("Tắt lỗi")}</button>}
        </div>
        {s.fault && <p className="faulton" role="status">{tr("Đang bật: {0}", faultLabel(s.fault[0]))}{s.fault[1] !== null && tr(", còn {0} lần", s.fault[1])}</p>}
      </section>
    </div>
  );
}
