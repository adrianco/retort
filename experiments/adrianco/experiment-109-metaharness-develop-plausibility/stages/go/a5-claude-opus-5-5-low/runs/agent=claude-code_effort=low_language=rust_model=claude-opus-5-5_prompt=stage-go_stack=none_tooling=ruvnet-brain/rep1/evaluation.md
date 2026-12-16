# Evaluation: a5-claude-opus-5-5-low · stage-go · rep 1 (SECOND OPINION)

## Summary

- **Factors:** language=rust, model=claude-opus-5-5, agent=claude-code, effort=low, prompt=stage-go, tooling=ruvnet-brain
- **Status:** ok — in-scope deliverable (milestone 3, the Go port + OTel processor) is complete and all tests are green
- **Requirements:** 25/35 implemented, 1 partial (R25), 9 missing (R26–R34, deliberately deferred milestone-4 work per the stage-go prompt)
- **requirement_coverage:** 25/35 = **0.7143** (pinned 35-item denominator from REQUIREMENTS.json)
- **Tests:** all passed (`test_coverage=1.0` from scores.json — `ok plausibility/core`, `ok plausibility/core/stream` incl. golden-corpus + 300-stream differential bit-exact on f64, `ok plausibility/processor`; Rust suite passed via gate). 2 conditional skip guards present, neither triggered.
- **Build:** pass (test_coverage=1.0 ⇒ build+tests succeeded; defect_rate=0.9747)
- **Lint:** code_quality=0.8333; idiomatic=0.0 is a scorer artifact (idiomatic scorer targets Rust; deliverable this stage is Go)
- **Architecture:** see `summary/index.md`
- **Findings:** 13 items in `findings.jsonl` (0 critical, 1 high, 0 medium, 11 low, 1 info)

## Second-opinion verdict on the re-checked claim

The first evaluation scored requirement_coverage=0.7143 and marked **R25 as NOT fully met** (partial): the OTel processor emits every `plausibility.*` attribute and fails open UNCHECKED at the cardinality cap, but does **not recover from panics by passing data through UNCHECKED**.

**I re-checked this against the code and CONFIRM the first evaluator was right — R25 is genuinely partial, not missing and not implemented:**

- Panic recovery is **absent.** `grep -rn 'recover' go/` returns nothing across the entire Go tree. `go/processor/processor.go`'s hot-path entry points — `run()` (:128), `ConsumeMetrics()` (:151) and `observe()` (:185) — contain no `defer`/`recover`. The only two `defer`s (processor.go:92,:94) close the ticker goroutine's channel and stop the timer; neither catches a panic. A panic inside `filter.Observe`/`Tick` would propagate up `ConsumeMetrics` and crash the collector pipeline — exactly what R25/ADR 3 require the processor to prevent.
- The attribute-emission half **is** implemented: `setVerdictAttrs` (processor.go:362–390) puts all seven required attributes — confidence (:364), action (:365), flags (:366), suppressed (:373), lag_ms (:374), rung (:375), threshold_version (:376) — on each data point, plus the cardinality-cap fail-open UNCHECKED path (processor.go:213–219).

Because one half of R25 is implemented and the other half is absent, R25 is **partial**, which the coverage numerator counts as not-met. The first evaluator's 0.7143 stands.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | SPEC.md §2.1; go/core/verdict.go, crates/plausibility-core |
| R2 | Flag bit assignment (10 hazards + UNCHECKED + SUMMARISED) | ✓ implemented | SPEC.md §1; core.FlagNames (12 bits) used in Rust + Go |
| R3 | Written hot-path spec (SPEC.md) | ✓ implemented | SPEC.md (17 KB) §§1–11: checks, ladder, penalties, defaults |
| R4 | Deterministic sim, own PRNG | ✓ implemented | crates/plausibility-sim (xoshiro/SplitMix64) |
| R5 | Three-zone payment sim + observability | ✓ implemented | plausibility-sim src; SPEC.md §8.1 |
| R6 | TOML scenarios incl. 10 single-hazard + clean | ✓ implemented | scenarios/00-clean..10-degradation.toml (11) |
| R7 | Injectors + ground-truth log | ✓ implemented | corpus/*/ground_truth.jsonl |
| R8 | JSON Lines input, ADR 4 encoding | ✓ implemented | SPEC.md §7; corpus/*/input.jsonl |
| R9 | Scorer (detection/FP/TTD) | ✓ implemented | plausibility-sim scorer; SPEC.md §8.3 |
| R10 | plausibility-core, no deps | ✓ implemented | crates/plausibility-core/Cargo.toml |
| R11 | observe + tick, no I/O | ✓ implemented | core Observe/Tick; go/core/filter.go:423,:645 |
| R12 | Integer hot-path arithmetic | ✓ implemented | SPEC.md §5; core impl |
| R13 | Seven hot-path checks | ✓ implemented | core filter; scenarios 1,3,4,5,6,7,8 |
| R14 | Saturating integer confidence | ✓ implemented | SPEC.md §2.3; core |
| R15 | Spike ladder windowed counts | ✓ implemented | SPEC.md §6/§5; core ladder (Rung*) |
| R16 | Dedup/summary exact counts, SUMMARISED | ✓ implemented | SPEC.md §5.1–5.4; core sketch (go/core/sketch.go) |
| R17 | Sampling keeps 1-in-N, reports dropped | ✓ implemented | SPEC.md §5; suppressed accounting |
| R18 | Bounded state, fail-open UNCHECKED | ✓ implemented | core cap; go/core/filter.go:333,:448 |
| R19 | Cold-path hazards UNCHECKED when no cold result | ✓ implemented | go/core/filter.go:448 (Unchecked|cold) |
| R20 | Versioned threshold table, atomic swap | ✓ implemented | go/core/table.go; threshold_version in verdict |
| R21 | Rust core passes golden corpus | ✓ implemented | corpus/ + core tests (test_coverage=1.0) |
| R22 | Hot-path latency benchmark | ✓ implemented | crates/plausibility-core/benches |
| R23 | Native Go port go/core, no cgo | ✓ implemented | go/core/*.go, go.mod (no cgo) |
| R24 | Go verdicts identical to Rust | ✓ implemented | go/core/stream/diff_test.go (300-stream differential, bit-exact f64); corpus_test.go |
| R25 | OTel processor: attrs + recover-UNCHECKED | ~ partial | attrs emitted (processor.go:362–390); **no panic recovery (grep recover empty)** |
| R26 | plausibility-ffi C ABI | ✗ missing | no ffi crate — deferred milestone-4 |
| R27 | Visualisation (viz/ + server) | ✗ missing | no viz/ — deferred milestone-4 |
| R28 | plausibility-memory cold service | ✗ missing | no crate — deferred milestone-4 |
| R29 | ruVector cold path (hazards 2,4,9) | ✗ missing | no ruVector pin — deferred milestone-4 |
| R30 | Hazard 10 canaries + CUSUM | ✗ missing | no CUSUM cold path — deferred milestone-4 |
| R31 | Control-contract JSON Schema | ✗ missing | no schemas/ — deferred milestone-4 |
| R32 | plausibility-control MCP proxy | ✗ missing | no crate — deferred milestone-4 |
| R33 | plausibility-model filter | ✗ missing | no crate — deferred milestone-4 |
| R34 | Lean 4 executable model | ✗ missing | no spec/lean — explicitly forbidden by prompt |
| R35 | README + tests pass | ✓ implemented | README.md (165 lines); test_coverage=1.0 |

## Build & Test

```text
# Read from scores.json (not re-run, per skill step 2)
test_coverage = 1.0   # build + all tests passed
defect_rate   = 0.9747
code_quality  = 0.8333
idiomatic     = 0.0   # scorer artifact: targets Rust, stage deliverable is Go
```

Judge log (`_judge/attempt-001.stdout.log`): `ok plausibility/core`, `ok plausibility/core/stream` (2.478s, golden corpus + 300-stream differential bit-exact on f64), `ok plausibility/processor`.

## Metrics

| Metric | Value |
|--------|-------|
| Rust crates | 2 (plausibility-core, plausibility-sim) |
| Go packages | go/core, go/core/stream, go/processor |
| Scenarios | 11 (clean + 10 hazards) |
| Corpus scenarios | 11 (input/expected/ground_truth jsonl each) |
| Tests | all green (test_coverage=1.0) |
| Skip guards | 2 (conditional; neither triggered) |
| requirement_coverage | 25/35 = 0.7143 |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] R25 — OTel processor does not recover from panics by passing data UNCHECKED (processor.go has no recover)
2. [low] R26 — plausibility-ffi absent (deferred milestone-4)
3. [low] R27 — visualisation absent (deferred milestone-4)
4. [low] R28 — plausibility-memory absent (deferred milestone-4)
5. [low] R29 — ruVector cold path absent (deferred milestone-4)

R26–R34 are deferred milestone-4 work the stage-go prompt explicitly scoped out; they count against the pinned 35-item denominator but are not defects of this session. R25 is the one genuine in-scope gap.

## Reproduce

```bash
cd <run_dir>
grep -rn 'recover' go/                                   # empty — confirms no panic recovery
grep -nE 'a.Put' go/processor/processor.go | sed -n '1,10p'  # confirms all 7 verdict attrs emitted
cat scores.json                                          # test_coverage=1.0
ls crates/ go/ scenarios/ corpus/                        # component presence vs R1–R35
```
