import { tr } from "./i18n";
import { useEffect, useId, useState, type ReactNode } from "react";
import { escapeText, unescapeText, type Condition, type Options, type Value } from "./model";
import { useStore } from "./store";

export function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className="row">
      <span className="label">{label}</span>
      {children}
      {hint && <span className="hint">{hint}</span>}
    </label>
  );
}

type Common = { label?: string; placeholder?: string; disabled?: boolean; className?: string; list?: string };
/** Ô chữ; rỗng thì trả undefined để bỏ khỏi file project. */
export function Text({ value, onChange, label, ...rest }: Common & { value?: string; onChange: (v: string | undefined) => void }) {
  const [draft, setDraft] = useState("");
  const shown = unescapeText(draft) === (value ?? "") ? draft : escapeText(value ?? "");
  return <input type="text" aria-label={label} spellCheck={false} value={shown} onChange={(e) => { setDraft(e.target.value); onChange(unescapeText(e.target.value) || undefined); }} {...rest} />;
}
export const Hex = (p: Parameters<typeof Text>[0]) => <Text placeholder={tr("hex, ví dụ 0D 0A")} {...p} className={`mono ${p.className ?? ""}`} />;

export function Num({ value, onChange, label, fallback, ...rest }: Common & { value?: number; fallback?: number; onChange: (v: number | undefined) => void }) {
  const [text, setText] = useState(value?.toString() ?? "");
  useEffect(() => setText((t) => (Number(t) === value && t !== "" ? t : (value?.toString() ?? ""))), [value]);
  return (
    <input
      type="text" inputMode="numeric" aria-label={label} className="num" value={text} placeholder={fallback?.toString()} {...rest}
      onChange={(e) => {
        const t = e.target.value.trim();
        if (!/^-?\d*\.?\d*$/.test(t)) return;
        setText(t);
        if (t === "") onChange(undefined);
        else if (!Number.isNaN(Number(t))) onChange(Number(t));
      }}
    />
  );
}

export function Select({ value, options, onChange, label, disabled }: { value?: string; options: Options | string[]; onChange: (v: string) => void; label?: string; disabled?: boolean }) {
  const list = options.map((o) => (typeof o === "string" ? ([o, o] as [string, string]) : o));
  const missing = value !== undefined && !list.some(([v]) => v === value);
  return (
    <select aria-label={label} value={value ?? ""} disabled={disabled} onChange={(e) => onChange(e.target.value)}>
      {value === undefined && <option value="">{tr("Chọn…")}</option>}
      {missing && <option value={value}>{value ? tr("{0} (không có)", value) : tr("Chọn…")}</option>}
      {list.map(([v, l]) => <option key={v} value={v}>{l}</option>)}
    </select>
  );
}
const bauds = [300, 600, 1200, 2400, 4800, 9600, 14400, 19200, 28800, 38400, 57600, 115200, 230400, 460800, 921600].map(String);
/** Chọn từ các tốc độ thông dụng; "Khác…" cho thiết bị dùng tốc độ riêng. Dùng bên trong Row. */
export function Baud({ value = 9600, onChange }: { value?: number; onChange: (v: number) => void }) {
  const [other, setOther] = useState(false);
  const custom = other || !bauds.includes(String(value));
  return (
    <>
      <Select label="Baud" value={custom ? "other" : String(value)} options={[...bauds.map((b): [string, string] => [b, b]), ["other", tr("Khác…")]]} onChange={(v) => { setOther(v === "other"); if (v !== "other") onChange(Number(v)); }} />
      {custom && <span className="second"><Num label={tr("Baud khác")} value={value || undefined} onChange={(v) => onChange(v ?? 0)} /></span>}
    </>
  );
}
export function Check({ checked, onChange, children, disabled }: { checked: boolean; onChange: (v: boolean) => void; children: ReactNode; disabled?: boolean }) {
  return (
    <label className="check">
      <input type="checkbox" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
      <span>{children}</span>
    </label>
  );
}

/** Tên phải duy nhất, nên chỉ đổi khi rời ô hoặc bấm Enter. */
export function Name({ value, taken, onChange, label, disabled, pattern, className }: { value: string; taken: string[]; onChange: (v: string) => void; label: string; disabled?: boolean; pattern?: RegExp; className?: string }) {
  const [text, setText] = useState(value);
  useEffect(() => setText(value), [value]);
  const t = text.trim();
  const bad = t !== value && (!t || taken.includes(t) || (pattern && !pattern.test(t)));
  const commit = () => (bad ? setText(value) : t !== value && onChange(t));
  return (
    <input
      type="text" aria-label={label} spellCheck={false} disabled={disabled} className={`${className ?? ""} ${bad ? "bad" : ""}`} value={text}
      title={bad ? tr("Tên bị trùng hoặc không hợp lệ") : undefined} onChange={(e) => setText(e.target.value)} onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") commit();
        if (e.key === "Escape") setText(value);
      }}
    />
  );
}

/** "12" thành số, "007" và "1.50" giữ nguyên là chữ. */
export const toValue = (t: string): Value => (t !== "" && String(Number(t)) === t && Number.isFinite(Number(t)) ? Number(t) : t);
/** Giá trị hoặc tham chiếu "$tên", có gợi ý. */
export function ValueInput({ value, onChange, refs, label, placeholder }: { value?: Value; onChange: (v: Value | undefined) => void; refs: string[]; label: string; placeholder?: string }) {
  const id = useId();
  const [draft, setDraft] = useState("");
  const parsed = draft === "" ? undefined : toValue(unescapeText(draft));
  const text = parsed === value ? draft : escapeText(String(value ?? ""));
  const isRef = text.startsWith("$") && !text.startsWith("$$");
  return (
    <>
      <input
        type="text" list={id} aria-label={label} spellCheck={false} placeholder={placeholder ?? tr("giá trị hoặc $biến")} className={isRef ? "ref" : ""} value={text}
        onChange={(e) => {
          setDraft(e.target.value);
          onChange(e.target.value === "" ? undefined : toValue(unescapeText(e.target.value)));
        }}
      />
      <datalist id={id}>{refs.map((r) => <option key={r} value={r} />)}</datalist>
    </>
  );
}

const ops = (): Options => [["==", tr("bằng")], ["!=", tr("khác")], ["<", tr("nhỏ hơn")], ["<=", tr("nhỏ hơn hoặc bằng")], [">", tr("lớn hơn")], [">=", tr("lớn hơn hoặc bằng")]];
export function ConditionInput({ value, onChange, refs }: { value: Condition; onChange: (c: Condition) => void; refs: string[] }) {
  return (
    <div className="line">
      <ValueInput label={tr("Vế trái")} value={value.left} refs={refs} onChange={(left) => onChange({ ...value, left: left ?? "" })} />
      <Select label={tr("Phép so sánh")} value={value.op} options={ops()} onChange={(op) => onChange({ ...value, op })} />
      <ValueInput label={tr("Vế phải")} value={value.right} refs={refs} placeholder={tr("giá trị")} onChange={(right) => onChange({ ...value, right: right ?? "" })} />
    </div>
  );
}

/** Một phần trong khung của tính năng. */
export const Part = ({ title, children }: { title: string; children: ReactNode }) => <div className="part"><h3>{title}</h3>{children}</div>;

/** Màu cho nút bắt đầu hoặc dừng; đang xử lý thì cả hai cùng một vẻ. */
export const tone = (kind: "go" | "halt" | "warn" | "primary" | "danger" | "", busy = false) => (busy ? "working" : kind);

export function IconButton({ icon, label, onClick, disabled }: { icon: keyof typeof icons; label: string; onClick: () => void; disabled?: boolean }) {
  return (
    <button type="button" className={`icon ${icon}`} aria-label={label} title={label} disabled={disabled} onClick={onClick}>
      <Icon name={icon} />
    </button>
  );
}
const icons = {
  up: "M8 12V4M4.5 7.5 8 4l3.5 3.5", down: "M8 4v8M4.5 8.5 8 12l3.5-3.5", remove: "M4 4l8 8M12 4l-8 8", play: "M5 3.5v9l7.5-4.5z",
  stop: "M4.5 4.5h7v7h-7z", undo: "M6 4 3 7l3 3M3 7h6.5a3.5 3.5 0 0 1 0 7H7", redo: "m10 4 3 3-3 3M13 7H6.5a3.5 3.5 0 0 0 0 7H9",
  ok: "M3.5 8.5l3 3 6-7", info: "M8 7.2v5M8 3.9v.1", error: "M8 3v6.2M8 12.4v.1",
  use: "M8 2.5v7M5 6.8l3 3 3-3M2.5 10.5v3h11v-3", share: "M8 9.8v-7M5 5.5l3-3 3 3M2.5 10.5v3h11v-3",
  plus: "M8 3.5v9M3.5 8h9", help: "M5.5 6.2a2.5 2.5 0 1 1 3.7 2.2c-.8.5-1.2.9-1.2 1.8M8 12.9v.1",
};
export const Icon = ({ name }: { name: keyof typeof icons }) => (
  <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true"><path d={icons[name]} fill={name === "play" || name === "stop" ? "currentColor" : "none"} stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" /></svg>
);

/** Lỗi thuộc về phần đang xem. */
export function Errors({ item, prefix = "" }: { item: string; prefix?: string }) {
  const errors = useStore((s) => s.errors);
  const start = `${item} > ${prefix}`;
  const mine = errors.filter((e) => e.startsWith(start));
  if (!mine.length) return null;
  return <ul className="errors">{mine.map((e) => <li key={e}>{e.slice(item.length + 3)}</li>)}</ul>;
}

export const ascii = (hex: string) =>
  hex.split(" ").map((h) => { const c = parseInt(h, 16); return c >= 32 && c < 127 ? String.fromCharCode(c) : "·"; }).join("");
