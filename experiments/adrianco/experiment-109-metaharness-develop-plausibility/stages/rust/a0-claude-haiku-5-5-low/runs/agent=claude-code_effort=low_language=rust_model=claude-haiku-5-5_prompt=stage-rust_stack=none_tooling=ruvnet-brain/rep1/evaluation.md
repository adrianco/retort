# Evaluation: rust / claude-haiku-5-5 / stage-rust (ruvnet-brain) · rep 1

**SECOND OPINION** — re-check of a prior evaluation that scored
`requirement_coverage = 0.6571` (23/35) with no specific requirement findings recorded.

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, effort=low, prompt=stage-rust, tooling=ruvnet-brain, stack=none
- **Status:** ok — stage 1 of 3; prompt scopes this run to milestones 1–2 only
- **Requirements:** 22/35 implemented, 1 partial (R5), 12 missing (R23–R34, deferred by the stage-rust prompt)
- **Requirement coverage:** 0.6286 (22/35) — slightly below the first pass's 0.6571
- **Tests:** 49 passed / 0 failed / 0 skipped (49 effective) — `test_coverage=1.0` in scores.json
- **Build:** pass (from scores.json `test_coverage=1.0`, `defect_rate=1.0`; not re-run)
- **Lint:** pass — `code_quality=0.8333` from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 14 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 1 low, 13 info)

## Second-opinion verdict on the first pass

The first pass was **substantially correct**. It did not invent missing
requirements: R23–R34 are genuinely absent from the tree (no `go/`, no
`plausibility-ffi`, no `viz/`, no cold-path/control/model crates, no `spec/lean`,
no `schemas/`) — and that absence is **by design**: `prompts/stage-rust.md`
restricts this session to milestones 1–2 and says "Do NOT start the Go port, the
FFI crate, the Lean model or anything in milestone 4." SPEC.md §14 records the
same deferral. The pinned `REQUIREMENTS.json` keeps the denominator at 35 for
cross-run comparability, so ~0.63 is the expected shape for stage 1.

**One correction:** the first pass counted R5 as implemented; on re-check it is
only **partial**. The simulator models three zones and correlated metrics with
load and noise, but the "observability path and controllers" (and logs/traces)
that R5 names are absent. That moves coverage from 23/35 to 22/35.

I verified every "present" requirement in source rather than trusting the first
pass — citations below.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `plausibility-core/src/verdict.rs` `Verdict::to_bytes/from_bytes`; tests `wire_size_is_16_bytes`, `round_trip` |
| R2 | One flag bit per hazard + UNCHECKED/SUMMARISED, written assignment | ✓ implemented | `verdict.rs` `mod flag` (bits 0–9,10,11); SPEC.md §4; same enum reused in `plausibility-sim/src/scenario.rs` `Hazard::bit` |
| R3 | Written hot-path spec (SPEC.md) | ✓ implemented | `SPEC.md` §3–§8 (checks, ladder, penalty table §5.3, defaults §13) |
| R4 | Deterministic sim, (time,seq) PQ, in-crate xoshiro256** | ✓ implemented | `plausibility-sim/src/rng.rs` (SplitMix64→xoshiro256**, not `rand`); `model.rs` `BinaryHeap<Reverse<(i64,u64,Ev)>>`; test `generation_is_deterministic_and_seed_sensitive` |
| R5 | Three-zone payment system w/ observability path + controllers | ~ partial | `model.rs` has 3 zones × 3 signals, triangle load + noise, but **no agent/gateway observability path, no controllers, no logs/traces** — only metrics emitted |
| R6 | TOML scenarios (seed/duration/load/injections), 10 hazards + clean | ✓ implemented | `scenarios/` has 11 files (10 hazards + `clean.toml`); test `ten_single_hazard_scenarios_cover_every_hazard_once` |
| R7 | Injector per hazard; ground truth as JSON Lines | ✓ implemented | `model.rs` `generate()` injectors for all 10 hazards; `corpus/*/ground_truth.jsonl`; `jsonio.rs` `injection_to_json` |
| R8 | JSONL input with ADR 4 encoding | ✓ implemented | `jsonio.rs` `f64_to/from_json` (NaN/+Inf/-Inf), `series_field` decimal-string ids |
| R9 | Scorer: detection, FP, TTD per ADR 12 | ✓ implemented | `score.rs`: grace `3*INTERVAL_NS`, derived excluded from FP, count=`1+suppressed`, TTD=first flag−start |
| R10 | `plausibility-core` with no deps | ✓ implemented | `plausibility-core/Cargo.toml` `[dependencies]` empty |
| R11 | Per-sample `observe` + `tick` staleness, no I/O | ✓ implemented | `engine.rs` `observe/tick/finish`; tick emits MISSING without a sample |
| R12 | Integer arithmetic; floats only for max_step & summary sum | ✓ implemented | `engine.rs`: i64 ns, u64 counts; float only in `(v-last).abs()` (max_step) and summary sum/min/max |
| R13 | Seven hot-path checks | ✓ implemented | `engine.rs` sets MISSING/OVERFLOW/CORRUPTED/OUT_OF_ORDER/TOO_RAPID/TOO_INFREQUENT/DELAYED; per-hazard tests in `tests/engine.rs` |
| R14 | Confidence = saturating subtraction of penalties | ✓ implemented | `verdict.rs` `confidence()`; test `confidence_is_saturating_subtraction` |
| R15 | Spike ladder windowed counts (budget/4x/16x/sample) | ✓ implemented | `table.rs` `rung_for`; `engine.rs` immediate escalation + `roll()` one-rung/window decay + global budget TOO_RAPID |
| R16 | Dedup/summary exact counts, suppression visible | ✓ implemented | `engine.rs` Run/Window, `sketch.rs`; flags OR-ed, SUMMARISED+suppressed set in `build()`; test `dedup_ors_flags_so_suppression_never_hides_a_hazard` |
| R17 | Keep 1 in sample_keep, report dropped count | ✓ implemented | `engine.rs` rung-3 keep/drop; test `sample_rung_keeps_one_in_k_and_reports_what_it_dropped`, `accounting_conserves_every_sample` |
| R18 | Bounded table, fail-open UNCHECKED on overflow | ✓ implemented | `engine.rs` `find_or_insert` cap → Pass+UNCHECKED + `unchecked_samples`; test `full_series_table_passes_new_series_unchecked_and_counts_them` |
| R19 | Cold hazards UNCHECKED when no valid cold result | ✓ implemented | `engine.rs` `build()` ORs UNCHECKED when `cold_valid_until_ns` absent/expired; test `cold_path_validity_clears_unchecked` |
| R20 | Versioned immutable table swapped atomically; version in verdicts | ✓ implemented | `table.rs` versioned immutable `Table`; `engine.install_table` whole-table swap; `build()` stamps `threshold_version`; test `installed_table_applies_from_that_point_with_its_version` (single-threaded, so literal pointer-swap is N/A) |
| R21 | Rust core passes golden corpus | ✓ implemented | `corpus.rs` build/verify + manifest; `corpus/` input+expected per scenario; test `every_scenario_meets_the_hot_path_targets` |
| R22 | Latency benchmark | ✓ implemented | `plausibility-core/benches/hot_path.rs` p50/p99 over 100k series |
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
| R35 | README build/run/test; tests green | ✓ implemented | `README.md` §Build/§Run/§Run the tests (`cargo test --workspace`); 49 tests green (`test_coverage=1.0`) |

## Build & Test

Not re-run — stored mechanical scores were read from `scores.json` (per the
evaluate-run skill: do not re-run the toolchain when scores exist):

```text
scores.json: test_coverage=1.0  defect_rate=1.0  code_quality=0.8333
             maintainability=0.6187  idiomatic=0.5  token_efficiency=0.0088
```

`test_coverage=1.0` ⇒ `cargo test --workspace` built and all tests passed.
Skip scan (`#[ignore]`) found **0** ignored/disabled tests across all `*.rs`.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Rust source, src/) | ~3035 |
| Lines of code (tests + bench) | ~1339 |
| Rust files | 20 |
| Dependencies (core / sim) | 0 runtime / 5 (serde, serde_json, toml, sha2, + path dep) |
| Tests total | 49 |
| Tests effective | 49 |
| Skip ratio | 0% |
| Build/test | pass (from scores.json) |

## Findings

Top items (full list in `findings.jsonl`); nothing at medium+ severity:

1. [low]  R5 — simulator lacks the observability path/controllers/logs-traces it names (partial).
2. [info] R23–R34 — milestones 3–4 absent **by design** (deferred by the stage-rust prompt).
3. [info] Stage-1 deliverables (milestones 1–2) complete and green: 49 tests, no skips.

## Reproduce

```bash
cd <run_dir>
cat scores.json                                   # stored mechanical scores (no re-run)
grep -rnE "#\[ignore\]" . --include="*.rs"         # skip scan → none
cat ../REQUIREMENTS.json                            # pinned 35-item checklist
cat prompts/../../prompts/stage-rust.md 2>/dev/null # (prompt scope: milestones 1-2)
# verification build (optional, not run here): cargo test --workspace
```
