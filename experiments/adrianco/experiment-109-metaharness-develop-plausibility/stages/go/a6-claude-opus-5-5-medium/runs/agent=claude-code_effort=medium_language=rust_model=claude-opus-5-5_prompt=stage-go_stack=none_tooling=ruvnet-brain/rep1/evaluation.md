# Evaluation: a6-claude-opus-5-5-medium · rep 1 (SECOND OPINION)

## Summary

- **Factors:** language=rust, model=claude-opus-5-5, agent=claude-code, effort=medium, prompt=stage-go, tooling=ruvnet-brain
- **Status:** ok — stage 2 of 3 (Go port). Milestones 1–3 complete; milestone 4 + Lean correctly NOT started (session prompt forbids them)
- **Requirements:** 26/35 implemented, 0 partial, 9 missing (all milestone-4/Lean, out of scope for this stage)
- **Tests:** build + all suites pass (`test_coverage=1.0`, `defect_rate=0.9749` from scores.json); a few conditional environment-guard skips in Go (see Findings)
- **Build:** pass — from `test_coverage=1.0` (scores.json)
- **Lint:** pass — `code_quality=0.8333` (scores.json)
- **Architecture:** run-summary skill not invoked (5-min budget); structure described inline below
- **Findings:** 11 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 9 low, 2 info)

## Second-opinion verdict

The first evaluation scored `requirement_coverage=0.7143` (= 25/35) and recorded no specific
requirement findings. I re-checked all 35 against the code. The first pass **under-counted by one**:
every milestone-1/2/3 requirement (R1–R25) plus R35 is genuinely implemented AND tested in the
workspace — I found and cite each below. The nine missing (R26–R34) are the milestone-4 and Lean
items the stage-go session prompt explicitly told the agent NOT to build. Corrected
**requirement_coverage = 26/35 = 0.7429**.

Nothing that the first pass may have called missing is actually missing; I did not find any
in-scope requirement that is unimplemented.

## Requirements

Denominator fixed at 35 by `REQUIREMENTS.json` (constant across runs of this task).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `crates/plausibility-core/src/verdict.rs:108-165`, test `roundtrip_and_layout` :171 asserts exact bytes |
| R2 | One flag bit per hazard + UNCHECKED/SUMMARISED, written | ✓ implemented | `verdict.rs:4-42` flags module; `SPEC.md` §1 bit table; same assignment in `go/core/verdict.go` |
| R3 | Written hot-path spec (checks, ladder, penalties, defaults) | ✓ implemented | `SPEC.md` §§2.3, 4, 5 (penalty table, defaults, observe rules) |
| R4 | Deterministic DES, integer-ns time, own PRNG | ✓ implemented | `crates/plausibility-sim/src/rng.rs` SplitMix64→xoshiro256**; `sim.rs:216` `BinaryHeap<Reverse<(i64,u64,usize)>>` ordered by (time, seq) |
| R5 | Three-zone payment model + observability + controllers | ✓ implemented | `sim.rs:13-14` components api/fraud/payment × zones a/b/c, customer load; correlated metrics |
| R6 | TOML scenarios incl. ten single-hazard + clean | ✓ implemented | `scenarios/00-clean.toml` … `10-degradation.toml` (11 files) |
| R7 | Injector per hazard + ground-truth log | ✓ implemented | `scenario.rs` Hazard enum (all 10); `corpus/*/ground_truth.jsonl` JSON Lines |
| R8 | JSON Lines input, ADR 4 encoding | ✓ implemented | `jsonl.rs` (NaN/±Inf, big ids as decimal strings) |
| R9 | Scorer: detection rate, FP rate, TTD per hazard | ✓ implemented | `score.rs:12-53` detected/ttd_ns/fp_rate |
| R10 | plausibility-core has no deps | ✓ implemented | `crates/plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | observe + tick staleness, no I/O | ✓ implemented | `filter.rs:487` observe, `:736` tick emits `missing` (hazard 1) |
| R12 | Integer arithmetic; floats only compared | ✓ implemented | i64 ns, u32 counts; only float ops on values are `(v-last).abs()>max_step` (`filter.rs:576`) and summary `sum += v` (`:158`) |
| R13 | Seven hot-path checks | ✓ implemented | `filter.rs:534-615` delayed/corrupted/overflow/OOO/infrequent/too-rapid; missing via tick |
| R14 | Confidence = saturating subtraction of penalties | ✓ implemented | `verdict.rs:49-61` `confidence()` uses `saturating_sub`; test `confidence_saturates` :209 |
| R15 | Spike ladder, windowed counts, global budget | ✓ implemented | `filter.rs:269` `target_rung` (budget/4×/16×); `:613` global_budget→TOO_RAPID |
| R16 | Dedup/summary keep exact counts + suppression | ✓ implemented | `filter.rs:100-172` Agg; `:462` SUMMARISED + OR'd flags; `sketch.rs` IEEE-bit sketch (no log) |
| R17 | Sampling keeps 1/N, next record reports dropped | ✓ implemented | `filter.rs:675-697` sample_keep + suppressed count; `tests/no_alloc.rs`, `core_test.go` accounting |
| R18 | Bounded state, fail-open UNCHECKED over cap | ✓ implemented | `filter.rs:285` fixed max_series; `:507-527` over-cap → UNCHECKED + counter |
| R19 | Cold hazards UNCHECKED when no valid cold result | ✓ implemented | `filter.rs:371-383` `cold_flags` → UNCHECKED when required/expired |
| R20 | Versioned immutable table, atomic swap, stamped | ✓ implemented | `table.rs` versioned; `filter.rs:310` `set_table`; `:395` threshold_version stamped |
| R21 | Rust core passes golden corpus | ✓ implemented | `corpus/manifest.tsv` (producer `rust-reference`) + `corpus/*/expected.jsonl`; corpus check |
| R22 | Hot-path latency benchmark | ✓ implemented | `crates/plausibility-core/benches/latency.rs` p50/p90/p99 at 100k series |
| R23 | Native Go port go/core, no cgo | ✓ implemented | `go/core/filter.go` (789 LoC) observe/tick, stdlib only |
| R24 | Go verdicts identical to Rust | ✓ implemented | `go/core/corpus_test.go` vs rust-reference expected.jsonl; `diff_test.go:226` differential (f64 by bits) |
| R25 | Go wrapped as OTel Collector processor, OTLP attrs | ✓ implemented | `go/processor/engine.go:18-31` `plausibility.*` attrs; `:161-182` panic→recover→UNCHECKED |
| R26 | plausibility-ffi C ABI crate | ✗ missing | no FFI crate (out of scope for stage-go) |
| R27 | Visualisation (viz/ + plausibility-viz) | ✗ missing | no viz/ (milestone 4) |
| R28 | Cold-path plausibility-memory | ✗ missing | no crate (milestone 4) |
| R29 | ruVector cold path (hazards 2/4/9) | ✗ missing | no traits/pin (milestone 4) |
| R30 | Canary + CUSUM degradation (hazard 10) | ✗ missing | flag defined, no detector (milestone 4) |
| R31 | Control-contract JSON Schema | ✗ missing | no schemas/ (milestone 4) |
| R32 | Control filter plausibility-control | ✗ missing | no crate (milestone 4) |
| R33 | Model filter plausibility-model | ✗ missing | no crate (milestone 4) |
| R34 | Lean 4 executable model | ✗ missing | no spec/lean (prompt forbids) |
| R35 | README build/run/test + tests pass | ✓ implemented | `README.md` Go section (lines 14-37); tests green (`test_coverage=1.0`) |

## Build & Test

Not re-run — scores read from `scores.json` (inline gate during `retort run`):

```text
test_coverage   = 1.0     (build + all Rust & Go suites passed)
defect_rate     = 0.9749
code_quality    = 0.8333
maintainability = 0.4336
idiomatic       = 0.0
token_efficiency= 0.0113
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (.rs + .go, source) | 7,982 |
| Files (excl. build/.git/judge/logs) | 115 |
| Rust crates | 2 (plausibility-core, plausibility-sim) |
| Go modules | 2 (go/core, go/processor) |
| Scenarios | 11 TOML + 11 corpus dirs |
| Rust `#[ignore]` tests | 0 |
| Go conditional skips | 5 (environment guards, not disabled behaviour) |

## Findings

Top items (full list in `findings.jsonl`) — all low/info; no in-scope defects:

1. [low] R26–R34: milestone-4 + Lean requirements absent — expected, out of scope for stage-go
2. [info] Go differential test skips when cargo absent / short mode — R24 still covered by the golden-corpus test
3. [info] Processor corpus test skips cold-required / mid-swap streams — covered by go/core

## Reproduce

```bash
cd "$run_dir"
cat scores.json
sqlite3 -readonly ../../retort.db "..."   # cross-check stored metrics
find crates go -name '*.rs' -o -name '*.go' | grep -v target/ | xargs wc -l
```
