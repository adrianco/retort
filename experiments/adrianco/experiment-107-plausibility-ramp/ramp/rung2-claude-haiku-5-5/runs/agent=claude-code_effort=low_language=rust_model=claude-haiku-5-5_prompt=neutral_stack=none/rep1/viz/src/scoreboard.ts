// Scoreboard table: live counts while a run replays, and the simulator score when it arrives.

import type { ScoreDoc } from "./model.js";

export interface LiveCounts {
  records: number;
  hazardous: number;
}

function cell(row: HTMLTableRowElement, text: string): void {
  const td = document.createElement("td");
  td.textContent = text;
  row.appendChild(td);
}

function fmt(v: number | null, digits = 3): string {
  return v === null ? "-" : v.toFixed(digits);
}

export function renderScoreboard(
  summary: HTMLElement,
  table: HTMLTableElement,
  score: ScoreDoc | null,
  live: LiveCounts,
): void {
  const liveText = `records ${live.records}, hazardous ${live.hazardous}`;
  if (!score) {
    summary.textContent = `${liveText}. Score not available yet.`;
    table.replaceChildren();
    return;
  }
  summary.textContent =
    `scenario ${score.scenario}: samples ${score.samples}, clean ${score.clean_samples}, ` +
    `flagged clean ${score.flagged_clean_samples}, false-positive rate ${fmt(score.false_positive_rate, 4)} (${liveText})`;

  const head = document.createElement("thead");
  const hr = document.createElement("tr");
  for (const h of ["hazard", "path", "injections", "detected", "rate", "mean time to detect (s)"]) {
    const th = document.createElement("th");
    th.textContent = h;
    hr.appendChild(th);
  }
  head.appendChild(hr);

  const body = document.createElement("tbody");
  for (const h of score.hazards) {
    const tr = document.createElement("tr");
    cell(tr, h.hazard);
    cell(tr, h.path);
    cell(tr, String(h.injections));
    cell(tr, String(h.detected));
    cell(tr, h.detection_rate === null ? "-" : `${(h.detection_rate * 100).toFixed(1)}%`);
    cell(tr, fmt(h.mean_time_to_detect_s, 2));
    body.appendChild(tr);
  }
  table.replaceChildren(head, body);
}
