# Architecture summary — Plausibility (rust, opus-5-5, neutral, effort=low)

Lightweight inline summary (the `run-summary` skill was not separately invoked to stay
within the evaluation time budget; this covers the same modules/interfaces/flow).

## Workspace

A Cargo workspace of seven crates plus a dependency-free Go module.

| Component | Path | Role |
|---|---|---|
| `plausibility-core` | `crates/plausibility-core` | Reference hot path. `#![forbid(unsafe_code)]`, empty `[dependencies]`. `Verdict` (16-byte LE), `Filter::observe/tick/flush`, spike ladder, sketch. |
| `plausibility-sim` | `crates/plausibility-sim` | Deterministic discrete-event simulator. In-crate `SplitMix64`→`xoshiro256**` PRNG, three-zone payment model, ten hazard injectors, ground-truth log, scorer (`score.rs`). |
| `plausibility-corpus` | `crates/plausibility-corpus` | ADR-4 JSON Lines encode/decode (`NaN`/`+Inf`/`-Inf`, big series ids as decimal strings). |
| `plausibility-memory` | `crates/plausibility-memory` | Cold path. `Topology`/`Coherence` traits (local impls, no ruVector), `ColdPath`, `Cusum`/`Drift`, canaries, versioned table publish. |
| `plausibility-control` | `crates/plausibility-control` | Control contract types + MCP proxy (`mcp.rs`) mapping gate permit/defer/deny → allow/hold/deny. |
| `plausibility-model` | `crates/plausibility-model` | Model filter: expected-vs-observed effect, CUSUM prediction-error trend. |
| `plausibility-viz` | `crates/plausibility-viz` | Small Rust server + self-contained `page.html` per recorded run (no live WebSocket SPA). |
| Go port | `go/core`, `go/processor`, `go/cmd/plausibility-conform` | Native (no cgo) port of the hot path, OTLP-shaped Collector processor, corpus conformance tool. |

## Data flow

1. `plausibility-sim` generates scenarios (`scenarios/*.toml`) → `input.jsonl` + ground truth.
2. `plausibility-core::Filter::observe` judges each sample → 16-byte `Verdict` records.
3. The same corpus (`corpus/<scenario>/{input,expected}.jsonl`) is replayed through the Go
   port and compared field-by-field for Rust/Go parity.
4. Cold path (`plausibility-memory`) consumes micro-batches, publishes versioned threshold
   tables that the hot path swaps in via `Arc` pointer.
5. `plausibility-control`/`plausibility-model` wrap verdicts into MCP gating and effect tracking.

## Verification

68 Rust `#[test]` + property tests; 11 Go tests under `-race`. No `#[ignore]`. Two Go corpus
tests skip only when the corpus is absent (it is present here). See `SPEC.md §13` for the
documented deviations (Lean, FFI, ruVector, live viz).
