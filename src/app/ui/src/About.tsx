import { useEffect, useState } from "react";
import { language, tr } from "./i18n";
import { call, checkUpdate, get, installUpdate, openHelp, setAutoUpdate, useStore } from "./store";
import type { Com0com } from "./Ports";
import { Check, tone } from "./ui";

type Info = { version: string; author: string; repository: string; windows: string; webview: string | null; bundled: boolean; webview_old: boolean; packaged: boolean; data: string; program: string };
type Driver = { com0com: Com0com | null } & ({ state: "ready"; version: string } | { state: "missing" } | { state: "broken"; why: string } | { state: "unsupported"; why: string });

/** Phần đầu của THIRD-PARTY-NOTICES.txt: mỗi thành phần một dòng "tên bản | giấy phép | địa chỉ". */
const components = (notices: string) =>
  notices.slice(0, notices.indexOf("=====")).split(/\r?\n/).map((l) => l.split("  |  ")).filter((c) => c.length === 3);

function Components() {
  const [notices, setNotices] = useState<string | null>();
  const [filter, setFilter] = useState("");
  const [full, setFull] = useState(false);
  useEffect(() => void call<string | null>("notices").then((n) => setNotices(n ?? null)), []);
  if (notices === undefined) return null;
  if (notices === null) return <p className="note">{tr("Không thấy file THIRD-PARTY-NOTICES.txt cạnh ứng dụng. File này có trong gói phát hành.")}</p>;
  const all = components(notices);
  const f = filter.trim().toLowerCase();
  const rows = all.filter((c) => !f || c.join(" ").toLowerCase().includes(f));
  return (
    <>
      <p className="note">{tr("FrameLab dùng {0} thành phần mã nguồn mở, đều cho phép dùng thương mại. Giao diện hiện bằng WebView2 của Microsoft.", all.length)}</p>
      <div className="line">
        <input type="search" aria-label={tr("Tìm thành phần")} placeholder={tr("Tìm thành phần")} value={filter} onChange={(e) => setFilter(e.target.value)} />
        <button type="button" aria-expanded={full} onClick={() => setFull(!full)}>{full ? tr("Xem danh sách") : tr("Xem toàn văn giấy phép")}</button>
      </div>
      {full ? <pre className="notices">{notices}</pre> : (
        <div className="notices">
          <table>
            <thead><tr><th>{tr("Tên")}</th><th>{tr("Giấy phép")}</th><th>{tr("Mã nguồn")}</th></tr></thead>
            <tbody>{rows.map((c) => <tr key={c[0]}><td>{c[0]}</td><td>{c[1]}</td><td className="mono">{c[2]}</td></tr>)}</tbody>
          </table>
        </div>
      )}
    </>
  );
}

function Updates({ packaged }: { packaged: boolean }) {
  const u = useStore((s) => s.update);
  if (!packaged) return <p className="note">{tr("Bản này không chạy từ gói phát hành, nên không tự cập nhật.")}</p>;
  const busy = u.progress !== null;
  const notes = u.release?.notes[language()] ?? u.release?.notes.en ?? [];
  return (
    <>
      {u.release ? (
        <>
          <h3>{tr("Có bản mới {0}", u.release.version)}</h3>
          {notes.length > 0 && <ul className="news">{notes.map((n) => <li key={n}>{n}</li>)}</ul>}
          {busy && <progress max={100} value={u.progress!} />}
          <div className="line">
            <button type="button" className={tone("go", busy)} disabled={busy} onClick={installUpdate}>{u.ready ? tr("Mở lại để dùng bản mới") : !busy ? tr("Cập nhật và mở lại") : u.progress! < 100 ? tr("Đang tải {0}%", u.progress) : tr("Đang cài bản mới…")}</button>
            <button type="button" disabled={busy} onClick={() => call("open_page", { page: "releases" })}>{tr("Tải bằng tay")}</button>
          </div>
          <p className="note">{tr("Các thiết bị đang chạy sẽ dừng, rồi FrameLab mở lại project này. Project và khoá của máy được giữ nguyên.")}</p>
        </>
      ) : (
        <div className="line">
          <button type="button" className={tone("", u.checking)} disabled={u.checking} onClick={() => checkUpdate()}>{u.checking ? tr("Đang hỏi bản mới…") : tr("Kiểm tra bản mới")}</button>
          {u.checked && !u.checking && <span role="status">{tr("Đang dùng bản mới nhất.")}</span>}
        </div>
      )}
      <Check checked={u.auto} onChange={setAutoUpdate}>{tr("Tự kiểm tra khi mở và mỗi ngày")}</Check>
    </>
  );
}

export function About() {
  const [info, setInfo] = useState<Info>();
  const [driver, setDriver] = useState<Driver>();
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    void call<Info>("about").then(setInfo);
    void call<Driver>("driver").then(setDriver);
  }, []);
  if (!info) return <div className="page" />;
  const webview = !info.webview ? tr("không rõ") : info.bundled ? tr("{0} (kèm trong gói)", info.webview) : info.webview;
  const drives = !driver ? "…" : driver.state === "ready" ? driver.version : driver.state === "missing" ? tr("chưa cài") : driver.state === "unsupported" ? (driver.com0com?.installed ? "" : tr("cần Windows 10 1903 trở lên")) : driver.why;
  const com0com = driver?.com0com;
  const both = [drives, com0com?.installed && `com0com ${com0com.version ?? ""}`].filter(Boolean).join(", ");
  const copy = async () => {
    // Không có đường dẫn nào, vì chúng thường chứa tên người dùng Windows.
    const p = get().project;
    const lines = [
      `FrameLab ${info.version}`, info.windows, `WebView2 ${info.webview ?? "?"}${info.bundled ? " (bundled)" : ""}`,
      `usbip-win2 ${!driver ? "?" : driver.state === "ready" ? driver.version : driver.state}`,
      ...(com0com ? [`com0com ${com0com.installed ? (com0com.version ?? "?") : "missing"}${com0com.problem ? " (problem)" : ""}, secure boot ${com0com.secureBoot ?? "none"}`] : []),
      `language ${language()}`,
      `devices ${p.devices?.length ?? 0}, bridges ${p.bridges?.length ?? 0}, running ${Object.keys(get().running).length}`,
    ];
    await navigator.clipboard.writeText(lines.join("\n"));
    setCopied(true);
  };
  return (
    <div className="page about">
      <section>
        <h1>FrameLab {info.version}</h1>
        <p>{tr("Giả lập thiết bị qua TCP và cổng COM, để viết và thử phần mềm giao tiếp khi không có thiết bị thật.")}</p>
        <div className="line">
          <button type="button" className="primary" onClick={() => openHelp("start")}>{tr("Mở hướng dẫn")}</button>
          <button type="button" onClick={() => openHelp("trouble")}>{tr("Khi gặp trục trặc")}</button>
          <button type="button" onClick={() => openHelp("privacy")}>{tr("Dữ liệu và bảo mật")}</button>
        </div>
      </section>
      <section>
        <h2>{tr("Dự án")}</h2>
        <dl className="facts">
          <div><dt>{tr("Tác giả")}</dt><dd>{info.author}</dd></div>
          <div><dt>{tr("Mã nguồn")}</dt><dd className="mono">{info.repository}</dd></div>
          <div><dt>{tr("Giấy phép")}</dt><dd>Apache-2.0</dd></div>
        </dl>
        <div className="line">
          <button type="button" onClick={() => call("open_page", { page: "repository" })}>{tr("Mở trang GitHub")}</button>
          <button type="button" onClick={() => call("open_page", { page: "issues" })}>{tr("Báo lỗi hoặc góp ý")}</button>
        </div>
        <p className="note">{tr("Mục báo lỗi trên GitHub ai cũng đọc được. Xem lại nhật ký và project trước khi gửi kèm.")}</p>
      </section>
      <section>
        <h2>{tr("Cập nhật")}</h2>
        <Updates packaged={info.packaged} />
      </section>
      <section>
        <h2>{tr("Máy này")}</h2>
        <dl className="facts">
          <div><dt>{tr("Phiên bản")}</dt><dd>{info.version}</dd></div>
          <div><dt>Windows</dt><dd>{info.windows}</dd></div>
          <div><dt>WebView2</dt><dd>{webview}</dd></div>
          <div><dt>{tr("Driver cổng COM ảo")}</dt><dd>{both}</dd></div>
          <div><dt>{tr("Thư mục chương trình")}</dt><dd className="mono">{info.program}</dd></div>
          <div><dt>{tr("Thư mục dữ liệu")}</dt><dd className="mono">{info.data}</dd></div>
        </dl>
        {info.webview_old && (
          <>
            <p className="errors">{tr("WebView2 kèm trong gói đã hơn sáu tháng tuổi, thiếu các bản vá bảo mật của Microsoft. Tự cập nhật không thay phần này.")}</p>
            <p>{tr("Tải gói đầy đủ (tên có -full) rồi giải nén vào một thư mục mới. Cài đặt và các máy đã ghép nối vẫn còn. Nếu đang bật “Mở FrameLab khi đăng nhập Windows” thì tắt rồi bật lại ở bản mới.")}</p>
            <div className="line"><button type="button" onClick={() => call("open_page", { page: "releases" })}>{tr("Mở trang tải")}</button></div>
          </>
        )}
        <div className="line">
          <button type="button" className={copied ? "go soft" : ""} onClick={copy}>{copied ? tr("Đã sao chép") : tr("Sao chép thông tin máy")}</button>
          <button type="button" onClick={() => call("open_folder", { data: false })}>{tr("Mở thư mục chương trình")}</button>
          <button type="button" onClick={() => call("open_folder", { data: true })}>{tr("Mở thư mục dữ liệu")}</button>
        </div>
        <p className="note">{tr("Phần sao chép dùng để gửi kèm khi báo lỗi. Nó không có đường dẫn, địa chỉ hay khoá của máy.")}</p>
      </section>
      <section>
        <h2>{tr("Thành phần mã nguồn mở")}</h2>
        <Components />
      </section>
    </div>
  );
}
