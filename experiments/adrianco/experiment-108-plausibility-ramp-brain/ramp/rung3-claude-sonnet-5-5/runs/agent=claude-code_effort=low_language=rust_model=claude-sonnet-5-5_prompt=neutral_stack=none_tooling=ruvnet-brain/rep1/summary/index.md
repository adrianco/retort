# Architecture summary — plausibility (rep1, claude-sonnet-5-5, ruvnet-brain)

> Regenerated during evaluation. The earlier copy was written mid-run (13:25) before the
> final files landed (13:34–13:36) and wrongly reported milestone 4 as "not built". All of
> milestones 1–4 are in fact present, build, and test green (`test_coverage=1.0`).

This is a REPAIR run of the `plausibility-from-docs` task: a seven-crate Rust + four-package
Go implementation of the Plausibility observability-plausibility filter, built from the ADR
design docs. The whole workspace builds and all suites pass.

## Workspace layout

- `crates/plausibility-core` (768 lines, **no dependencies**) — the hot path: 16-byte
  `Verdict`, `observe`/`tick`/`flush`, the seven checks, the spike ladder (rungs 0–3),
  integer-only arithmetic, bounded fail-open series table, and the versioned `ThresholdTable`
  swapped in through an `AtomicPtr` (ADR 2,5,6,7,8). 45 `#[test]`s incl. property/accounting.
- `crates/plausibility-sim` — deterministic discrete-event simulator: `rng.rs`
  (SplitMix64-seeded xoshiro256**), `sim.rs` (BinaryHeap queue, three-zone api/fraud/payment
  model, diurnal load + noise, ten hazard injectors, JSONL ground truth), `codec.rs`
  (ADR 4 JSONL), `score.rs` (ADR 12 scorer), `corpus.rs` (golden-corpus generator).
- `crates/plausibility-ffi` — C ABI (cdylib/staticlib): `pl_new/observe/observe_batch/tick/flush`.
- `crates/plausibility-memory` — cold path: bounded ring, versioned table publication,
  `ruvector-mincut` topology (pinned `36563ff`) behind traits, hazards 2/4-cross/9, and
  hazard-10 canaries + two-sided CUSUM (ADR 8,10,14).
- `crates/plausibility-control` + `schemas/control-contract.schema.json` — control contract,
  ten control-hazard checks, MCP proxy over `mcp-gate` (permit/defer/deny → allow/hold/deny),
  HPA/OpenSLO importers (ADR 13).
- `crates/plausibility-model` — expected-vs-observed effect, CUSUM on prediction error, eight
  model hazards (ADR 15).
- `crates/plausibility-viz` + `viz/src/app.ts` — Rust WebSocket + static server and a
  no-framework TypeScript SPA (SVG topology, canvas timeline, scoreboard); live or replay (ADR 11).
- `go/core` + `go/jsonl` + `go/processor` + `go/cmd/corpus` — native Go hot-path port (no cgo),
  golden-corpus cross-check vs the Rust-generated `expected.jsonl`, and an OTel Collector
  processor emitting `plausibility.*` OTLP attributes, failing open on panic.
- `spec/lean` — Lean 4 executable model of rung-0 observe/tick with a `confidence ≤ 255` proof.
- `scenarios/` 12 TOML scenarios; `corpus/` 12 input+expected+ground_truth sets + sha256 manifest.

## Verification

`scripts/verify.sh 500`: full build, Rust/Go/processor tests, corpus manifest check, Lean
comparison (10 rung-0 scenarios match; 2 ladder scenarios skipped by design), and 500 random
Rust-vs-Go differential streams — **0 differ**.

## Known gaps (see `findings.jsonl`)

- R16: summary records omit the deferred bucketed quantile sketch.
- R29: only `Topology` wraps a real ruVector crate; Coherence/Absence/Clusterer are stand-ins.
