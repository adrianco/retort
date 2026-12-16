# Architecture summary — plausibility (stage-go rep1)

Staged build; this session's scope was **milestone 3 (the Go port)**. Milestones 1–2
(Rust) were present on entry; milestone 4 was explicitly out of scope.

## Modules

| Path | Language | Role |
|------|----------|------|
| `crates/plausibility-sim` | Rust | Deterministic discrete-event simulator, scenarios, golden-corpus generator + scorer (M1) |
| `crates/plausibility-core` | Rust | Reference hot path: 7 checks, spike ladder, 16-byte verdict, no deps, no per-sample alloc (M2) |
| `go/core` | Go | Native port of the hot path — `Filter.Observe`/`Tick`, verdict codec, sketch, table (M3) |
| `go/processor` | Go | OpenTelemetry Collector metrics processor wrapping `go/core`; verdicts → `plausibility.*` OTLP attrs (M3) |
| `scenarios/`, `corpus/` | data | 11 TOML scenarios (10 hazards + clean); per-scenario input/expected/ground_truth JSONL |
| `docs/`, `SPEC.md` | docs | PRFAQ, DESIGN, ADR 1–16; SPEC.md fixes flag bits, penalties, defaults |

## Key interfaces

- **Verdict** (`go/core/verdict.go`, `crates/plausibility-core/src/verdict.rs`): 16-byte LE record —
  confidence u8, action u8, flags u16, suppressed u32, lag_ms u32, format_version u8, rung u8,
  threshold_version u16. Flag bits 0–9 hazards, 10 UNCHECKED, 11 SUMMARISED, 12–15 reserved.
- **`Filter.Observe(sample, sink)`**: per-sample hot path, emits sample/run/summary records via the
  spike ladder (pass → dedup → summarise → sample).
- **`Filter.Tick(nowNs, sink)`**: deadline-driven missing-update verdicts without a sample arriving.
- **Processor `ConsumeMetrics`**: judges every gauge/sum data point, attaches verdict attributes,
  removes ladder-absorbed points and appends aggregates/missing in a `plausibility` scope.

## Conformance flow (R24)

`go/core/corpus_test.go` runs each scenario's `input.jsonl` through `RunStream` and compares
field-by-field (f64 by bit pattern) against `expected.jsonl` — the golden corpus the Rust core
produces (corpus.rs notes Lean is the eventual producer but is not built in this stage), so a
match establishes Rust/Go verdict identity. `core_test.go:TestDifferentialAgainstRust` adds a
randomised differential check but **skips** unless `target/release/plausibility-sim` is built.

Full per-run detail would be produced by the `run-summary` skill; this is a compact stand-in.
