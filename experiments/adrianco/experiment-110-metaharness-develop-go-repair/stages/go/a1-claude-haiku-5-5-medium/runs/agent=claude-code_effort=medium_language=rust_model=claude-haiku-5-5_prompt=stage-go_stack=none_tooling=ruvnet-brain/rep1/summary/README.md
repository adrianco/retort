# Codebase summary: Plausibility

Generated structured summary of the run workspace at
`experiment-110-metaharness-develop-go-repair/.../rep1`.

**Plausibility** is an open-source confidence filter for observability data. It runs
inside the OpenTelemetry Collector and attaches a 16-byte *verdict* (confidence +
hazard flags) to every metric sample, so that automated controllers (autoscalers,
AI SRE agents, deployment gates) can tell when telemetry should not be trusted. The
design borrows from process-control "self-validating sensors": every value travels
with an uncertainty and a status.

The repository is a **Rust reference implementation plus a byte-identical native Go
port**, driven by a single normative `SPEC.md` and a golden corpus that proves the two
implementations agree.

## Index

| file | contents |
| --- | --- |
| [`overview.md`](overview.md) | product framing, hazards, repository layout, milestone status |
| [`architecture.md`](architecture.md) | hot/cold split, the verdict, the spike ladder, key design decisions (ADRs) |
| [`rust-core.md`](rust-core.md) | `crates/plausibility-core` and `crates/plausibility-sim` (reference + simulator) |
| [`go-port.md`](go-port.md) | `go/core` (hot-path port) and `go/processor` (Collector processor) |
| [`spec-and-conformance.md`](spec-and-conformance.md) | SPEC.md verdict format, hot-path rules, golden corpus, differential testing |
| [`build-and-test.md`](build-and-test.md) | how to build, run the simulator, run the tests |
| [`run-context.md`](run-context.md) | this is a retort experiment run: stack, prompt stage, scores |

## One-paragraph orientation

Samples enter the **hot path** one at a time via `observe(sample)`; it judges each
from bounded local state, never allocating, and emits zero or more records carrying a
verdict. A `tick(now)` fires staleness deadlines (MISSING), and `flush()` closes open
aggregates. Under load the hot path walks a four-rung **spike ladder** (pass → dedup →
summarise → sample) so it never becomes the cause of missing data: every record
reports how many samples it stands for (`suppressed`). Cross-signal "cold" hazards
(zeroed, coordination, degradation) are out of scope in this milestone and are only
ever flagged `UNCHECKED`; the hot path deliberately depends on nothing.
