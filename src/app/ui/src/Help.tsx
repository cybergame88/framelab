// Hướng dẫn trong ứng dụng. Nội dung nằm ở help/*.md, mỗi ngôn ngữ một file, cùng thứ tự các phần.
// Cú pháp: "# mã | Tên" mở một chủ đề, "## Tên" mở một mục; bảng, danh sách, "> ghi chú" và khối ``` như Markdown.
// {{Chạy}} là nhãn trên giao diện, viết bằng tiếng Việt trong mọi file rồi được dịch như chính giao diện,
// Khối ``` có tên là hình, mỗi dòng chia bằng " | ":
//   chain   ô | dây | ô | dây | ô            sơ đồ kết nối; dây bắt đầu bằng ">" hoặc "<" là một chiều
//   bytes   frame, data hoặc check | hex | ý nghĩa; dòng không có "|" là tên của dải byte tiếp theo
//   talk    dòng đầu là hai bên; rồi ">", "<" hoặc "." | nội dung | ghi chú
//   pick    mã chủ đề, thêm ":số" để tới một mục | nhu cầu | gợi ý      thẻ dẫn tới chủ đề
//   shot x  chú thích                        ảnh help/img/<ngôn ngữ>-x.webp, chụp bằng e2e/pictures.mjs
// nên hướng dẫn luôn gọi đúng tên nút. {{Giao quyền cho {0}|PC-2}} điền giá trị cho nhãn; [[flow|Luồng]] dẫn tới chủ đề khác.
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import en from "./help/en.md?raw";
import vi from "./help/vi.md?raw";
import zh from "./help/zh.md?raw";
import { hasLabel, language, tr } from "./i18n";
import { get, goBack, openHelp, useStore, type View } from "./store";
import { IconButton } from "./ui";

const pictures = import.meta.glob<string>("./help/img/*.webp", { eager: true, query: "?url", import: "default" });

type Section = { title: string; lines: string[] };
type Topic = { id: string; title: string; sections: Section[] };

function parse(text: string): Topic[] {
  const topics: Topic[] = [];
  let code = false;
  for (const line of text.split(/\r?\n/)) {
    if (line.startsWith("```")) code = !code;
    const topic = !code && line.match(/^# (\w+) \| (.+)$/);
    if (topic) topics.push({ id: topic[1], title: topic[2], sections: [{ title: "", lines: [] }] });
    else if (!code && line.startsWith("## ")) topics.at(-1)!.sections.push({ title: line.slice(3), lines: [] });
    else topics.at(-1)?.sections.at(-1)!.lines.push(line);
  }
  return topics;
}
const parsed: Record<string, Topic[]> = {};
const topics = () => (parsed[language()] ??= parse({ vi, en, zh }[language()]));

/** Chủ đề nói về trang đang mở. */
export function topicOf(v: View): string {
  if (v.page === "device") return v.tab;
  return { topology: "start", replay: "log", remote: "remote", ports: "ports", plugins: "plugins", bridge: "bridge", help: "start", about: "privacy" }[v.page];
}

const marks = /`([^`]+)`|\{\{(.+?)\}\}|\[\[(\w+)\|(.+?)\]\]/g;
const label = (text: string) => {
  const [key, ...values] = text.split("|");
  return hasLabel(key) ? tr(key, ...values) : undefined;
};
/** Ô có thể để trống: "a | | b" là ba ô. */
const cells = (line: string) => line.split(/ \|(?= |$)/).map((c) => c.trim());
function inline(text: string): ReactNode[] {
  const out: ReactNode[] = [];
  let at = 0;
  for (const m of text.matchAll(marks)) {
    out.push(text.slice(at, m.index));
    at = m.index + m[0].length;
    const [, code, ui, topic, name] = m;
    if (code !== undefined) out.push(<code key={at}>{code}</code>);
    else if (ui !== undefined) out.push(<b key={at} className={label(ui) === undefined ? "missing" : "ui"}>{label(ui) ?? ui}</b>);
    else out.push(<button key={at} type="button" className="goto" data-topic={topic} onClick={() => openHelp(topic)}>{name}</button>);
  }
  return [...out, text.slice(at)];
}
const plain = (text: string) =>
  text.replace(marks, (_, code, ui, _topic, name) => code ?? (ui === undefined ? name : (label(ui) ?? ui))).replace(/^(\d+\. |- |> |\| ?)/, "").replace(/ ?\|$/, "").replaceAll(" | ", ": ");

function Bytes({ lines }: { lines: string[] }) {
  const strips: { name: string; parts: string[][] }[] = [];
  for (const l of lines) {
    if (!l.includes(" | ")) strips.push({ name: l, parts: [] });
    else (strips.at(-1) ?? strips[strips.push({ name: "", parts: [] }) - 1]).parts.push(cells(l));
  }
  return strips.map((s, i) => (
    <div className="strip" key={i}>
      {s.name && <p>{inline(s.name)}</p>}
      <div>{s.parts.map(([kind, hex, what], k) => <span key={k} className={kind}><b>{hex}</b><small>{inline(what)}</small></span>)}</div>
    </div>
  ));
}
function Talk({ lines }: { lines: string[] }) {
  const [left, right] = cells(lines[0]);
  return (
    <>
      <div className="sides"><b>{inline(left)}</b><b>{inline(right)}</b></div>
      {lines.slice(1).map((l, i) => {
        const [way, text, note] = cells(l);
        return <div key={i} className={way === ">" ? "say right" : way === "<" ? "say left" : "say"}><span>{inline(text)}</span>{note && <small>{inline(note)}</small>}</div>;
      })}
    </>
  );
}
function figure(name: string, lines: string[], key: number): ReactNode {
  const [kind, id] = name.split(" ");
  if (kind === "chain")
    return (
      <figure key={key} className="chain">
        {lines.map((l, i) => (
          <div key={i}>{cells(l).map((c, k) => (k % 2 ? <span key={k} className={`wire ${c[0] === ">" ? "to" : c[0] === "<" ? "from" : ""}`}><span>{inline(c.replace(/^[<>] ?/, ""))}</span></span> : <span key={k} className="node"><span>{inline(c)}</span></span>))}</div>
        ))}
      </figure>
    );
  if (kind === "bytes") return <figure key={key} className="bytes"><Bytes lines={lines} /></figure>;
  if (kind === "talk") return <figure key={key} className="talk"><Talk lines={lines} /></figure>;
  if (kind === "pick")
    return (
      <div key={key} className="picks">
        {lines.map((l, i) => { const [to, need, hint] = cells(l); const [topic, at] = to.split(":"); return <button key={i} type="button" className="goto" data-topic={topic} onClick={() => openHelp(topic, at ? Number(at) : undefined)}><b>{inline(need)}</b><span>{inline(hint)}</span></button>; })}
      </div>
    );
  const src = pictures[`./help/img/${language()}-${id}.webp`];
  return <figure key={key} className="shot">{src ? <img src={src} alt={plain(lines.join(" "))} /> : <span className="missing">{id}</span>}<figcaption>{inline(lines.join(" "))}</figcaption></figure>;
}

function blocks(lines: string[]): ReactNode[] {
  const out: ReactNode[] = [];
  for (let i = 0; i < lines.length; ) {
    const from = i;
    const take = (ok: (l: string) => boolean) => {
      while (i < lines.length && ok(lines[i])) i++;
      return lines.slice(from, i);
    };
    const line = lines[i];
    if (!line.trim()) i++;
    else if (line.startsWith("```")) {
      i++;
      while (i < lines.length && !lines[i].startsWith("```")) i++;
      const [name, body] = [line.slice(3).trim(), lines.slice(from + 1, i)];
      out.push(name ? figure(name, body, from) : <pre key={from}>{body.join("\n")}</pre>);
      i++;
    } else if (line.startsWith("|")) {
      const [head, , ...rows] = take((l) => l.startsWith("|")).map((l) => cells(l.slice(1, -1).trimEnd()));
      out.push(
        <table key={from}>
          <thead><tr>{head.map((c, k) => <th key={k}>{inline(c)}</th>)}</tr></thead>
          <tbody>{rows.map((r, n) => <tr key={n}>{r.map((c, k) => <td key={k}>{inline(c)}</td>)}</tr>)}</tbody>
        </table>,
      );
    } else if (/^\d+\. /.test(line)) out.push(<ol key={from}>{take((l) => /^\d+\. /.test(l)).map((l, n) => <li key={n}>{inline(l.replace(/^\d+\. /, ""))}</li>)}</ol>);
    else if (line.startsWith("- ")) out.push(<ul key={from}>{take((l) => l.startsWith("- ")).map((l, n) => <li key={n}>{inline(l.slice(2))}</li>)}</ul>);
    else if (line.startsWith("> ")) out.push(<p key={from} className="tip">{inline(line.slice(2))}</p>), i++;
    else out.push(<p key={from}>{inline(line)}</p>), i++;
  }
  return out;
}

/** Bỏ dấu và chữ hoa, giữ nguyên độ dài để biết vị trí trong câu gốc. */
const fold = (s: string) => [...s].map((c) => { const f = c.toLowerCase().normalize("NFD")[0]; return f === "đ" ? "d" : f.padEnd(c.length); }).join("");

type Hit = { topic: Topic; section: number; text: string; at: number; length: number };
function search(query: string): Hit[] {
  const phrase = fold(query).trim();
  const words = phrase.split(/\s+/).filter(Boolean);
  const hits: (Hit & { rank: number })[] = [];
  for (const topic of topics())
    topic.sections.forEach((s, section) => {
      const heading = fold(`${topic.title} ${s.title}`);
      let drawn = false; // chữ trong sơ đồ quá vụn để làm kết quả tìm
      const lines = s.lines.filter((l) => {
        if (l.startsWith("```")) return (drawn = /^```(chain|bytes|talk)/.test(l)), false;
        return !drawn && l.trim() && !l.startsWith("|-");
      }).map(plain);
      const all = `${heading} ${lines.map(fold).join(" ")}`;
      if (!lines.length || !words.every((w) => all.includes(w))) return;
      // Dòng có đúng cả cụm, hoặc chứa nhiều từ cần tìm nhất.
      const score = (l: string) => (fold(l).includes(phrase) ? 100 : words.filter((w) => fold(l).includes(w)).length);
      const text = lines.reduce((a, b) => (score(b) > score(a) ? b : a));
      const word = [phrase, ...words].find((w) => fold(text).includes(w)) ?? "";
      hits.push({ topic, section, text, at: word ? fold(text).indexOf(word) : 0, length: word.length, rank: (all.includes(phrase) ? 100 : 0) + words.filter((w) => heading.includes(w)).length });
    });
  return hits.sort((a, b) => b.rank - a.rank);
}

export function HelpButton({ topic }: { topic: string }) {
  return <IconButton icon="help" label={tr("Hướng dẫn: {0}", topics().find((t) => t.id === topic)?.title ?? topic)} onClick={() => openHelp(topic)} />;
}

export function Help({ topic: id, at }: { topic: string; at?: number }) {
  useStore((s) => s.lang);
  const back = useStore((s) => s.back);
  const [query, setQuery] = useState("");
  const article = useRef<HTMLDivElement>(null);
  const list = topics();
  const index = Math.max(0, list.findIndex((t) => t.id === id));
  const topic = list[index];
  const hits = useMemo(() => (query.trim() ? search(query) : null), [query, list]);
  useEffect(() => {
    setQuery("");
    const target = at ? article.current?.querySelector(`[data-section="${at}"]`) : null;
    if (target) target.scrollIntoView();
    else if (article.current) article.current.scrollTop = 0;
  }, [id, at]);
  // Bấm lại đúng mục đang mở thì chỉ cần đóng kết quả tìm.
  const go = (to: string, section?: number) => { setQuery(""); openHelp(to, section); };
  return (
    <div className="split">
      <nav className="sublist helplist" aria-label={tr("Hướng dẫn")}>
        <input type="search" aria-label={tr("Tìm trong hướng dẫn")} placeholder={tr("Tìm trong hướng dẫn")} value={query} onChange={(e) => setQuery(e.target.value)} onKeyDown={(e) => e.key === "Escape" && setQuery("")} />
        {list.map((t) => <button key={t.id} type="button" className={t === topic && !hits ? "current" : ""} aria-current={t === topic && !hits} onClick={() => go(t.id)}>{t.title}</button>)}
      </nav>
      <div className="page" ref={article}>
        {hits ? (
          <div className="article" role="status">
            <h1>{hits.length ? tr("{0} mục có “{1}”", hits.length, query.trim()) : tr("Không tìm thấy “{0}”", query.trim())}</h1>
            {!hits.length && <p>{tr("Thử từ khác hoặc ít từ hơn.")}</p>}
            <ul className="hits">
              {hits.map((h) => (
                <li key={`${h.topic.id}${h.section}`}>
                  <button type="button" onClick={() => go(h.topic.id, h.section)}>
                    <b>{h.topic.title}{h.section > 0 && ` › ${h.topic.sections[h.section].title}`}</b>
                    <span>{h.text.slice(0, h.at)}<mark>{h.text.slice(h.at, h.at + h.length)}</mark>{h.text.slice(h.at + h.length)}</span>
                  </button>
                </li>
              ))}
            </ul>
          </div>
        ) : (
          <article className="article" key={topic.id}>
            {back && <button type="button" className="back" onClick={goBack}>{tr("Quay lại trang trước")}</button>}
            <h1>{topic.title}</h1>
            {topic.sections.length > 4 && (
              <nav className="toc" aria-label={tr("Trong phần này")}>
                {topic.sections.map((s, i) => i > 0 && <button key={i} type="button" onClick={() => article.current?.querySelector(`[data-section="${i}"]`)?.scrollIntoView({ behavior: "smooth" })}>{s.title}</button>)}
              </nav>
            )}
            {topic.sections.map((s, i) => <section key={i} data-section={i}>{s.title && <h2>{s.title}</h2>}{blocks(s.lines)}</section>)}
            <footer>
              {index > 0 && <button type="button" onClick={() => go(list[index - 1].id)}>← {list[index - 1].title}</button>}
              <span className="spring" />
              {index < list.length - 1 && <button type="button" onClick={() => go(list[index + 1].id)}>{list[index + 1].title} →</button>}
            </footer>
          </article>
        )}
      </div>
    </div>
  );
}

/** F1 và nút trên thanh công cụ: phần nói về trang đang mở. */
export const helpHere = () => { const v = get().view; if (v.page !== "help") openHelp(topicOf(v)); };
