# Architecture

## Hot / cold split (ADRs 7, 8)

- **Hot path** — per-sample, in the Collector, bounded state, no allocation, no
  dependencies. Judges hazards 1, 3–8 from local series state only. Fails open.
- **Cold path** — a companion service (planned, built on ruVector) for cross-signal
  hazards 2, 9, 10. Not in this milestone. The hot path reserves the cold bits and
  only ever sets `UNCHECKED` when `cold_mode = required` and cold results have expired.

Two serving tiers select behaviour via `cold_mode`: `disabled` (agent tier — cold
hazards simply not judged) and `required` (gateway tier — expired cold results mark
records `UNCHECKED`).

## The verdict (ADR 2, SPEC.md section 2)

A 16-byte little-endian wire record attached to every output:

| offset | size | field |
| --- | --- | --- |
| 0 | u8 | `confidence` (0–255) |
| 1 | u8 | `action` (0 pass, 1 annotate, 2 dedup, 3 summarise, 4 sample) |
| 2 | u16 | `flags` (hazard bits) |
| 4 | u32 | `suppressed` (extra samples this record stands for) |
| 8 | u32 | `lag_ms` (event→arrival lag) |
| 12 | u8 | `format_version` = 1 |
| 13 | u8 | `rung` (0 pass, 1 dedup, 2 summarise, 3 sample) |
| 14 | u16 | `threshold_version` |

`confidence = 255 − Σ penalty[bit]` (saturating, floor 0) over set flags. A decoder
rejects `format_version != 1`, any reserved bit set, `action > 4`, or `rung > 3`.

## The spike ladder (ADR 6, SPEC.md 5)

Per window (`window_ns`, default 1 s) the filter counts samples per series against a
budget and climbs a four-rung ladder as a series gets noisier:

- **pass** (`count ≤ b`) — emit every sample.
- **dedup** (`≤ 4b`) — collapse consecutive equal values into a `run`.
- **summarise** (`≤ 16b`) — fold into a `summary` aggregate.
- **sample** (`> 16b`) — keep 1 in `sample_keep` (default 10); dropped samples fold
  into an aggregate that the next kept sample carries.

The rung rises immediately when the count crosses a threshold and de-escalates at most
one rung per elapsed window. Every aggregate closes at window boundaries, so an
aggregate never spans more than one window. `Σ(1 + suppressed)` over all output equals
the input sample count (missing records count 0) — this accounting invariant is
property-tested, and `SUMMARISED` is set iff `suppressed > 0`.

A global budget (`global_budget`, default 100 000 samples/window across all series)
sets `TOO_RAPID` independently of the per-series budget.

## Determinism and numeric discipline (ADR 5)

- All times are `i64` nanoseconds; arithmetic saturates at the `i64` range; division is
  floor division (`div_euclid`). Implemented identically in Rust and Go
  (`go/core/arith.go` mirrors Rust `saturating_*`).
- Values are IEEE binary64, compared only (no transcendental functions). Step checks
  use a single IEEE subtraction. The simulator's noise uses only single IEEE ops so
  streams are bit-identical across platforms.
- The **sketch** (SPEC.md 5.4) is a 16-slot bit-indexed quantile sketch: keys derived
  directly from IEEE exponent + top mantissa bits (no logarithm), ~3 % bucket width.

## Key architecture decisions (`docs/adr/`)

| ADR | decision |
| --- | --- |
| 1 | record architecture decisions |
| 2 | verdict wire format (16 bytes) |
| 3 | Rust reference implementation with a native Go port |
| 4 | conformance by golden corpus + differential testing |
| 5 | integer arithmetic, comparison-only values in the hot path |
| 6 | spike ladder driven by windowed counts |
| 7 | fail open, bounded state |
| 8 | hot/cold path interface |
| 9 | formal verification of the hot path (Lean; Kani excluded for this task) |
| 10 | ruVector as a cold-path dependency (hot path depends on nothing) |
| 11 | visualisation: local web view, then Prometheus + Grafana |
| 12 | simulator design |
| 13 | control contract and control filter |
| 14 | state memory, canaries, operator feedback |
| 15 | model filter |
| 16 | contributing to ruVector |

ADRs refine and **override** `docs/DESIGN.md` where they differ; `SPEC.md` is the final
word on hot-path behaviour (a disagreement between SPEC and code is a bug).

## Fail-open behaviour (ADR 7)

Bounded state holds at most `max_series` series, fixed at construction. A sample for an
untracked series when the table is full passes immediately with `UNCHECKED` (action
`annotate`), keeps no state, but still counts toward the global window. In the Collector
processor, a panic inside the filter on a data point forwards that point unchanged with
`UNCHECKED` and the pipeline keeps running; a panic in the time-driven close is
recovered and the batch is still returned.
