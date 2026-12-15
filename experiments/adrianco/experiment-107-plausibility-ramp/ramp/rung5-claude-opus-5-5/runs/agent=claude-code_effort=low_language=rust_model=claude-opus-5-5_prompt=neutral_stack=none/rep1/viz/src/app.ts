// Plausibility demo view (ADR 11): SVG topology, canvas signal timeline,
// spike-ladder table and scoreboard. No framework. Events come either embedded
// in the page (recorded run) or live over a WebSocket from plausibility-viz.

interface VerdictRecord {
  series: string; kind: string; time_ns: number; first_ns: number; last_ns: number;
  value: number | string; count: number; confidence: number; flags: number;
  action: string; suppressed: number; lag_ms: number; rung: string; threshold_version: number;
}
interface Truth { hazard: string; series: string[]; start_ns: number; end_ns: number; }
interface HazardScore { hazard: string; injections: number; detected: number; mean_ttd_ms: number | null; }
interface Score { hazards: HazardScore[]; fp_flagged: number; fp_total: number; fp_rate: number; }
interface Health { type: "health"; series: number; samples_in: number; records_out: number; }
type VizEvent =
  | { type: "series"; series: string; name: string }
  | { type: "truth"; truth: Truth }
  | { type: "verdict"; v: VerdictRecord }
  | { type: "score"; score: Score }
  | Health;
interface Ladder { in: number; out: number; supp: number; rung: string; }

declare global {
  interface Window { PLAUSIBILITY_EVENTS?: VizEvent[]; PLAUSIBILITY_LIVE?: string; }
}

const S = {
  names: {} as Record<string, string>,
  verdicts: [] as VerdictRecord[],
  truth: [] as Truth[],
  score: null as Score | null,
  health: null as Health | null,
  latest: {} as Record<string, VerdictRecord>,
  ladder: {} as Record<string, Ladder>,
};

const FLAGS: string[] = ["missing", "zeroed", "overflow", "corrupted", "out_of_order", "too_rapid",
  "infrequent", "delayed", "coordination", "degradation", "unchecked", "summarised"];
const UNCHECKED = 1 << 10;
const css = (n: string): string => getComputedStyle(document.documentElement).getPropertyValue(n).trim();
const flagNames = (f: number): string => FLAGS.filter((_, i) => f & (1 << i)).join(", ");
const el = <T extends HTMLElement | SVGElement>(id: string): T => document.getElementById(id) as unknown as T;

function colour(v: VerdictRecord | null | undefined): string {
  if (!v || v.flags & UNCHECKED) return css("--unk");
  return v.confidence >= 200 ? css("--ok") : v.confidence >= 100 ? css("--warn") : css("--bad");
}

export function ingest(e: VizEvent): void {
  switch (e.type) {
    case "series": {
      S.names[e.series] = e.name;
      const o = document.createElement("option");
      o.value = e.series; o.textContent = e.name;
      el<HTMLSelectElement>("pick").appendChild(o);
      break;
    }
    case "truth": S.truth.push(e.truth); break;
    case "verdict": {
      const v = e.v;
      S.verdicts.push(v);
      S.latest[v.series] = v;
      const l = S.ladder[v.series] || (S.ladder[v.series] = { in: 0, out: 0, supp: 0, rung: "pass" });
      l.in += v.kind === "missing" ? 0 : 1 + v.suppressed;
      l.out++; l.supp += v.suppressed; l.rung = v.rung;
      break;
    }
    case "score": S.score = e.score; break;
    case "health": S.health = e; break;
  }
}

function drawTopo(): void {
  const svg = el<SVGSVGElement>("topo");
  let h = "";
  const svcs: [number, string][] = [[1, "api"], [2, "fraud"], [3, "payment"]];
  const zones = ["a", "b", "c"];
  svcs.forEach(([s, n], i) => {
    zones.forEach((z, j) => {
      const x = 20 + i * 150, y = 20 + j * 65;
      const ids = [1, 2, 3].map((m) => String(s * 1000 + j * 100 + m));
      const vs = ids.map((id) => S.latest[id]).filter(Boolean);
      const worst = vs.length ? vs.reduce((a, b) => (a.confidence <= b.confidence ? a : b)) : null;
      const flags = vs.reduce((a, v) => a | (v.flags & 0x3ff), 0);
      h += `<rect x="${x}" y="${y}" width="120" height="50" rx="6" fill="${colour(worst)}" opacity="0.85"><title>${n}.${z}: ${flagNames(flags) || "no hazards"}</title></rect>`;
      h += `<text x="${x + 6}" y="${y + 16}">${n}.${z}</text><text x="${x + 6}" y="${y + 32}">${worst ? "conf " + worst.confidence : "no data"}</text>`;
      if (flags) h += `<text x="${x + 6}" y="${y + 45}">${flagNames(flags).slice(0, 22)}</text>`;
      if (i < 2) h += `<line x1="${x + 120}" y1="${y + 25}" x2="${x + 150}" y2="${y + 25}" stroke="${css("--muted")}"/>`;
    });
  });
  svg.innerHTML = h;
}

function drawTimeline(): void {
  const c = el<HTMLCanvasElement>("tl");
  const g = c.getContext("2d");
  if (!g) return;
  const id = el<HTMLSelectElement>("pick").value;
  g.clearRect(0, 0, c.width, c.height);
  const vs = S.verdicts.filter((v) => v.series === id);
  if (!vs.length) return;
  let t0 = Infinity, t1 = -Infinity;
  for (const v of S.verdicts) { t0 = Math.min(t0, v.first_ns); t1 = Math.max(t1, v.last_ns); }
  const X = (t: number): number => 40 + ((t - t0) / (t1 - t0 || 1)) * (c.width - 60);
  S.truth.filter((t) => t.series.map(String).includes(id)).forEach((t) => {
    g.fillStyle = "rgba(207,34,46,0.12)";
    g.fillRect(X(t.start_ns), 0, X(t.end_ns) - X(t.start_ns), c.height - 20);
    g.fillStyle = css("--bad");
    g.fillText("injected: " + t.hazard, X(t.start_ns) + 3, 12);
  });
  const vals = vs.map((v) => +v.value).filter(Number.isFinite);
  const lo = Math.min(...vals), hi = Math.max(...vals);
  const Y = (v: number): number => 20 + (1 - (v - lo) / (hi - lo || 1)) * (c.height - 120);
  g.strokeStyle = css("--accent");
  g.beginPath();
  let first = true;
  vs.forEach((v) => {
    const y = +v.value;
    if (!Number.isFinite(y)) return;
    if (first) g.moveTo(X(v.time_ns), Y(y)); else g.lineTo(X(v.time_ns), Y(y));
    first = false;
  });
  g.stroke();
  vs.forEach((v) => {
    g.fillStyle = colour(v);
    g.fillRect(X(v.first_ns), c.height - 70, Math.max(2, X(v.last_ns) - X(v.first_ns)), 30);
  });
  g.fillStyle = css("--muted");
  g.fillText("value", 2, 30);
  g.fillText("verdict", 2, c.height - 52);
  g.fillText(((t1 - t0) / 1e9).toFixed(0) + " s", c.width - 40, c.height - 4);
}

function drawTables(): void {
  const sc = el<HTMLTableElement>("score");
  if (S.score) {
    const s = S.score;
    sc.innerHTML = "<tr><th>hazard</th><th>injected</th><th>detected</th><th>mean ttd ms</th></tr>" +
      s.hazards.map((h) => `<tr><td>${h.hazard}</td><td>${h.injections}</td><td>${h.detected}</td><td>${h.mean_ttd_ms ?? "–"}</td></tr>`).join("") +
      `<tr><td>false positives</td><td colspan=3>${s.fp_flagged} / ${s.fp_total} (${(100 * s.fp_rate).toFixed(2)}%)</td></tr>`;
  }
  const he = el<HTMLTableElement>("health");
  he.innerHTML = S.health
    ? `<tr><td>series</td><td>${S.health.series}</td></tr><tr><td>samples in</td><td>${S.health.samples_in}</td></tr><tr><td>records out</td><td>${S.health.records_out}</td></tr>`
    : `<tr><td>records so far</td><td>${S.verdicts.length}</td></tr>`;
  const busy = Object.entries(S.ladder).filter(([, l]) => l.supp > 0 || l.rung !== "pass");
  el<HTMLTableElement>("ladder").innerHTML = "<tr><th>series</th><th>rung</th><th>samples in</th><th>records out</th><th>suppressed</th></tr>" +
    (busy.length
      ? busy.map(([id, l]) => `<tr><td>${S.names[id] || id}</td><td>${l.rung}</td><td>${l.in}</td><td>${l.out}</td><td>${l.supp}</td></tr>`).join("")
      : "<tr><td colspan=5>no series above budget</td></tr>");
}

function redraw(): void { drawTopo(); drawTimeline(); drawTables(); }

el<HTMLSelectElement>("pick").onchange = drawTimeline;

if (window.PLAUSIBILITY_EVENTS) {
  window.PLAUSIBILITY_EVENTS.forEach(ingest);
  const inj = S.truth[0];
  if (inj) el<HTMLSelectElement>("pick").value = String(inj.series[0]);
  redraw();
}

if (window.PLAUSIBILITY_LIVE) {
  const url = new URL(window.PLAUSIBILITY_LIVE, location.href);
  url.protocol = location.protocol === "https:" ? "wss:" : "ws:";
  const ws = new WebSocket(url.toString());
  let pending = false;
  ws.onmessage = (m: MessageEvent<string>) => {
    ingest(JSON.parse(m.data) as VizEvent);
    if (!pending) { pending = true; setTimeout(() => { pending = false; redraw(); }, 250); }
  };
}
