# Evaluation: agent=claude-code model=claude-haiku-5-5 effort=medium prompt=stage-go tooling=ruvnet-brain · rep 1

> **SECOND OPINION.** This re-checks a prior evaluation that scored
> `requirement_coverage = 0.7143` (25/35) and claimed **R25** was not met
> (processor never recovers from panics by passing data UNCHECKED).
>
> **Verdict on the re-checked claim: the first evaluator was CORRECT.** There is
> no `recover(` and no `panic` reference anywhere under `go/` (decisive grep). The
> processor's ConsumeMetrics (`go/processor/processor.go:147-167`) and
> `observeDataPoint` (`:199-257`) call `core.Filter.Observe/Tick` with no
> `defer`/`recover()`. The only UNCHECKED path in the processor is the series-cap
> fail-open (`processor_test.go:240 TestSeriesCapFailsOpen`), which is **R18**,
> not panic recovery. The OTLP-attribute half of R25 IS implemented
> (`processor.go:335-343 setVerdictAttributes`), so R25 is **partial**, not fully
> absent — which still leaves it not-met for coverage purposes.
>
> Re-scored over the full pinned 35-item checklist, I **confirm 25/35 = 0.7143**.

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, effort=medium, prompt=stage-go, tooling=ruvnet-brain, stack=none
- **Status:** ok (build + all tests pass)
- **Requirements:** 25/35 implemented, 1 partial (R25), 9 missing (R26–R34)
- **Requirement coverage:** 25/35 = **0.7143**
- **Tests:** build + all suites pass (`test_coverage=1.0` from scores.json); 1 conditional skip (differential test)
- **Build:** pass (`test_coverage=1.0`, `defect_rate=0.9747` from scores.json — not re-run)
- **Lint:** `code_quality=0.8333` from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 11 items in `findings.jsonl` (0 critical, 10 high, 1 medium)

This is the Go stage of a milestone-ordered build: milestones 1–3 (spec + simulator,
Rust reference core, native Go port / OTel processor) are implemented and tested;
milestone 4 ("as much of the rest as you can" — FFI, viz, cold path, control/model
filters, Lean model) is essentially absent. The 10 not-met requirements are exactly
R25's panic-recovery gap plus the nine milestone-4 subsystems.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `crates/plausibility-core/src/verdict.rs` fields confidence/action/flags/suppressed/lag_ms/format_version/rung/threshold_version |
| R2 | Flag bit per hazard + UNCHECKED/SUMMARISED | ✓ implemented | `verdict.rs:5-16`, mirrored `go/core/verdict.go`; SPEC.md fixes the assignment |
| R3 | SPEC.md hot-path spec | ✓ implemented | `SPEC.md` (16KB: checks, ladder, penalties, defaults) |
| R4 | Deterministic sim, in-crate xoshiro256** | ✓ implemented | `crates/plausibility-sim/src/rng.rs` SplitMix64→xoshiro256**, not rand |
| R5 | Three-zone payment sim + observability | ✓ implemented | `crates/plausibility-sim/src/sim.rs`; tests green |
| R6 | TOML scenarios incl. 10 single-hazard + clean | ✓ implemented | `scenarios/00-clean.toml`..`10-degradation.toml` |
| R7 | Injector per hazard + ground-truth log | ✓ implemented | `corpus/*/ground_truth.jsonl` present for all 10 + clean |
| R8 | JSON Lines input, ADR 4 encoding | ✓ implemented | `crates/plausibility-sim/src/jsonl.rs` |
| R9 | Scorer: detection/FP/time-to-detect | ✓ implemented | `crates/plausibility-sim/src/score.rs` |
| R10 | plausibility-core has no deps | ✓ implemented | `crates/plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | observe + tick, no I/O | ✓ implemented | `crates/plausibility-core/src/filter.rs`; `go/core/filter.go` |
| R12 | Integer hot-path arithmetic | ✓ implemented | `filter.rs` i64 ns, u32/u64 counts, pow-2 shift EWMA |
| R13 | Seven hot-path checks | ✓ implemented | `filter.rs`; `go/core/hot_path_test.go` (16 tests) |
| R14 | Saturating-subtraction confidence | ✓ implemented | `verdict.rs:51 confidence(...)` penalties[12] |
| R15 | Spike ladder windowed counts | ✓ implemented | `filter.rs`; `processor_test.go:238` ladder-reduces-volume test |
| R16 | Dedup/summary exact counts + sketch | ✓ implemented | `crates/plausibility-core/src/sketch.rs`, `go/core/sketch.go` |
| R17 | 1-in-sample_keep, dropped count reported | ✓ implemented | accounting test `processor_test.go:228-234` |
| R18 | Bounded table, fail-open UNCHECKED | ✓ implemented | `processor_test.go:240 TestSeriesCapFailsOpen`, `go/core/hot_path_test.go:342` |
| R19 | Cold hazards UNCHECKED when no cold result | ✓ implemented | `go/core/filter.go:467`; `hot_path_test.go:363` |
| R20 | Versioned atomic threshold table | ✓ implemented | `crates/plausibility-core/src/table.rs`, `go/core/table.go` |
| R21 | Passes golden corpus | ✓ implemented | `go/core/corpus_test.go:75 TestGoldenCorpus`, `corpus/manifest.tsv` sha256 |
| R22 | Hot-path latency benchmark | ✓ implemented | `crates/plausibility-core/benches/latency.rs`, `go/core/bench_test.go` |
| R23 | Native Go port, no cgo | ✓ implemented | `go/core/*.go`, no cgo imports |
| R24 | Go verdicts identical to Rust | ✓ implemented | `go/core/differential_test.go:248` + golden corpus (producer=rust-reference); **note** differential skips if Rust binary absent (`:254`) |
| R25 | OTel processor: OTLP attrs **+ recover from panics UNCHECKED** | ~ partial | attrs done `processor.go:335-343`; **panic recovery absent** — no `recover(`/`panic` in go/ |
| R26 | C ABI crate plausibility-ffi + batch | ✗ missing | no ffi crate / no `extern "C"` |
| R27 | Visualisation + plausibility-viz server | ✗ missing | no viz/, no .ts, no viz crate |
| R28 | Cold-path plausibility-memory service | ✗ missing | no memory crate |
| R29 | ruVector cold path (hazards 2,4,9) | ✗ missing | ruvector only in docs; no pinned dep at 36563ff |
| R30 | Hazard 10 canaries + CUSUM → DEGRADATION | ✗ missing | DEGRADATION flag defined, never raised |
| R31 | control-contract JSON Schema | ✗ missing | no schemas/ dir |
| R32 | plausibility-control MCP proxy | ✗ missing | only ADR 13 doc |
| R33 | plausibility-model filter | ✗ missing | only ADR 15 doc |
| R34 | Lean 4 model under spec/lean | ✗ missing | no spec/, no .lean; expected.jsonl from rust-reference |
| R35 | README build/run/test + tests pass | ✓ implemented | `README.md` (13KB); `test_coverage=1.0` |

## Build & Test

Scores read from `scores.json` (not re-run, per skill step 2):

```text
test_coverage   = 1.0     → build + all tests passed
defect_rate     = 0.9747  → build+test succeeded
code_quality    = 0.8333
maintainability = 0.4349
idiomatic       = 0.0
token_efficiency= 0.0056
```

Test inventory: Rust 33 `#[test]` fns across the two crates; Go 41 `func Test*`
(core 30, processor 11). One conditional skip: `differential_test.go:254` when the
Rust reference binary is not pre-built.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Rust, source+tests) | 3389 |
| Lines of code (Go, source+tests) | 3939 |
| Source files (.rs + .go) | 34 |
| Rust tests (`#[test]`) | 33 |
| Go tests (`func Test*`) | 41 |
| Skipped tests | 1 (conditional) |
| Requirement coverage | 25/35 = 0.7143 |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] R25 — OTel processor never recovers from panics by passing data UNCHECKED (`go/processor/processor.go:147-167`, `:199-257`; no `recover(` in go/)
2. [high] R26 — no C ABI crate plausibility-ffi with batch calls
3. [high] R27 — no visualisation web view / plausibility-viz server
4. [high] R28 — no cold-path plausibility-memory service
5. [high] R29 — no ruVector-backed cold path (hazards 2, 4, 9)

## Reproduce

```bash
cd <run_dir>
cat scores.json
grep -rn 'recover(' go/            # empty → no panic recovery (R25)
grep -rni 'panic' go/              # empty
grep -n setVerdictAttributes go/processor/processor.go   # :335 attrs ARE attached
find . -iname '*ffi*' | grep -v target      # empty → R26 missing
find . -name '*.ts' | grep -v node_modules  # empty → R27 missing
ls spec schemas 2>/dev/null                  # absent → R34, R31 missing
```
