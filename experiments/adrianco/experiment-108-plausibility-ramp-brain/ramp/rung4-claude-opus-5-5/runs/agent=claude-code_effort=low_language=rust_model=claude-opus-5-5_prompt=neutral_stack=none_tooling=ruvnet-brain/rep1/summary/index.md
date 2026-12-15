# Architecture summary — Plausibility

> Generated manually by `evaluate-run` (the `run-summary` skill was not
> available in this session). Covers the modules, interfaces and flow.

## Workspace layout

A Cargo workspace of 8 Rust crates plus a Go module and a Lean model.

| Module | Role | ADRs |
|---|---|---|
| `crates/plausibility-core` | Dependency-free reference hot path: 16-byte verdict, 7 checks, spike ladder, `observe`/`tick`, bounded series table, atomic threshold swap | 2, 5, 6, 7, 8 |
| `crates/plausibility-sim` | Deterministic discrete-event simulator (in-crate SplitMix64→xoshiro256** PRNG), hazard injectors, ground-truth log, scorer, golden-corpus + differential generators, `bench` subcommand | 4, 12 |
| `crates/plausibility-drift` | Hazard 10: canaries + two-sided CUSUM baselines → DEGRADATION | 14 |
| `crates/plausibility-memory` | Cold-path service: bounded ring intake, versioned threshold-table publishing, ruVector-backed topology/coherence/absence (pinned `36563ff`) for hazards 2, 4, 9 | 8, 10 |
| `crates/plausibility-control` | Control contract + MCP-proxy control filter; `cognitum-gate-kernel` gate mapping permit/defer/deny → allow/hold/deny | 13 |
| `crates/plausibility-model` | Model filter: expected-vs-observed effect, CUSUM prediction-error trend per controller | 15 |
| `crates/plausibility-viz` | Rust server streaming events over WebSocket + run replay; single-page `assets/index.html` (SVG topology, canvas timeline, scoreboard) | 11 |
| `crates/plausibility-ffi` | C ABI (`cdylib`/`staticlib`): `pl_observe_batch`, `pl_tick`, `pl_flush`, `pl_apply_cold` | 3 |
| `go/core` | Native Go port of the hot path (no cgo); JSONL IO; corpus + Lean-table differential tests | 3, 4 |
| `go/processor` | OpenTelemetry Collector processor emitting verdicts as OTLP attributes, panic-safe (UNCHECKED) | 3 |
| `spec/lean/Plausibility.lean` | Lean 4 model of the pure decision functions (confidence table, rung ladder) with proofs; executable prints tables Rust & Go test against | 9 |

## Key interfaces

- `observe(&mut self, &Sample, out)` / `tick(&mut self, now_ns, out)` — the hot-path entry points, no I/O, emit `Record`s.
- `Verdict::to_bytes() -> [u8;16]` / `from_bytes(&[u8;16]) -> Option<Verdict>` — the wire format, little-endian, reserved bits rejected.
- `GateDecision {Permit,Defer,Deny}` → `Outcome {Allow,Hold,Deny}` — the control filter decision.
- C ABI `pl_*` functions over an opaque `PlFilter` for cross-language embedding.

## Flow

Simulator → JSONL sample stream (+ ground-truth log) → hot path (`observe`/`tick`)
emits 16-byte verdicts → cold path (`plausibility-memory`) consumes micro-batches
and republishes versioned threshold tables consumed via atomic swap → scorer
computes detection rate / FP / time-to-detect per hazard against ground truth.
Rust core and Go core are held byte-identical by `scripts/verify-corpus.sh` and
the golden corpus under `corpus/` (`manifest.tsv`).

## Notable gaps (see findings.jsonl)

- Lean models only the pure tables, not the full `observe`/`tick` state machine,
  and does not generate `expected.jsonl` (the Rust reference does) — the README
  flags this as the main open item against ADR 4.
- The viz SPA is a single inline `index.html` (HTML+JS), not TypeScript sources.
