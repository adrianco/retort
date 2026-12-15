// Plausibility visualisation SPA (ADR 11): no framework. SVG topology, canvas timeline, text scoreboard.
// Only erasable TypeScript syntax is used so the file can be type-stripped to dist/app.js (scripts/build-viz.sh).
interface Node { id: string; kind: string; zone?: string }
interface Edge { from: string; to: string }
interface Rec { series: string; t0: number; t1: number; confidence: number; flags: number; kind: string }

const NS = "http://www.w3.org/2000/svg";
const pos: Record<string, [number, number]> = {};
const flagged: Record<string, number> = {};
const seriesNode: Record<string, string> = {};
const points: Rec[] = [];
let tmax = 1;

function el(name: string, attrs: Record<string, string | number>): SVGElement {
  const e = document.createElementNS(NS, name);
  for (const k of Object.keys(attrs)) e.setAttribute(k, String(attrs[k]));
  return e as SVGElement;
}

function drawTopology(nodes: Array<Node & { series?: Array<{ id: string }> }>, edges: Edge[]): void {
  const g = document.getElementById("nodes")!;
  const ge = document.getElementById("edges")!;
  const zones = ["a", "b", "c"];
  const kinds = ["load", "api", "fraud", "payment"];
  for (const n of nodes) {
    const x = 60 + kinds.indexOf(n.kind) * 160;
    const y = n.zone ? 60 + zones.indexOf(n.zone) * 90 : 150;
    pos[n.id] = [x, y];
    for (const s of n.series ?? []) seriesNode[s.id] = n.id;
  }
  for (const e of edges) {
    const [x1, y1] = pos[e.from], [x2, y2] = pos[e.to];
    ge.appendChild(el("line", { x1, y1, x2, y2, stroke: "#456", "stroke-width": 1.5 }));
  }
  for (const n of nodes) {
    const [x, y] = pos[n.id];
    g.appendChild(el("circle", { id: "n-" + n.id, cx: x, cy: y, r: 16, fill: "#2a7", stroke: "#fff" }));
    const t = el("text", { x, y: y + 30, fill: "#aab", "font-size": 10, "text-anchor": "middle" });
    t.textContent = n.id;
    g.appendChild(t);
  }
}

function colourNodes(): void {
  for (const id of Object.keys(pos)) {
    const c = document.getElementById("n-" + id);
    if (c) c.setAttribute("fill", (flagged[id] ?? 0) > 0 ? "#d33" : "#2a7");
  }
}

function drawTimeline(): void {
  const cv = document.getElementById("timeline") as HTMLCanvasElement;
  const ctx = cv.getContext("2d")!;
  ctx.clearRect(0, 0, cv.width, cv.height);
  for (const p of points) {
    const x = (p.t1 / tmax) * (cv.width - 4);
    const y = cv.height - (p.confidence / 255) * (cv.height - 4) - 2;
    ctx.fillStyle = (p.flags & 0x3ff) !== 0 ? "#f55" : "#3b8";
    ctx.fillRect(x, y, 2, 2);
  }
}

function connect(): void {
  const ws = new WebSocket(`ws://${location.host}/ws`);
  const status = document.getElementById("status")!;
  ws.onopen = () => (status.textContent = "streaming");
  let dirty = false;
  ws.onmessage = (m: MessageEvent) => {
    const d = JSON.parse(m.data);
    if (d.type === "topology") drawTopology(d.nodes, d.edges);
    else if (d.type === "record") {
      const r = d as Rec;
      points.push(r);
      tmax = Math.max(tmax, r.t1);
      const n = seriesNode[r.series];
      if (n && (r.flags & 0x3ff) !== 0) flagged[n] = (flagged[n] ?? 0) + 1;
      dirty = true;
    } else if (d.type === "scoreboard") document.getElementById("score")!.textContent = d.text;
    else if (d.type === "end") { status.textContent = `done (${d.records} records)`; dirty = true; }
  };
  setInterval(() => { if (dirty) { dirty = false; colourNodes(); drawTimeline(); } }, 100);
}
connect();
