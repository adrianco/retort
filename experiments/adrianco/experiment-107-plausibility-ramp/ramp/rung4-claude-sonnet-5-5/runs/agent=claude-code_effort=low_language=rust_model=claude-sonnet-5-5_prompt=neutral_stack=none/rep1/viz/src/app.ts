// Plausibility viz SPA (ADR 11): SVG topology, canvas timeline, scoreboard. No framework.
// dist/app.js is the same program with types erased (no tsc is needed to run it).
interface Verdict { confidence: number; flags: number }
interface Rec { series: string; t: number; value: number; v: Verdict }
const zones = ["a", "b", "c"], tiers = ["api", "fraud", "payment"];
const NS = "http://www.w3.org/2000/svg";
const topo = document.getElementById("topo") as unknown as SVGSVGElement;
const nodeEl: Record<string, SVGRectElement> = {};
zones.forEach((z, zi) => tiers.forEach((t, ti) => {
  const r = document.createElementNS(NS, "rect");
  r.setAttribute("x", String(20 + zi * 230)); r.setAttribute("y", String(20 + ti * 80));
  r.setAttribute("width", "200"); r.setAttribute("height", "50"); r.setAttribute("fill", "#cfc");
  topo.appendChild(r); nodeEl[`${t}-${z}`] = r;
  const x = document.createElementNS(NS, "text");
  x.setAttribute("x", String(30 + zi * 230)); x.setAttribute("y", String(50 + ti * 80)); x.textContent = `${t}-${z}`;
  topo.appendChild(x);
}));
const pts: Record<string, Rec[]> = {};
const truth: any[] = [];
const sel = document.getElementById("series") as HTMLSelectElement;
const cv = document.getElementById("tl") as HTMLCanvasElement;
function draw() {
  const g = cv.getContext("2d")!; g.clearRect(0, 0, cv.width, cv.height);
  const rs = pts[sel.value] || []; if (!rs.length) return;
  const t0 = rs[0].t, t1 = rs[rs.length - 1].t || t0 + 1;
  const vs = rs.map(r => r.value).filter(isFinite); const lo = Math.min(...vs), hi = Math.max(...vs, lo + 1);
  const X = (t: number) => 10 + (t - t0) / (t1 - t0 || 1) * 880, Y = (v: number) => 250 - (v - lo) / (hi - lo) * 240;
  for (const tr of truth) { g.fillStyle = "rgba(255,160,0,.2)"; g.fillRect(X(tr.start), 0, Math.max(2, X(tr.end) - X(tr.start)), 260); }
  g.strokeStyle = "#036"; g.beginPath(); rs.forEach((r, i) => { const x = X(r.t), y = isFinite(r.value) ? Y(r.value) : 0; i ? g.lineTo(x, y) : g.moveTo(x, y); }); g.stroke();
  for (const r of rs) if (r.v.flags & 0xfff) { g.fillStyle = "red"; g.fillRect(X(r.t) - 2, 0, 3, 8); }
}
function ingest(r: Rec) {
  if (!pts[r.series]) { pts[r.series] = []; const o = document.createElement("option"); o.textContent = r.series; sel.appendChild(o); }
  pts[r.series].push(r);
  if (r.v.flags & 0xfff) { const k = Object.keys(nodeEl)[Number(BigInt(r.series) % 9n)]; nodeEl[k].setAttribute("fill", "#f99"); }
}
const ws = new WebSocket(`ws://${location.host}/ws`);
const st = document.getElementById("status")!; let n = 0;
ws.onmessage = e => {
  const m = JSON.parse(e.data);
  if (m.type === "hello") document.getElementById("score")!.textContent = m.scoreboard;
  else if (m.type === "truth") truth.push(m.data);
  else if (m.type === "record") { ingest(m.data); if (++n % 50 === 0) { st.textContent = `${n} records`; draw(); } }
  else if (m.type === "end") { st.textContent = `done: ${n} records`; draw(); }
};
sel.onchange = draw;
