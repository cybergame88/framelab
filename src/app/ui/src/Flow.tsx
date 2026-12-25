import { tr } from "./i18n";
import dagre from "@dagrejs/dagre";
import {
  Background, BaseEdge, ConnectionMode, Controls, EdgeLabelRenderer, Handle, MarkerType, Position, ReactFlow, ReactFlowProvider, useConnection,
  useInternalNode, useNodesInitialized, useNodesState, useReactFlow, type Edge, type EdgeProps, type Node, type NodeProps,
} from "@xyflow/react";
import { createContext, useContext, useEffect, useMemo, useRef, useState } from "react";
import {
  actionKinds, actionLabel, buttons, eventKinds, eventLabel, kindOf, moveItem, parameterNames, references, renameState, uniqueName, valueFields,
  type Action, type Device, type Event, type Flow as FlowModel, type Transition,
} from "./model";
import { editDevice, useFired, useStore, type DeviceStatus } from "./store";
import { Check, ConditionInput, Errors, Hex, IconButton, Name, Num, Row, Select, Text, ValueInput } from "./ui";

/** Ô "mọi trạng thái". Tên trạng thái không được rỗng nên không đụng. */
const ANY = "";
const nodeId = (state: string) => `s:${state}`;
type Selection = { state: string } | { from: string; index: number } | null;
const listOf = (f: FlowModel, state: string) => (state === ANY ? f.any : f.states[state]?.on) ?? [];

const Ctx = createContext<{ select: (s: Selection) => void; selection: Selection; flash: (from: string, index: number) => number | undefined }>(null!);

function TransitionRow({ from, index, t }: { from: string; index: number; t: Transition }) {
  const { select, selection, flash } = useContext(Ctx);
  const chosen = !!selection && "from" in selection && selection.from === from && selection.index === index;
  const id = flash(from, index);
  const extra = [t.if?.length ? tr("có điều kiện") : "", ...(t.do ?? []).map(actionLabel)].filter(Boolean);
  return (
    <button type="button" className={`transition nodrag nopan ${chosen ? "chosen" : ""}`} onClick={(e) => { e.stopPropagation(); select({ from, index }); }}>
      {id !== undefined && <span key={id} className="flash" />}
      <span className="when">{eventLabel(t.event)}</span>
      {extra.length > 0 && <span className="then">{extra.join(", ")}</span>}
    </button>
  );
}

type StateNode = Node<{ state: string; initial: boolean; active: boolean; own: [number, Transition][]; selected: boolean }, "state">;
function StateBox({ data }: NodeProps<StateNode>) {
  const connecting = useConnection((c) => c.inProgress);
  const any = data.state === ANY;
  return (
    <div className={`state ${any ? "any" : ""} ${data.active ? "active" : ""} ${data.selected ? "chosen" : ""}`}>
      <div className="statehead">
        {data.initial && <span className="initial" title={tr("Trạng thái ban đầu")} />}
        <span className="statename">{any ? tr("Mọi trạng thái") : data.state}</span>
      </div>
      {data.own.map(([i, t]) => <TransitionRow key={i} from={data.state} index={i} t={t} />)}
      <Handle type="source" id="out" position={Position.Right} className="out" title={tr("Kéo sang trạng thái khác để nối")} />
      {!any && <Handle type="target" id="in" position={Position.Left} className={`in ${connecting ? "open" : ""}`} isConnectableStart={false} />}
    </div>
  );
}

type Box = { x: number; y: number; w: number; h: number };
/** Điểm trên cạnh hộp, trên đường từ tâm tới `to`. */
function border(b: Box, to: { x: number; y: number }, gap = 0) {
  const [cx, cy] = [b.x + b.w / 2, b.y + b.h / 2];
  const [dx, dy] = [to.x - cx, to.y - cy];
  if (!dx && !dy) return { x: cx, y: cy };
  const k = Math.min(dx ? (b.w / 2 + gap) / Math.abs(dx) : Infinity, dy ? (b.h / 2 + gap) / Math.abs(dy) : Infinity);
  return { x: cx + dx * k, y: cy + dy * k };
}
export function useBox(id: string): Box | null {
  const n = useInternalNode(id);
  return n?.measured.width ? { x: n.internals.positionAbsolute.x, y: n.internals.positionAbsolute.y, w: n.measured.width, h: n.measured.height ?? 0 } : null;
}
/** Đường cong giữa hai hộp; `bend` đẩy sang một bên để hai chiều không chồng nhau. */
export function curve(a: Box, b: Box, bend: number, gap = 4) {
  const [ax, ay, bx, by] = [a.x + a.w / 2, a.y + a.h / 2, b.x + b.w / 2, b.y + b.h / 2];
  const length = Math.hypot(bx - ax, by - ay) || 1;
  const c = { x: (ax + bx) / 2 - ((by - ay) / length) * bend * 2, y: (ay + by) / 2 + ((bx - ax) / length) * bend * 2 };
  const [s, e] = [border(a, c), border(b, c, gap)];
  return { path: `M${s.x},${s.y} Q${c.x},${c.y} ${e.x},${e.y}`, x: (s.x + 2 * c.x + e.x) / 4, y: (s.y + 2 * c.y + e.y) / 4 };
}

type FlowEdge = Edge<{ from: string; list: [number, Transition][]; back: boolean }, "transitions">;
function TransitionEdge({ source, target, data, markerEnd }: EdgeProps<FlowEdge>) {
  const { select, selection } = useContext(Ctx);
  const [a, b] = [useBox(source), useBox(target)];
  if (!a || !b || !data) return null;
  const chosen = !!selection && "from" in selection && selection.from === data.from && data.list.some(([i]) => i === selection.index);
  const [dx, dy] = [a.x + a.w / 2 - b.x - b.w / 2, a.y + a.h / 2 - b.y - b.h / 2].map(Math.abs);
  // Nhãn rộng hơn cao, nên hai chiều chạy dọc phải tách xa nhau hơn khi chạy ngang.
  const apart = (dy * 66 + dx * (14 + 13 * data.list.length)) / (dx + dy || 1);
  const { path, x, y } = curve(a, b, data.back ? apart : 0);
  return (
    <>
      <g onClick={() => select({ from: data.from, index: data.list[0][0] })}>
        <BaseEdge path={path} markerEnd={markerEnd} className={chosen ? "chosen" : ""} />
      </g>
      <EdgeLabelRenderer>
        <div className="edgelabel nodrag nopan" style={{ transform: `translate(-50%,-50%) translate(${x}px,${y}px)` }}>
          {data.list.map(([i, t]) => <TransitionRow key={i} from={data.from} index={i} t={t} />)}
        </div>
      </EdgeLabelRenderer>
    </>
  );
}
const nodeTypes = { state: StateBox };
const edgeTypes = { transitions: TransitionEdge };

type Spot = [number, number];
function layout(f: FlowModel, size: (state: string) => { width: number; height: number }): Record<string, Spot> {
  const g = new dagre.graphlib.Graph();
  g.setGraph({ rankdir: "TB", nodesep: 160, ranksep: 46, edgesep: 50, marginx: 20, marginy: 20 });
  g.setDefaultEdgeLabel(() => ({}));
  const states = [...Object.keys(f.states), ANY];
  for (const s of states) g.setNode(nodeId(s), size(s));
  for (const from of states) {
    const targets = new Map<string, string[]>();
    const text = (t: Transition) => [eventLabel(t.event), t.if?.length ? tr("có điều kiện") : "", ...(t.do ?? []).map(actionLabel)].join(" ").slice(0, 32);
    for (const t of listOf(f, from)) if (t.goto !== undefined && t.goto !== from && f.states[t.goto]) targets.set(t.goto, [...(targets.get(t.goto) ?? []), text(t)]);
    // Chừa chỗ cho nhãn mũi tên.
    for (const [to, lines] of targets) g.setEdge(nodeId(from), nodeId(to), { width: 24 + 7 * Math.max(...lines.map((l) => l.length)), height: 24 * lines.length, labelpos: "c" });
  }
  dagre.layout(g);
  return Object.fromEntries(states.map((s) => {
    const n = g.node(nodeId(s))!;
    return [s, [Math.round(n.x! - n.width! / 2), Math.round(n.y! - n.height! / 2)] as Spot];
  }));
}
const guess = (f: FlowModel) => (s: string) => ({ width: 210, height: 48 + 30 * listOf(f, s).filter((t) => t.goto === undefined || t.goto === s).length });

function Diagram({ index, device, selection, select }: { index: number; device: Device; selection: Selection; select: (s: Selection) => void }) {
  const flow = device.flow;
  const status = useStore((s) => s.running[device.name]) as DeviceStatus | undefined;
  const active = useMemo(() => new Set(status?.states.map(([, s]) => s)), [status]);
  const fired = useFired(device.name);
  const opened = useRef(Math.max(0, ...fired.map((f) => f.id)));
  const flash = (from: string, i: number) => fired.findLast((f) => (f.state ?? ANY) === from && f.index === i && f.id > opened.current)?.id;
  const rf = useReactFlow<StateNode, FlowEdge>();
  const ready = useNodesInitialized();
  const fitted = useRef(false);
  const auto = useMemo(() => layout(flow, guess(flow)), [flow]);
  const [nodes, setNodes, onNodesChange] = useNodesState<StateNode>([]);

  useEffect(() => {
    setNodes((old) => {
      const before = new Map(old.map((n) => [n.id, n]));
      return [...Object.keys(flow.states), ANY].map((state) => {
        const id = nodeId(state);
        const [x, y] = (state === ANY ? flow.anyPosition : flow.states[state].position) ?? auto[state];
        const was = before.get(id);
        return {
          ...was, id, type: "state" as const, position: was?.dragging ? was.position : { x, y },
          data: {
            state, initial: flow.initial === state, active: active.has(state), selected: !!selection && "state" in selection && selection.state === state,
            own: listOf(flow, state).map((t, i): [number, Transition] => [i, t]).filter(([, t]) => t.goto === undefined || t.goto === state || !flow.states[t.goto]),
          },
        };
      });
    });
  }, [flow, active, selection, auto, setNodes]);

  const edges = useMemo(() => {
    const out: FlowEdge[] = [];
    for (const from of [...Object.keys(flow.states), ANY]) {
      const groups = new Map<string, [number, Transition][]>();
      listOf(flow, from).forEach((t, i) => {
        if (t.goto === undefined || t.goto === from || !flow.states[t.goto]) return;
        groups.set(t.goto, [...(groups.get(t.goto) ?? []), [i, t]]);
      });
      for (const [to, list] of groups) {
        const back = listOf(flow, to).some((t) => t.goto === from);
        out.push({
          id: `${nodeId(from)}>${to}`, source: nodeId(from), target: nodeId(to), type: "transitions",
          data: { from, list, back }, markerEnd: { type: MarkerType.ArrowClosed, width: 18, height: 18 }, selectable: false,
        });
      }
    }
    return out;
  }, [flow]);

  useEffect(() => {
    if (!ready || fitted.current) return;
    fitted.current = true;
    rf.fitView({ maxZoom: 1, padding: "8%" });
  }, [ready, rf]);

  const place = (spots: Record<string, Spot>) => editDevice(index, (d) => {
    for (const [s, p] of Object.entries(spots)) if (s === ANY) d.flow.anyPosition = p; else d.flow.states[s].position = p;
  });
  const arrange = () => {
    place(layout(flow, (s) => {
      const m = rf.getNode(nodeId(s))?.measured;
      return { width: m?.width ?? 210, height: m?.height ?? 48 };
    }));
    setTimeout(() => rf.fitView({ maxZoom: 1, padding: "8%", duration: 200 }), 60);
  };
  const addState = () => {
    const name = uniqueName(tr("Trạng thái"), Object.keys(flow.states));
    const area = document.querySelector(".diagram")!.getBoundingClientRect();
    const p = rf.screenToFlowPosition({ x: area.left + area.width / 2, y: area.top + area.height / 2 });
    const taken = nodes.map((n) => n.position);
    let [x, y] = [Math.round(p.x - 90), Math.round(p.y)];
    while (taken.some((t) => Math.abs(t.x - x) < 200 && Math.abs(t.y - y) < 70)) y += 90;
    // Ô mới có vị trí riêng, nên giữ luôn chỗ của các ô đang được xếp tự động.
    editDevice(index, (d) => {
      for (const n of nodes) {
        const at: Spot = [n.position.x, n.position.y];
        if (n.data.state === ANY) d.flow.anyPosition = at; else d.flow.states[n.data.state].position = at;
      }
      d.flow.states[name] = { on: [], position: [x, y] };
    });
    select({ state: name });
  };

  return (
    <Ctx.Provider value={{ select, selection, flash }}>
      <div className="diagram">
        <div className="tools">
          <button type="button" onClick={addState}>{tr("Thêm trạng thái")}</button>
          <button type="button" onClick={arrange}>{tr("Sắp xếp lại")}</button>
        </div>
        <ReactFlow
          nodes={nodes} edges={edges} nodeTypes={nodeTypes} edgeTypes={edgeTypes} onNodesChange={onNodesChange} connectionMode={ConnectionMode.Strict}
          deleteKeyCode={null} elevateNodesOnSelect={false} minZoom={0.05} maxZoom={1.6} connectionRadius={40} proOptions={{ hideAttribution: false }} zoomOnDoubleClick={false}
          onNodeClick={(_, n) => select({ state: n.data.state })} onPaneClick={() => select(null)}
          onNodeDragStop={(_, n) => {
            const at: Spot = [Math.round(n.position.x), Math.round(n.position.y)];
            const old = n.data.state === ANY ? flow.anyPosition : flow.states[n.data.state]?.position;
            if (JSON.stringify(old) !== JSON.stringify(at)) place({ [n.data.state]: at });
          }}
          onConnect={({ source, target }) => {
            const [from, to] = [source.slice(2), target.slice(2)];
            const i = listOf(flow, from).length;
            const button = uniqueName(tr("Nút"), buttons(device));
            editDevice(index, (d) => {
              const t: Transition = { event: { button }, goto: to };
              if (from === ANY) d.flow.any = [...(d.flow.any ?? []), t];
              else d.flow.states[from].on = [...(d.flow.states[from].on ?? []), t];
            });
            select({ from, index: i });
          }}
        >
          <Background gap={24} size={1} />
          <Controls showInteractive={false} />
        </ReactFlow>
      </div>
    </Ctx.Provider>
  );
}

function EventForm({ device, event, onChange }: { device: Device; event: Event; onChange: (e: Event, key?: string) => void }) {
  const kind = kindOf(event, eventKinds());
  const messages = Object.entries(device.messages ?? {}).map(([n]) => n);
  const params = parameterNames(device);
  const starts: Record<string, Event> = {
    received: { received: messages[0] ?? "" }, set: { set: params[0] ?? "" }, afterMs: { afterMs: 1000 }, everyMs: { everyMs: 1000 },
    button: { button: uniqueName(tr("Nút"), buttons(device)) }, connected: { connected: true }, disconnected: { disconnected: true }, unmatched: { unmatched: true }, start: { start: true },
  };
  return (
    <>
      <Row label={tr("Khi")}><Select label={tr("Khi")} value={kind} options={eventKinds()} onChange={(k) => onChange(starts[k])} /></Row>
      {kind === "received" && <Row label={tr("Bản tin")}><Select label={tr("Bản tin nhận")} value={event.received ?? ""} options={messages} onChange={(received) => onChange({ received })} /></Row>}
      {kind === "set" && (
        <>
          <Row label={tr("Tham số")}><Select label={tr("Tham số")} value={event.set ?? ""} options={params} onChange={(set) => onChange({ ...event, set })} /></Row>
          <Row label={tr("Thành giá trị")} hint={tr("Để trống thì giá trị nào cũng tính.")}><Text className="mono" placeholder={tr("bất kỳ")} value={event.to} onChange={(to) => onChange({ ...event, to }, "to")} /></Row>
        </>
      )}
      {kind === "afterMs" && <Row label={tr("Sau (ms)")} hint={tr("Tính từ lúc vào trạng thái.")}><Num value={event.afterMs} onChange={(v) => onChange({ afterMs: v ?? 0 }, "ms")} /></Row>}
      {kind === "everyMs" && <Row label={tr("Mỗi (ms)")}><Num value={event.everyMs} onChange={(v) => onChange({ everyMs: v ?? 0 }, "ms")} /></Row>}
      {kind === "button" && <Row label={tr("Tên nút")} hint={tr("Nút này hiện ở tab Điều khiển.")}><input type="text" value={event.button ?? ""} onChange={(e) => onChange({ button: e.target.value }, "button")} /></Row>}
    </>
  );
}

function Pairs({ value, names, refs, onChange }: { value: Record<string, any>; names: string[]; refs: string[]; onChange: (v: Record<string, any>, key?: string) => void }) {
  const free = names.filter((n) => !(n in value));
  return (
    <>
      {Object.entries(value).map(([k, v]) => (
        <div className="line" key={k}>
          <Select label={tr("Biến")} value={k} options={[k, ...free]} onChange={(to) => onChange(Object.fromEntries(Object.entries(value).map(([a, b]) => [a === k ? to : a, b])))} />
          <ValueInput label={tr("Giá trị {0}", k)} value={v} refs={refs} onChange={(x) => onChange({ ...value, [k]: x ?? "" }, `pair.${k}`)} />
          {Object.keys(value).length > 1 && <IconButton icon="remove" label={tr("Bỏ {0}", k)} onClick={() => onChange(Object.fromEntries(Object.entries(value).filter(([a]) => a !== k)))} />}
        </div>
      ))}
      {free.length > 0 && <button type="button" onClick={() => onChange({ ...value, [free[0]]: "" })}>{tr("Thêm biến")}</button>}
    </>
  );
}

function ActionForm({ device, action: a, received, onChange }: { device: Device; action: Action; received?: string; onChange: (a: Action, key?: string) => void }) {
  const refs = references(device, received);
  const kind = kindOf(a, actionKinds());
  const vars = [...Object.keys(device.variables ?? {}), ...Object.keys(device.sessionVariables ?? {})];
  const toAll = <Check checked={!!a.toAll} onChange={(v) => onChange({ ...a, toAll: v || undefined })}>{tr("Gửi cho mọi kết nối")}</Check>;
  switch (kind) {
    case "send": return (
      <>
        <Select label={tr("Bản tin gửi")} value={a.send} options={Object.entries(device.messages ?? {}).filter(([, m]) => m.type !== "commandList").map(([n]) => n)} onChange={(send) => onChange({ ...a, send, with: undefined })} />
        {valueFields(device.messages?.[a.send ?? ""]).map((f) => (
          <label className="mini" key={f.name}>
            <span>{f.name || "?"}</span>
            <ValueInput label={tr("Giá trị {0}", f.name)} value={a.with?.[f.name]} refs={refs} placeholder={f.value === undefined ? tr("cần giá trị") : tr("mặc định {0}", f.value)}
              onChange={(v) => {
                const { [f.name]: _, ...rest } = a.with ?? {};
                const next = v === undefined ? rest : { ...rest, [f.name]: v };
                onChange({ ...a, with: Object.keys(next).length ? next : undefined }, `with.${f.name}`);
              }} />
          </label>
        ))}
        {toAll}
      </>
    );
    case "sendRaw": return <><Hex label={tr("Byte gửi")} value={a.sendRaw} onChange={(v) => onChange({ ...a, sendRaw: v ?? "" }, "raw")} />{toAll}</>;
    case "delayMs": return <label className="mini"><span>{tr("ms, trước các hành động sau")}</span><Num label={tr("Thời gian chờ")} value={a.delayMs} onChange={(v) => onChange({ delayMs: v ?? 0 }, "ms")} /></label>;
    case "assign": return <Pairs value={a.assign!} names={vars} refs={refs} onChange={(assign, key) => onChange({ assign }, key)} />;
    case "increment": return <Pairs value={a.increment!} names={vars} refs={refs} onChange={(increment, key) => onChange({ increment }, key)} />;
    case "log": return <input type="text" aria-label={tr("Nội dung log")} placeholder={tr("Lần đọc thứ $count")} value={a.log} onChange={(e) => onChange({ log: e.target.value }, "log")} />;
    default: return null;
  }
}

function TransitionInspector({ index, device, from, at, select }: { index: number; device: Device; from: string; at: number; select: (s: Selection) => void }) {
  const list = listOf(device.flow, from);
  const t = list[at];
  const edit = (change: (t: Transition, all: Transition[], d: Device) => void, key?: string) =>
    editDevice(index, (d) => { const all = listOf(d.flow, from); change(all[at], all, d); }, key && `t.${from}.${at}.${key}`);
  const received = t.event.received;
  const refs = references(device, received);
  const vars = [...Object.keys(device.variables ?? {}), ...Object.keys(device.sessionVariables ?? {})];
  const sendable = Object.entries(device.messages ?? {}).find(([, m]) => m.type !== "commandList")?.[0] ?? "";
  const starts: Record<string, Action> = {
    send: { send: sendable }, sendRaw: { sendRaw: "06" }, delayMs: { delayMs: 100 }, assign: { assign: { [vars[0] ?? ""]: "" } },
    increment: { increment: { [vars[0] ?? ""]: 1 } }, log: { log: "" }, disconnect: { disconnect: true },
  };
  const move = (by: number) => { edit((_, all) => moveItem(all, at, by)); select({ from, index: at + by }); };
  return (
    <>
      <div className="line heading">
        <h2>{from === ANY ? tr("Ở mọi trạng thái") : tr("Ở “{0}”", from)}</h2>
        <span className="spring" />
        <IconButton icon="up" label={tr("Xét sớm hơn")} disabled={at === 0} onClick={() => move(-1)} />
        <IconButton icon="down" label={tr("Xét muộn hơn")} disabled={at === list.length - 1} onClick={() => move(1)} />
        <IconButton icon="remove" label={tr("Xoá bước chuyển")} onClick={() => { edit((_, all) => void all.splice(at, 1)); select(from === ANY ? null : { state: from }); }} />
      </div>
      <Errors item={device.name} prefix={from === ANY ? `flow.any[${at}]` : `flow.states.${from}.on[${at}]`} />
      <EventForm device={device} event={t.event} onChange={(e, key) => edit((t) => void (t.event = e), key)} />
      <h3>{tr("Nếu")}</h3>
      {(t.if ?? []).map((c, i) => (
        <div className="line" key={i}>
          <ConditionInput value={c} refs={refs} onChange={(v) => edit((t) => void (t.if![i] = v), `if${i}`)} />
          <IconButton icon="remove" label={tr("Bỏ điều kiện")} onClick={() => edit((t) => { t.if!.splice(i, 1); if (!t.if!.length) delete t.if; })} />
        </div>
      ))}
      <button type="button" onClick={() => edit((t) => void (t.if = [...(t.if ?? []), { left: refs[0] ?? "", op: "==", right: 1 }]))}>{tr("Thêm điều kiện")}</button>
      <h3>{tr("Thì")}</h3>
      <ol className="actions">
        {(t.do ?? []).map((a, i) => (
          <li key={i}>
            <div className="line">
              <Select label={tr("Hành động {0}", i + 1)} value={kindOf(a, actionKinds())} options={actionKinds()} onChange={(k) => edit((t) => void (t.do![i] = starts[k]))} />
              <span className="spring" />
              <IconButton icon="up" label={tr("Đưa hành động lên")} disabled={i === 0} onClick={() => edit((t) => moveItem(t.do!, i, -1))} />
              <IconButton icon="down" label={tr("Đưa hành động xuống")} disabled={i === t.do!.length - 1} onClick={() => edit((t) => moveItem(t.do!, i, 1))} />
              <IconButton icon="remove" label={tr("Xoá hành động")} onClick={() => edit((t) => { t.do!.splice(i, 1); if (!t.do!.length) delete t.do; })} />
            </div>
            <ActionForm device={device} action={a} received={received} onChange={(v, key) => edit((t) => void (t.do![i] = v), key && `do${i}.${key}`)} />
          </li>
        ))}
      </ol>
      <button type="button" onClick={() => edit((t) => void (t.do = [...(t.do ?? []), sendable ? starts.send : starts.sendRaw]))}>{tr("Thêm hành động")}</button>
      <h3>{tr("Rồi chuyển sang")}</h3>
      <Select label={tr("Chuyển sang")} value={t.goto ?? ""} options={[["", tr("Ở nguyên trạng thái")], ...Object.keys(device.flow.states).map((s): [string, string] => [s, s])]}
        onChange={(v) => edit((t) => void (t.goto = v || undefined))} />
    </>
  );
}

function StateInspector({ index, device, state, select }: { index: number; device: Device; state: string; select: (s: Selection) => void }) {
  const any = state === ANY;
  const list = listOf(device.flow, state);
  const names = Object.keys(device.flow.states);
  const add = () => {
    const t: Transition = { event: Object.keys(device.messages ?? {}).length ? { received: Object.keys(device.messages!)[0] } : { button: uniqueName(tr("Nút"), buttons(device)) } };
    editDevice(index, (d) => {
      if (any) d.flow.any = [...(d.flow.any ?? []), t];
      else d.flow.states[state].on = [...(d.flow.states[state].on ?? []), t];
    });
    select({ from: state, index: list.length });
  };
  return (
    <>
      <div className="line heading">
        {any ? <h2>{tr("Mọi trạng thái")}</h2> : (
          <Name className="title" label={tr("Tên trạng thái")} value={state} taken={names} onChange={(to) => { editDevice(index, (d) => renameState(d, state, to)); select({ state: to }); }} />
        )}
      </div>
      {any ? <p className="note">{tr("Có hiệu lực ở mọi trạng thái, xét sau các bước chuyển của trạng thái hiện tại.")}</p> : (
        <div className="line">
          <button type="button" disabled={device.flow.initial === state} onClick={() => editDevice(index, (d) => void (d.flow.initial = state))}>
            {device.flow.initial === state ? tr("Là trạng thái ban đầu") : tr("Đặt làm ban đầu")}
          </button>
          <button type="button" disabled={names.length < 2} onClick={() => {
            editDevice(index, (d) => {
              delete d.flow.states[state];
              if (d.flow.initial === state) d.flow.initial = Object.keys(d.flow.states)[0];
              // Bỏ luôn các mũi tên dẫn tới trạng thái không còn nữa.
              for (const s of Object.values(d.flow.states)) if (s.on) s.on = s.on.filter((t) => t.goto !== state);
              if (d.flow.any) d.flow.any = d.flow.any.filter((t) => t.goto !== state);
            });
            select(null);
          }}>{tr("Xoá trạng thái")}</button>
        </div>
      )}
      <h3>{tr("Bước chuyển")}</h3>
      {list.length > 1 && <p className="note">{tr("Xét từ trên xuống, chạy bước đầu tiên khớp.")}</p>}
      <ol className="steps">
        {list.map((t, i) => (
          <li key={i}><button type="button" onClick={() => select({ from: state, index: i })}>
            {eventLabel(t.event)}{t.do?.length ? `: ${t.do.map(actionLabel).join(", ")}` : ""}{t.goto !== undefined && ` → ${t.goto}`}
          </button></li>
        ))}
      </ol>
      <button type="button" onClick={add}>{tr("Thêm bước chuyển")}</button>
    </>
  );
}

export function Flow({ index, device }: { index: number; device: Device }) {
  const [selection, select] = useState<Selection>(null);
  const f = device.flow;
  // Hoàn tác hoặc xoá có thể làm lựa chọn không còn.
  const valid = selection && ("state" in selection ? selection.state === ANY || !!f.states[selection.state] : !!listOf(f, selection.from)[selection.index]) ? selection : null;
  return (
    <div className="flowpage">
      <ReactFlowProvider><Diagram index={index} device={device} selection={valid} select={select} /></ReactFlowProvider>
      <aside className="inspector" aria-label={tr("Thuộc tính")}>
        {valid && "from" in valid ? <TransitionInspector key={`${valid.from}/${valid.index}`} index={index} device={device} from={valid.from} at={valid.index} select={select} />
          : valid ? <StateInspector key={valid.state} index={index} device={device} state={valid.state} select={select} /> : (
            <>
              <h2>{tr("Luồng")}</h2>
              <p className="note">{tr("Thiết bị luôn ở một trạng thái. Kéo từ chấm bên phải của một ô sang ô khác để tạo bước chuyển, hoặc bấm vào ô rồi thêm bước chuyển.")}</p>
              <Row label={tr("Trạng thái ban đầu")}><Select label={tr("Trạng thái ban đầu")} value={f.initial} options={Object.keys(f.states)} onChange={(v) => editDevice(index, (d) => void (d.flow.initial = v))} /></Row>
              <Row label={tr("Trạng thái thuộc về")}><Select label={tr("Trạng thái thuộc về")} value={f.scope ?? "connection"} options={[["connection", tr("Từng kết nối")], ["device", tr("Cả thiết bị")]]} onChange={(v) => editDevice(index, (d) => void (d.flow.scope = v as FlowModel["scope"]))} /></Row>
              <Errors item={device.name} prefix="flow" />
            </>
          )}
      </aside>
    </div>
  );
}
