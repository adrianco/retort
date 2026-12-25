# Evaluation: a2-claude-haiku-5-5-medium · rep 1

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, effort=medium, prompt=stage-rust, tooling=ruvnet-brain, stack=none
- **Status:** ok — passes every in-scope requirement; build + all tests green
- **Scope:** `prompts/stage-rust.md` restricts this run to **milestones 1–2 only** (SPEC + simulator + Rust `plausibility-core`). Go port, FFI, Lean, cold path, viz, control/model and k8s are explicitly deferred to later stages, so R23–R34 and R37–R43 are **out of scope**, not failures.
- **Requirements (in scope):** 24/24 implemented (R1–R22, R35, R36), 0 partial, 0 missing
- **Tests:** 61 passed / 0 failed / 0 skipped (61 effective) — from the stored test gate (`test_coverage=1.0`), not re-run
- **Build:** pass (inferred from `test_coverage=1.0` / `defect_rate=1.0` in scores.json)
- **Lint:** not re-run; `code_quality=0.833` stored. README documents `cargo clippy --workspace --all-targets`.
- **Architecture:** see [`summary/index.md`](summary/index.md)
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 2 info)

## Requirements

In-scope (milestones 1–2 per the stage-rust prompt):

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `verdict.rs:88` `#[repr(C)]`, `to_bytes/from_bytes`, test `verdict_is_sixteen_bytes_and_round_trips` |
| R2 | Flag bit per hazard + UNCHECKED + SUMMARISED, written | ✓ implemented | `verdict.rs:8` flags mod; SPEC.md §3.2; reserved bits 12–15 zero |
| R3 | Written hot-path SPEC (checks, ladder, penalties, defaults) | ✓ implemented | `SPEC.md` §3.3 penalty table, §4.1/4.2 defaults, §6 checks, §7 ladder |
| R4 | Deterministic DES, integer-ns, own PRNG | ✓ implemented | `prng.rs` SplitMix64→xoshiro256**; `des.rs` (time,seq) queue; test `the_same_scenario_generates_identical_bytes` |
| R5 | Three-zone payment model + observability path | ✓ implemented | `model.rs:15` 3 zones × 6 signals (load/throughput/counter/latency/downstream/canary), diurnal + noise |
| R6 | TOML scenarios incl. 10 single-hazard + clean | ✓ implemented | `scenarios/` 11 files; test asserts `names.len()==11` |
| R7 | Injector per hazard + ground-truth JSONL | ✓ implemented | `generate.rs:105` all 10 injectors; `ground_truth()` writes JSONL |
| R8 | JSON Lines input, ADR 4 encoding | ✓ implemented | `stream/lib.rs` enc/dec NaN/±Inf strings, >2^53 → decimal string; test `sample_round_trips_including_big_ids_and_special_floats` |
| R9 | Scorer: detection, FP rate, TTD per hazard (ADR 12) | ✓ implemented | `score.rs:63` overlap+grace detection, derived-excluded FP, TTD = first flag − start |
| R10 | `plausibility-core` with no dependencies | ✓ implemented | `plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | Per-sample `observe` + `tick` staleness, no I/O | ✓ implemented | `filter.rs:353` `observe`, `:595` `tick` emits MISSING without a sample |
| R12 | Integer arithmetic; values only compared | ✓ implemented | `filter.rs` i64 ns, EWMA `>>3`; only float ops are max_step sub and summary sum |
| R13 | Seven hot-path checks | ✓ implemented | `filter.rs:503` judge(): missing/overflow/corrupt/order/too_rapid/infrequent/delayed |
| R14 | Confidence by saturating subtraction | ✓ implemented | `verdict.rs:70` `confidence_for` saturating_sub; test |
| R15 | Spike ladder budget/4x/16x + global budget | ✓ implemented | `filter.rs:199` `rung_for`, de-escalation ≤1 rung/window, global→TOO_RAPID |
| R16 | Dedup/summary exact counts + visible suppression | ✓ implemented | `filter.rs` Acc/sketch; `sketch.rs` bit-indexed buckets (no log); SUMMARISED+suppressed set |
| R17 | Sampling 1-in-N, next kept reports dropped count | ✓ implemented | `filter.rs:475` rung 3 + `DropAcc`; property test accounts every sample |
| R18 | Bounded state, fail-open UNCHECKED over cap | ✓ implemented | `filter.rs:378` cap → UNCHECKED + `over_cap` counter |
| R19 | Cold-path hazards UNCHECKED when no valid cold result | ✓ implemented | `filter.rs:434` `cold_valid_at` else UNCHECKED; `config.rs` cold_valid_until_ns |
| R20 | Versioned immutable table, atomic swap, version in verdict | ✓ implemented | `config.rs` `Table`/`TableBuilder`; `Filter::install_table` Arc swap; threshold_version stamped |
| R21 | Rust core passes golden corpus | ✓ implemented | `corpus.rs` verify vs `corpus/manifest.tsv`; test `golden_corpus_matches_its_manifest` (11 rows) |
| R22 | Latency benchmark for the hot path | ✓ implemented | `benches/observe.rs` mean/p50/p99/p99.9; `tests/no_alloc.rs` zero-alloc |
| R35 | README build/run/test; tests pass | ✓ implemented | `README.md` Build / Run the tests / Run the simulator / Benchmark; 61 tests green |
| R36 | Template cluster = one series via rep(s), ADR 20 | ✓ implemented | `config.rs:259` `rep_of` (smallest member); `filter.rs:367` lazy retire; out-of-u32 cluster = decode error (`stream/lib.rs` test) |

Out of scope for this stage (deferred by `prompts/stage-rust.md`, not evaluated as failures): **R23–R34** (Go port, OTel processor, FFI, viz, cold-path service, ruVector traits, CUSUM degradation, control contract/filter, model filter, Lean) and **R37–R43** (basic-sim crate, stuck-at, absent rules/drains, ADR 19 FP rules, gRPC cold path, k8s packaging, incident/viz amendments).

## Build & Test

Not re-run — per the evaluate-run skill, the stored mechanical scores stand in for re-running the toolchain.

```text
source: scores.json (inline gate during `retort run`)
test_coverage = 1.0   → build succeeded AND all tests executed and passed
defect_rate   = 1.0   → build+test succeeded
code_quality  = 0.833
maintainability = 0.548
idiomatic     = 0.0   (anomaly — see findings)
```

```text
static test inventory (grep):
  #[test]/#[tokio::test] = 61
  #[ignore] / disabled   = 0
  → 61 effective, 0 skipped
suites: core unit (verdict/flags/penalty/sketch/table/clusters), hot_path.rs behaviour,
        properties.rs (400 randomised streams), no_alloc.rs, stream codec round-trip,
        sim scenarios.rs (determinism + per-scenario expectation), corpus.rs (manifest).
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Rust, source only, excl tests/benches) | 3,541 |
| Lines of code (all `.rs` incl tests/benches) | 4,696 |
| Crates | 3 (`plausibility-core`, `plausibility-stream`, `plausibility-sim`) |
| Rust source files | 25 |
| Dependencies — core | 0 (ADR 10 satisfied) |
| Dependencies — sim/stream | serde, serde_json, toml, sha2 |
| Scenarios | 11 (10 hazards + clean) |
| Golden corpus scenarios | 11 (input/truth/expected + manifest) |
| Tests total / effective | 61 / 61 |
| Skip ratio | 0% |

## Findings

Top items by severity (full list in `findings.jsonl`):

1. [low] `filter.rs` is 784 lines; maintainability metric 0.55 — optional decomposition.
2. [info] Stored idiomatic score is 0.0 despite idiomatic Rust — likely a scorer artifact, not a code property.
3. [info] Milestones 3–4 (Go/FFI/cold-path/viz/control/model/Lean/k8s) deferred by the stage-rust prompt — not missing.

No critical, high, or medium findings. This run fully implements its in-scope spec with all tests passing.

## Reproduce

```bash
cd "experiments/adrianco/experiment-122-metaharness-develop-plausibility-muse/stages/rust/a2-claude-haiku-5-5-medium/runs/agent=claude-code_effort=medium_language=rust_model=claude-haiku-5-5_prompt=stage-rust_stack=none_tooling=ruvnet-brain/rep1"
cat scores.json                                   # stored build/test/quality scores (no re-run)
grep -rE '#\[test\]|#\[ignore\]' crates --include='*.rs' | wc -l   # test / skip inventory
cat corpus/manifest.tsv                           # golden corpus (11 scenarios)
# Optional live re-run (slow; one experiment at a time per CLAUDE.md):
#   cargo test --workspace
#   cargo run --release -p plausibility-sim -- scenarios
#   cargo run --release -p plausibility-sim -- corpus verify
#   cargo bench -p plausibility-core --bench observe
```
