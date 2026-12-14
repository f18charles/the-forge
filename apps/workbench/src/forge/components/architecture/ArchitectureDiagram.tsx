import { useAppStore } from "@/store/useAppStore";
import type { ArchGraph, NodeStatus } from "@/types/protocol";

const NODE_W = 130;
const NODE_H = 50;
const H_GAP = 70;
const V_GAP = 24;
const PAD = 20;

function statusColor(status: NodeStatus): string {
  switch (status) {
    case "new":
      return "#03DAC6";
    case "modified":
      return "#FFCA28";
    case "planned":
      return "#757575";
    default:
      return "#444";
  }
}

function statusCaption(status: NodeStatus): string | null {
  switch (status) {
    case "new":
      return "NEW";
    case "modified":
      return "MODIFIED";
    case "planned":
      return "PLANNED";
    default:
      return null;
  }
}

function computeLayers(graph: ArchGraph): Record<string, number> {
  const incoming = new Map<string, number>();
  const outgoing = new Map<string, string[]>();
  for (const n of graph.nodes) {
    incoming.set(n.id, 0);
    outgoing.set(n.id, []);
  }
  for (const e of graph.edges) {
    if (!incoming.has(e.from) || !incoming.has(e.to)) continue;
    incoming.set(e.to, (incoming.get(e.to) ?? 0) + 1);
    outgoing.get(e.from)!.push(e.to);
  }
  const layer: Record<string, number> = {};
  for (const n of graph.nodes) layer[n.id] = 0;
  let changed = true;
  let guard = 0;
  while (changed && guard < 50) {
    changed = false;
    guard++;
    for (const [from, tos] of outgoing) {
      for (const to of tos) {
        if (layer[to] < layer[from] + 1) {
          layer[to] = layer[from] + 1;
          changed = true;
        }
      }
    }
  }
  return layer;
}

export default function ArchitectureDiagram() {
  const arch = useAppStore((s) => s.arch);

  if (!arch.nodes.length) {
    return (
      <div className="flex-1 flex items-center justify-center text-faint p-6">
        No architecture rules yet. Add .forge/rules.toml
      </div>
    );
  }

  const layers = computeLayers(arch);
  const columns = new Map<number, string[]>();
  let maxLayer = 0;
  for (const n of arch.nodes) {
    const l = layers[n.id] ?? 0;
    maxLayer = Math.max(maxLayer, l);
    const arr = columns.get(l) ?? [];
    arr.push(n.id);
    columns.set(l, arr);
  }

  const pos = new Map<string, { x: number; y: number }>();
  for (const [l, ids] of columns) {
    ids.forEach((id, i) => {
      pos.set(id, {
        x: PAD + l * (NODE_W + H_GAP),
        y: PAD + i * (NODE_H + V_GAP),
      });
    });
  }

  const maxY = Math.max(...Array.from(pos.values()).map((p) => p.y)) + NODE_H + PAD;
  const width = PAD * 2 + (maxLayer + 1) * (NODE_W + H_GAP) - H_GAP;
  const height = maxY;

  return (
    <div className="flex-1 min-h-0 overflow-auto p-2 bg-bg">
      <div className="flex items-center justify-between mb-1 px-2">
        <div className="text-[11px] tracking-widest text-muted">LIVE ARCHITECTURE</div>
        <div className="flex gap-2 text-[10px]">
          <span className="text-secondary">new</span>
          <span className="text-warn">modified</span>
          <span className="text-faint">planned</span>
        </div>
      </div>
      <svg viewBox={`0 0 ${width} ${height}`} width="100%" height="100%">
        <defs>
          <marker
            id="arrow"
            viewBox="0 0 10 10"
            refX="10"
            refY="5"
            markerWidth="6"
            markerHeight="6"
            orient="auto-start-reverse"
          >
            <path d="M 0 0 L 10 5 L 0 10 z" fill="#616161" />
          </marker>
        </defs>
        {arch.edges.map((e, i) => {
          const a = pos.get(e.from);
          const b = pos.get(e.to);
          if (!a || !b) return null;
          const x1 = a.x + NODE_W;
          const y1 = a.y + NODE_H / 2;
          const x2 = b.x;
          const y2 = b.y + NODE_H / 2;
          const mx = (x1 + x2) / 2;
          return (
            <path
              key={i}
              d={`M ${x1} ${y1} C ${mx} ${y1}, ${mx} ${y2}, ${x2} ${y2}`}
              stroke="#616161"
              strokeWidth={1.5}
              fill="none"
              markerEnd="url(#arrow)"
            />
          );
        })}
        {arch.nodes.map((n) => {
          const p = pos.get(n.id);
          if (!p) return null;
          const color = statusColor(n.status);
          const caption = statusCaption(n.status);
          return (
            <g key={n.id}>
              <rect
                x={p.x}
                y={p.y}
                width={NODE_W}
                height={NODE_H}
                rx={6}
                fill="#1e1e1e"
                stroke={color}
                strokeWidth={n.status === "planned" ? 1 : 1.5}
                strokeDasharray={n.status === "planned" ? "4 3" : undefined}
              />
              <text
                x={p.x + NODE_W / 2}
                y={p.y + (caption ? NODE_H / 2 - 4 : NODE_H / 2 + 2)}
                textAnchor="middle"
                fill="#e0e0e0"
                fontSize={12}
                fontFamily="Arial, Helvetica, sans-serif"
              >
                {n.label}
              </text>
              {caption && (
                <text
                  x={p.x + NODE_W / 2}
                  y={p.y + NODE_H / 2 + 12}
                  textAnchor="middle"
                  fill={color}
                  fontSize={9}
                  fontFamily="Arial, Helvetica, sans-serif"
                >
                  {caption}
                </text>
              )}
            </g>
          );
        })}
      </svg>
    </div>
  );
}