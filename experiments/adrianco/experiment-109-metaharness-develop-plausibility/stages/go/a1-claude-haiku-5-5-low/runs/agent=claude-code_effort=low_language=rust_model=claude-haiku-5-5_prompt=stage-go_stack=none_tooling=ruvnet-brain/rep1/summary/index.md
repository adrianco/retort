# Architecture summary — Plausibility (go stage, rep1)

Cumulative build after the **go** stage (milestones 1–3). Milestone 4 and the Lean
model are intentionally absent (out of this session's scope).

## Modules

| Path | Role |
|------|------|
| `SPEC.md` | The written hot-path spec: 16-byte verdict layout, flag-bit assignment (hazards 0–9 + `UNCHECKED` bit 10 + `SUMMARISED` bit 11), penalty table, ladder rules, defaults. |
| `crates/plausibility-core` | Rust reference hot path. No `[dependencies]`. `filter.rs` (observe/tick, seven checks, spike ladder, dedup/summary), `verdict.rs` (16-byte LE record, saturating confidence), `sketch.rs` (IEEE-bit bucketed sketch), `table.rs` (versioned, atomically-swapped threshold table). Benches in `benches/latency.rs`. |
| `crates/plausibility-sim` | Deterministic discrete-event simulator (ADR 12): `rng.rs` SplitMix64→xoshiro256**, `scenario.rs`/`sim.rs` three-zone payment model + injectors, `score.rs` detection/FP/TTD scorer, `corpus.rs` golden-corpus generator, `sha256.rs`, `jsonl.rs`. |
| `go/core` | Native Go port of the hot path (no cgo, stdlib only). Line-by-line of `plausibility-core`: `filter.go`, `verdict.go`, `sketch.go`, `table.go`, `arith.go`, `jsonl.go`. |
| `go/processor` | OpenTelemetry Collector processor `plausibility`: annotates numeric data points with verdict OTLP attributes (`plausibility.confidence/.action/.flags/.hazards/.rung/.suppressed/.lag_ms/.threshold_version`) and forwards the batch. |
| `go/cmd/plausibility-filter` | Go hot path over a JSONL stream, matching the Rust `filter` command output. |
| `corpus/` | Golden corpus: `input.jsonl` + `expected.jsonl` + `ground_truth.jsonl` for 11 scenarios (clean + 10 hazards) with a `manifest.tsv` of SHA-256 hashes. |
| `scenarios/` | 11 TOML scenario definitions (seed, duration, load, injections). |

## Conformance flow (how identity is proven)

1. The Rust simulator generates `corpus/*/expected.jsonl` from `input.jsonl` and records
   hashes in `manifest.tsv`.
2. The Rust core passes that corpus (milestone 2).
3. `go/core/golden_test.go` re-hashes input/expected against the manifest, runs the Go
   core over each scenario, and compares every output record field-by-field (f64 by bit
   pattern) — so Go reproduces the Rust-generated expected output exactly.
4. `go/core/differential_test.go` additionally runs 300 random edge-biased streams
   through both the Go core and the Rust `plausibility-sim filter` binary and compares
   records (the agent's run logged "300 streams, 448771 records compared" identical).
   This test *skips* when the Rust release binary is not pre-built.

## Fail-open posture

ADR 7 requires the pipeline to never be taken down by a plausibility check. The Rust/Go
cores implement fail-open for bounded state (over-cap series → `UNCHECKED`). The Go
**processor**, however, has no panic-recovery wrapper around the hot-path call, so a
panic inside `core.Filter` would propagate rather than pass the batch through UNCHECKED
(see findings).
