# Evaluation: rust / claude-haiku-5-5 / stage-rust (ruvnet-brain) · rep 1

**SECOND OPINION** — re-check of a prior evaluation that scored
`requirement_coverage = 0.913` with no specific requirement findings recorded.

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, effort=medium, prompt=stage-rust, tooling=ruvnet-brain, stack=none
- **Status:** ok — stage 1 of 3; `prompts/stage-rust.md` scopes this run to milestones 1–2 only
- **Requirements:** 21/35 implemented, 2 partial (R5, R19), 12 missing (R23–R34, deferred by the stage-rust prompt)
- **Requirement coverage:** 0.6000 (21/35) — far below the first pass's 0.913
- **Tests:** 34 `#[test]` / 0 failed / 0 skipped (34 effective) — `test_coverage=1.0` in scores.json
- **Build:** pass (from scores.json `test_coverage=1.0`, `defect_rate=1.0`; not re-run)
- **Lint:** pass — `code_quality=0.8333` from scores.json
- **Architecture:** summary skill unavailable (not installed); module map in README.md §Layout
- **Findings:** 14 items in `findings.jsonl` (0 critical, 0 high, 1 medium, 1 low, 12 info)

## Second-opinion verdict on the first pass

**The first pass's 0.913 was substantially too high.** 0.913 × 35 ≈ 32 implemented,
which can only be reached by counting the 12 milestone-3/4 requirements (R23–R34)
as implemented — they are not, and cannot be: there is no `go/`, no
`plausibility-ffi`, no `viz/`, no cold-path/control/model crate, no `spec/lean`,
no `schemas/` in the tree, and that absence is **by design** (the stage-rust
prompt restricts this session to milestones 1–2). The first pass also recorded no
requirement findings at all, so it missed both partials.

On re-check against the actual source, coverage is **0.60 (21/35)**. This is one
requirement *below* the a0 sibling's 0.6286, and the one-requirement gap is
explained: **a0 implemented R19 (cold hazards → UNCHECKED); a2 explicitly deferred
it.** SPEC.md:379 states "The hot path does not set their bits, so they score 0
by design" — i.e. a2 silently *passes* cold hazards rather than marking them
UNCHECKED, which is the exact behaviour R19 forbids ("never passed"). I count R19
as **partial** here.

I verified every "present" requirement in source rather than trusting the first
pass — citations below.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `plausibility-core/src/verdict.rs:83-108` field order matches; tests `sketch_verdict.rs:57-63` (`len()==16`, `from_bytes` round-trip) |
| R2 | One flag bit per hazard + UNCHECKED/SUMMARISED, written assignment | ✓ implemented | `verdict.rs:11-29` (bits 0–9,10,11; reserved 12–15 masked); SPEC.md §3.1; same bits in `plausibility-sim/src/hazard.rs:55` `Hazard::bit` |
| R3 | Written hot-path spec (SPEC.md) | ✓ implemented | `SPEC.md` §3–§8 (checks, ladder, penalty table §3.3, defaults §14) |
| R4 | Deterministic sim, (time,seq) PQ, in-crate xoshiro256** | ✓ implemented | `plausibility-sim/src/rng.rs` (SplitMix64→xoshiro256**, not `rand`); `sim.rs:31-42` `BinaryHeap<Reverse<(i64,u64)>>`; test `rng.rs:52 same_seed_same_stream`, `scenarios.rs all_scenarios_parse_and_are_deterministic` |
| R5 | Three-zone payment system w/ observability path + controllers | ~ partial | `model.rs` 4 comps × 3 zones × 2 metrics, `load_factor` + noise, but **no agent/gateway observability path, no controllers, only metrics (no logs/traces)** |
| R6 | TOML scenarios (seed/duration/load/injections), 10 hazards + clean | ✓ implemented | `plausibility-sim/scenarios/` has 11 files (10 hazards + `clean.toml`); test `scenarios.rs:ten_hazard_scenarios_exist_with_one_injection_each` |
| R7 | Injector per hazard; ground truth as JSON Lines | ✓ implemented | `sim.rs:115-140` injectors for all 10 hazards; `plausibility-sim.rs:37-53` writes `truth.jsonl` (hazard, series, interval via `Truth`) |
| R8 | JSONL input with ADR 4 encoding | ✓ implemented | `jsonl.rs:19-50` `enc_f64` (NaN/+Inf/-Inf), `enc_u64` decimal-string >2^53; decoders accept both forms |
| R9 | Scorer: detection, FP, TTD per ADR 12 | ✓ implemented | `score.rs`: grace `3*PERIOD_NS` (`scenario.rs:130`), overlap on [start, end+grace], count by record `count`, TTD=first flag−start (`score.rs:66`), FP over inactive series |
| R10 | `plausibility-core` with no deps | ✓ implemented | `plausibility-core/Cargo.toml` `[dependencies]` empty |
| R11 | Per-sample `observe` + `tick` staleness, no I/O | ✓ implemented | `engine.rs:413 observe`, `:561 tick`; `advance` emits MISSING with no sample (`engine.rs:583-593`); output via `Sink` trait, no I/O |
| R12 | Integer arithmetic; floats only for max_step & summary sum | ✓ implemented | `engine.rs`: i64 ns, u64 counts, `div_euclid` windows; floats only in `(v-last).abs()` (`:290`) and summary sum/min/max (`absorb`); no EWMA used |
| R13 | Seven hot-path checks | ✓ implemented | `engine.rs` sets MISSING/OVERFLOW/CORRUPT/OUT_OF_ORDER/TOO_RAPID/INFREQUENT/DELAYED; `tests/hazards.rs` (12 tests); `hazard.rs:86` asserts 7 hot hazards |
| R14 | Confidence = saturating subtraction of penalties | ✓ implemented | `verdict.rs:56-64 confidence_for`; penalty table `verdict.rs:41-53` |
| R15 | Spike ladder windowed counts (budget/4x/16x/sample) | ✓ implemented | `engine.rs:169-183 target`; immediate escalation `:477`, ≤1-rung/window decay `:465-471`, global-budget TOO_RAPID `:439`; `tests/ladder.rs` (6 tests) |
| R16 | Dedup/summary exact counts, suppression visible | ✓ implemented | `engine.rs agg_record` sets SUMMARISED + suppressed, ORs flags (`absorb:632`); `sketch.rs` bit-derived buckets, no log (`key_of`) |
| R17 | Keep 1 in sample_keep, report dropped count | ✓ implemented | `engine.rs:531-555` rung-3 keep/accumulate; test `scenarios.rs:accounting_holds_for_every_scenario`, `properties.rs` |
| R18 | Bounded table, fail-open UNCHECKED on overflow | ✓ implemented | `engine.rs:395,420-424` cap → UNCHECKED + `stats.unchecked`; test `hazards.rs:149 series_table_full_passes_unchecked_and_counts` |
| R19 | Cold hazards UNCHECKED when no valid cold result | ~ partial | **cold hazards are silently passed, not UNCHECKED** — `SPEC.md:379` "score 0 by design"; no `cold_valid_until_ns` in `thresholds.rs`; UNCHECKED used only for table overflow. Deviates from R19 "never passed". a0 implemented this. |
| R20 | Versioned immutable table swapped atomically; version in verdicts | ✓ implemented | `thresholds.rs` immutable `ThresholdTable` + `version()`; `engine.set_table` whole-table replace; `verdict_for` stamps `threshold_version` (single-threaded, so literal atomic-pointer swap is N/A) |
| R21 | Rust core passes golden corpus | ✓ implemented | `corpus/manifest.tsv` (input+expected sha256 per scenario) + `scripts/verify-corpus.sh` regenerate-and-verify; `tests/scenarios.rs:hot_path_detects_each_hot_hazard_in_its_scenario` |
| R22 | Latency benchmark | ✓ implemented | `plausibility-core/benches/latency.rs` p50/p90/p99/p999 over 100k series |
| R23 | Go hot-path port, no cgo | ✗ missing | no `go/`; **out of scope** (stage-rust prompt) |
| R24 | Go/Rust differential identical verdicts | ✗ missing | depends on R23; out of scope |
| R25 | OTel Collector processor | ✗ missing | no `go/processor`; out of scope |
| R26 | C ABI crate `plausibility-ffi` | ✗ missing | not a workspace member; out of scope |
| R27 | Visualisation SPA + server | ✗ missing | no `viz/`; out of scope (milestone 4) |
| R28 | Cold-path `plausibility-memory` | ✗ missing | no crate; out of scope |
| R29 | ruVector cold path (hazards 2,4,9) | ✗ missing | no crate / no ruVector dep; out of scope |
| R30 | Hazard 10 canaries + CUSUM | ✗ missing | no CUSUM code; out of scope |
| R31 | Control-contract JSON Schema | ✗ missing | no `schemas/`; out of scope |
| R32 | Control filter MCP proxy | ✗ missing | no crate; out of scope |
| R33 | Model filter | ✗ missing | no crate; out of scope |
| R34 | Lean 4 executable model | ✗ missing | no `spec/lean`; out of scope |
| R35 | README build/run/test; tests green | ✓ implemented | `README.md` §Build/§Run the simulator/§Run the tests (`cargo test`)/§Latency/§Golden corpus; 34 tests green (`test_coverage=1.0`) |

## Build & Test

Not re-run — stored mechanical scores were read from `scores.json` (per the
evaluate-run skill: do not re-run the toolchain when scores exist):

```text
scores.json: test_coverage=1.0  defect_rate=1.0  code_quality=0.8333
             maintainability=0.6421  idiomatic=0.88  token_efficiency=0.0049
```

`test_coverage=1.0` ⇒ `cargo test` built and all tests passed.
Skip scan (`#[ignore]`) found **0** ignored/disabled tests across all `*.rs`.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Rust source, src/) | 2330 |
| Lines of code (tests + bench) | 928 |
| Rust files | 25 |
| Dependencies (core / sim) | 0 runtime / 3 (serde, serde_json, toml) + core path dep |
| Tests total | 34 |
| Tests effective | 34 |
| Skip ratio | 0% |
| Build/test | pass (from scores.json) |

## Findings

Top items (full list in `findings.jsonl`); nothing at high+ severity:

1. [medium] R19 — cold-path hazards silently passed, not marked UNCHECKED (partial; a0 implemented it).
2. [low]  R5 — simulator lacks the observability path/controllers/logs-traces it names (partial).
3. [info] R23–R34 — milestones 3–4 absent **by design** (deferred by the stage-rust prompt).
4. [info] Stage-1 deliverables (milestones 1–2) complete and green: 34 tests, no skips.

## Reproduce

```bash
cd <run_dir>
cat scores.json                                    # stored mechanical scores (no re-run)
grep -rnE "#\[ignore\]" . --include="*.rs"          # skip scan → none
cat ../../REQUIREMENTS.json                          # pinned 35-item checklist
cat ../../prompts/stage-rust.md                      # prompt scope: milestones 1-2
grep -n "score 0 by design" SPEC.md                  # R19 deferral
# verification build (optional, not run here): cargo test
```
