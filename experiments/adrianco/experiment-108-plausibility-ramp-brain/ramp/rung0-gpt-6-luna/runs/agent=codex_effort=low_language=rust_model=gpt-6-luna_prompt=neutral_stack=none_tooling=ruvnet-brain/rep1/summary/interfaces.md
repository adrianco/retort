# Interfaces

## HTTP routes

(none) — no server or visualisation endpoints are implemented.

## CLI commands

`plausibility-sim` (positional hazard name or `all`, plus flags):

| Invocation | Effect |
|------------|--------|
| `plausibility-sim all [--seed N]` | Runs all 10 single-hazard scenarios; writes corpus files per hazard (defaults `--scenario-dir corpus`), quiet stdout |
| `plausibility-sim <hazard> [--seed N]` | Runs one scenario; prints score JSON to stdout unless `--score` given |
| `--seed N` | Seed for the deterministic SplitMix64 → xoshiro256** generator (default 1) |
| `--output PATH` | Write hot-path input JSONL (else stdout, unless `--quiet`) |
| `--expected PATH` | Write expected verdict-stream JSONL |
| `--ground-truth PATH` | Write hazard ground-truth JSONL |
| `--score PATH` | Write score JSON (else stdout) |
| `--scenario-dir DIR` | Write `input/expected/ground-truth.jsonl` + `score.json` under `DIR/<hazard>/` |
| `--quiet` | Suppress stdout writes |

Valid hazards: `missing`, `zeroed`, `overflowed`, `corrupted`, `out_of_order`, `too_rapid`, `infrequent`, `delayed`, `coordination`, `degradation`. Unknown names exit with code 2.

## Library API

### plausibility-core (Rust) / go/core (Go)

- `Core::observe(Sample) -> Verdict` / `Core.Observe(Input) Verdict` — one verdict per sample.
- `Core::tick(now_ns) -> Vec<Missing>` / `Core.Tick(now) []MissingRecord` — emits one missing record per stale series.
- `Core::new(Config)` / `New(Config)`; `Config::default()` / `DefaultConfig()`.
- `Verdict::to_bytes() -> [u8;16]` / `Verdict.Bytes() [16]byte`; Rust also has `from_bytes`.
- `Core::cardinality_overflow()` / `Core.CardinalityOverflow` field — count of samples dropped past `max_series`.

### plausibility-memory (Rust)

Traits `Topology`, `Coherence`, `Absence`, `Forecast`, `Clusterer`, `Gate`, `Drift`; `Cusum::new(allowance, threshold)` implementing `Drift`; free functions `cross_signal_flags(...)`, `cold_unavailable_flags()`, `canary_failed()`.

### plausibility-control (Rust)

`ContractGate<G: GateAdapter>::evaluate(&Contract, Request) -> Result { decision: Allow|Hold|Deny, flags: u16, receipt: String }`.

### plausibility-model (Rust)

`ModelTracker::begin(ExpectedEffect, before, action_time_ns)`; `ModelTracker::observe(now, Option<(value, confidence)>) -> Prediction { matched, missing_input, delayed, degrading, confidence }`.

## Data schema

### Verdict wire record (16 bytes, little-endian; SPEC.md, ADR 0002)

| Offset | Field | Type |
|--------|-------|------|
| 0 | confidence | u8 |
| 1 | action | u8 (pass0, annotate1, dedup2, summarise3, sample4) |
| 2–3 | flags | u16 |
| 4–7 | suppressed | u32 |
| 8–11 | lag_ms | u32 |
| 12 | format_version | u8 |
| 13 | rung | u8 (pass0, dedup1, summarise2, sample3) |
| 14–15 | threshold_version | u16 |

Flag bits: missing0, zeroed1, overflowed2, corrupted3, out_of_order4, too_rapid5, infrequent6, delayed7, coordination8, degradation9, unchecked10, summarised11.

### Simulator JSONL

- input: `{series_id, event_time_ns, arrival_time_ns, sequence, value, counter}`
- expected: `{time_ns, confidence, flags, action, suppressed, lag_ms, rung}`
- ground-truth: `{hazard, series_id, start_ns, end_ns, derived}`
- score: `{scenario, seed, detected, time_to_detect_ns, false_positive_samples, clean_samples}`

### Control contract (schemas/control-contract.schema.json)

Object requiring `controller_id, kind (human|automated|AI), version, runbook_version, signals[], actions[], low_confidence`. Each action requires `name, target_selector, blast_radius_limit, readiness_precondition, useful_window_ns, maximum_repeats, maximum_duration_ns, conflicting_actions[], expected_effects[]`; `low_confidence.policy` is hold|fallback|escalate. Note: the JSON Schema field names (`target_selector`, `blast_radius_limit`, `expected_effects`, …) differ from the Rust `ActionContract` struct field names (`target`, `max_blast_radius`, …); the control crate does not parse this schema.
