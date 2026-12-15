// Plausibility demo view (ADR 11). No framework: SVG topology, canvas
// timeline, HTML tables. Build with `npm run build` (tsc) in viz/; the
// compiled dist/app.js is checked in and embedded by `plausibility-viz`.

// Record tuple: [series, kind, _, t_ms, value|null, count, confidence, flags, rung]
type Rec = [number, string, unknown, number, number | null, number, number, number, number];
interface Series { name: string; service?: string; zone?: string; }
interface Truth { series: string[]; start_ns: number; end_ns: number; derived?: boolean; }
interface HazardScore { injections: number; detected: number; mean_ttd_ms: number | null; }
interface Score { per_hazard: Record<string, HazardScore>; false_positive_rate: number; flagged_clean_samples: number; clean_samples: number; }
interface Health { hot_ns_per_sample: number; samples: number; records: number; series: number; suppressed: number; cold_batches: number; cold_tables: number; }
interface Payload {
  scenario: { name: string; description?: string; duration_s: number };
  catalog: Series[]; records: Rec[]; truth: Truth[]; score: Score | null;
  boundary?: string[]; health: Health; flag_names: string[];
  bySeries?: Rec[][];
}
type Msg = { type: 'init'; payload: Payload } | { type: 'records'; records: Rec[] } | { type: 'end' };

declare const EMBED: Payload | null;

const $ = <T extends HTMLElement = HTMLElement>(id: string): T => document.getElementById(id) as T;
const css = (v: string): string => getComputedStyle(document.documentElement).getPropertyValue(v).trim();
const RUNGS = ['pass', 'dedup', 'summarise', 'sample'];
let P: Payload | null = null;
let T = 0;

function pay(): Payload { if (!P) throw new Error('no payload'); return P; }
function flagNames(f: number): string { return pay().flag_names.filter((_, i) => f & (1 << i)).join(', ') || 'none'; }
function confColor(c: number | null): string {
  return c == null ? css('--unchecked') : c >= 200 ? css('--good') : c >= 100 ? css('--warning') : css('--critical');
}
function tip(e: MouseEvent, html: string | null): void {
  const t = $('tip');
  if (!html) { t.style.display = 'none'; return; }
  t.innerHTML = html; t.style.display = 'block';
  t.style.left = (e.clientX + 12) + 'px'; t.style.top = (e.clientY + 12) + 'px';
}

function load(p: Payload): void {
  P = p;
  const by: Rec[][] = p.catalog.map(() => []);
  for (const r of p.records) if (r[0] < p.catalog.length) by[r[0]].push(r);
  p.bySeries = by;
  $('scen').textContent = `${p.scenario.name} — ${p.scenario.description || ''}`;
  const tm = $<HTMLInputElement>('time');
  tm.max = String(p.scenario.duration_s); tm.value = String(p.scenario.duration_s); T = +tm.value * 1000;
  const sel = $<HTMLSelectElement>('series'); sel.innerHTML = '';
  p.catalog.forEach((s, i) => sel.add(new Option(s.name, String(i))));
  const hit = p.truth[0]?.series;
  if (hit) sel.value = String(p.catalog.findIndex(s => s.name === hit[0]));
  render();
}

function latest(i: number): Rec | null {
  if (i < 0) return null;
  let best: Rec | null = null;
  for (const r of pay().bySeries![i]) { if (r[3] <= T) best = r; else break; }
  return best;
}

function renderTopo(): void {
  const p = pay();
  const svg = $('topo') as unknown as SVGSVGElement; svg.innerHTML = '';
  const ns = 'http://www.w3.org/2000/svg';
  const el = (n: string, a: Record<string, string | number>): SVGElement => {
    const e = document.createElementNS(ns, n) as SVGElement;
    for (const k in a) e.setAttribute(k, String(a[k]));
    svg.appendChild(e); return e;
  };
  ['a', 'b', 'c'].forEach((z, zi) => {
    const y = 50 + zi * 90;
    el('text', { x: 8, y: y + 5, fill: css('--muted'), 'font-size': 12 }).textContent = 'zone ' + z;
    ['api', 'fraud', 'payment'].forEach((s, si) => {
      const x = 110 + si * 150;
      if (si < 2) el('line', { x1: x + 50, y1: y, x2: x + 100, y2: y, stroke: css('--grid'), 'stroke-width': 2 });
      const ids = p.catalog.map((c, i) => [c, i] as [Series, number]).filter(([c]) => c.service === s && c.zone === z);
      ids.forEach(([c, i], k) => {
        const r = latest(i); const conf = r ? r[6] : null;
        const sq = el('rect', { x: x - 40 + k * 22, y: y - 10, width: 18, height: 18, rx: 4, fill: confColor(conf),
          stroke: css('--surface'), 'stroke-width': 2, class: 'node' });
        sq.addEventListener('mousemove', e => tip(e as MouseEvent,
          `<b>${c.name}</b><br>confidence ${conf ?? '—'}<br>flags: ${r ? flagNames(r[7]) : '—'}<br>rung: ${r ? RUNGS[r[8]] : '—'}`));
        sq.addEventListener('mouseleave', e => tip(e as MouseEvent, null));
        sq.addEventListener('click', () => { $<HTMLSelectElement>('series').value = String(i); renderTimeline(); });
      });
      const bad = (p.boundary || []).includes(`${s}.${z}`);
      el('text', { x: x - 40, y: y + 26, fill: bad ? css('--critical') : css('--ink'), 'font-size': 12 }).textContent =
        s + (bad ? ' ⚠ incoherent' : '');
    });
    const r = latest(p.catalog.findIndex(c => c.name === `canary.${z}.value`));
    el('circle', { cx: 530, cy: y, r: 8, fill: confColor(r ? r[6] : null), stroke: css('--surface'), 'stroke-width': 2 });
    el('text', { x: 500, y: y + 26, fill: css('--muted'), 'font-size': 11 }).textContent = 'canary';
  });
}

function renderTimeline(): void {
  const p = pay();
  const i = +$<HTMLSelectElement>('series').value, c = $<HTMLCanvasElement>('tl'), ctx = c.getContext('2d')!;
  const dpr = window.devicePixelRatio || 1, W = c.clientWidth, H = 220;
  c.width = W * dpr; c.height = H * dpr; ctx.scale(dpr, dpr); ctx.clearRect(0, 0, W, H);
  $('sname').textContent = p.catalog[i].name;
  const rs = p.bySeries![i], dur = p.scenario.duration_s * 1000, L = 48, R = W - 10, top = 10, bot = H - 24;
  const vals = rs.map(r => r[4]).filter((v): v is number => v != null && isFinite(v) && Math.abs(v) < 1e11);
  const lo = Math.min(...vals, 0); let hi = Math.max(...vals, 1); if (hi === lo) hi = lo + 1;
  const X = (t: number) => L + (R - L) * t / dur, Y = (v: number) => bot - (bot - top) * (v - lo) / (hi - lo);
  for (const g of p.truth) if (g.series.includes(p.catalog[i].name)) {
    ctx.fillStyle = g.derived ? 'rgba(154,154,160,.25)' : 'rgba(251,179,21,.35)';
    ctx.fillRect(X(g.start_ns / 1e6), top, X(g.end_ns / 1e6) - X(g.start_ns / 1e6), bot - top);
  }
  ctx.strokeStyle = css('--grid'); ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(L, bot); ctx.lineTo(R, bot); ctx.stroke();
  ctx.fillStyle = css('--muted'); ctx.font = '11px system-ui';
  ctx.fillText(hi.toPrecision(4), 2, top + 8); ctx.fillText(lo.toPrecision(4), 2, bot);
  for (let s = 0; s <= dur / 1000; s += Math.max(10, Math.round(dur / 10000) * 10)) ctx.fillText(s + 's', X(s * 1000) - 8, H - 6);
  ctx.strokeStyle = css('--accent'); ctx.lineWidth = 2; ctx.beginPath(); let pen = false;
  for (const r of rs) {
    const v = r[4];
    if (v == null || r[1] === 'missing' || Math.abs(v) >= 1e11) { pen = false; continue; }
    const x = X(r[3]), y = Y(v); if (pen) ctx.lineTo(x, y); else ctx.moveTo(x, y); pen = true;
  }
  ctx.stroke();
  for (const r of rs) if (r[7] & 0x3ff) {
    const v = r[4]; const y = (v == null || Math.abs(v) >= 1e11) ? top + 6 : Y(v);
    ctx.fillStyle = css('--critical'); ctx.strokeStyle = css('--surface'); ctx.lineWidth = 2;
    ctx.beginPath(); ctx.arc(X(r[3]), y, 4, 0, 7); ctx.fill(); ctx.stroke();
  }
  ctx.strokeStyle = css('--muted'); ctx.setLineDash([3, 3]); ctx.beginPath(); ctx.moveTo(X(T), top); ctx.lineTo(X(T), bot); ctx.stroke(); ctx.setLineDash([]);
  c.onmousemove = (e: MouseEvent) => {
    const t = (e.offsetX - L) / (R - L) * dur; let best: Rec | null = null, bd = 1e18;
    for (const r of rs) { const d = Math.abs(r[3] - t); if (d < bd) { bd = d; best = r; } }
    if (!best) return tip(e, null);
    tip(e, `<b>${(best[3] / 1000).toFixed(2)} s</b> ${best[1]}<br>value ${best[4] ?? 'NaN/—'}<br>count ${best[5]}, confidence ${best[6]}<br>flags: ${flagNames(best[7])}<br>rung: ${RUNGS[best[8]]}`);
  };
  c.onmouseleave = (e: MouseEvent) => tip(e, null);
}

function renderScore(): void {
  const s = pay().score;
  if (!s) { $('score').textContent = 'ground truth off (operational view)'; return; }
  let h = '<table><tr><th>hazard</th><th>detected</th><th>mean time to detect</th></tr>';
  for (const [k, v] of Object.entries(s.per_hazard)) if (v.injections)
    h += `<tr><td>${k}</td><td>${v.detected} / ${v.injections}</td><td>${v.mean_ttd_ms == null ? '—' : (v.mean_ttd_ms / 1000).toFixed(2) + ' s'}</td></tr>`;
  h += `</table><p>False-positive rate: <b>${(s.false_positive_rate * 100).toFixed(3)} %</b> (${s.flagged_clean_samples} of ${s.clean_samples} clean samples)</p>`;
  $('score').innerHTML = h;
}

function renderLadder(): void {
  const p = pay();
  const rows = p.catalog.map((c, i) => {
    const rs = p.bySeries![i].filter(r => r[3] <= T);
    const inn = rs.reduce((a, r) => a + (r[1] === 'missing' ? 0 : r[5]), 0);
    const rung = rs.length ? Math.max(...rs.slice(-20).map(r => r[8])) : 0;
    return { name: c.name, inn, out: rs.length, sup: inn - rs.filter(r => r[1] !== 'missing').length, rung };
  }).filter(r => r.sup > 0 || r.rung > 0).sort((a, b) => b.sup - a.sup).slice(0, 10);
  $('ladder').innerHTML = rows.length
    ? '<table><tr><th>series</th><th>rung (recent)</th><th>samples in</th><th>records out</th><th>suppressed</th></tr>' +
      rows.map(r => `<tr><td>${r.name}</td><td>${RUNGS[r.rung]}</td><td>${r.inn}</td><td>${r.out}</td><td>${r.sup}</td></tr>`).join('') + '</table>'
    : '<p>All series on the pass rung.</p>';
}

function renderHealth(): void {
  const h = pay().health;
  $('health').innerHTML = `<table>
    <tr><td>hot path latency</td><td>${h.hot_ns_per_sample.toFixed(0)} ns / sample</td></tr>
    <tr><td>samples in → records out</td><td>${h.samples} → ${h.records}</td></tr>
    <tr><td>series cardinality</td><td>${h.series}</td></tr>
    <tr><td>suppressed (counted)</td><td>${h.suppressed}</td></tr>
    <tr><td>cold-path micro-batches / tables</td><td>${h.cold_batches} / ${h.cold_tables}</td></tr></table>`;
}

function render(): void {
  $('tlabel').textContent = (T / 1000).toFixed(0) + ' s';
  renderTopo(); renderTimeline(); renderScore(); renderLadder(); renderHealth();
}

$<HTMLInputElement>('time').oninput = (e: Event) => { T = +(e.target as HTMLInputElement).value * 1000; render(); };
$<HTMLSelectElement>('series').onchange = renderTimeline;
window.onresize = () => { if (P) renderTimeline(); };

// Live replay of a recorded run over a WebSocket (/ws?scenario=NAME).
function stream(name: string): void {
  const proto = location.protocol === 'https:' ? 'wss:' : 'ws:';
  const ws = new WebSocket(`${proto}//${location.host}/ws?scenario=${encodeURIComponent(name)}`);
  let p: Payload | null = null;
  ws.onmessage = (ev: MessageEvent) => {
    const m = JSON.parse(ev.data as string) as Msg;
    if (m.type === 'init') { p = m.payload; load(p); }
    else if (m.type === 'records' && p) {
      p.records.push(...m.records); load(p);
      const last = p.records[p.records.length - 1];
      const tm = $<HTMLInputElement>('time'); tm.value = String(Math.ceil((last ? last[3] : 0) / 1000));
      T = +tm.value * 1000; render();
    } else if (m.type === 'end') ws.close();
  };
}

if (EMBED) load(EMBED);
else fetch('/scenarios').then(r => r.json()).then((names: string[]) => {
  const pick = $<HTMLSelectElement>('pick'); pick.hidden = false;
  names.forEach(n => pick.add(new Option(n, n)));
  pick.onchange = () => stream(pick.value);
  pick.value = names.includes('zone-failure') ? 'zone-failure' : names[0];
  stream(pick.value);
});
