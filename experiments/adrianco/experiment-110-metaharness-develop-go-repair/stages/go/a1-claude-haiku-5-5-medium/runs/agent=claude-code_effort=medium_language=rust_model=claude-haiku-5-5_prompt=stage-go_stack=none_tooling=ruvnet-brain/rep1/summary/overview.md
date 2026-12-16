# Overview

## What it is

Plausibility is a filter for the OpenTelemetry Collector that checks every metric
sample for the ten ways a sensor can mislead a controller, and attaches a confidence
verdict as ordinary OTLP attributes that any backend already stores. The motivation
(`docs/PRFAQ.md`): automated and AI controllers act on whatever telemetry says, so the
data needs built-in skepticism. The hot path adds under a microsecond per sample,
allocates nothing per sample, and never blocks telemetry — if anything goes wrong it
fails open, passing data marked `unchecked`.

## The ten hazards (SPEC.md section 1)

| # | hazard | path | meaning |
| --- | --- | --- | --- |
| 1 | `MISSING` | hot (tick) | a series went silent past its deadline |
| 2 | `ZEROED` | cold | value stuck at zero while neighbours are busy |
| 3 | `OVERFLOW` | hot | ±Inf, counter wrap/reset, counter sign flip |
| 4 | `CORRUPTED` | hot (bounds) / cold | NaN, out of bounds, impossible step, future timestamp |
| 5 | `OUT_OF_ORDER` | hot | seq or event time went backwards |
| 6 | `TOO_RAPID` | hot | samples exceed the per-window budget |
| 7 | `INFREQUENT` | hot | event gap beyond `infrequent_factor × interval` |
| 8 | `DELAYED` | hot | arrival lag beyond `max_lag` |
| 9 | `COORDINATION` | cold | cross-series inconsistency (unit change, etc.) |
| 10 | `DEGRADATION` | cold | slowly rising lag |

Two extra bits are not hazards: `UNCHECKED` (bit 10) and `SUMMARISED` (bit 11). Bits
12–15 are reserved and MUST be zero. **The hot path never sets the cold bits (2, 9,
10).** This milestone builds only the hot path, so cold hazards are reported `n/a` by
the simulator.

## Repository layout

```
SPEC.md                         normative verdict format + hot-path rules (format v1)
docs/PRFAQ.md, docs/DESIGN.md   product framing and initial design
docs/adr/0001..0016-*.md        16 architecture decision records (override DESIGN.md)
crates/plausibility-core/       Rust reference hot path (no deps, no per-sample alloc)
crates/plausibility-sim/        deterministic simulator, JSONL stream, scorer, corpus tooling
go/core/                        native Go port of the hot path (module plausibility/core)
go/core/cmd/plausibility-go/    Go CLI: hot path over a JSONL stream
go/processor/                   OTel Collector metrics processor wrapping go/core
scenarios/*.toml                11 scenarios (clean + 10 single-hazard)
corpus/manifest.tsv             golden corpus manifest (hashes; data files regenerated)
```

## Milestone status (from README.md and TASK.md)

The task (`TASK.md`) is a **continue-an-existing-build**: milestones 1–3 were already
present, and this session's stage is the Go port (milestone 3). Built and working:

1. **Milestone 1** — verdict format + hot-path rules in `SPEC.md`; deterministic
   simulator with single-hazard scenarios, ground truth, and scorer.
2. **Milestone 2** — Rust reference hot path `plausibility-core`: seven hot checks,
   spike ladder, 16-byte verdict, no deps, no per-sample allocation.
3. **Milestone 3** — native Go port as an OTel Collector processor, passing the same
   golden corpus as the Rust core.

**Not yet built** (milestone 4 and beyond): FFI crate, cold path (ruVector, ADRs 8/10/
14), visualisation (ADR 11), control contract / control filter (ADR 13), model filter
(ADR 15), Lean model (ADR 9). Per the task constraints, Kani model-checking is
explicitly excluded.

## Reported results (README "Current scores")

- `plausibility-sim all`: all seven hot-path hazards detected (time to detect
  0.5–5.3 s), 0 false positives across all scenarios. Zeroed, coordination and
  degradation are cold hazards, reported `n/a`.
- Latency benchmark (Apple silicon, release): p50 41 ns, p99 125 ns per `observe` at
  100 000 series, against a 1 µs target.
- Rust vs Go compared on the golden corpus plus 55 extra streams (11 scenarios × 5
  seeds, ~358 000 records); all agreed.
