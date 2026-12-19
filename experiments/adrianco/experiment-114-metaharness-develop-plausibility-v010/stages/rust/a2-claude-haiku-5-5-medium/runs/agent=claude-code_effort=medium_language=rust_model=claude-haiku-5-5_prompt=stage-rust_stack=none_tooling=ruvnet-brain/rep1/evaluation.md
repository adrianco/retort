# Evaluation: a2-claude-haiku-5-5-medium · rep 1 (SECOND OPINION)

> Re-check of a prior evaluation (opus-4.8, see `_judge/attempt-001.stdout.log`) that scored
> `requirement_coverage=0.5581`. This pass independently verified each in-scope requirement in the
> code and each deferred requirement's absence. **Conclusion: the first pass was correct** — all 24
> in-scope requirements are genuinely implemented (evidence below), the 19 deferred requirements are
> genuinely absent but deferred by the stage prompt (not defects), and the re-score is unchanged at
> **24/43 = 0.5581**.

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, effort=medium, tooling=ruvnet-brain, prompt=stage-rust (stage 1 of 3, REPAIR)
- **Status:** ok — clean completion of the Rust stage (milestones 1–2)
- **Requirements (full pinned checklist of 43):** 24 implemented, 1 partial (R36 Go-parity clause), 19 deferred-missing → `requirement_coverage = 24/43 = 0.5581`
- **In-scope requirements (R1–R22, R35, R36):** 24/24 implemented
- **Repair targets fixed:** R5 ✓ (payment topology), R16 ✓ (bucket sketch), R36 ✓ (Rust side + flood-cluster fixture)
- **Tests:** build + all pass (`test_coverage=1.0` from `scores.json`); 62 `#[test]` functions; **0 skipped / 0 `#[ignore]`** → 62 effective
- **Build:** pass — from `scores.json` (`defect_rate=0.9919`), not re-run (skill §2)
- **Lint/quality:** `code_quality=0.8333` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 21 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 0 low, 21 info)

## Scope note

`prompts/stage-rust.md` scopes this session to **milestones 1–2 only** (SPEC, deterministic
simulator, scenarios, ground truth, scorer, JSON Lines input, golden corpus, and the zero-dependency
Rust `plausibility-core` hot path) and **explicitly forbids** the Go port, FFI crate, Lean model and
all milestone-4 work. The 19 deferred requirements are therefore expected absences, not defects. The
pinned `REQUIREMENTS.json` (43 items) is the constant denominator for cross-run comparability, so a
perfect Rust stage necessarily scores ~24/43.

## Requirements

### In scope — verified implemented

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ | `core/src/verdict.rs:52-93` struct + `to_bytes`/`from_bytes`; round-trip in `sim/src/codec.rs:544` |
| R2 | Flags: 10 hazards + UNCHECKED + SUMMARISED | ✓ | `core/src/verdict.rs:7-20`; SPEC.md §2 |
| R3 | Written hot-path spec (checks/ladder/penalties/defaults) | ✓ | `SPEC.md` §1–8 |
| R4 | Deterministic sim, int-ns time, in-crate SplitMix64→xoshiro256** | ✓ | `sim/src/rng.rs:10-50` + determinism test `:57`; PQ `sim/src/generate.rs:124-157` |
| R5 | Three-zone payment topology + observability + controllers + logs/traces | ✓ **(repair)** | `sim/src/topology.rs:12-215` (4 components × zones a/b/c, otel-agent/gateway, autoscaler/ai-sre/operator); `sim/src/telemetry.rs` emits spans + logs |
| R6 | TOML scenarios: 10 single-hazard + clean | ✓ | `scenarios/` h01–h10 + clean (+ flood-cluster); `sim/src/scenario.rs` |
| R7 | 10 injectors + ground-truth JSONL | ✓ | `sim/src/generate.rs:69-98,329-382` (all 10 hazards); `encode_truth` `codec.rs:144` |
| R8 | JSON Lines input, ADR 4 encoding | ✓ | `sim/src/codec.rs:12-22` (NaN/+Inf/-Inf), `:175-183` string ids >2^53; test `:463` |
| R9 | Scorer: detection, FP, time-to-detect, ADR 12 rules | ✓ | `sim/src/score.rs:67-143` (grace=3×interval, derived excluded from FP, 1+suppressed weight) |
| R10 | `plausibility-core` zero deps | ✓ | `core/Cargo.toml` empty `[dependencies]` |
| R11 | `observe` + `tick`/staleness, no I/O | ✓ | `core/src/filter.rs:426` observe, `:421` tick, `:650` missing-update emit |
| R12 | Integer arithmetic for time/rates/windows/counts | ✓ | `filter.rs` i64 ns times, u64 counts, `div_euclid` windows; only float ops are max_step sub `:513` and summary sum `:756` |
| R13 | Seven hot-path checks | ✓ | `filter.rs:498-527` (order, bounds/corrupt, overflow, infrequent, delayed) + `:576` too-rapid + `:650` missing |
| R14 | Confidence = saturating subtraction of int penalties | ✓ | `verdict.rs:39-50` |
| R15 | Spike ladder windowed counts (budget/4×/16×/sample) | ✓ | `filter.rs:192-202` target + `:559-578` de-escalation ≤1 rung/window + global budget |
| R16 | Dedup/summary exact counts + bucketed sketch | ✓ **(repair)** | `core/src/sketch.rs` bit-keyed (top 16 bits, no log); `filter.rs:97-109,299-316` SUMMARISED+suppressed |
| R17 | Sampling 1-in-keep, dropped count reported | ✓ | `filter.rs:606-616` carry; `tests/accounting.rs` |
| R18 | Bounded state, fail-open UNCHECKED | ✓ | `filter.rs:438-466,718-728` slot cap → passthrough_overflow + UNCHECKED |
| R19 | Cold hazards UNCHECKED when no valid cold result | ✓ | `filter.rs:580-585` |
| R20 | Versioned immutable table, atomic swap, version in verdict | ✓ | `core/src/table.rs:71-176` immutable build; `filter.rs:388-400` install; version stamped `:233` |
| R21 | Rust core passes golden corpus | ✓ | `sim/src/corpus.rs:163-216` verify(); `corpus/manifest.tsv` SHA-256 rows |
| R22 | Latency benchmark | ✓ | `core/examples/bench.rs` (per-sample observe percentiles, 100k series) |
| R35 | README build/run/test + tests pass | ✓ | `README.md`; `test_coverage=1.0` |
| R36 | Template cluster = one series (rep = smallest id), Rust≡Go | ✓ (Rust) / ~ (Go) | `table.rs:120-127` rep; `filter.rs:431-436` lazy retire; `codec.rs:292` out-of-u32 error; `corpus/flood-cluster/` passes in Rust. Go parity deferred (see R36-go). |

### Deferred by stage prompt — verified absent, not defects

R23–R34 and R37–R43 (Go port, FFI, OTel processor, viz, cold path, ruVector, CUSUM, control
contract/filter, model filter, Lean, basic-sim, absent-rules/drains, cold FP rules, gRPC, k8s,
incident scenarios). Each confirmed absent (`crates/` has only `plausibility-core` and
`plausibility-sim`; no `go/`, `schemas/`, `k8s/`, `helm/`, `spec/lean`). All recorded as `info` in
`findings.jsonl` — expected absences under `prompts/stage-rust.md`.

## Build & Test

Scores read from `scores.json` (not re-run, per skill §2):

```text
test_coverage = 1.0     # build + all tests pass; tests executed
defect_rate   = 0.9919  # build+test succeeded
code_quality  = 0.8333
idiomatic     = 0.8
```

Skip detection: `grep -rE "#\[ignore\]|#\[cfg\(ignore\)\]" crates --include=*.rs` → **0**. 62 `#[test]`
functions, 62 effective (0 skipped).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of Rust (source, 2 crates) | ~5,523 (incl. tests/examples) |
| Crates | 2 (plausibility-core, plausibility-sim) |
| Scenarios | 12 (h01–h10, clean, flood-cluster) |
| Corpus rows | 12 (`corpus/manifest.tsv`) |
| Tests total / effective | 62 / 62 |
| Skip ratio | 0% |

## Findings

All 21 findings are severity `info` (deferred requirements + 1 documented SPEC §5.7 limitation + the
R36 Go-parity partial). There are **no** critical/high/medium/low findings. With `min_severity=high`
all are filtered, so `penalty_score = 1.0000`.

## Reproduce

```bash
cd <run_dir>
cat scores.json                                   # stored mechanical scores (not re-run)
grep -rE "#\[ignore\]|#\[cfg\(ignore\)\]" crates --include="*.rs" | wc -l   # 0
ls crates/                                         # only plausibility-core, plausibility-sim
# full build/test (optional, slow): cargo test --workspace
```
