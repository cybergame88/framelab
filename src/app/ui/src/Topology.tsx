import { tr } from "./i18n";
import {
  Background, BaseEdge, ConnectionMode, Controls, EdgeLabelRenderer, Handle, Position, ReactFlow, ReactFlowProvider, useNodesInitialized, useNodesState, useReactFlow,
  type Edge, type EdgeProps, type Node, type NodeProps,
} from "@xyflow/react";
import { useEffect, useMemo, useRef } from "react";
import { curve, useBox } from "./Flow";
import { transportLabel, uniqueName, type Transport } from "./model";
import { edit, editDevice, loadRemote, set, startItem, stopItem, toast, useStore, type Machine, type Port, type RemoteStatus, type Status, type View } from "./store";
import { IconButton } from "./ui";

const SOFTWARE = "software";
const noMachines: Machine[] = [];
type Data = { title: string; lines: string[]; kind: "software" | "device" | "bridge" | "port" | "remote"; index?: number; state?: "run" | "busy" | "fault" | "off"; missing?: boolean; port?: string };
type BoxNode = Node<Data, "box">;
type Wire = Edge<{ label: string; detail: string; state: "off" | "ready" | "live" | "cut"; lost: number; bend: number; view: View }, "wire">;

const rate = (n: number) => (n < 1000 ? `${Math.round(n)} B/s` : `${(n / 1000).toFixed(1)} kB/s`);

function BoxView({ data }: NodeProps<BoxNode>) {
  const project = useStore((s) => s.project);
  const item = data.kind === "device" ? project.devices?.[data.index!] : data.kind === "bridge" ? project.bridges?.[data.index!] : undefined;
  return (
    <div className={`box ${data.kind} ${data.state ?? ""} ${data.missing ? "missing" : ""}`}>
      <Handle type="source" id="l" position={Position.Left} />
      <div className="boxhead">
        {data.state && <span className={`lamp ${data.state}`} />}
        <strong>{data.title}</strong>
        {item && (
          <span className="nodrag" onClick={(e) => e.stopPropagation()}>
            {data.state === "off" ? <IconButton icon="play" label={tr("Chạy {0}", item.name)} onClick={() => startItem(data.kind as "device", item)} />
              : <IconButton icon="stop" label={tr("Dừng {0}", item.name)} disabled={data.state === "busy"} onClick={() => stopItem(item.name)} />}
          </span>
        )}
      </div>
      {data.lines.map((l, i) => <span className="boxline" key={i}>{l}</span>)}
      <Handle type="source" id="r" position={Position.Right} />
    </div>
  );
}
function WireView({ source, target, data }: EdgeProps<Wire>) {
  const [a, b] = [useBox(source), useBox(target)];
  if (!a || !b || !data) return null;
  const { path, x, y } = curve(a, b, data.bend, 0);
  return (
    <>
      <BaseEdge path={path} className={`wire ${data.state}`} />
      <EdgeLabelRenderer>
        <button type="button" className={`wirelabel nodrag nopan ${data.state}`} style={{ transform: `translate(-50%,-50%) translate(${x}px,${y}px)` }} onClick={() => set({ view: data.view })}>
          <span className="mono">{data.label}</span>
          {data.detail && <span>{data.detail}</span>}
          {data.lost > 0 && <span className="lost">{tr("mất {0} byte", data.lost)}</span>}
        </button>
      </EdgeLabelRenderer>
    </>
  );
}
const nodeTypes = { box: BoxView };
const edgeTypes = { wire: WireView };

/** Người dùng kéo ô đi đâu thì nhớ trong lần mở này. */
const moved: Record<string, { x: number; y: number }> = {};
const same = (p: Port, port: string) => p.name.toLowerCase() === port.toLowerCase() || (!!p.reference && p.reference.toLowerCase().startsWith(port.toLowerCase()));

function Map() {
  const project = useStore((s) => s.project);
  const running = useStore((s) => s.running);
  const busy = useStore((s) => s.busy);
  const rates = useStore((s) => s.rates);
  const ports = useStore((s) => s.ports);
  const machines = useStore((s) => s.remote?.machines) ?? noMachines;
  const distant = [...(project.devices ?? []).map((d) => d.transport), ...(project.bridges ?? []).flatMap((b) => [b.a, b.b])].some((t) => t.type === "remote");
  useEffect(() => void (distant && loadRemote()), [distant]);
  const rf = useReactFlow();
  const ready = useNodesInitialized();
  const count = useRef(0);
  const [nodes, setNodes, onNodesChange] = useNodesState<BoxNode>([]);

  const { boxes, wires } = useMemo(() => {
    const boxes: (Omit<BoxNode, "position"> & { column: number })[] = [];
    const wires: Wire[] = [];
    const right: typeof boxes = [];
    // Cổng ảo của FrameLab cũng có trong danh sách của Windows, nhưng ô thiết bị đã thể hiện nó.
    const own = new Set(Object.values(running).flatMap((s) => (s.kind === "device" ? [s.address] : s.sides.map((x) => x.address))));
    const shownPort = (port: string): string => {
      const p = ports.find((p) => same(p, port));
      const id = `port:${(p?.name ?? port).toUpperCase()}`;
      if (!right.some((b) => b.id === id)) right.push({ id, type: "box", column: 2, data: { kind: "port", title: p?.name ?? port, lines: [p?.description ?? tr("không thấy trên máy")], missing: !p, port: p?.reference ?? p?.name ?? port } });
      return id;
    };
    const wire = (id: string, item: string, t: Transport, view: View, live: { address: string; connected: boolean; plugged: boolean; lost: number; rate: number; waiting?: boolean; remote?: RemoteStatus | null } | null, bend: number, who = "") => {
      const place = t.type === "remote" ? `${t.machine}/${t.device}` : t.type === "tcpClient" || t.type === "rfc2217" ? t.connect : "";
      const outer = t.type === "tcpServer" || (t.type === "serial" && t.port === "virtual") ? SOFTWARE : t.type === "serial" ? shownPort(t.port) : `remote:${place}`;
      if (place && !right.some((b) => b.id === outer)) {
        const machine = t.type === "remote" && (machines.find((m) => m.id === t.machine)?.name ?? live?.remote?.machine ?? t.machine.slice(0, 10));
        const lines = [t.type === "remote" ? tr("ở máy {0}", machine || "?") : t.type === "rfc2217" ? tr("cổng COM qua RFC 2217") : tr("máy khác qua TCP")];
        if (live?.remote?.connected && !live.remote.control) lines.push(live.remote.controller ? tr("{0} đang điều khiển", live.remote.controller) : tr("chưa ai điều khiển"));
        right.push({ id: outer, type: "box", column: 2, data: { kind: "remote", title: t.type === "remote" ? t.device || "?" : place, lines } });
      }
      const state = !live ? "off" : !live.plugged ? "cut" : live.waiting ? "off" : live.connected ? "live" : "ready";
      const detail = !live ? "" : !live.plugged ? tr("đã rút") : live.waiting ? tr("chờ máy ở xa") : live.connected ? rate(live.rate) : tr("chờ kết nối");
      const r = live?.remote;
      const label = r?.connected && r.direct !== null ? `${r.direct ? tr("trực tiếp") : tr("qua relay")} ${r.latencyMs === null ? "" : `${Math.round(r.latencyMs)} ms`}${r.slow ? `, ${tr("quá chậm")}` : ""}`
        : live?.address && !live.waiting && t.type === "serial" ? live.address : transportLabel(t);
      wires.push({ id, type: "wire", source: outer === SOFTWARE ? SOFTWARE : item, target: outer === SOFTWARE ? item : outer, selectable: false, data: { label: !who ? label : t.type === "tcpServer" ? `${who}TCP ${t.listen.slice(t.listen.lastIndexOf(":"))}` : who + label, detail, state, lost: live?.lost ?? 0, bend, view } });
    };
    const lamp = (name: string, s?: Status) => (busy[name] ? "busy" : !s ? "off" : s.kind === "device" && s.fault ? "fault" : "run") as Data["state"];

    boxes.push({ id: SOFTWARE, type: "box", column: 0, data: { kind: "software", title: tr("Phần mềm của bạn"), lines: [tr("mở TCP hoặc cổng COM ảo")] } });
    (project.devices ?? []).forEach((d, i) => {
      const s = running[d.name];
      const id = `device:${i}`;
      const live = s?.kind === "device" ? s : null;
      const states = [...new Set(live?.states.map(([, st]) => st))];
      boxes.push({ id, type: "box", column: 1, data: { kind: "device", index: i, title: d.name, state: lamp(d.name, s), lines: live ? [states.length ? states.join(", ") : tr("chưa có kết nối")] : [tr("chưa chạy")] } });
      const [inn, out] = rates[d.name] ?? [0, 0];
      wire(`w:${id}`, id, d.transport, { page: "device", index: i, tab: "connection" }, live && { address: live.address, connected: live.connections > 0, plugged: live.plugged, lost: 0, rate: inn + out }, 0);
    });
    (project.bridges ?? []).forEach((b, i) => {
      const s = running[b.name];
      const id = `bridge:${i}`;
      const live = s?.kind === "bridge" ? s : null;
      boxes.push({ id, type: "box", column: 1, data: { kind: "bridge", index: i, title: b.name, state: lamp(b.name, s), lines: [tr("cầu nối")] } });
      const [x, y] = [b.a, b.b].map((t) => (t.type === "tcpServer" || (t.type === "serial" && t.port === "virtual") ? "left" : "right"));
      ([b.a, b.b] as const).forEach((t, k) => {
        const side = live?.sides[k];
        wire(`w:${id}:${k}`, id, t, { page: "bridge", index: i }, side ? { address: side.address, connected: side.connections.length > 0, plugged: side.plugged, lost: side.lost, waiting: side.waiting, remote: side.remote, rate: rates[b.name]?.[k] ?? 0 } : null, x === y ? (k ? 40 : -40) : 0);
      });
      (b.extra ?? []).forEach((e, n) => {
        const side = live?.sides[n + 2];
        const step = Math.floor(n / 2) + 1;
        wire(`w:${id}:${n + 2}`, id, e.transport, { page: "bridge", index: i }, side ? { address: side.address, connected: side.connections.length > 0, plugged: side.plugged, lost: 0, waiting: side.waiting, rate: rates[b.name]?.[n + 2] ?? 0 } : null, (n % 2 ? step : -step) * 45, `${e.name}: `);
      });
    });
    for (const p of ports) if (!own.has(p.name)) shownPort(p.name);
    return { boxes: [...boxes, ...right], wires };
  }, [project, running, busy, rates, ports, machines]);

  useEffect(() => {
    setNodes((old) => {
      const before = new globalThis.Map(old.map((n) => [n.id, n]));
      const size = [1, 2].map((c) => boxes.filter((b) => b.column === c).length);
      const tall = Math.max(...size, 1);
      const next = [0, 0, 0];
      return boxes.map(({ column, ...b }) => {
        const n = column === 0 ? 1 : size[column - 1];
        const y = (next[column]++ + (tall - n) / 2) * 110;
        const was = before.get(b.id);
        return { ...was, ...b, position: was?.dragging ? was.position : (moved[b.id] ?? { x: column * 420, y }) };
      });
    });
  }, [boxes, setNodes]);

  // Nhìn lại toàn cảnh khi có thêm hoặc bớt ô.
  useEffect(() => {
    if (!ready || count.current === boxes.length) return;
    count.current = boxes.length;
    rf.fitView({ maxZoom: 1, padding: "6%" });
  }, [ready, boxes.length, rf]);

  const connect = (a: BoxNode, b: BoxNode) => {
    const [x, y] = [a, b].sort((p, q) => ["software", "device", "bridge", "port", "remote"].indexOf(p.data.kind) - ["software", "device", "bridge", "port", "remote"].indexOf(q.data.kind));
    const kinds = `${x.data.kind}-${y.data.kind}`;
    const device = [x, y].find((n) => n.data.kind === "device");
    if (device && running[project.devices![device.data.index!].name]) return toast("info", tr("Dừng thiết bị trước khi đổi kết nối."));
    const serial = (port: string): Transport => ({ type: "serial", port, baud: 9600 });
    if (kinds === "device-port") {
      const old = project.devices![x.data.index!].transport;
      editDevice(x.data.index!, (d) => void (d.transport = old.type === "serial" && old.port !== "virtual" ? { ...old, port: y.data.port! } : serial(y.data.port!)));
    } else if (kinds === "software-device") editDevice(y.data.index!, (d) => void (d.transport = { type: "serial", port: "virtual" }));
    else if (kinds === "software-port" || kinds === "port-port") {
      const names = [...(project.devices ?? []), ...(project.bridges ?? [])].map((i) => i.name);
      edit((p) => void (p.bridges = [...(p.bridges ?? []), { name: uniqueName(tr("Cầu nối"), names), a: kinds === "port-port" ? serial(x.data.port!) : { type: "serial", port: "virtual" }, b: serial(y.data.port!) }]));
    } else toast("info", tr("Nối được: thiết bị với cổng COM, phần mềm với thiết bị, phần mềm với cổng COM, hoặc hai cổng COM với nhau."));
  };

  return (
    <div className="diagram topology">
      <ReactFlow
        nodes={nodes} edges={wires} nodeTypes={nodeTypes} edgeTypes={edgeTypes} onNodesChange={onNodesChange} connectionMode={ConnectionMode.Loose} deleteKeyCode={null} elevateNodesOnSelect={false}
        minZoom={0.05} maxZoom={1.6} connectionRadius={50} zoomOnDoubleClick={false} onNodeDragStop={(_, n) => void (moved[n.id] = n.position)}
        onNodeClick={(_, n) => {
          if (n.data.kind === "device") set({ view: { page: "device", index: n.data.index!, tab: running[n.data.title] ? "control" : "flow" } });
          if (n.data.kind === "bridge") set({ view: { page: "bridge", index: n.data.index! } });
        }}
        onConnect={({ source, target }) => {
          const [a, b] = [source, target].map((id) => nodes.find((n) => n.id === id));
          if (a && b && a !== b) connect(a, b);
        }}
      >
        <Background gap={24} size={1} />
        <Controls showInteractive={false} />
      </ReactFlow>
      {!project.devices?.length && !project.bridges?.length && <p className="floating">{tr("Bấm “Thêm thiết bị” ở bên trái để bắt đầu.")}</p>}
    </div>
  );
}
export const Topology = () => <ReactFlowProvider><Map /></ReactFlowProvider>;
