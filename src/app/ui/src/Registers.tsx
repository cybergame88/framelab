import { tr } from "./i18n";
import { Fragment, useEffect, useState } from "react";
import { framingFits, modbusFraming, moveItem, newVariable, parseRegisters, registerKinds, registerTables, wordsOf, type Device, type Message, type Options, type Register } from "./model";
import { editDevice } from "./store";
import { Check, ConditionInput, IconButton, Num, Row, Select, Text, ValueInput } from "./ui";

const orders = (): Options => [["ABCD", tr("ABCD, cao trước")], ["CDAB", tr("CDAB, đổi chỗ hai thanh ghi")], ["BADC", tr("BADC, đổi chỗ hai byte")], ["DCBA", tr("DCBA, thấp trước")]];

/** Địa chỉ tính từ 0; nhận cả 72, 0x48 và 48h vì tài liệu hay ghi hex. */
function Address({ value, label, onChange }: { value: number; label: string; onChange: (v: number) => void }) {
  const parse = (t: string) => { const s = t.trim(); const n = /^\d+$/.test(s) ? Number(s) : /^0x[\da-f]+$/i.test(s) ? parseInt(s, 16) : /^[\da-f]+h$/i.test(s) ? parseInt(s, 16) : NaN; return n <= 65535 ? n : NaN; };
  const [text, setText] = useState(String(value));
  useEffect(() => setText((t) => (parse(t) === value ? t : String(value))), [value]);
  return (
    <span className="address">
      <input type="text" className={`num ${Number.isNaN(parse(text)) ? "bad" : ""}`} aria-label={label} spellCheck={false} value={text}
        onChange={(e) => { setText(e.target.value); const n = parse(e.target.value); if (!Number.isNaN(n)) onChange(n); }} />
      <span className="hint mono">0x{value.toString(16).toUpperCase().padStart(4, "0")}</span>
    </span>
  );
}

/** Danh sách địa chỉ phụ, ví dụ "248" hoặc "248, 250". */
function Units({ value, onChange }: { value?: number[]; onChange: (v?: number[]) => void }) {
  const show = (value ?? []).join(", ");
  const [text, setText] = useState(show);
  const parse = (t: string) => t.split(/[\s,;]+/).filter(Boolean).map(Number);
  const good = parse(text).every((n) => Number.isInteger(n) && n >= 0 && n <= 255);
  useEffect(() => setText((t) => (parse(t).join(", ") === show ? t : show)), [show]);
  return <input type="text" aria-label={tr("Địa chỉ phụ")} placeholder={tr("không có")} className={good ? "" : "bad"} value={text}
    onChange={(e) => { setText(e.target.value); const n = parse(e.target.value); if (n.every((x) => Number.isInteger(x) && x >= 0 && x <= 255)) onChange(n.length ? n : undefined); }} />;
}

export function Registers({ index, name, device, message, edit, refs }: { index: number; name: string; device: Device; message: Message; edit: (change: (m: Message) => void, key?: string) => void; refs: string[] }) {
  const [open, setOpen] = useState<number | null>(null);
  const [paste, setPaste] = useState<string | null>(null);
  const [bad, setBad] = useState<string[]>([]);
  const list = message.registers ?? [];
  const mode = message.mode ?? "rtu";
  const variables = refs.filter((r) => !r.includes("."));
  const put = (i: number, c: Partial<Register>, key?: string) => edit((m) => void (m.registers![i] = { ...m.registers![i], ...c }), key && `r${i}.${key}`);
  const missing = (v: unknown) => (typeof v === "string" && /^\$[\p{L}\p{N}_]+$/u.test(v) && !variables.includes(v) ? v.slice(1) : null);
  const addVariable = (d: Device, v: string, value: string | number = 0) => { d.variables = { ...d.variables, [v]: value }; };
  const add = () => editDevice(index, (d) => {
    const m = d.messages![name];
    const last = m.registers?.at(-1);
    const table = last?.table ?? "holding";
    const address = Math.max(0, ...(m.registers ?? []).filter((r) => (r.table ?? "holding") === table).map((r) => r.address + wordsOf(r)));
    const v = newVariable(tr("thanhghi"), d);
    addVariable(d, v);
    m.registers = [...(m.registers ?? []), { table, address: Math.min(address, 65535), ...(last?.type && last.type !== "string" && { type: last.type }), ...(last?.order && { order: last.order }), value: `$${v}` }];
  });
  const addPasted = () => {
    const { rows, bad } = parseRegisters(paste ?? "");
    if (rows.length) editDevice(index, (d) => {
      const m = d.messages![name];
      for (const { variable, initial, register } of rows) {
        if (variable && !(variable in { ...d.variables, ...d.sessionVariables })) addVariable(d, variable, initial);
        m.registers = [...(m.registers ?? []), register];
      }
    });
    setBad(bad);
    setPaste(bad.length ? bad.join("\n") : null);
  };
  return (
    <>
      <p className="note">{tr("FrameLab tự trả lời lệnh đọc và ghi Modbus theo bảng này. Mỗi thanh ghi lấy giá trị từ một biến; phần mềm ghi vào thanh ghi thì biến đổi theo.")}</p>
      <div className="grid2">
        <div>
          <Row label={tr("Kiểu truyền")}><Select label={tr("Kiểu truyền")} value={mode} options={[["rtu", "Modbus RTU"], ["tcp", "Modbus TCP"], ["ascii", "Modbus ASCII"]]}
            onChange={(v) => editDevice(index, (d) => {
              const fits = framingFits(d.framing, mode);
              d.messages![name].mode = v as Message["mode"];
              if (fits) d.framing = modbusFraming(v);
            })} /></Row>
          <Row label={tr("Địa chỉ thiết bị")}><ValueInput label={tr("Địa chỉ thiết bị")} value={message.unit ?? 1} refs={refs} onChange={(unit) => edit((m) => void (m.unit = unit), "unit")} /></Row>
        </div>
        <div>
          <Row label={tr("Địa chỉ phụ")} hint={tr("Thiết bị cũng trả lời các địa chỉ này.")}><Units value={message.alsoUnits} onChange={(v) => edit((m) => void (m.alsoUnits = v), "also")} /></Row>
          <Check checked={!!message.fillGaps} onChange={(v) => edit((m) => void (m.fillGaps = v || undefined))}>{tr("Đọc thanh ghi không có trong bảng thì trả 0")}</Check>
        </div>
      </div>
      {!framingFits(device.framing, mode) && (
        <div className="line warnline" role="alert">
          <span>{tr("Cách chia khung ở tab Kết nối chưa hợp với kiểu truyền này, nên thiết bị sẽ không nhận ra lệnh.")}</span>
          <button type="button" className="warn" onClick={() => editDevice(index, (d) => void (d.framing = modbusFraming(mode)))}>{tr("Sửa cách chia khung")}</button>
        </div>
      )}
      <h3>{tr("Thanh ghi")}</h3>
      {list.length > 0 && (
        <table className="params registers">
          <thead><tr><th>{tr("Bảng")}</th><th>{tr("Địa chỉ")}</th><th>{tr("Kiểu")}</th><th>{tr("Giá trị")}</th><th>{tr("Hệ số")}</th><th>{tr("Ghi chú")}</th><th /></tr></thead>
          <tbody>
            {list.map((r, i) => {
              const table = r.table ?? "holding";
              const bit = table === "coil" || table === "discrete";
              const writable = table === "coil" || table === "holding";
              const type = r.type ?? "uint16";
              const text = type === "string";
              const at = `${table} ${r.address}`;
              const lost = missing(r.value);
              const marks = [r.order && r.order !== "ABCD" && r.order, text && tr("{0} thanh ghi", r.length ?? "?"), r.min !== undefined && `≥ ${r.min}`, r.max !== undefined && `≤ ${r.max}`, writable && r.readOnly && tr("chỉ đọc"), r.if && tr("khi {0}", `${r.if.left} ${r.if.op} ${r.if.right}`)].filter(Boolean);
              return (
                <Fragment key={i}>
                  <tr>
                    <td><Select label={tr("Bảng của dòng {0}", i + 1)} value={table} options={registerTables()} onChange={(t) => edit((m) => {
                      const { address, value, note, if: when, ...rest } = m.registers![i];
                      const bits = t === "coil" || t === "discrete";
                      m.registers![i] = bits ? { table: t, address, value, ...(note && { note }), ...(when && { if: when }) } : { ...rest, address, value, ...(note && { note }), ...(when && { if: when }), table: t };
                    })} /></td>
                    <td><Address label={tr("Địa chỉ của dòng {0}", i + 1)} value={r.address} onChange={(address) => put(i, { address }, "address")} /></td>
                    <td>{bit ? <span className="hint bit">bit</span> : <Select label={tr("Kiểu của dòng {0}", i + 1)} value={type} options={registerKinds()} onChange={(t) => edit((m) => {
                      const { length, scale, min, max, order, ...rest } = m.registers![i];
                      m.registers![i] = t === "string" ? { ...rest, type: t, length: length ?? 8 } : { ...rest, type: t, ...(order && { order }), ...(scale !== undefined && { scale }), ...(min !== undefined && { min }), ...(max !== undefined && { max }) };
                    })} />}</td>
                    <td><ValueInput label={tr("Giá trị của {0}", at)} value={r.value} refs={refs} onChange={(v) => put(i, { value: v ?? "" }, "value")} /></td>
                    <td>{!bit && !text && <Num label={tr("Hệ số của {0}", at)} fallback={1} value={r.scale} onChange={(scale) => put(i, { scale }, "scale")} />}</td>
                    <td><Text label={tr("Ghi chú của {0}", at)} value={r.note} onChange={(note) => put(i, { note }, "note")} /></td>
                    <td className="rowtools">
                      <button type="button" aria-expanded={open === i} aria-label={tr("Tuỳ chọn của {0}", at)} onClick={() => setOpen(open === i ? null : i)}>{open === i ? tr("Đóng") : tr("Thêm…")}</button>
                      <IconButton icon="remove" label={tr("Xoá {0}", at)} onClick={() => { edit((m) => void m.registers!.splice(i, 1)); setOpen(null); }} />
                    </td>
                  </tr>
                  {(open === i || lost || marks.length > 0) && (
                    <tr className="more">
                      <td colSpan={7}>
                        {lost && <div className="line"><span className="errors">{tr("Chưa có biến {0}.", lost)}</span><button type="button" onClick={() => editDevice(index, (d) => addVariable(d, lost, text ? "" : 0))}>{tr("Tạo biến {0}", lost)}</button></div>}
                        {open !== i && marks.length > 0 && <span className="hint">{marks.join(", ")}</span>}
                        {open === i && (
                          <div className="line details">
                            {!bit && <label className="mini"><span>{tr("Thứ tự byte")}</span><Select label={tr("Thứ tự byte của {0}", at)} value={r.order ?? "ABCD"} options={orders()} onChange={(o) => put(i, { order: o === "ABCD" ? undefined : o })} /></label>}
                            {text && <label className="mini"><span>{tr("Số thanh ghi")}</span><Num label={tr("Số thanh ghi")} value={r.length} onChange={(length) => put(i, { length }, "length")} /></label>}
                            {table === "holding" && !text && (["min", "max"] as const).map((k) => <label className="mini" key={k}><span>{k === "min" ? tr("Nhỏ nhất") : tr("Lớn nhất")}</span><Num label={k === "min" ? tr("Nhỏ nhất") : tr("Lớn nhất")} placeholder={tr("tự do")} value={r[k]} onChange={(v) => put(i, { [k]: v }, k)} /></label>)}
                            {writable && <Check checked={!!r.readOnly} onChange={(v) => put(i, { readOnly: v || undefined })}>{tr("Chỉ đọc")}</Check>}
                            <Check checked={!!r.if} onChange={(v) => put(i, { if: v ? { left: refs[0] ?? "", op: "==", right: 1 } : undefined })}>{tr("Chỉ dùng dòng này khi")}</Check>
                            {r.if && <ConditionInput value={r.if} refs={refs} onChange={(c) => put(i, { if: c }, "if")} />}
                            <span className="spring" />
                            <IconButton icon="up" label={tr("Đưa {0} lên", at)} disabled={i === 0} onClick={() => { edit((m) => moveItem(m.registers!, i, -1)); setOpen(i - 1); }} />
                            <IconButton icon="down" label={tr("Đưa {0} xuống", at)} disabled={i === list.length - 1} onClick={() => { edit((m) => moveItem(m.registers!, i, 1)); setOpen(i + 1); }} />
                          </div>
                        )}
                      </td>
                    </tr>
                  )}
                </Fragment>
              );
            })}
          </tbody>
        </table>
      )}
      <div className="line">
        <button type="button" onClick={add}>{tr("Thêm thanh ghi")}</button>
        <button type="button" onClick={() => setPaste(paste === null ? "" : null)}>{tr("Dán nhiều dòng")}</button>
      </div>
      {paste !== null && (
        <div className="paste">
          <p className="note">{tr("Mỗi dòng: bảng, địa chỉ, kiểu, tên biến, giá trị đầu, hệ số, ghi chú. Từ giá trị đầu trở đi có thể bỏ trống. Dán thẳng từ bảng tính cũng được. Ví dụ:")}</p>
          <pre>{"input 0 float32 voltage 230.2\ninput 0x0006 float32/CDAB current 1.5\nholding 20 uint16 limit 1000 0.1\n40021 int16 offset\ncoil 0 relay"}</pre>
          <textarea aria-label={tr("Danh sách thanh ghi")} rows={8} className="mono" value={paste} onChange={(e) => setPaste(e.target.value)} />
          {bad.length > 0 && <p className="errors">{tr("Còn {0} dòng chưa hiểu, sửa rồi thêm lại.", bad.length)}</p>}
          <button type="button" className="primary" disabled={!paste.trim()} onClick={addPasted}>{tr("Thêm các thanh ghi này")}</button>
        </div>
      )}
    </>
  );
}
