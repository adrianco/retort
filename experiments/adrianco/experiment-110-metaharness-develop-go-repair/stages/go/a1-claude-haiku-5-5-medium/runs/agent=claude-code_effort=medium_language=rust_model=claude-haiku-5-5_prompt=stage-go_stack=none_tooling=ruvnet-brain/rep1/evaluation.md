# Evaluation: a1-claude-haiku-5-5-medium · stage go · rep 1 (SECOND OPINION)

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, effort=medium, prompt=stage-go, tooling=ruvnet-brain
- **Status:** ok — the stage's scope (milestone 3, the Go port, R23–R25) is fully met and independently verified.
- **Requirements:** 26/35 implemented, 0 partial, 9 missing (all deferred milestone-4 work, out of this stage's scope)
- **Tests:** Rust gate `test_coverage=1.0` (build+tests pass); Go `go/core` and `go/processor` suites both green, 0 effective skips (2 conditional guards did not fire)
- **Build:** pass — Rust `test_coverage=1.0` from scores.json; Go `go test ./...` ok for both modules
- **Lint:** code_quality=0.8333 from scores.json; idiomatic=0.0 is a scorer artifact (see findings)
- **Architecture:** see `summary/README.md`
- **Findings:** 11 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 9 low, 2 info)

## Second-opinion verdict

The first evaluation scored `requirement_coverage=0.7429` (26/35) and recorded no specific
requirement findings. I re-checked the full 35-item pinned checklist and **confirm 0.7429**.

Burden of proof was on each "missing" claim. For each of the 9 (R26–R34) I looked for the
implementation in the codebase and found it genuinely absent: there is no `viz/`, `spec/` or
`schemas/` directory, and `crates/` contains only `plausibility-core` and `plausibility-sim`
(no `plausibility-ffi`, `-memory`, `-control`, `-model`). These are all milestone-4 deliverables
that the `stage-go` prompt explicitly scopes out ("Do NOT start the Lean model or milestone 4"),
so they are **not defects of this run** — but the pinned denominator is constant across all runs
for comparability, so they count as unmet in `requirement_coverage`.

I confirmed the 26 present requirements hold, focusing on this stage's deliverables:

- **R23** — native `go/core`, no cgo. `grep -rn 'import "C"' go/` returns nothing; `go/core/go.mod` is stdlib-only (`go 1.22`, no requires).
- **R24** — Go verdicts identical to Rust. `go/core/corpus_test.go:84 TestGoldenCorpus` compares field-by-field against the Rust reference corpus; `go test ./...` → ok.
- **R25** — OTel processor attaches all `plausibility.*` OTLP attributes **and** fails open on panic. The repair target from the prior attempt is implemented: `go/processor/plausibilityprocessor/processor.go:141` and `:231` recover from panics and forward the point with UNCHECKED; three tests cover it (`processor_test.go:260 TestPanickingFilterPassesUnchecked`, `:302 TestPanicAfterEmitIsNotDuplicated`, `:326 TestTickPanicDoesNotFailConsume`).

Carried-over milestones 1–2 (R1–R22) and R35 are all present: `verdict.rs` (R1), `SPEC.md`
with the flag assignment and hot-path spec (R2, R3), `plausibility-sim/src/rng.rs` xoshiro256**
(R4), the 11 TOML scenarios + `ground_truth.jsonl` + scorer (R5–R9), dependency-free core
(`plausibility-core/Cargo.toml` empty `[dependencies]`, R10), `filter.rs`/`table.rs`/`sketch.rs`
(R11–R20), corpus + `plausibility-sim` conformance test (R21), `benches/latency.rs` (R22), and
README + green suites (R35).

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict (ADR 2 layout) | ✓ implemented | `crates/plausibility-core/src/verdict.rs`; SPEC.md §2.1 |
| R2 | Flag bit per hazard + UNCHECKED/SUMMARISED | ✓ implemented | SPEC.md §1; shared Rust/Go flag consts |
| R3 | Written hot-path spec | ✓ implemented | `SPEC.md` §1–§8 |
| R4 | Deterministic sim, in-crate xoshiro256** PRNG | ✓ implemented | `crates/plausibility-sim/src/rng.rs` |
| R5 | Three-zone payment sim w/ observability path | ✓ implemented | `plausibility-sim/src/lib.rs` |
| R6 | TOML scenarios incl. 10 single-hazard + clean | ✓ implemented | `scenarios/00-clean.toml … 10-degradation.toml` |
| R7 | Injectors + JSONL ground truth | ✓ implemented | `corpus/*/ground_truth.jsonl` |
| R8 | JSONL hot-path input (ADR 4 encoding) | ✓ implemented | `plausibility-sim/src/jsonl.rs`; SPEC.md §7 |
| R9 | Scorer: detection/FP/time-to-detect | ✓ implemented | SPEC.md §8.3; sim scorer |
| R10 | `plausibility-core` no dependencies | ✓ implemented | `plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | observe + tick, no I/O | ✓ implemented | `plausibility-core/src/filter.rs` |
| R12 | Integer arithmetic in hot path | ✓ implemented | `filter.rs`; SPEC.md §5 |
| R13 | Seven hot-path checks | ✓ implemented | `filter.rs`; core_test |
| R14 | Confidence via saturating subtraction | ✓ implemented | `filter.rs`; SPEC.md §2.3 |
| R15 | Spike ladder windowed counts | ✓ implemented | `filter.rs`; SPEC.md §5 |
| R16 | Dedup/summary exact counts + SUMMARISED | ✓ implemented | `filter.rs`, `sketch.rs` |
| R17 | Sampling reports dropped count | ✓ implemented | `filter.rs` |
| R18 | Bounded state, fail-open UNCHECKED | ✓ implemented | `filter.rs`, `table.rs` |
| R19 | Cold-path hazards UNCHECKED when no cold result | ✓ implemented | `filter.rs`; SPEC.md §4.4 |
| R20 | Versioned atomic threshold table | ✓ implemented | `table.rs`; SPEC.md §4 |
| R21 | Rust core passes golden corpus | ✓ implemented | `plausibility-sim/src/corpus.rs`, `tests/sim.rs`; `corpus/manifest.tsv` |
| R22 | Hot-path latency benchmark | ✓ implemented | `crates/plausibility-core/benches/latency.rs` |
| R23 | Native Go port `go/core`, no cgo | ✓ implemented | `go/core/*.go`; no `import "C"`; stdlib go.mod |
| R24 | Go verdicts identical to Rust | ✓ implemented | `go/core/corpus_test.go:84 TestGoldenCorpus`; `go test` ok |
| R25 | Go OTel processor + panic fail-open UNCHECKED | ✓ implemented | `go/processor/.../processor.go:141,231`; 3 panic tests |
| R26 | `plausibility-ffi` C ABI | ✗ missing | no ffi crate (deferred milestone-4) |
| R27 | Visualisation viz/ + plausibility-viz | ✗ missing | no `viz/` (deferred milestone-4) |
| R28 | Cold-path `plausibility-memory` | ✗ missing | no memory crate (deferred milestone-4) |
| R29 | ruVector cold path (hazards 2,4,9) | ✗ missing | no ruVector/traits (deferred milestone-4) |
| R30 | Hazard-10 canaries + CUSUM | ✗ missing | no CUSUM/canary (deferred milestone-4) |
| R31 | Control-contract JSON Schema | ✗ missing | no `schemas/` (deferred milestone-4) |
| R32 | Control filter `plausibility-control` | ✗ missing | no control crate (deferred milestone-4) |
| R33 | Model filter `plausibility-model` | ✗ missing | no model crate (deferred milestone-4) |
| R34 | Lean 4 model under spec/lean | ✗ missing | no `spec/` (forbidden to start by prompt) |
| R35 | README build/run/test + green tests | ✓ implemented | `README.md`; Rust + Go suites green |

## Build & Test

```text
scores.json (Rust gate): test_coverage=1.0, defect_rate=0.9747, code_quality=0.8333
```

```text
go/core:      go test ./...  -> ok  (TestGoldenCorpus 11/11, 0 effective skips)
go/processor: go test ./...  -> ok  (panic/UNCHECKED fail-open tests pass)
```

Note: the scored `test_coverage=1.0` is the **Rust** gate (`language=rust`). The scorer does
not exercise the Go port, which is this stage's whole deliverable — I ran the Go suites
manually and both are green.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source, rust+go, excl tests) | 5722 |
| Go test LOC | 960 |
| Scenarios | 11 (10 hazards + clean) |
| Corpus scenarios | 11 (input/expected/ground_truth each) |
| Rust `#[ignore]` tests | 0 |
| Go effective skips | 0 (2 conditional corpus guards, did not fire) |

## Findings

Top items (full list in `findings.jsonl`):

1. [low] R26–R34 — 9 milestone-4 requirements absent (ffi, viz, memory, cold-path/ruVector, canaries, control schema+filter, model filter, Lean); all deferred by the stage-go prompt, not defects
2. [info] idiomatic=0.0 scorer artifact for a rust-labeled run whose stage output is Go
3. [info] TestGoldenCorpus conditional skip guards did not fire (corpus present, 11/11 green)

## Reproduce

```bash
cd <run_dir>
grep -rn 'import "C"' go/ || echo no cgo          # R23
(cd go/core && go test ./...)                      # R24, golden corpus
(cd go/processor && go test ./...)                 # R25, panic fail-open
grep -n "recover()\|UNCHECKED" go/processor/plausibilityprocessor/processor.go
ls crates/ viz spec schemas 2>&1                   # confirm R26-R34 absent
```
