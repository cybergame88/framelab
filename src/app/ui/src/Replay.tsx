import { tr } from "./i18n";
import { useState } from "react";
import type { Device, Transport } from "./model";
import { TransportForm } from "./Connection";
import { addDevice, call, toast, useStore } from "./store";
import { Check, Num, Row, Select, tone } from "./ui";

// Giữ lựa chọn khi chuyển trang.
let kept = { path: "", side: "b", speed: 1 as number | undefined, wait: true, transport: { type: "tcpServer", listen: "127.0.0.1:9100" } as Transport };

export function Replay() {
  const [o, setO] = useState(kept);
  const [busy, setBusy] = useState(false);
  const status = useStore((s) => s.replay);
  const put = (c: Partial<typeof kept>) => setO((kept = { ...o, ...c }));
  const run = async (command: string, args?: object) => {
    setBusy(true);
    await call(command, args as Record<string, unknown>);
    setBusy(false);
  };
  const learn = async () => {
    const l = await call<{ device: Device; notes: string[] }>("learn", { path: o.path });
    if (!l) return;
    addDevice((port) => ({ ...l.device, transport: { type: "tcpServer", listen: `127.0.0.1:${port}` } }));
    toast("ok", l.notes.join("\n"), 30000);
  };
  return (
    <div className="page columns">
      <section>
        <h2>{tr("Phát lại lưu lượng")}</h2>
        <p className="note">{tr("Dùng file ghi từ thiết bị, cầu nối hoặc nhật ký. FrameLab đóng vai một phía và gửi lại đúng các byte đã ghi.")}</p>
        <Row label={tr("File ghi")}><input type="text" className="mono" value={o.path} placeholder={tr("chưa chọn")} onChange={(e) => put({ path: e.target.value })} /></Row>
        <button type="button" onClick={async () => { const path = await call<string | null>("pick_capture"); if (path) put({ path }); }}>{tr("Chọn file…")}</button>
        <button type="button" disabled={!o.path} onClick={learn}>{tr("Tạo thiết bị giả lập từ file này")}</button>
        <p className="note">{tr("Thiết bị mới trả lời từng lệnh như trong bản ghi, theo thứ tự nào cũng được, và sửa tiếp được.")}</p>
        <Row label={tr("Đóng vai")}><Select label={tr("Đóng vai")} value={o.side} options={[["b", tr("Thiết bị (phía b)")], ["a", tr("Phần mềm (phía a)")]]} onChange={(side) => put({ side })} /></Row>
        <Check checked={o.wait} onChange={(wait) => put({ wait })}>{tr("Chờ phía kia gửi đủ như bản ghi rồi mới trả lời")}</Check>
        <Row label={tr("Tốc độ")} hint={tr("1 là đúng nhịp đã ghi, 2 là nhanh gấp đôi, 1000 là gần như không chờ.")}><Num value={o.speed} onChange={(speed) => put({ speed })} /></Row>
      </section>
      <section>
        <h2>{tr("Kết nối")}</h2>
        <TransportForm value={o.transport} disabled={!!status} onChange={(transport) => put({ transport })} />
      </section>
      <section>
        <h2>{tr("Chạy")}</h2>
        {status ? (
          <>
            <progress max={status.total || 1} value={status.sent} />
            <p role="status">
              {status.done ? tr("Đã phát xong.") + " " : ""}{tr("Đã gửi {0} trong {1} lượt, nhận {2} byte tại {3}.", status.sent, status.total, status.received, status.address)}
            </p>
            {status.firstDifference !== null ? <p className="errors">{tr("Phía kia gửi khác bản ghi từ byte thứ {0}.", status.firstDifference + 1)}</p> : status.received > 0 && <p>{tr("Phía kia gửi giống bản ghi tới lúc này.")}</p>}
            <button type="button" className={tone(status.done ? "" : "halt", busy)} disabled={busy} onClick={() => run("stop_replay")}>{tr("Dừng phát lại")}</button>
          </>
        ) : (
          <button type="button" className={tone("go", busy)} disabled={busy || !o.path || !o.speed} onClick={() => run("start_replay", { path: o.path, side: o.side === "a" ? 0 : 1, speed: o.speed, wait: o.wait, transport: o.transport })}>
            {busy ? tr("Đang mở…") : tr("Bắt đầu phát lại")}
          </button>
        )}
      </section>
    </div>
  );
}
