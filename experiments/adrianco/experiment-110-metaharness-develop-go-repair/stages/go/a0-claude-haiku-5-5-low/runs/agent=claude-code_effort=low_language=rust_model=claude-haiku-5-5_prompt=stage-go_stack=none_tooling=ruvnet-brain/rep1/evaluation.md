# Evaluation: a0-claude-haiku-5-5-low · rep 1 (SECOND OPINION)

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=stage-go, tooling=ruvnet-brain
- **Status:** ok — this is the **stage-go** (milestone 3) run; the Go hot-path port is the deliverable in scope.
- **Requirements:** 25/35 implemented, 1 partial (R25), 9 missing (R26–R34, milestone 4, out of stage scope)
- **requirement_coverage:** 0.7143 (25/35) — **corrects the first evaluation's 0.6857 (24/35)**
- **Tests:** build + all tests pass (test_coverage=1.0 from scores.json); 38 Rust `#[test]`, 28 Go `TestXxx`; 0 `#[ignore]`, 2 conditional `t.Skip` (did not fire)
- **Build:** pass (test_coverage=1.0 ⇒ build succeeded; not re-run per skill)
- **Lint:** code_quality=0.83 from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 12 items in `findings.jsonl` (0 critical, 1 high, 0 medium, 8 low, 3 info)

## Second-opinion verdict on the disputed claim (R25)

The first evaluation claimed R25's panic-recovery fail-open path is **absent**. **I confirm the claim — it is genuinely missing**, and the burden-of-proof check passed against it:

- `grep -rn 'recover(' go/` returns **nothing**.
- `go/processor/plausibilityprocessor/processor.go:100` `consume()` and `:152` `judge()` call `p.filter.Observe` / `p.filter.Tick` with no `recover()`. The only `defer`s in the file are `p.mu.Unlock()` (lines 103, 133) — not a recover trampoline. A panic inside the filter would propagate out of `ConsumeMetrics` and fault the collector pipeline, which is exactly what ADR 3 / R25 says must not happen.
- `processor_test.go` has no panic test.
- `config.go:20-21` documents the `UNCHECKED` flag only for **max_series overflow** (the R18 series-table fail-open), not for a panic.

So R25 is **partial, not fully met**: the attribute half is complete (`emit()` at `processor.go:222-229` attaches all seven required attributes — `plausibility.confidence/.flags/.action/.suppressed/.lag_ms/.rung/.threshold_version` — plus kind/count/sum/min/max), but the "recover from panics by passing data UNCHECKED" half is unmet and untested. This matches the first evaluator; R25 stays uncounted.

**Independent correction found during the full re-score:** the first evaluation lumped **R35** into its "R26–R35 absent by design" sweep, but R35 (README documents build/run-simulator/run-tests, and tests exist and pass) **is implemented** — `README.md` documents `cargo build --release`, `cargo run -p plausibility-sim -- run/all`, `cargo test` and `go test ./...` (README.md:35-37,103,110-113,135), and test_coverage=1.0 confirms the suites pass. That raises coverage from 24/35 to **25/35 = 0.7143**.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict (ADR 2 layout) | ✓ implemented | core verdict type + round-trip tests, Rust suite green (test_coverage=1.0) |
| R2 | One flag bit per hazard + UNCHECKED/SUMMARISED | ✓ implemented | SPEC.md fixes bit assignment; same used in `go/core/verdict.go` & Rust |
| R3 | Written hot-path SPEC.md | ✓ implemented | SPEC.md (16.5KB) covers checks/ladder/penalties/defaults |
| R4 | Deterministic sim, in-crate xoshiro256** PRNG | ✓ implemented | crates/plausibility-sim; determinism tested, Rust suite green |
| R5 | Three-zone payment sim w/ observability | ✓ implemented | plausibility-sim components & zones a/b/c |
| R6 | TOML scenarios incl. ten single-hazard | ✓ implemented | scenarios/00-clean..10-degradation.toml (11 files) |
| R7 | Injectors per hazard + ground-truth JSONL | ✓ implemented | sim injectors; corpus/*/ground_truth.jsonl present |
| R8 | Hot-path input JSON Lines (ADR 4 encoding) | ✓ implemented | `go/core/jsonl.go`, corpus input.jsonl |
| R9 | Scorer: detection/FP/time-to-detect (ADR 12) | ✓ implemented | plausibility-sim scorer; `-- all` exits 1 on miss |
| R10 | plausibility-core has no deps | ✓ implemented | Cargo.toml member; empty [dependencies] |
| R11 | observe + tick, no I/O | ✓ implemented | `go/core/filter.go` observe/tick mirror Rust core |
| R12 | Integer hot-path arithmetic | ✓ implemented | `go/core/arith.go` i64/u32 + shift EWMA |
| R13 | Seven hot-path checks | ✓ implemented | filter.go checks; tests exercise hazards 1,3,4,5,6,7,8 |
| R14 | Saturating integer confidence penalties | ✓ implemented | confidence from 255 with saturating subtract |
| R15 | Spike ladder windowed counts | ✓ implemented | ladder in filter.go; global budget TOO_RAPID |
| R16 | Exact dedup/summary + suppression visible | ✓ implemented | run/summary records + sketch.go, SUMMARISED + suppressed |
| R17 | Sampling 1-in-N reports dropped count | ✓ implemented | sample rung; accounting test (Σ(1+suppressed)=inputs) |
| R18 | Bounded state + fail-open UNCHECKED | ✓ implemented | fixed max_series; overflow → UNCHECKED + counter |
| R19 | Cold-path hazards UNCHECKED when no cold result | ✓ implemented | hazards 2,4(cross),9,10 UNCHECKED absent valid cold table |
| R20 | Versioned immutable threshold table, atomic swap | ✓ implemented | `go/core/table.go` atomic pointer; threshold_version stamped |
| R21 | Rust core passes golden corpus | ✓ implemented | corpus/ materialised; Rust suite green |
| R22 | Latency benchmark for hot path | ✓ implemented | `cargo bench -p plausibility-core` (README.md:136) |
| R23 | Native Go port, no cgo | ✓ implemented | `grep '"C"' go/` → none; go/core package |
| R24 | Go verdicts identical to Rust | ✓ implemented | `go/core/corpus_test.go:84 TestGoldenCorpus` ran green (corpus materialised), field-by-field, f64 by bit pattern |
| R25 | OTel Collector processor + panic→UNCHECKED | ~ partial | attributes ✓ (processor.go:222-229); **no recover() → panic fail-open missing** |
| R26 | C-ABI plausibility-ffi batch calls | ✗ missing | no cdylib/staticlib crate (milestone 4) |
| R27 | Viz SPA + plausibility-viz server | ✗ missing | no viz/ or plausibility-viz (milestone 4) |
| R28 | plausibility-memory cold-path service | ✗ missing | no crate (milestone 4) |
| R29 | ruVector cold path, hazards 2/4/9 | ✗ missing | no ruVector traits/dep (milestone 4) |
| R30 | Canary + CUSUM DEGRADATION (hazard 10) | ✗ missing | not present (milestone 4) |
| R31 | control-contract JSON Schema | ✗ missing | no schemas/ (milestone 4) |
| R32 | plausibility-control MCP proxy | ✗ missing | no crate (milestone 4) |
| R33 | plausibility-model filter | ✗ missing | no crate (milestone 4) |
| R34 | Lean 4 executable model | ✗ missing | no spec/lean (milestone 4) |
| R35 | README build/run/test + tests pass | ✓ implemented | README.md:35-37,103,110-113,135; test_coverage=1.0 |

The 9 missing items (R26–R34) are **milestone 4**, which the stage-go prompt scopes out ("Then as much of the rest as you can"), and R34's sibling Kani is explicitly forbidden. They are genuine gaps against the fixed 35-item checklist (hence counted in the denominator) but are not failures of this stage's deliverable.

## Build & Test

Not re-run — mechanical scores read from `scores.json` per the evaluate-run skill:

```text
test_coverage   = 1.0    (build succeeded + all tests passed; the test gate)
code_quality    = 0.8333
defect_rate     = 0.9747 (build+test succeeded)
maintainability = 0.4349
idiomatic       = 0.0    (outlier — see finding idiomatic-0; likely scorer-plumbing artifact)
token_efficiency= 0.0117
```

Stage log (quoted in the prior judge run): `ok plausibility/core 13.060s` — `TestGoldenCorpus` ran, not skipped.

## Metrics

| Metric | Value |
|--------|-------|
| Source files (.rs + .go) | 32 |
| Go LOC | 3139 |
| Rust LOC | 3389 |
| Rust tests (#[test]) | 38 |
| Go tests (func Test) | 28 |
| Rust #[ignore] | 0 |
| Go t.Skip (conditional, did not fire) | 2 |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] R25 — OTel processor attaches all verdict attributes but has **no panic-recovery fail-open path** (`processor.go`; no `recover()` in `go/`).
2. [low] R26 — no C-ABI plausibility-ffi crate (milestone 4).
3. [low] R27 — no visualisation SPA / plausibility-viz server (milestone 4).
4. [low] R28 — no cold-path plausibility-memory service (milestone 4).
5. [low] R29 — no ruVector cold path for hazards 2/4/9 (milestone 4).

## Reproduce

```bash
cd <run_dir>
cat scores.json
grep -rn 'recover(' go/                      # empty → R25 fail-open missing
grep -n 'defer' go/processor/plausibilityprocessor/processor.go   # only mu.Unlock
sed -n '220,236p' go/processor/plausibilityprocessor/processor.go # attributes attached
grep '"C"' -rn go/                           # empty → R23 no cgo
ls corpus/00-clean/                          # input.jsonl + expected.jsonl present → R24 ran
grep -nE 'cargo|go test' README.md           # R35 build/run/test docs
```
