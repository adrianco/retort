# Evaluation: rust · claude-opus-5-5 · effort=low · tooling=ruvnet-brain · rep 1

> **SECOND OPINION.** A first pass scored `requirement_coverage=0.6286` (22/35) and
> recorded no specific requirement findings. This re-check verified every requirement
> against the code. **Correction: coverage is 23/35 = 0.6571.** All of milestones 1–2
> (R1–R22) and the README (R35) are implemented with passing tests; the first pass
> under-counted by one. Milestones 3–4 (R23–R34) are genuinely absent, confirmed below.

## Summary

- **Factors:** language=rust, model=claude-opus-5-5, effort=low, prompt=stage-rust, stack=none, tooling=ruvnet-brain
- **Status:** ok — build + all tests pass (`test_coverage=1.0` from scores.json)
- **Requirements:** 23/35 implemented, 0 partial, 12 missing
- **Tests:** 33 `#[test]` functions, 0 skipped/ignored (`#[ignore]`=0) — all effective; all pass
- **Build:** pass — not re-run (`defect_rate=0.9747`, `test_coverage=1.0` from scores.json)
- **Lint:** pass — `code_quality=0.8333` from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 12 items in `findings.jsonl` (0 critical, 4 high, 8 medium)

## Scope delivered

The agent built **milestones 1 and 2 only** — the deterministic simulator + scorer
(`plausibility-sim`) and the dependency-free Rust reference hot path
(`plausibility-core`) — and said so in `README.md:15`. This is consistent with an
`effort=low` budget (run duration 396 s, `_judge/attempt-001.json`).

## Requirements (pinned checklist, `../REQUIREMENTS.json`, denominator = 35)

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `verdict.rs:133` to_bytes; test `roundtrip_and_layout` verdict.rs:172; reserved bits 12-15 rejected verdict.rs:190 |
| R2 | one flag bit per hazard + UNCHECKED + SUMMARISED | ✓ implemented | `verdict.rs:4-20`; same assignment used in sim via `flags::hazard` scenario.rs:41 |
| R3 | written hot-path spec (checks, ladder, penalties, defaults) | ✓ implemented | `SPEC.md` §2.3 confidence, §5 observe, §4.1 defaults, §10 recorded choices |
| R4 | deterministic DES, integer-ns, own PRNG | ✓ implemented | `rng.rs` SplitMix64→xoshiro256** (not rand); BinaryHeap keyed (t,qseq) sim.rs:216; test `simulator_is_deterministic_and_seed_sensitive` |
| R5 | three-zone payment system + observability + controllers | ✓ implemented | `sim.rs:50` api/fraud/payment × zones a/b/c + customer load, diurnal `load()` sim.rs:224, noise `rng.unit()` |
| R6 | TOML scenarios + ten single-hazard + clean | ✓ implemented | `scenarios/00-clean..10-degradation.toml` (11 files); Scenario fields seed/duration/base_rps/injections scenario.rs:80 |
| R7 | injector per hazard + JSONL ground truth | ✓ implemented | all ten `Hazard` arms sim.rs:285-318; `Truth::to_json` sim.rs:89 |
| R8 | JSONL hot-path input, ADR 4 encoding | ✓ implemented | `f64_json`/`f64_from` NaN/+Inf/-Inf jsonl.rs:11,23; ids as decimal strings, `get_u64` parses string ids jsonl.rs:42 |
| R9 | scorer: detection / FP / TTD per ADR 12 | ✓ implemented | `score.rs:109` grace = end+3×max interval, derived excluded from FP (filter `!t.derived` score.rs:111), weight=1+suppressed score.rs:97, ttd=first-start score.rs:129 |
| R10 | plausibility-core no dependencies | ✓ implemented | `crates/plausibility-core/Cargo.toml` empty `[dependencies]`; `#![forbid(unsafe_code)]` lib.rs:7 |
| R11 | observe + tick, no I/O | ✓ implemented | `filter.rs:487` observe→records via Sink, `tick` fires missing filter.rs:736 |
| R12 | integer arithmetic; floats only compared | ✓ implemented | i64 ns, u32/u64 counts; sketch from IEEE bits no log sketch.rs:27; floats only on max_step filter.rs:576 and summary sum |
| R13 | seven hot-path checks | ✓ implemented | missing(tick), overflow filter.rs:561, corrupted bounds filter.rs:565, OOO filter.rs:543, too-rapid filter.rs:613, infrequent filter.rs:586, delayed filter.rs:535; tests h1/h3/h4/h5/h6/h7/h8 |
| R14 | saturating integer confidence | ✓ implemented | `confidence()` verdict.rs:51 saturating_sub; test `confidence_saturates` |
| R15 | spike ladder budget/4×/16×/beyond + global | ✓ implemented | `target_rung` filter.rs:269; de-escalation ≤1 rung/window filter.rs:597; global budget→TOO_RAPID filter.rs:613; test `h6_burst_climbs_every_rung` |
| R16 | dedup/summary exact counts + suppression visible | ✓ implemented | `Agg`/`close_pending` filter.rs:448 SUMMARISED+suppressed+OR flags; bit-sketch sketch.rs; test `too_rapid_scenario_drives_every_ladder_rung` |
| R17 | sample 1/sample_keep, report dropped count | ✓ implemented | `Rung::Sample` branch filter.rs:675; property test accounting `property_accounting...` hot_path.rs:328 |
| R18 | bounded state, fail-open UNCHECKED + counter | ✓ implemented | fixed `max_series` filter.rs:285, over-cap→UNCHECKED filter.rs:510, over_cap_samples++; test `cap_fails_open_with_unchecked` |
| R19 | cold-path hazards UNCHECKED when no valid cold result | ✓ implemented | `cold_flags` ColdMode::Required past validity→UNCHECKED filter.rs:372; test `cold_required_and_expired_sets_unchecked` |
| R20 | versioned immutable table, version in verdicts | ✓ implemented | `ThresholdTable.version` table.rs:73, stamped each verdict filter.rs:395, `set_table` swap recomputes budgets filter.rs:310 (single-threaded; literal atomic-pointer swap not needed) |
| R21 | Rust core passes golden corpus | ✓ implemented | `corpus.rs` manifest.tsv + regenerate/verify; test `golden_corpus_verifies` compares field-by-field sim.rs:117 |
| R22 | latency benchmark | ✓ implemented | `benches/latency.rs` per-sample observe at 100k series, p50/p99 reported |
| R23 | Go port go/core (no cgo) | ✗ missing | no go/ dir; README.md:15 "Not yet built: the Go port" |
| R24 | Go≡Rust differential check | ✗ missing | no Go code to compare |
| R25 | OTel Collector processor (go/processor) | ✗ missing | no go/processor, no OTLP attrs |
| R26 | plausibility-ffi C ABI + batch | ✗ missing | not a workspace member; no extern "C"/cdylib |
| R27 | visualisation (viz/ + plausibility-viz) | ✗ missing | no viz/ dir |
| R28 | cold-path service plausibility-memory | ✗ missing | no crate |
| R29 | cold path over ruVector (hazards 2,4-cross,9) | ✗ missing | no traits, no ruVector dep |
| R30 | hazard 10 canaries + CUSUM | ✗ missing | DEGRADATION bit defined but never set |
| R31 | control-contract JSON Schema | ✗ missing | no schemas/ dir |
| R32 | control filter plausibility-control (MCP) | ✗ missing | no crate |
| R33 | model filter plausibility-model | ✗ missing | no crate |
| R34 | Lean 4 model (spec/lean) | ✗ missing | no spec/lean; corpus.rs:13 notes producer is rust-reference until Lean exists |
| R35 | README build/run/test + tests pass | ✓ implemented | `README.md` Build/Run/Tests sections; 33 tests pass (`test_coverage=1.0`) |

## Build & Test

Not re-run — stored scores used per the evaluate-run skill.

```text
scores.json: test_coverage=1.0 (build + all tests pass), defect_rate=0.9747,
code_quality=0.8333, maintainability=0.4349, idiomatic=0.0, token_efficiency=0.0253
```

33 `#[test]` functions across core (verdict, sketch, hot_path, no_alloc) and sim
(sim.rs, scenario.rs, rng.rs). Zero `#[ignore]`/disabled tests, so effective = 33.
The no-allocation test (`no_alloc.rs`) proves observe/tick/flush allocate nothing via
a counting global allocator; a 300-seed randomised property test checks the accounting
and soundness invariants.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Rust, crates/, incl. tests/benches) | ~3,389 |
| Source files (.rs) | 18 |
| Dependencies (sim: serde, serde_json, toml; core: 0) | 3 external |
| Tests total | 33 |
| Tests effective | 33 |
| Skip ratio | 0% |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] R23 — no native Go port of the hot path (go/core)
2. [high] R24 — no Rust/Go differential equivalence check
3. [high] R25 — no OpenTelemetry Collector processor wrapper
4. [high] R26 — no C ABI crate plausibility-ffi with batch calls
5. [medium] R27 — no visualisation (viz/ SPA + plausibility-viz server)

(R28–R34 also missing — see findings.jsonl.)

## Reproduce

```bash
cd <run_dir>
cat scores.json                                  # stored build/test/lint signals
cat ../REQUIREMENTS.json                          # pinned 35-item checklist
find . -type d -not -path '*/target/*'            # confirms only core+sim crates
grep -rnE "#\[ignore\]" . --include="*.rs" | wc -l   # 0 skipped tests
grep -rnE "#\[test\]" . --include="*.rs" | wc -l     # 33 tests
# per-requirement evidence: read SPEC.md and crates/plausibility-{core,sim}/src/*.rs
```
