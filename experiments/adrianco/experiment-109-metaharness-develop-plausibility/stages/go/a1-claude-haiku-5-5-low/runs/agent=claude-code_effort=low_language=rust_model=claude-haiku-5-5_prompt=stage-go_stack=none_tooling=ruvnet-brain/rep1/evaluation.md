# Evaluation (SECOND OPINION): go/a1-claude-haiku-5-5-low · rep 1

Re-check of a prior evaluation that scored `requirement_coverage=0.7143` and claimed R25 was not met.

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=stage-go, tooling=ruvnet-brain
- **Stage:** 2 of 3 (Go). Scope this session = milestone 3 (go/core port + go/processor OTel wrapper); milestone 4 explicitly deferred.
- **Status:** ok (build+tests green)
- **Requirements:** 25/35 implemented, 1 partial (R25), 9 missing (R26–R34, all milestone-4, out of stage scope)
- **requirement_coverage:** 0.7143 (25/35, fixed denominator from REQUIREMENTS.json) — **unchanged from the first evaluation**
- **Tests:** build+all tests pass (test_coverage=1.0 from scores.json); 1 conditional Go skip (differential vs Rust binary)
- **Build:** pass — `test_coverage=1.0`, `defect_rate=0.9747` (scores.json)
- **Lint:** code_quality=0.8333 (scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 11 items in `findings.jsonl` (0 critical, 1 high, 1 medium, 9 info)

## Second-opinion verdict on R25

**The first evaluator was CORRECT. The panic-recovery clause is genuinely absent.**

R25 has two clauses (REQUIREMENTS.json `how_to_verify`): (a) a `go/processor` package attaches
`plausibility.confidence/.flags/.action/.suppressed/.lag_ms/.rung/.threshold_version` to data points,
and (b) the processor "recovers from panics by passing data UNCHECKED".

- Clause (a) — **implemented.** `annotate` (go/processor/processor.go:155-164) writes all seven (plus
  `plausibility.hazards`) attributes; called from `judgePoints` at :149.
- Clause (b) — **absent.** `grep -rn recover go/` returns nothing. `ConsumeMetrics` (processor.go:83-111)
  and `judgePoints` (113-152) invoke `core.Filter.Observe`/`Tick` with no `defer`/`recover()`. A panic in
  the hot path propagates out of `ConsumeMetrics` and crashes the collector pipeline — the opposite of the
  fail-open behaviour ADR 7 / R25 require.

Because clause (b) is missing, R25 is **partial** and does not count toward coverage. Confirmed by direct
code inspection, not inherited from the first evaluation.

## Requirements (full 35-item checklist)

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict record | ✓ | crates/plausibility-core/src/verdict.rs; go/core/verdict.go + verdict_test.go round-trip |
| R2 | Flag bit assignment (10 hazards + UNCHECKED/SUMMARISED) | ✓ | SPEC.md; shared Rust/Go FlagNames |
| R3 | SPEC.md hot-path spec | ✓ | SPEC.md (16.5 KB: checks, ladder, penalties, defaults) |
| R4 | Deterministic sim, in-crate PRNG | ✓ | crates/plausibility-sim/src/rng.rs, sim.rs |
| R5 | Three-zone payment sim | ✓ | plausibility-sim/src/sim.rs, scenario.rs |
| R6 | TOML scenarios incl. 10 hazards + clean | ✓ | scenarios/ (00-clean … 10-degradation, 11 files) |
| R7 | Injectors + ground-truth JSONL | ✓ | corpus/<s>/ground_truth.jsonl for every scenario |
| R8 | JSONL input with ADR 4 encoding | ✓ | plausibility-sim/src/jsonl.rs; go/core/jsonl.go |
| R9 | Scorer (detection/FP/time-to-detect) | ✓ | plausibility-sim/src/score.rs |
| R10 | plausibility-core no deps | ✓ | Cargo.toml `[dependencies]` empty |
| R11 | observe + tick/staleness, no I/O | ✓ | plausibility-core/src/filter.rs; go/core/filter.go |
| R12 | Integer hot-path arithmetic | ✓ | go/core/arith.go; filter.rs |
| R13 | Seven hot-path checks | ✓ | filter.rs / go/core/filter.go + filter_test.go |
| R14 | Saturating integer confidence penalties | ✓ | verdict/filter logic + tests |
| R15 | Spike ladder windowed counts | ✓ | filter.rs ladder; filter_test.go rung tests |
| R16 | Dedup/summary exact counts + sketch | ✓ | sketch.rs / go/core/sketch.go |
| R17 | Sampling keeps 1/N, reports dropped | ✓ | filter accounting; property tests Σ(1+suppressed) |
| R18 | Bounded max_series, overflow UNCHECKED | ✓ | table.rs / go/core/table.go (cardinality cap test) |
| R19 | Cold-path hazards UNCHECKED when no result | ✓ | verdict/table UNCHECKED handling |
| R20 | Versioned atomic threshold table | ✓ | table.rs; threshold_version stamped in verdict |
| R21 | Golden corpus passes (Rust) | ✓ | corpus/manifest.tsv + plausibility-core corpus test |
| R22 | Latency benchmark | ✓ | crates/plausibility-core/benches/latency.rs |
| R23 | Native Go port, no cgo | ✓ | go/core/*.go; no `import "C"` (verdict.go:3 comment only) |
| R24 | Go verdicts identical to Rust | ✓ | go/core/golden_test.go (vs corpus) + differential_test.go |
| **R25** | **OTel processor + panic fail-open** | **~ partial** | **attrs at processor.go:155-164; NO recover() anywhere in go/** |
| R26 | plausibility-ffi C ABI | ✗ | no crate (milestone 4, out of stage scope) |
| R27 | Visualisation viz/ + plausibility-viz | ✗ | absent (milestone 4) |
| R28 | plausibility-memory cold service | ✗ | absent (milestone 4) |
| R29 | Cold path over ruVector | ✗ | absent (milestone 4) |
| R30 | Hazard 10 CUSUM DEGRADATION | ✗ | absent (milestone 4) |
| R31 | Control-contract JSON Schema | ✗ | absent (milestone 4) |
| R32 | plausibility-control MCP proxy | ✗ | absent (milestone 4) |
| R33 | plausibility-model filter | ✗ | absent (milestone 4) |
| R34 | Lean 4 executable model | ✗ | absent (explicitly deferred by prompt) |
| R35 | README build/run/test + tests pass | ✓ | README.md (build/run/test for Rust+Go); test_coverage=1.0 |

Implemented = R1–R24 + R35 = 25. Partial = R25. Missing = R26–R34 = 9. **25/35 = 0.7143.**

## Build & Test

Scores read from `scores.json` (not re-run, per skill step 2):

```text
test_coverage   = 1.0      # build + all Rust and Go tests pass
defect_rate     = 0.9747
code_quality    = 0.8333
maintainability = 0.4349
idiomatic       = 0.0
token_efficiency= 0.0236
```

Skipped tests: 1 (Go) — `go/core/differential_test.go:30` skips the live differential comparison when the
Rust `plausibility-sim` binary is not built; the golden-corpus test (`golden_test.go`) still cross-checks
the Go core against Rust-generated `expected.jsonl`. No Rust `#[ignore]`.

## Metrics

| Metric | Value |
|--------|-------|
| Go source files | 16 (go/core 11, go/processor 4, go/cmd 1) |
| Rust crates | 2 (plausibility-core, plausibility-sim) |
| Scenarios | 11 (10 hazards + clean) |
| Corpus scenarios | 11 (+ manifest.tsv) |
| Go test funcs | 28 across 5 files |
| Go skips | 1 (conditional) |

## Findings

Top items (full list in `findings.jsonl`):

1. [high] R25 — OTel processor has no panic-recovery / fail-open path (processor.go:83-152, no recover())
2. [medium] Differential test vs Rust binary skips when the binary is absent (differential_test.go:30)
3. [info] R26–R34 — milestone-4 deliverables absent (out of stage-go scope; counted against fixed denominator)

## Reproduce

```bash
cd <run_dir>
grep -rn "recover" go/                 # -> no matches (confirms R25 fail-open absent)
sed -n '83,164p' go/processor/processor.go
cat scores.json
python3 -m json.tool ../../../../REQUIREMENTS.json   # fixed 35-item checklist
```
