// Canvas signal timeline: one lane per zone and signal, injection bands behind hazardous points.

import { ZONES, SIGNALS, type TruthEvent } from "./model.js";

export interface Point {
  t: number; // seconds
  lane: number;
  hazardous: boolean;
}

const LABEL_W = 130;
const PAD_R = 12;
const PAD_T = 14;
const LANE_H = 30;

export class Timeline {
  private readonly ctx: CanvasRenderingContext2D;

  constructor(private readonly canvas: HTMLCanvasElement) {
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("canvas 2d context unavailable");
    this.ctx = ctx;
  }

  get laneCount(): number {
    return ZONES.length * SIGNALS.length;
  }

  draw(points: readonly Point[], truths: readonly TruthEvent[]): void {
    const dpr = window.devicePixelRatio || 1;
    const cssW = this.canvas.clientWidth || 900;
    const cssH = PAD_T * 2 + this.laneCount * LANE_H;
    this.canvas.width = Math.round(cssW * dpr);
    this.canvas.height = Math.round(cssH * dpr);
    this.canvas.style.height = `${cssH}px`;
    const g = this.ctx;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, cssW, cssH);
    g.font = "12px system-ui, sans-serif";

    const times = [
      ...points.map((p) => p.t),
      ...truths.flatMap((t) => [t.start_ns / 1e9, t.end_ns / 1e9]),
    ];
    const t0 = times.length ? Math.min(...times) : 0;
    const t1 = times.length ? Math.max(...times) : 1;
    const span = t1 - t0 || 1;
    const plotW = cssW - LABEL_W - PAD_R;
    const xOf = (t: number) => LABEL_W + ((t - t0) / span) * plotW;
    const yOf = (lane: number) => PAD_T + lane * LANE_H + LANE_H / 2;

    // Lane labels and separators.
    g.fillStyle = "#555";
    g.strokeStyle = "#ddd";
    ZONES.forEach((zone, zi) => {
      SIGNALS.forEach((signal, si) => {
        const lane = zi * SIGNALS.length + si;
        const y = PAD_T + lane * LANE_H;
        g.fillText(`${zone} ${signal}`, 6, yOf(lane) + 4);
        g.beginPath();
        g.moveTo(LABEL_W, y + LANE_H);
        g.lineTo(cssW - PAD_R, y + LANE_H);
        g.stroke();
      });
    });

    // Injection bands: a truth applies to lanes of its signal, in its zone (or every zone if null).
    g.fillStyle = "rgba(230, 150, 40, 0.18)";
    for (const t of truths) {
      const x = xOf(t.start_ns / 1e9);
      const w = Math.max(2, xOf(t.end_ns / 1e9) - x);
      ZONES.forEach((zone, zi) => {
        if (t.zone !== null && t.zone !== zone) return;
        SIGNALS.forEach((signal, si) => {
          if (t.signal !== signal) return;
          const lane = zi * SIGNALS.length + si;
          g.fillRect(x, PAD_T + lane * LANE_H + 2, w, LANE_H - 4);
        });
      });
    }

    // Verdict points: grey when clean, red when a hazard bit is set.
    for (const p of points) {
      if (p.lane < 0 || p.lane >= this.laneCount) continue;
      g.fillStyle = p.hazardous ? "#c0392b" : "#7f8c8d";
      g.beginPath();
      g.arc(xOf(p.t), yOf(p.lane), p.hazardous ? 3 : 1.5, 0, Math.PI * 2);
      g.fill();
    }
  }
}
