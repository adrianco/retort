// Pure functions and types for the viz UI. No DOM access, so they run under node --test.

export const ZONES = ["a", "b", "c"] as const;
/** Signals per zone, in series-id order (see plausibility-sim model.rs). */
export const SIGNALS = ["api.requests", "api.latency_ms", "payment.errors"] as const;

/** Bits 0..9 of the verdict flags are hazard bits (SPEC section 2); 10 and 11 are markers. */
export const HAZARD_MASK = 0x03ff;

/** Names of flag bits 0..11 (SPEC section 2). */
export const FLAG_NAMES: readonly string[] = [
  "MISSING",
  "ZEROED",
  "OVERFLOW",
  "CORRUPTED",
  "OUT_OF_ORDER",
  "TOO_RAPID",
  "TOO_INFREQUENT",
  "DELAYED",
  "COORDINATION",
  "DEGRADATION",
  "UNCHECKED",
  "SUMMARISED",
];

export interface RecordEvent {
  series: number;
  time_ns: number;
  end_ns: number;
  value: number | string;
  count: number;
  sum: number | string;
  min: number | string;
  max: number | string;
  verdict: string;
}

export interface TruthEvent {
  hazard: string;
  signal: string;
  zone: string | null;
  series: number[];
  start_ns: number;
  end_ns: number;
}

export interface HazardScore {
  hazard: string;
  path: string;
  injections: number;
  detected: number;
  detection_rate: number | null;
  mean_time_to_detect_s: number | null;
}

export interface ScoreDoc {
  scenario: string;
  samples: number;
  clean_samples: number;
  flagged_clean_samples: number;
  false_positive_rate: number;
  hazards: HazardScore[];
}

export type VizEvent =
  | { kind: "record"; data: RecordEvent }
  | { kind: "truth"; data: TruthEvent }
  | { kind: "score"; data: ScoreDoc }
  | { kind: "end"; data: null };

/** A decoded 16-byte verdict (SPEC section 1, little-endian). */
export interface Verdict {
  confidence: number;
  action: number;
  flags: number;
  suppressed: number;
  lagMs: number;
  formatVersion: number;
  rung: number;
  thresholdVersion: number;
}

/** Parse one WebSocket text frame. Returns null for anything that is not a known event. */
export function parseEvent(text: string): VizEvent | null {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return null;
  }
  if (typeof raw !== "object" || raw === null) return null;
  const kind = (raw as { kind?: unknown }).kind;
  switch (kind) {
    case "record":
    case "truth":
    case "score":
    case "end":
      return raw as VizEvent;
    default:
      return null;
  }
}

/** Decode the 32-hex-digit verdict string emitted by the simulator. */
export function decodeVerdict(hex: string): Verdict | null {
  if (!/^[0-9a-f]{32}$/.test(hex)) return null;
  const b = new Uint8Array(16);
  for (let i = 0; i < 16; i++) b[i] = parseInt(hex.slice(2 * i, 2 * i + 2), 16);
  const u16 = (o: number) => b[o] | (b[o + 1] << 8);
  const u32 = (o: number) => (b[o] | (b[o + 1] << 8) | (b[o + 2] << 16) | (b[o + 3] << 24)) >>> 0;
  return {
    confidence: b[0],
    action: b[1],
    flags: u16(2),
    suppressed: u32(4),
    lagMs: u32(8),
    formatVersion: b[12],
    rung: b[13],
    thresholdVersion: u16(14),
  };
}

/** Names of the set flag bits; bits without a v1 name are shown as `bitN`. */
export function flagNames(flags: number): string[] {
  const out: string[] = [];
  for (let i = 0; i < 16; i++) {
    if ((flags >>> i) & 1) out.push(FLAG_NAMES[i] ?? `bit${i}`);
  }
  return out;
}

/** True when the record carries at least one hazard bit (0..9). */
export function isHazardous(flags: number): boolean {
  return (flags & HAZARD_MASK) !== 0;
}

/** Zone and signal for a series id: id = z * SIGNALS.length + s + 1. */
export function seriesInfo(id: number): { zone: string; signal: string } | null {
  const idx = id - 1;
  if (!Number.isInteger(idx) || idx < 0) return null;
  const zone = ZONES[Math.floor(idx / SIGNALS.length)];
  const signal = SIGNALS[idx % SIGNALS.length];
  if (zone === undefined) return null;
  return { zone, signal };
}

export type NodeId = "customer" | "api" | "fraud" | "payment";

/** Topology node fed by a signal. The fraud gateway has no signal of its own. */
export function nodeForSignal(signal: string): NodeId | null {
  switch (signal) {
    case "api.requests":
      return "customer";
    case "api.latency_ms":
      return "api";
    case "payment.errors":
      return "payment";
    default:
      return null;
  }
}

/** Lane index (0..8) for a zone and signal: zone-major, signal-minor. */
export function laneIndex(zone: string, signal: string): number {
  const z = (ZONES as readonly string[]).indexOf(zone);
  const s = (SIGNALS as readonly string[]).indexOf(signal);
  return z < 0 || s < 0 ? -1 : z * SIGNALS.length + s;
}

export function nsToSeconds(ns: number): number {
  return ns / 1e9;
}
