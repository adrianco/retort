// Entry point: connects to /ws, folds events into state, and redraws on animation frames.

import {
  decodeVerdict,
  isHazardous,
  laneIndex,
  nodeForSignal,
  nsToSeconds,
  parseEvent,
  seriesInfo,
  type ScoreDoc,
  type TruthEvent,
  type VizEvent,
} from "./model.js";
import { buildTopology, updateTopology } from "./topology.js";
import { Timeline, type Point } from "./timeline.js";
import { renderScoreboard } from "./scoreboard.js";

const state = {
  points: [] as Point[],
  truths: [] as TruthEvent[],
  score: null as ScoreDoc | null,
  nodeCounts: new Map<string, number>(),
  records: 0,
  hazardous: 0,
  status: "connecting",
};

function bump(key: string): void {
  state.nodeCounts.set(key, (state.nodeCounts.get(key) ?? 0) + 1);
}

function apply(ev: VizEvent): void {
  switch (ev.kind) {
    case "truth":
      state.truths.push(ev.data);
      break;
    case "score":
      state.score = ev.data;
      break;
    case "end":
      state.status = "replay finished";
      break;
    case "record": {
      const verdict = decodeVerdict(ev.data.verdict);
      const info = seriesInfo(ev.data.series);
      if (!verdict || !info) break;
      const hazardous = isHazardous(verdict.flags);
      state.records++;
      state.points.push({
        t: nsToSeconds(ev.data.time_ns),
        lane: laneIndex(info.zone, info.signal),
        hazardous,
      });
      if (hazardous) {
        state.hazardous++;
        const node = nodeForSignal(info.signal);
        if (node) bump(`${info.zone}/${node}`);
        bump(`${info.zone}/fraud`);
      }
      break;
    }
  }
}

function main(): void {
  const svg = document.getElementById("topology") as unknown as SVGSVGElement;
  const canvas = document.getElementById("timeline") as HTMLCanvasElement;
  const table = document.getElementById("scoreboard") as HTMLTableElement;
  const summary = document.getElementById("scoreboard-summary") as HTMLElement;
  const status = document.getElementById("status") as HTMLElement;

  buildTopology(svg);
  const timeline = new Timeline(canvas);

  let scheduled = false;
  const render = (): void => {
    scheduled = false;
    updateTopology(svg, state.nodeCounts);
    timeline.draw(state.points, state.truths);
    renderScoreboard(summary, table, state.score, { records: state.records, hazardous: state.hazardous });
    status.textContent = state.status;
  };
  const schedule = (): void => {
    if (!scheduled) {
      scheduled = true;
      requestAnimationFrame(render);
    }
  };

  const proto = location.protocol === "https:" ? "wss" : "ws";
  const ws = new WebSocket(`${proto}://${location.host}/ws`);
  ws.onopen = () => {
    state.status = "streaming";
    schedule();
  };
  ws.onmessage = (m) => {
    const ev = parseEvent(String(m.data));
    if (ev) apply(ev);
    schedule();
  };
  ws.onclose = () => {
    if (state.status !== "replay finished") state.status = "disconnected";
    schedule();
  };
  ws.onerror = () => {
    state.status = "connection error (is plausibility-viz running?)";
    schedule();
  };
  window.addEventListener("resize", schedule);
  schedule();
}

main();
