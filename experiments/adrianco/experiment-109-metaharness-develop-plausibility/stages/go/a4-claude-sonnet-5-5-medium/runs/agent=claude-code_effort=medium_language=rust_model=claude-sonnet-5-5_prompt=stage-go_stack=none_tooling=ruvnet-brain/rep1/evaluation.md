# Evaluation (SECOND OPINION): a4-claude-sonnet-5-5-medium / stage-go · rep 1

Re-check of a prior evaluation that scored `requirement_coverage=0.6857` and
claimed R25 was not met. This pass independently verified R25 and re-scored the
full pinned checklist.

## Summary

- **Factors:** language=rust, model=claude-sonnet-5-5, agent=claude-code, effort=medium, prompt=stage-go, tooling=ruvnet-brain
- **Status:** ok — build + tests pass (`test_coverage=1.0`, `defect_rate=0.9747` from `scores.json`, not re-run per skill)
- **Stage scope:** milestone 3 of the build (native Go port of the hot path + OTel processor). R1–R22 kept green, R23–R25 are this stage's work, R26–R35 are later milestones the prompt forbids starting.
- **Requirements:** 24/35 implemented, 2 partial (R20, R25), 9 missing (R26–R34, out of scope)
- **requirement_coverage:** 0.6857 (24/35, pinned constant denominator)
- **Tests:** Rust `cargo test` green (33 across suites); Go `go test ./...` green; 1 differential test skips when the Rust binary isn't pre-built
- **Findings:** 12 items in `findings.jsonl` (1 high, 2 medium, 9 info)

## Second-opinion verdict on the R25 claim

**The first evaluator was CORRECT.** R25 requires the Go OTel processor to
"recover from panics by passing data UNCHECKED" (the ADR 7 fail-open property).

- `go/processor/processor.go:170-204` — `ConsumeMetrics` walks every data point
  and calls into `core.Filter.Observe`/`Tick` with **no `defer`/`recover`**.
- `grep -rn "recover" go/` returns **nothing**. The only `defer`s in the package
  (`processor.go:123,125`) are `wg.Done()`/`tk.Stop()` in the Start-timer
  goroutine — unrelated to panic recovery on the data path.
- `TestCardinalityCapPassesUnchecked` (`processor_test.go:246`) exercises R18's
  **core-level** cardinality fail-open, not a recovered processor panic.

A panic inside the hot path would therefore propagate out of `ConsumeMetrics`
and tear down the collector pipeline instead of forwarding the batch UNCHECKED.

**Correction to the first evaluator's framing:** R25 is **partial**, not
entirely missing. The verdict-attribute half of R25 *is* implemented and tested
— `setVerdict` (`processor.go:341`) attaches `plausibility.confidence/.action/
.rung/.flags/.suppressed/.lag_ms/.threshold_version/...` and
`processor_test.go:104,134,206,233` assert them. Only the panic→UNCHECKED
fail-open clause is absent.

## Divergence from the first evaluation (same score, corrected breakdown)

Both evaluations land on **24/35 = 0.6857**, but via a different (and this pass
argues, more accurate) breakdown:

| Req | First eval | This pass | Why |
|----|----|----|----|
| R20 | implemented | **partial** | `set_table` (`filter.rs:310`) is a plain `&mut` mutation; SPEC.md:335-336 defers the ADR 8 lock-free atomic swap to the cold path. Version stamping (`filter.rs:395`) is present. |
| R35 | counted among "R26–R35 missing" | **implemented** | README build/run/test sections exist (`README.md:21-59,89-104`) and both test suites run green. R35 is not a milestone-4 item. |

The two corrections offset exactly (one implemented→partial, one missing→
implemented), so `requirement_coverage` is unchanged at 0.6857.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict | ✓ | `verdict.rs:108-165`; tests `roundtrip_and_layout`, `reserved_bits_rejected` |
| R2 | one flag bit per hazard + UNCHECKED/SUMMARISED | ✓ | `verdict.rs:4-21`; SPEC.md:17-33; Go `verdict.go:11-30` |
| R3 | written hot-path spec | ✓ | SPEC.md §5, §6, 2.3, §4, §10 |
| R4 | deterministic sim, xoshiro256**/SplitMix64 | ✓ | `sim.rs:216,232`; `rng.rs:4-38`; test `known_values` |
| R5 | three-zone payment model | ✓ | `sim.rs:50-73,224-281` |
| R6 | TOML scenarios, 10 hazards + clean | ✓ | `scenarios/00..10-*.toml` (11 files) |
| R7 | injectors for 10 hazards + ground-truth JSONL | ✓ | `sim.rs:285-318`; `Truth::to_json` `sim.rs:89-105` |
| R8 | JSONL encoding (NaN/Inf, big ids as strings) | ✓ | `jsonl.rs:11-48`; test `special_floats_and_compare` |
| R9 | scorer: detection/FP/TTD per ADR 12 | ✓ | `score.rs:109-158,29-35` |
| R10 | core crate, no deps | ✓ | `plausibility-core/Cargo.toml:9` empty `[dependencies]` |
| R11 | observe + tick emits missing | ✓ | `filter.rs:487,736,772-794`; test `h1_missing_fires_from_tick...` |
| R12 | integer hot-path arithmetic | ✓ | `filter.rs:493,592,576,153-162` (EWMA clause vacuous — no EWMA in build) |
| R13 | seven hot-path checks | ✓ | `filter.rs:535,538,543-588,613,771`; tests h1/h3/h4/h5/h6/h7/h8 |
| R14 | saturating integer confidence from 255 | ✓ | `verdict.rs:49-61`; Go `verdict.go:113` |
| R15 | spike ladder windowed counts | ✓ | `filter.rs:269-281,597-621,500,613`; tests `h6_burst...`, `global_budget...` |
| R16 | dedup/summary exact counts + sketch | ✓ | `filter.rs:448-482,166`; `sketch.rs:27-40`; test `full_sketch_merges...` |
| R17 | sampling keeps 1-in-N, counts drops | ✓ | `filter.rs:675-697`; test `property_accounting_and_soundness...` |
| R18 | bounded state, over-cap UNCHECKED | ✓ | `filter.rs:285-303,507-526`; test `cap_fails_open_with_unchecked` |
| R19 | cold-path hazards UNCHECKED when no cold result | ✓ | `filter.rs:371-383,504,771`; test `cold_required_and_expired...` |
| R20 | threshold table versioned + atomic swap | ~ partial | versioned/stamped `table.rs:71-100`,`filter.rs:395`; **atomic swap absent** `filter.rs:310`, SPEC.md:335-336 |
| R21 | Rust core passes golden corpus | ✓ | `corpus/*/{input,expected,ground_truth}.jsonl` + `manifest.tsv`; test `golden_corpus_verifies` |
| R22 | latency benchmark | ✓ | `benches/latency.rs:1-53` (p50..p99.9); `tests/no_alloc.rs` |
| R23 | native Go port, no cgo | ✓ | `go/core/filter.go:412,614,451-610`; stdlib-only; `go test` ok |
| R24 | Go verdicts identical to Rust | ✓ | `differential_test.go:105`; `corpus_test.go:12`; f64 bit-compare `stream.go:315` |
| R25 | OTel processor: attrs + panic→UNCHECKED | ~ partial | attrs ✓ `processor.go:341`; **no recover()** `processor.go:170-204`, grep `recover` go/ = none |
| R26 | plausibility-ffi C ABI | ✗ | crate absent (milestone 4) |
| R27 | visualisation viz/ + plausibility-viz | ✗ | absent (milestone 4) |
| R28 | cold-path plausibility-memory | ✗ | crate absent (milestone 4) |
| R29 | ruVector cold path | ✗ | no ruvector/36563ff refs (milestone 4) |
| R30 | hazard 10 canaries + CUSUM | ✗ | absent (milestone 4) |
| R31 | control-contract JSON Schema | ✗ | no schemas/ (milestone 4) |
| R32 | control filter plausibility-control | ✗ | crate absent (milestone 4) |
| R33 | model filter plausibility-model | ✗ | crate absent (milestone 4) |
| R34 | Lean 4 model spec/lean | ✗ | absent (milestone 4) |
| R35 | README + tests pass | ✓ | `README.md:21-59,89-104`; both suites green |

## Build & Test

Not re-run (per skill §2) — stored scores used:

```text
scores.json: test_coverage=1.0  defect_rate=0.9747  code_quality=0.8333
             maintainability=0.4349  idiomatic=0.0  token_efficiency=0.0252
```

The classification pass separately confirmed `cargo test` and `go test ./...`
run green this session.

## Skipped tests

- `go/core/differential_test.go:108` — `t.Skip("Rust reference binary not built")`.
  The golden-corpus test (`corpus_test.go:12`) still runs; only the live
  Go-vs-Rust differential is conditionally skipped.

## Findings

Top items (full list in `findings.jsonl`):

1. [high] R25 — OTel processor does not recover from panics to pass data UNCHECKED
2. [medium] R20 — threshold table versioned/stamped but not swapped via atomic pointer
3. [medium] differential Go-vs-Rust test skips when the Rust binary isn't pre-built
4. [info] R26–R34 — later-milestone components absent (correctly out of scope for the Go stage)

## Reproduce

```bash
cd <run_dir>
grep -rn "recover" go/                       # (none) — confirms R25 gap
sed -n '170,204p' go/processor/processor.go  # ConsumeMetrics, no defer/recover
sed -n '305,320p' crates/plausibility-core/src/filter.rs   # set_table (R20)
sed -n '325,336p' SPEC.md                     # documents the deferred atomic swap
for p in crates/plausibility-ffi crates/plausibility-viz crates/plausibility-memory \
         crates/plausibility-control crates/plausibility-model viz schemas spec/lean; do
  [ -e "$p" ] && echo "PRESENT: $p" || echo "ABSENT:  $p"; done   # R26-R34 absent
```

Architecture `summary/` not generated — `run-summary` is not a registered skill
this session.
