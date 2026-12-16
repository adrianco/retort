# Evaluation: a3-claude-sonnet-5-5-low (rust / ruvnet-brain) · rep 1  — SECOND OPINION

## Summary

- **Factors:** language=rust, model=claude-sonnet-5-5, effort=low, prompt=stage-rust, stack=none, tooling=ruvnet-brain
- **Status:** ok — strong pass (staged session, milestones 1–2 only)
- **Requirements (in-scope = R1–R22 + R35 = 23):** 21 implemented, 2 partial (R19, R20), 0 missing → **requirement_coverage = 21/23 = 0.913**
- **Out of scope (R23–R34 = 12):** Go port, FFI, viz, cold path, control/model filters, Lean — the `stage-rust` prompt explicitly forbids these. Excluded from the denominator; not defects.
- **Tests:** 38 pass / 0 fail / 0 skipped (0 `#[ignore]`) — `test_coverage=1.0` from `scores.json`
- **Build:** pass (implied by test_coverage=1.0; not re-run per skill)
- **Lint:** `code_quality=0.83` from `scores.json`
- **Other mechanical:** defect_rate=0.94, maintainability=0.59, idiomatic=0.78, token_efficiency=0.022
- **Architecture:** `run-summary` not invoked this session (evaluated by direct source reading)
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 2 info)

## Second-opinion verdict

The first evaluation scored `requirement_coverage=0.913` and flagged R19 and R20 as partial with
nothing missing. **This re-check CONFIRMS that result.** For each claim I looked at the code:

- Both "partial" items are genuinely partial, not secretly complete:
  - **R20** — `swap_table` really is a plain `std::mem::replace(&mut self.table, t)` at
    `plausibility-core/src/filter.rs:206-208`, not the ADR 8 atomic-pointer swap. But
    `threshold_version` *is* stamped into every verdict and the table is versioned/immutable
    and swapped whole (`table.rs:53-96`). README documents the gap. → partial is the fair call.
  - **R19** — the cold-hazard branch at `filter.rs:391-398` is gated on `self.table.cold_enabled`,
    which defaults to `false` (`table.rs:77`), so cold hazards are left unmarked rather than
    UNCHECKED in stage 1. The correct UNCHECKED branch exists for when cold is enabled. → partial.
- Nothing scored `implemented` is a stub, and no in-scope requirement the first pass credited is
  actually missing. Spot-verified R1, R2/R3 (SPEC.md), R4 (in-crate SplitMix64+xoshiro256**, no
  `rand`), R10 (empty `[dependencies]`), R11–R18 (hot path), R21 (corpus manifest + test), R22
  (bench), R35 (README + 38 passing tests).

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `verdict.rs:37-88`; test `core.rs:verdict_layout_is_16_bytes_little_endian` |
| R2 | One bit per hazard + UNCHECKED/SUMMARISED, written | ✓ implemented | `verdict.rs:7-22`; `SPEC.md §2`; test `flag_bits_are_distinct_and_reserved_bits_stay_zero` |
| R3 | Written hot-path spec (checks, ladder, penalties, defaults) | ✓ implemented | `SPEC.md §1-§11` |
| R4 | Deterministic DES, in-crate SplitMix64+xoshiro256** PRNG | ✓ implemented | `plausibility-sim/src/prng.rs:1-63` (no `rand`); tests `prng_is_deterministic_and_seed_sensitive`, `generation_is_byte_identical...` |
| R5 | Three-zone payment model + observability + controllers | ✓ implemented | `SPEC.md §10`; `gen.rs`; test `input_stream_...covers_the_model_system` |
| R6 | TOML scenarios incl. ten single-hazard + clean | ✓ implemented | `scenarios/h01..h10`, `h11-spike-ladder`, `h12-clean` |
| R7 | Injector per hazard + ground-truth JSONL | ✓ implemented | `gen.rs:96-229` match on hazard 1–10; ground_truth.jsonl emitted |
| R8 | JSONL input with ADR 4 encoding (NaN/Inf, big-id strings) | ✓ implemented | `jsonl.rs`; test `jsonl_special_floats_roundtrip_by_bit_pattern` |
| R9 | Scorer: detection, FP, time-to-detect per hazard (ADR 12) | ✓ implemented | `score.rs`; tests `scorer_applies_grace_derived_exclusions_and_weights`, `time_to_detect_is_reported...` |
| R10 | `plausibility-core` has no dependencies | ✓ implemented | `plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | `observe` + `tick`/staleness, no I/O | ✓ implemented | `filter.rs:245,456`; test `missing_by_tick_and_not_reflagged...` |
| R12 | Integer time/count arithmetic; floats only compared | ✓ implemented | `SPEC.md §1`; `filter.rs` (only `v-prev` and summary `sum`) |
| R13 | Seven hot-path checks | ✓ implemented | `filter.rs:333-398`; tests `overflow_checks`, `corruption_nan_...`, `out_of_order_...`, `delayed_and_infrequent`, `too_rapid_...`, `missing_...` |
| R14 | Confidence = saturating penalty subtraction | ✓ implemented | `verdict.rs:52-62`; test `confidence_is_saturating_penalty_subtraction` |
| R15 | Spike ladder windowed, budget/4x/16x, 1 rung/window | ✓ implemented | `filter.rs:165-177,314-331,482-495`; test `ladder_escalates_immediately_and_deescalates_one_rung_per_window` |
| R16 | Dedup/summary exact counts + visible suppression + sketch | ✓ implemented | `filter.rs:575-679`, `sketch.rs`; tests `dedup_collapses...`, `summary_has_exact_count_sum_min_max_and_sketch` |
| R17 | Sampling 1-in-keep, dropped count reported | ✓ implemented | `filter.rs:426-449`; test `properties.rs:accounting_every_sample_is_represented_exactly_once` |
| R18 | Bounded state, fail-open UNCHECKED over cap | ✓ implemented | `filter.rs:264-294`; test `series_cap_passes_unchecked_and_counts` |
| R19 | Cold hazards reported UNCHECKED when no valid cold result | ~ partial | `filter.rs:391-398` gated on `cold_enabled` (default false → unmarked); branch exists when enabled |
| R20 | Versioned, immutable, atomically-swapped threshold table | ~ partial | version stamped + immutable + whole-swap (`table.rs`), but `swap_table` is `&mut` replace (`filter.rs:206-208`), not atomic pointer |
| R21 | Rust core passes golden corpus | ✓ implemented | `corpus/manifest.tsv`; test `golden_corpus_matches_manifest` |
| R22 | Hot-path latency benchmark | ✓ implemented | `plausibility-core/benches/latency.rs` |
| R23–R34 | Go port, FFI, OTel, viz, cold path, control/model, Lean | — out of scope | `prompts/stage-rust.md` forbids milestone 3/4 work this session |
| R35 | README build/run/test + tests pass | ✓ implemented | `README.md`; 38 tests pass (`test_coverage=1.0`) |

## Build & Test

Not re-run (per evaluate-run step 2). Scores read from `scores.json`:

```text
test_coverage = 1.0   → build + all 38 tests pass, 0 skipped / 0 #[ignore]
code_quality  = 0.83
defect_rate   = 0.94
idiomatic     = 0.78
```

Skip/ignore scan: `grep -rE '#\[ignore\]|#\[cfg\(ignore\)\]' --include='*.rs'` → 0 hits.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Rust src + Cargo.toml) | 2795 |
| Source files (crates) | plausibility-core (8 .rs) + plausibility-sim (9 .rs) |
| Dependencies (core) | 0 |
| Dependencies (sim) | serde_json, sha2 |
| Scenarios | 12 (ten hazards + spike-ladder + clean) |
| Tests total / effective | 38 / 38 |
| Skip ratio | 0% |

## Findings

Full list in `findings.jsonl`:

1. [low] R20 — threshold-table swap is `&mut` replace, not ADR 8 atomic pointer (honestly documented)
2. [low] R19 — cold hazards unmarked (not UNCHECKED) under stage-1 `cold_enabled=false` (documented)
3. [info] R23–R34 out of scope for this staged session — not defects
4. [info] run-summary architecture skill not invoked

## Reproduce

```bash
cd <run_dir>
cat scores.json                        # mechanical scores (do not re-run toolchain)
cat ../../REQUIREMENTS.json            # pinned 35-item checklist (in-scope = R1-R22,R35)
cat prompts/stage-rust.md              # staged scope: milestones 1-2 only
grep -rE '#\[ignore\]' --include='*.rs' . | wc -l   # 0
sed -n '206,208p' plausibility-core/src/filter.rs   # R20: &mut swap_table
sed -n '391,398p' plausibility-core/src/filter.rs   # R19: cold_enabled gate
```
