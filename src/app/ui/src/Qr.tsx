import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { tr } from "./i18n";

/** Số điểm ảnh cho mỗi ô: lúc hiện, và lúc sao chép để ảnh gửi qua chat vẫn đọc được sau khi bị nén. */
const SHOWN = 3;
const COPIED = 8;

/** Luôn đen trên trắng, kể cả ở nền tối. */
export function QrImage({ code }: { code: string }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [rows, setRows] = useState<string[] | null>(null);
  const [state, setState] = useState("");
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    let live = true;
    setRows(null);
    setState("");
    setCopied(false);
    invoke<string[] | null>("draw_qr", { code }).then((r) => live && setRows(r), () => {});
    return () => void (live = false);
  }, [code]);
  useEffect(() => {
    const c = canvas.current;
    if (!c || !rows) return;
    c.width = c.height = rows.length * COPIED;
    const g = c.getContext("2d")!;
    g.fillStyle = "#fff";
    g.fillRect(0, 0, c.width, c.height);
    g.fillStyle = "#000";
    rows.forEach((r, y) => [...r].forEach((d, x) => d === "1" && g.fillRect(x * COPIED, y * COPIED, COPIED, COPIED)));
    c.scrollIntoView({ block: "center" }); // phải thấy trọn mã thì máy khác mới quét được
  }, [rows]);
  if (!rows) return null;
  const copy = async () => {
    try {
      const png = new Promise<Blob>((ok, no) => canvas.current!.toBlob((b) => (b ? ok(b) : no(new Error())), "image/png"));
      await navigator.clipboard.write([new ClipboardItem({ "image/png": png })]);
      setState(tr("Đã sao chép ảnh"));
      setCopied(true);
    } catch {
      setState(tr("Không sao chép được ảnh"));
    }
  };
  return (
    <>
      <canvas ref={canvas} className="qr" role="img" aria-label={tr("Mã QR của mã mời")} style={{ width: rows.length * SHOWN }} />
      <div className="line">
        <button type="button" className={copied ? "go soft" : ""} onClick={copy}>{tr("Sao chép ảnh QR")}</button>
        <span className="note" role="status">{state || tr("Quét ở máy kia bằng camera, hoặc gửi ảnh này.")}</span>
      </div>
    </>
  );
}

/** Đọc mã QR trong một hình, thu nhỏ về tối đa `limit` điểm ảnh mỗi cạnh. */
async function readFrame(source: CanvasImageSource, width: number, height: number, limit: number): Promise<string | null> {
  const k = Math.min(1, limit / Math.max(width, height));
  const w = Math.max(1, Math.round(width * k)), h = Math.max(1, Math.round(height * k));
  const c = new OffscreenCanvas(w, h);
  const g = c.getContext("2d", { willReadFrequently: true })!;
  g.fillStyle = "#fff"; // ảnh có nền trong suốt
  g.fillRect(0, 0, w, h);
  g.drawImage(source, 0, 0, w, h);
  const rgba = g.getImageData(0, 0, w, h).data;
  const gray = new Uint8Array(w * h);
  for (let i = 0, p = 0; i < gray.length; i++, p += 4) gray[i] = (rgba[p] * 77 + rgba[p + 1] * 151 + rgba[p + 2] * 28) >> 8;
  return invoke<string | null>("read_qr", gray, { headers: { width: String(w) } });
}

export async function readQrImage(image: Blob): Promise<string | null> {
  const b = await createImageBitmap(image);
  try {
    // Ảnh chụp cả màn hình thì mã nhỏ, cần giữ độ phân giải; ảnh điện thoại thì thu nhỏ lại dễ đọc hơn.
    for (const limit of [1600, 4000, 800]) {
      const found = await readFrame(b, b.width, b.height, limit);
      if (found) return found;
    }
    return null;
  } finally {
    b.close();
  }
}

export function QrCamera({ onFound }: { onFound: (text: string) => void }) {
  const video = useRef<HTMLVideoElement>(null);
  const found = useRef(onFound);
  found.current = onFound;
  const [problem, setProblem] = useState("");
  useEffect(() => {
    let live = true;
    let stream: MediaStream | undefined;
    const run = async () => {
      try {
        stream = await navigator.mediaDevices.getUserMedia({ video: { width: { ideal: 1920 }, height: { ideal: 1080 } } });
      } catch (e) {
        const name = (e as DOMException).name;
        if (live) setProblem(name === "NotFoundError" ? tr("Máy này không có camera. Dùng ảnh mã QR hoặc dán mã.") : name === "NotAllowedError" ? tr("Chưa được phép dùng camera. Kiểm tra quyền camera trong cài đặt Windows.") : tr("Không mở được camera, có thể ứng dụng khác đang dùng."));
        return;
      }
      const v = video.current;
      if (!live || !v) return stream.getTracks().forEach((t) => t.stop());
      v.srcObject = stream;
      await v.play().catch(() => {});
      while (live) {
        const text = v.videoWidth ? await readFrame(v, v.videoWidth, v.videoHeight, 1920).catch(() => null) : null;
        if (live && text) return found.current(text);
        await new Promise((r) => setTimeout(r, 150));
      }
    };
    void run();
    return () => {
      live = false;
      stream?.getTracks().forEach((t) => t.stop());
    };
  }, []);
  if (problem) return <p className="errors">{problem}</p>;
  return (
    <>
      <video ref={video} className="camera" muted playsInline aria-label={tr("Hình từ camera")} />
      <p className="note">{tr("Đưa mã QR vào giữa khung hình. Hình chỉ được xử lý trên máy này.")}</p>
    </>
  );
}
