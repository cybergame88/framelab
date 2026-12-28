import { tr } from "./i18n";
import { HelpButton } from "./Help";
import { useEffect, useState } from "react";
import {
  checksums, fieldKinds, moveItem, framingFits, modbusFraming, newCommandList, newModbus, parseParameters, references, renameMessage, renameParameter, renameVariable, uniqueName, valueFields,
  type Device, type Field, type Message, type Options, type Parameter, type Value,
} from "./model";
import { editDevice } from "./store";
import { ascii, Check, ConditionInput, Errors, Hex, IconButton, Name, Num, Row, Select, Text, ValueInput } from "./ui";
import { Registers } from "./Registers";
import { invoke } from "@tauri-apps/api/core";

type Edit = (change: (m: Message) => void, key?: string) => void;

const blankField = (kind: string, name?: string): Field => {
  switch (kind) {
    case "const": return { name, const: "00" };
    case "asciiNumber": return { name, type: kind, width: 6 };
    case "uint": case "int": case "length": return { name, type: kind, size: 1 };
    case "float": return { name, type: kind, size: 4 };
    case "bcd": return { name, type: kind, size: 2 };
    case "bits": return { type: kind, size: 1, parts: [{ name: `${name ?? "bit"}0`, bits: 8 }] };
    case "enum": return { name, type: kind, size: 1, values: { A: 0, B: 1 } };
    case "checksum": return { name, type: kind, algorithm: "sum8" };
    default: return { name, type: kind };
  }
};

function EnumValues({ value, onChange }: { value: Record<string, number>; onChange: (v: Record<string, number>) => void }) {
  const show = (v: Record<string, number>) => Object.entries(v).map(([k, n]) => `${k}=${n}`).join(", ");
  const [text, setText] = useState(show(value));
  const parse = (t: string) => {
    const pairs = t.split(",").map((p) => p.trim()).filter(Boolean).map((p) => p.match(/^(.+?)\s*=\s*(-?\d+)$/));
    return pairs.length && pairs.every(Boolean) ? Object.fromEntries(pairs.map((m) => [m![1], Number(m![2])])) : null;
  };
  useEffect(() => setText((t) => (JSON.stringify(parse(t)) === JSON.stringify(value) ? t : show(value))), [value]);
  return (
    <input type="text" aria-label={tr("Danh sách mã")} className={parse(text) ? "" : "bad"} value={text}
      onChange={(e) => { setText(e.target.value); const v = parse(e.target.value); if (v) onChange(v); }} />
  );
}

/** Những ô riêng của từng loại trường. */
function FieldDetails({ field: f, names, put, refs }: { field: Field; names: string[]; put: (c: Partial<Field>, key?: string) => void; refs: string[] }) {
  const kind = f.const !== undefined ? "const" : (f.type ?? "string");
  const num = (k: keyof Field, label: string, fallback?: number) => (
    <label className="mini"><span>{label}</span><Num label={label} value={f[k] as number} fallback={fallback} onChange={(v) => put({ [k]: v }, k)} /></label>
  );
  const endian = (f.size ?? 1) > 1 && (
    <label className="mini"><span>{tr("Thứ tự byte")}</span><Select label={tr("Thứ tự byte")} value={f.endian ?? "big"} options={[["big", tr("Cao trước")], ["little", tr("Thấp trước")]]} onChange={(v) => put({ endian: v })} /></label>
  );
  const range = (["from", "to"] as const).map((k) => (
    <label className="mini" key={k}>
      <span>{k === "from" ? tr("Tính từ") : tr("Đến")}</span>
      <Select label={k === "from" ? tr("Tính từ trường") : tr("Đến trường")} value={f[k] ?? ""} options={[["", k === "from" ? tr("trường đầu") : tr("trường ngay trước")], ...names.map((n): [string, string] => [n, n])]} onChange={(v) => put({ [k]: v || undefined })} />
    </label>
  ));
  const hexText = <Check checked={!!f.asciiHex} onChange={(v) => put({ asciiHex: v || undefined })}>{tr("Viết bằng chữ số hex")}</Check>;
  switch (kind) {
    case "const": return <label className="mini"><span>{tr("Byte")}</span><Hex label={tr("Byte hằng số")} value={f.const} onChange={(v) => put({ const: v ?? "" }, "const")} /></label>;
    case "string": case "bytes": return <><label className="mini"><span>{tr("Số byte")}</span><Num label={tr("Số byte")} value={f.length} placeholder={tr("tự do")} onChange={(length) => put({ length }, "length")} /></label>{f.length !== undefined && kind === "string" && <label className="mini"><span>{tr("Byte đệm")}</span><Hex label={tr("Byte đệm")} placeholder="20" value={f.pad} onChange={(pad) => put({ pad }, "pad")} /></label>}</>;
    case "asciiNumber": return <>{num("width", tr("Số ký tự"))}{num("decimals", tr("Số lẻ"), 0)}</>;
    case "uint": case "int": return <>{num("size", tr("Số byte"))}{endian}</>;
    case "float": return <>{num("size", tr("Số byte (4 hoặc 8)"))}{endian}</>;
    case "bcd": return <>{num("size", tr("Số byte"))}</>;
    case "enum": return <>{num("size", tr("Số byte"))}{endian}<label className="mini wide"><span>{tr("Tên = mã, cách nhau dấu phẩy")}</span><EnumValues value={f.values ?? {}} onChange={(values) => put({ values }, "values")} /></label></>;
    case "length": return <>{num("size", tr("Số byte"))}{endian}{range}{num("adjust", tr("Cộng thêm"), 0)}{hexText}</>;
    case "checksum": return (
      <>
        <label className="mini"><span>{tr("Thuật toán")}</span>
          <Select label={tr("Thuật toán")} value={f.crc ? "crc" : f.algorithm} options={[...checksums.map((c): [string, string] => [c, c]), ["crc", tr("CRC tự khai báo")]]}
            onChange={(v) => put(v === "crc" ? { algorithm: undefined, crc: { width: 16, poly: "1021", init: "FFFF" } } : { algorithm: v, crc: undefined })} />
        </label>
        {f.crc && (
          <>
            <label className="mini"><span>{tr("Số bit")}</span><Num label={tr("Số bit CRC")} value={f.crc.width} onChange={(width) => put({ crc: { ...f.crc!, width: width ?? 0 } }, "crc.w")} /></label>
            {(["poly", "init", "xorout"] as const).map((k) => <label className="mini" key={k}><span>{k}</span><Text className="mono" label={`CRC ${k}`} value={f.crc![k]} onChange={(v) => put({ crc: { ...f.crc!, [k]: k === "xorout" ? v : (v ?? "") } }, `crc.${k}`)} /></label>)}
            <Check checked={!!f.crc.reflect} onChange={(reflect) => put({ crc: { ...f.crc!, reflect } })}>{tr("Đảo bit")}</Check>
          </>
        )}
        {endian}{range}
        <label className="mini"><span>{tr("Tính thêm byte trước")}</span><Hex label={tr("Tính thêm byte trước")} placeholder={tr("không")} value={f.prefix} onChange={(prefix) => put({ prefix }, "prefix")} /></label>
        <label className="mini"><span>{tr("Tính thêm byte sau")}</span><Hex label={tr("Tính thêm byte sau")} placeholder={tr("không")} value={f.suffix} onChange={(suffix) => put({ suffix }, "suffix")} /></label>
        {hexText}
      </>
    );
    case "bits": return (
      <>
        {num("size", tr("Số byte"))}{endian}
        <div className="parts">
          <span className="hint">{tr("Từ bit cao xuống bit thấp")}</span>
          {(f.parts ?? []).map((p, i) => {
            const part = (c: object, key: string) => put({ parts: f.parts!.map((x, j) => (j === i ? { ...x, ...c } : x)) }, `part${i}.${key}`);
            return (
              <div className="line" key={i}>
                <Text label={tr("Tên phần bit {0}", i + 1)} value={p.name} onChange={(v) => part({ name: v ?? "" }, "name")} />
                <Num label={tr("Số bit phần {0}", i + 1)} value={p.bits} onChange={(v) => part({ bits: v ?? 0 }, "bits")} />
                <ValueInput label={tr("Giá trị phần {0}", i + 1)} value={p.value} refs={refs} onChange={(value) => part({ value }, "value")} />
                <IconButton icon="remove" label={tr("Xoá phần bit {0}", i + 1)} disabled={f.parts!.length < 2} onClick={() => put({ parts: f.parts!.filter((_, j) => j !== i) })} />
              </div>
            );
          })}
          <button type="button" onClick={() => put({ parts: [...(f.parts ?? []), { name: uniqueName("bit", (f.parts ?? []).map((p) => p.name)).replace(" ", ""), bits: 1 }] })}>{tr("Thêm phần bit")}</button>
        </div>
      </>
    );
    default: return null;
  }
}

function Fields({ message, edit, refs }: { message: Message; edit: Edit; refs: string[] }) {
  const fields = message.fields ?? [];
  const names = fields.map((f) => f.name).filter((n): n is string => !!n);
  return (
    <>
      <Check checked={message.framed ?? true} onChange={(v) => edit((m) => void (m.framed = v ? undefined : false))}>{tr("Bọc trong khung của thiết bị khi gửi")}</Check>
      <ol className="fields">
        {fields.map((f, i) => {
          const kind = f.const !== undefined ? "const" : (f.type ?? "string");
          const put = (c: Partial<Field>, key?: string) => edit((m) => void (m.fields![i] = { ...m.fields![i], ...c }), key && `f${i}.${key}`);
          return (
            <li key={i}>
              <div className="line">
                {kind !== "bits" && <Text className="fieldname" label={tr("Tên trường {0}", i + 1)} placeholder={tr("tên trường")} value={f.name} onChange={(name) => put({ name }, "name")} />}
                <Select label={tr("Loại trường {0}", i + 1)} value={kind} options={fieldKinds()} onChange={(k) => edit((m) => void (m.fields![i] = { ...blankField(k, f.name), if: f.if }))} />
                {!["const", "bits", "length", "checksum"].includes(kind) && <ValueInput label={tr("Giá trị khi gửi {0}", i + 1)} placeholder={tr("giá trị khi gửi")} value={f.value} refs={refs} onChange={(value) => put({ value }, "value")} />}
                <span className="spring" />
                <IconButton icon="up" label={tr("Đưa trường {0} lên", i + 1)} disabled={i === 0} onClick={() => edit((m) => moveItem(m.fields!, i, -1))} />
                <IconButton icon="down" label={tr("Đưa trường {0} xuống", i + 1)} disabled={i === fields.length - 1} onClick={() => edit((m) => moveItem(m.fields!, i, 1))} />
                <IconButton icon="remove" label={tr("Xoá trường {0}", i + 1)} onClick={() => edit((m) => void m.fields!.splice(i, 1))} />
              </div>
              <div className="line details">
                <FieldDetails field={f} names={names.filter((n) => n !== f.name)} put={put} refs={refs} />
                <Check checked={!!f.if} onChange={(v) => put({ if: v ? { left: refs[0] ?? "", op: "==", right: 1 } : undefined })}>{tr("Chỉ gửi khi")}</Check>
                {f.if && <ConditionInput value={f.if} refs={refs} onChange={(c) => put({ if: c }, "if")} />}
              </div>
            </li>
          );
        })}
      </ol>
      <button type="button" onClick={() => edit((m) => void (m.fields = [...(m.fields ?? []), blankField("string", uniqueName("data", names).replace(" ", ""))]))}>{tr("Thêm trường")}</button>
    </>
  );
}

const paramKinds = (): Options => [["range", tr("Số trong khoảng")], ["hexMax", tr("Chuỗi hex")], ["info", tr("Chỉ đọc")], ["reset", tr("Khôi phục mặc định")], ["free", tr("Giá trị bất kỳ")]];
const paramKind = (p: Parameter) => (p.reset ? "reset" : p.info ? "info" : p.range !== undefined ? "range" : p.hexMax !== undefined ? "hexMax" : "free");

function CommandList({ index, name, message, edit }: { index: number; name: string; message: Message; edit: Edit }) {
  const [paste, setPaste] = useState<string | null>(null);
  const [bad, setBad] = useState<string[]>([]);
  const parameters = message.parameters ?? {};
  const names = Object.keys(parameters);
  const syntax = (k: string, label: string, isNumber = false) => (
    <Row label={label}>
      {isNumber ? <Num value={message.syntax?.[k]} onChange={(v) => edit((m) => void (m.syntax![k] = v ?? 0), `s.${k}`)} />
        : <input type="text" className="char mono" maxLength={1} aria-label={label} value={message.syntax?.[k] ?? ""} onChange={(e) => edit((m) => void (m.syntax![k] = e.target.value), `s.${k}`)} />}
    </Row>
  );
  const reply = (k: string, label: string) => <Row label={label}><Hex value={message.reply?.[k]} onChange={(v) => edit((m) => void (m.reply![k] = v ?? ""), `r.${k}`)} /></Row>;
  const put = (p: string, c: Partial<Parameter>, key?: string) => edit((m) => void (m.parameters![p] = { ...m.parameters![p], ...c }), key && `p.${p}.${key}`);
  const add = () => {
    const { parameters: found, bad } = parseParameters(paste ?? "");
    if (Object.keys(found).length) edit((m) => void (m.parameters = { ...m.parameters, ...found }));
    setBad(bad);
    setPaste(bad.length ? bad.join("\n") : null);
  };
  return (
    <>
      <p className="note">
        {tr("Dành cho thiết bị nhận lệnh dạng chữ, mỗi lệnh gồm tên tham số và giá trị, như máy quét Newland: @SCNENA0 đặt SCNENA bằng 0, @SCNENA* hỏi giá trị. FrameLab tự lưu giá trị và tự trả lời.")}
      </p>
      <details>
        <summary>{tr("Cú pháp lệnh và mã trả lời")}</summary>
        <div className="grid2">
          <div>
            {syntax("permanent", tr("Lệnh lưu lâu dài"))}{syntax("temporary", tr("Lệnh lưu tạm"))}{syntax("itemSeparator", tr("Ngăn các lệnh cùng nhóm"))}{syntax("groupSeparator", tr("Ngăn các nhóm"))}
            {syntax("tagLength", tr("Số ký tự nhóm"), true)}{syntax("nameLength", tr("Số ký tự tên"), true)}
          </div>
          <div>
            {syntax("queryCurrent", tr("Hỏi giá trị hiện tại"))}{syntax("queryDefault", tr("Hỏi giá trị mặc định"))}{syntax("queryRange", tr("Hỏi khoảng hợp lệ"))}
            {reply("ok", tr("Trả lời thành công"))}{reply("badValue", tr("Trả lời sai giá trị"))}{reply("unknown", tr("Trả lời không hiểu lệnh"))}
          </div>
        </div>
      </details>
      <h3>{tr("Tham số")}</h3>
      {names.length > 0 && (
        <table className="params">
          <thead><tr><th>{tr("Tên")}</th><th>{tr("Loại")}</th><th>{tr("Mặc định")}</th><th>{tr("Giới hạn")}</th><th>{tr("Liệt kê")}</th><th>{tr("Ghi chú")}</th><th /></tr></thead>
          <tbody>
            {names.map((p) => {
              const v = parameters[p];
              const kind = paramKind(v);
              return (
                <tr key={p}>
                  <td><Name className="mono" label={tr("Tên tham số {0}", p)} value={p} taken={names} onChange={(to) => editDevice(index, (d) => renameParameter(d, name, p, to))} /></td>
                  <td><Select label={tr("Loại tham số {0}", p)} value={kind} options={paramKinds()} onChange={(k) => edit((m) => {
                    const { default: d, listed, note } = m.parameters![p];
                    m.parameters![p] = { default: d, listed, note, ...(k === "range" ? { range: "0-1" } : k === "hexMax" ? { hexMax: 10 } : k === "info" ? { info: true } : k === "reset" ? { reset: true, listed: false } : {}) };
                  })} /></td>
                  <td>{kind !== "reset" && <Text className="mono" label={tr("Mặc định {0}", p)} value={v.default} onChange={(d) => put(p, { default: d }, "default")} />}</td>
                  <td>
                    {kind === "range" && <Text className="mono" label={tr("Khoảng {0}", p)} placeholder={tr("0-1 hoặc 0|2-4")} value={v.range} onChange={(range) => put(p, { range: range ?? "" }, "range")} />}
                    {kind === "hexMax" && <Num label={tr("Số byte tối đa {0}", p)} value={v.hexMax} onChange={(hexMax) => put(p, { hexMax: hexMax ?? 0 }, "hexMax")} />}
                  </td>
                  <td><input type="checkbox" aria-label={tr("Hiện {0} khi hỏi cả nhóm", p)} checked={v.listed ?? true} onChange={(e) => put(p, { listed: e.target.checked ? undefined : false })} /></td>
                  <td><Text label={tr("Ghi chú {0}", p)} value={v.note} onChange={(note) => put(p, { note }, "note")} /></td>
                  <td><IconButton icon="remove" label={tr("Xoá tham số {0}", p)} onClick={() => edit((m) => void delete m.parameters![p])} /></td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
      <div className="line">
        <button type="button" onClick={() => edit((m) => {
          const length = (m.syntax?.tagLength ?? 3) + (m.syntax?.nameLength ?? 3);
          let i = 1;
          const next = () => "P" + String(i).padStart(length - 1, "0");
          while (m.parameters?.[next()]) i++;
          m.parameters = { ...m.parameters, [next()]: { default: "0", range: "0-1" } };
        })}>{tr("Thêm tham số")}</button>
        <button type="button" onClick={() => setPaste(paste === null ? "" : null)}>{tr("Dán nhiều dòng")}</button>
      </div>
      {paste !== null && (
        <div className="paste">
          <p className="note">{tr("Mỗi dòng: tên, giá trị mặc định, khoảng. Dán thẳng từ bảng tính cũng được. Ví dụ:")}</p>
          <pre>{"SCNENA 1 0-1\nSCNMOD 2 0|2-4|7|15\nTSUSET 0D hex 7\nQRYPDN EM27 "}{tr("chỉ đọc")}{"\nFACDEF "}{tr("khôi phục")}</pre>
          <textarea aria-label={tr("Danh sách tham số")} rows={8} className="mono" value={paste} onChange={(e) => setPaste(e.target.value)} />
          {bad.length > 0 && <p className="errors">{tr("Còn {0} dòng chưa hiểu, sửa rồi thêm lại.", bad.length)}</p>}
          <button type="button" className="primary" disabled={!paste.trim()} onClick={add}>{tr("Thêm các tham số này")}</button>
        </div>
      )}
    </>
  );
}

function useEncoded(device: Device, message: string, enabled: boolean) {
  const [result, setResult] = useState<{ hex?: string; error?: string }>({});
  useEffect(() => {
    if (!enabled) return setResult({});
    let live = true;
    const timer = setTimeout(() => {
      invoke<string>("preview_encode", { device, message, with: [] }).then((hex) => live && setResult({ hex }), (e) => live && setResult({ error: String(e) }));
    }, 150);
    return () => { live = false; clearTimeout(timer); };
  }, [device, message, enabled]);
  return result;
}

export const HexView = ({ hex }: { hex: string }) => <div className="hexview"><code>{hex}</code><code className="ascii">{ascii(hex)}</code></div>;

type Decoded = { kind: "message" | "unmatched" | "junk"; name?: string; hex: string; fields?: [string, string][]; reply?: string | null; reasons?: string[] };
function Decoder({ device }: { device: Device }) {
  const [text, setText] = useState("");
  const [result, setResult] = useState<{ rows?: Decoded[]; error?: string }>({});
  useEffect(() => {
    if (!text.trim()) return setResult({});
    let live = true;
    const timer = setTimeout(() => invoke<Decoded[]>("preview_decode", { device, text }).then((rows) => live && setResult({ rows }), (e) => live && setResult({ error: String(e) })), 200);
    return () => { live = false; clearTimeout(timer); };
  }, [device, text]);
  return (
    <section className="decoder">
      <h3>{tr("Thử với dữ liệu nhận được")}</h3>
      <Hex label={tr("Dữ liệu thử")} placeholder={tr("dán byte hex phần mềm gửi tới, ví dụ 7E 01 30…")} value={text} onChange={(v) => setText(v ?? "")} />
      {result.error && <p className="errors">{result.error}</p>}
      {result.rows?.length === 0 && <p className="note">{tr("Chưa đủ một khung.")}</p>}
      {result.rows?.map((r, i) => (
        <div className={`decoded ${r.kind}`} key={i}>
          <strong>{r.kind === "message" ? r.name : r.kind === "unmatched" ? tr("Không khớp bản tin nào") : tr("Bị bỏ qua")}</strong>
          <HexView hex={r.hex} />
          {!!r.fields?.length && <dl>{r.fields.map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>}
          {r.reply && <><span className="hint">{tr("Tự trả lời")}</span><HexView hex={r.reply} /></>}
          {!!r.reasons?.length && <ul className="errors">{r.reasons.map((x, j) => <li key={j}>{x}</li>)}</ul>}
        </div>
      ))}
    </section>
  );
}

function MessageEditor({ index, device, name, onRename, onRemove }: { index: number; device: Device; name: string; onRename: (to: string) => void; onRemove: () => void }) {
  const message = device.messages![name];
  const edit: Edit = (change, key) => editDevice(index, (d) => change(d.messages![name]), key && `m.${name}.${key}`);
  const kind = message.type ?? "fields";
  const { hex, error } = useEncoded(device, name, kind === "fields" && !!message.fields?.length);
  const missing = valueFields(message).filter((f) => f.value === undefined);
  return (
    <section className="editor">
      <div className="line heading">
        <Name className="title" label={tr("Tên bản tin")} value={name} taken={Object.keys(device.messages!)} pattern={/^(?!msg$)[^.]+$/} onChange={onRename} />
        <Select label={tr("Loại bản tin")} value={kind} options={[["fields", tr("Các trường nối tiếp")], ["commandList", tr("Bộ lệnh đọc/ghi tham số")], ["modbus", tr("Bảng thanh ghi Modbus")]]}
          onChange={(k) => editDevice(index, (d) => void (d.messages![name] = k === "commandList" ? newCommandList() : k === "modbus" ? newModbus() : { fields: [] }))} />
        {kind !== "fields" && <HelpButton topic={kind === "modbus" ? "modbus" : "parameters"} />}
        <span className="spring" />
        <button type="button" onClick={onRemove}>{tr("Xoá bản tin")}</button>
      </div>
      <Errors item={device.name} prefix={`messages.${name}`} />
      {kind === "modbus" ? <Registers index={index} name={name} device={device} message={message} edit={edit} refs={references(device)} /> : kind === "commandList" ? <CommandList index={index} name={name} message={message} edit={edit} /> : <Fields message={message} edit={edit} refs={references(device)} />}
      {hex !== undefined && <div className="preview"><span className="label">{tr("Byte sẽ gửi")}</span><HexView hex={hex} /></div>}
      {error && !missing.length && <p className="note">{tr("Chưa xem trước được: {0}", error)}</p>}
      {error && missing.length > 0 && <p className="note">{tr("Trường {0} chưa có giá trị khi gửi. Điền ở đây, hoặc điền ở hành động gửi trong luồng. Bản tin chỉ để nhận thì không cần.", missing.map((f) => f.name).join(", "))}</p>}
    </section>
  );
}

const varKinds = (): Options => [["string", tr("Chữ")], ["number", tr("Số")], ["boolean", tr("Đúng/sai")]];
const convert = (v: Value, kind: string): Value => (kind === "string" ? String(v) : kind === "number" ? Number(v) || 0 : v === true || v === "true" || v === 1);
export const newVariableName = (taken: string[]) => { let i = 1; while (taken.includes(`${tr("bien")}${i}`)) i++; return `${tr("bien")}${i}`; };
function Variables({ index, device }: { index: number; device: Device }) {
  const taken = [...Object.keys(device.variables ?? {}), ...Object.keys(device.sessionVariables ?? {})];
  const table = (group: "variables" | "sessionVariables", title: string, note: string) => (
    <section>
      <h3>{title}</h3>
      <p className="note">{note}</p>
      {Object.entries(device[group] ?? {}).map(([k, v]) => {
        const put = (to: Value, key?: string) => editDevice(index, (d) => void (d[group]![k] = to), key && `v.${k}`);
        return (
          <div className="line" key={k}>
            <Name className="mono" label={tr("Tên biến {0}", k)} value={k} taken={taken} pattern={/^[\p{L}\p{N}_]+$/u} onChange={(to) => editDevice(index, (d) => renameVariable(d, group, k, to))} />
            <Select label={tr("Kiểu biến {0}", k)} value={typeof v} options={varKinds()} onChange={(kind) => put(convert(v, kind))} />
            {typeof v === "string" && <Text label={tr("Giá trị biến {0}", k)} placeholder={tr("rỗng")} value={v} onChange={(t) => put(t ?? "", "v")} />}
            {typeof v === "number" && <Num label={tr("Giá trị biến {0}", k)} value={v} onChange={(n) => put(n ?? 0, "v")} />}
            {typeof v === "boolean" && <Select label={tr("Giá trị biến {0}", k)} value={String(v)} options={[["true", tr("đúng")], ["false", tr("sai")]]} onChange={(b) => put(b === "true")} />}
            <IconButton icon="remove" label={tr("Xoá biến {0}", k)} onClick={() => editDevice(index, (d) => void delete d[group]![k])} />
          </div>
        );
      })}
      <Errors item={device.name} prefix={`${group}.`} />
      <button type="button" onClick={() => editDevice(index, (d) => void (d[group] = { ...d[group], [newVariableName(taken)]: "" }))}>{tr("Thêm biến")}</button>
    </section>
  );
  return (
    <div className="editor">
      {table("variables", tr("Biến của thiết bị"), tr("Dùng chung cho mọi kết nối. Bản tin và luồng lấy giá trị bằng $tên. Khi đang chạy, đổi giá trị ở tab Điều khiển."))}
      {table("sessionVariables", tr("Biến của từng kết nối"), tr("Mỗi phần mềm kết nối tới có một bản riêng, mất khi ngắt."))}
    </div>
  );
}

export function Messages({ index, device }: { index: number; device: Device }) {
  const names = Object.keys(device.messages ?? {});
  const [chosen, setChosen] = useState<string | null>(names[0] ?? null);
  const current = chosen === "$" ? "$" : chosen !== null && names.includes(chosen) ? chosen : (names[0] ?? null);
  const add = (make: () => Message, base: string) => {
    const name = uniqueName(base, names);
    editDevice(index, (d) => {
      d.messages = { ...d.messages, [name]: make() };
      // Thiết bị còn trống thì đặt luôn cách chia khung cho Modbus.
      if (d.messages[name].type === "modbus" && !names.length && !framingFits(d.framing, "rtu")) d.framing = modbusFraming("rtu");
    });
    setChosen(name);
  };
  return (
    <div className="split">
      <nav className="sublist" aria-label={tr("Bản tin")}>
        {names.map((n) => <button key={n} type="button" className={n === current ? "current" : ""} aria-current={n === current} onClick={() => setChosen(n)}>{n}</button>)}
        <button type="button" className="add" onClick={() => add(() => ({ fields: [] }), tr("Bản tin"))}>{tr("Thêm bản tin")}</button>
        <button type="button" className="add" onClick={() => add(newCommandList, tr("Lệnh"))}>{tr("Thêm bộ lệnh tham số")}</button>
        <button type="button" className="add" onClick={() => add(newModbus, tr("Thanh ghi"))}>{tr("Thêm bảng Modbus")}</button>
        <hr />
        <button type="button" className={current === "$" ? "current" : ""} aria-current={current === "$"} onClick={() => setChosen("$")}>{tr("Biến")}</button>
      </nav>
      <div className="page">
        {current === "$" ? <Variables index={index} device={device} /> : current === null ? (
          <div className="empty"><h2>{tr("Chưa có bản tin")}</h2><p>{tr("Bản tin mô tả các byte mà thiết bị nhận hoặc gửi. Khai báo từng trường, FrameLab sẽ tự nhận ra và tự dựng byte.")}</p></div>
        ) : (
          <MessageEditor key={current} index={index} device={device} name={current}
            onRename={(to) => { editDevice(index, (d) => renameMessage(d, current, to)); setChosen(to); }}
            onRemove={() => editDevice(index, (d) => void delete d.messages![current])} />
        )}
        {current !== "$" && names.length > 0 && <Decoder device={device} />}
      </div>
    </div>
  );
}
