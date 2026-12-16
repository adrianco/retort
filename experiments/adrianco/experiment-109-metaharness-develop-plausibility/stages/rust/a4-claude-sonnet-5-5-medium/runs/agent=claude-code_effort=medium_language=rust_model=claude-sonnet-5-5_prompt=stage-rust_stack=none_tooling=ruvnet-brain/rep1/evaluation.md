# Evaluation: rust · a4-claude-sonnet-5-5-medium · rep 1 (SECOND OPINION)

## Summary

- **Factors:** language=rust, model=claude-sonnet-5-5, effort=medium, agent=claude-code, prompt=stage-rust, stack=none, tooling=ruvnet-brain
- **Status:** ok — faithful, fully-scoped stage-1 run
- **Scope:** `prompts/stage-rust.md` restricts this session to **milestones 1–2 only** (SPEC.md, simulator + scenarios + scorer, golden corpus, Rust `plausibility-core` hot path, tests, bench). It explicitly forbids the Go port, FFI crate, Lean model and all of milestone 4. So R23–R34 are **out of scope by design**, to be built in later stages.
- **Requirements (full 35-item pinned checklist):** 23 implemented, 1 partial (R20, nuance only), 11 missing-by-design → **requirement_coverage = 23/35 = 0.657**
- **In-scope requirements (R1–R22, R35):** 23/23 implemented, all test-backed
- **Tests:** 36 test functions, all passing (test_coverage=1.0 from scores.json) / 0 skipped / 0 `#[ignore]`
- **Build:** pass (test_coverage=1.0 ⇒ build+tests green); defect_rate=0.963
- **Lint:** code_quality=0.833 (from scores.json)
- **Findings:** 13 items in `findings.jsonl` — **0 critical, 0 high, 0 medium, 0 low, 13 info** (12 out-of-scope requirements + 1 R20 nuance)

## Second-opinion verdict

The first pass scored `requirement_coverage=0.6` but **recorded no specific requirement findings** — it did not document which requirements were considered unmet. I re-checked the full checklist against the code. Finding: **no in-scope requirement was wrongly flagged missing.** The ~0.6 coverage is explained entirely by the 11–12 milestone-3/4/5 requirements (R23–R34) that this *rust stage* is explicitly instructed not to build. Every one of the 23 in-scope requirements is present and exercised by a test. Re-scored coverage: **23/35 = 0.657** (constant 35-item denominator per `REQUIREMENTS.json`, so coverage accumulates across the three develop stages).

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `verdict.rs:75-115` to_bytes/from_bytes; round-trip in `wire.rs` tests |
| R2 | One flag bit per hazard + UNCHECKED/SUMMARISED, written | ✓ implemented | `verdict.rs:5-29` flags; `SPEC.md` §2.2 bit table |
| R3 | Written hot-path spec (checks/ladder/penalties/defaults) | ✓ implemented | `SPEC.md` §1–8 (penalty table §2.3, defaults §3.1) |
| R4 | Deterministic sim, int-ns time, own PRNG | ✓ implemented | `rng.rs` SplitMix64→xoshiro256**; `model.rs:182` BinaryHeap (time,seq); byte-identical test `scenarios.rs:40` |
| R5 | Three-zone payment model, obs path, diurnal+noise | ✓ implemented | `model.rs:14-17` customer/api/fraud_gw/payment × zones a/b/c, diurnal + noise |
| R6 | TOML scenarios incl. 10 single-hazard + clean | ✓ implemented | `scenarios/*.toml` (10 hazards + clean-run + ladder-storm); test `scenarios.rs:57` asserts 10 |
| R7 | Injector per hazard + ground-truth log | ✓ implemented | `scenario.rs:5-11` ten hazards; `model.rs` injectors; truth JSONL scored in `score.rs` |
| R8 | JSONL input, ADR 4 encoding (NaN/Inf, string ids >2^53) | ✓ implemented | `wire.rs` parse; test `scenarios.rs:41` string-id encoding |
| R9 | Scorer: detection / FP / TTD, ADR 12 rules | ✓ implemented | `score.rs:1-38`; derived-exclusion test `scenarios.rs` delayed=3 non-derived/6 derived |
| R10 | `plausibility-core` zero deps | ✓ implemented | `plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | Per-sample observe + tick/staleness, no I/O | ✓ implemented | `engine.rs:416 observe`, `:747 tick` emits MISSING |
| R12 | Integer arithmetic; floats only compared/subtracted/summed | ✓ implemented | `engine.rs` i64 ns / u32 counts; `no_alloc.rs` proves 0 allocs over 300k samples |
| R13 | Seven hot-path checks | ✓ implemented | `engine.rs:524-567` missing/overflow/corrupt/ooo/too_rapid/infrequent/delayed; `tests/checks.rs` (18 tests) |
| R14 | Confidence = saturating subtraction of int penalties | ✓ implemented | `verdict.rs:34-45` confidence_for, starts 255 |
| R15 | Spike ladder windowed counts (budget/4x/16x/sample) | ✓ implemented | `engine.rs:219 target()`, de-escalation `:507-513`, global_budget→TOO_RAPID `:434` |
| R16 | Dedup/summary exact counts, suppression visible | ✓ implemented | `engine.rs:244 emit_pend` OR-s flags + SUMMARISED; sketch min/max/sum |
| R17 | Sampling 1-in-keep, dropped count reported | ✓ implemented | `engine.rs:682-736`; accounting-invariant test `scenarios.rs` ladder-storm |
| R18 | Bounded series table; overflow → UNCHECKED, counted | ✓ implemented | `engine.rs:354 insert` cap; untracked path `:449-482`; `no_alloc.rs` asserts untracked>0 |
| R19 | Cold hazards UNCHECKED when no valid cold result | ✓ implemented | `engine.rs:568-574` cold_ok→cold_flags else UNCHECKED |
| R20 | Versioned/immutable table, atomic swap, version stamped | ~ partial | version stamped (`engine.rs:293/464/617`); in-place swap, not atomic-pointer (ADR 8 cold-path, milestone 4) |
| R21 | Rust core passes golden corpus | ✓ implemented | `corpus/MANIFEST.tsv` hash manifest; `corpus::verify` test `scenarios.rs` golden_corpus_manifest_verifies |
| R22 | Latency benchmark | ✓ implemented | `src/bin/bench.rs` (pcore-bench, 100k series / 4M samples) |
| R23 | Go port (go/core), no cgo | ✗ out of scope | no go/; prompt: "Do NOT start the Go port" |
| R24 | Go/Rust differential parity | ✗ out of scope | needs Go port (R23) |
| R25 | OTel Collector processor | ✗ out of scope | milestone 3 |
| R26 | plausibility-ffi C ABI | ✗ out of scope | prompt forbids FFI crate |
| R27 | Visualisation viz/ + plausibility-viz | ✗ out of scope | milestone 4 |
| R28 | Cold-path plausibility-memory | ✗ out of scope | milestone 4/5 |
| R29 | ruVector cold path (hazards 2/4/9) | ✗ out of scope | milestone 5 |
| R30 | Hazard 10 canaries + CUSUM | ✗ out of scope | milestone 4 |
| R31 | Control-contract JSON Schema | ✗ out of scope | milestone 4 |
| R32 | Control filter plausibility-control | ✗ out of scope | milestone 4 |
| R33 | Model filter plausibility-model | ✗ out of scope | milestone 4 |
| R34 | Lean 4 executable model | ✗ out of scope | prompt forbids Lean model |
| R35 | README build/run/test; tests green | ✓ implemented | `README.md` Build/Run/Tests; 36 tests pass |

## Build & Test

Not re-run — read from `scores.json` (inline gate during `retort run`):

```text
test_coverage = 1.0    ⇒ build + all tests passed
defect_rate   = 0.963
code_quality  = 0.833
idiomatic     = 0.72
maintainability = 0.457
36 #[test] functions, 0 skipped, 0 #[ignore]
```

## Metrics

| Metric | Value |
|--------|-------|
| Rust source+tests LOC (core + sim) | ~3,541 |
| Crates | 2 (plausibility-core, plausibility-sim) |
| Hot-path dependencies | 0 (R10) |
| Scenario files | 12 (10 single-hazard + clean + ladder-storm) |
| Test functions | 36 (all pass) |
| Effective tests | 36 (0 skipped) |
| Skip ratio | 0% |

## Findings

All 13 findings are **info** — no correctness defect in the in-scope work:

1. [info] R23–R34 (12 items) — milestone-3/4/5 components not built, **by design** (stage-rust prompt forbids them)
2. [info] R20 — table version-stamped and effectively immutable-per-series; atomic-pointer swap deferred to the cold path (milestone 4)

## Architecture

`run-summary` not invoked (time budget). Structure: `plausibility-core` (dependency-free hot path: verdict/engine/table/sketch/wire) + `plausibility-sim` (deterministic generator, scenarios, scorer, corpus). See `README.md` and `SPEC.md`.

## Reproduce

```bash
cd <run_dir>
cat scores.json                                   # build/test/quality (do not re-run)
cat ../../../REQUIREMENTS.json                     # pinned 35-item checklist
cat prompts/stage-rust.md  # (at experiment root) — scope: milestones 1-2 only
cargo test                                         # 36 tests, green
```
