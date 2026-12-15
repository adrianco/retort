# Architecture summary — plausibility (rung4 · Sonnet 5.5 · repair)

Cargo workspace of six Rust crates plus a Go module, a Lean model, a TS SPA, a
simulator corpus and scripts. ~4,982 source lines across 149 files.

## Modules

| Area | Path | Role |
|------|------|------|
| Hot path (Rust) | `plausibility-core/src/lib.rs` | `observe`/`tick`, 7 hot checks, spike ladder, 16-byte verdict, no deps |
| Simulator | `plausibility-sim/` | deterministic DES, `rng.rs` SplitMix64→xoshiro256**, injectors, scorer |
| Cold path | `plausibility-cold/src/lib.rs` | CUSUM `Drift`, `Canary`, cross-signal functions, `ColdPath` publish→core |
| Control | `plausibility-control/src/{contract,filter,model}.rs` | control contract, filter, model filter (in-crate module) |
| FFI | `plausibility-ffi/` | C ABI (7 `extern "C"`), batch observe, panic-caught |
| Viz | `viz/` (TS SPA) + `plausibility-viz/` (Rust WS server) | SVG topology, canvas timeline, replay |
| Go port | `go/core`, `go/processor`, `go/cmd/{plrun,plcmp}` | native hot path + OTel processor, no cgo |
| Lean | `spec/lean/Plausibility.lean` | verdict/confidence/ladder proofs + `main` executable |
| Corpus | `corpus/` + `manifest.tsv` | per-scenario input/expected hashes (clean, h01–h10, fuzz_*) |
| Scripts | `scripts/{corpus,diff}.sh` | corpus regen + Rust↔Go differential harness |

## Flow

Simulator emits correlated JSONL + ground truth → Rust `core.observe` produces
16-byte verdicts → scorer computes detection/FP/TTD per hazard. Go core mirrors
the Rust verdicts bit-for-bit (differential harness). The cold path ingests
hot-path output micro-batches, raises DEGRADATION/cross-signal flags, and
publishes cold flags back into the core with a validity deadline.

## Notes

- `run-summary` was produced inline (concise) rather than via the full skill, to
  stay within the evaluation time budget. Depth is intentionally shallow.
