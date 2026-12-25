# Evaluation: Muse-Glimmer-1.5-30B · stage-rust · q4cpp · ruvnet-brain · rep 1 (SECOND OPINION)

## Summary

- **Factors:** language=rust, agent=hermes-local, model=llamacpp/Muse-Glimmer-1.5-30B, effort=default, stack=q4cpp, prompt=stage-rust, tooling=ruvnet-brain
- **Status:** ok (succeeded; milestones 1-2 delivered, milestones 3-4 not attempted)
- **Requirements:** 21/43 implemented, 2 partial, 20 missing (pinned REQUIREMENTS.json, constant denominator 43)
- **Tests:** 39 tests, all pass / 0 failed / 0 skipped (39 effective) — `test_coverage=1.0` from scores.json
- **Build:** pass — `test_coverage=1.0` ⇒ build + all tests passed (not re-run)
- **Lint:** pass — `code_quality=0.8333` from scores.json
- **Architecture:** `run-summary` sub-skill not invoked (second-opinion re-eval); architecture summarised inline below
- **Findings:** 22 items in `findings.jsonl` (0 critical, 20 high, 2 medium)

## Second-opinion verdict on the flagged claim

The first evaluation scored `requirement_coverage=0.4884` and claimed **R6 was NOT met**
(scenarios hardcoded in Rust, no `scenarios/*.toml`). **This re-check UPHOLDS that claim —
the first evaluator was right.**

Evidence I verified directly:
- `crates/plausibility-sim/src/main.rs:65` — `pub const SCENARIOS: [&str; 11]` is a fixed
  string array of scenario names.
- `generate()` (`main.rs:209-337`) hardcodes every injection/load/duration by `match scenario`
  on those names; `truth_for()` (`main.rs:171-201`) hardcodes each hazard's series and interval.
- `find . -name '*.toml' -not -name Cargo.toml` → **none**; there is no `scenarios/` directory.
- `SPEC.md:197-226` itself documents the scenarios as a hardcoded table, not as TOML files.

R6's `how_to_verify` requires "a `scenarios/` directory holds TOML scenarios ... naming seed,
duration, load and injections." No such files exist. **R6 is genuinely missing.**

My independent full re-score landed at **21/43 = 0.4884**, matching the prior evaluation exactly.

## Requirements

Pinned checklist: `../../REQUIREMENTS.json` (43 requirements, R1–R43, constant denominator).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `plausibility-core/src/verdict.rs:106-159` + tests `layout`, `verdict_byte_layout_and_penalties` |
| R2 | One flag bit per hazard + UNCHECKED/SUMMARISED, written | ✓ implemented | `verdict.rs:11-22`; `SPEC.md:26-41` fixes each bit |
| R3 | Written hot-path spec (checks, ladder, penalties, defaults) | ✓ implemented | `SPEC.md` sections 1–6, defaults table :93-109 |
| R4 | Deterministic sim, integer-ns time, own PRNG (not rand) | ✓ implemented | `main.rs:11-54` SplitMix64→xoshiro256**; `determinism` test |
| R5 | Three-zone payment system, observability path, controllers | ~ partial | `main.rs:90-109` 8 series over zones a/b/c but no customer-load/observability-path/controllers; `SPEC.md:203` load is steady not diurnal |
| R6 | Scenarios are TOML files (scenarios/) incl. ten single-hazard | ✗ missing | hardcoded `main.rs:65` SCENARIOS array; no scenarios/ or non-Cargo *.toml |
| R7 | Injector per hazard; injections written to ground-truth log | ✓ implemented | `truth_for()` main.rs:171-201 (ten hazards), `truth.jsonl` per scenario |
| R8 | Hot-path input is JSON Lines with ADR 4 encoding | ✓ implemented | `record.rs` decimal-string series, NaN/±Inf strings, `round_trip_nan_and_big_series` (id 9007199254740993 > 2^53) |
| R9 | Scorer: detection rate, FP rate, time-to-detect per hazard | ✓ implemented | `score()` main.rs:~400-482 (grace 3×interval, 1+suppressed accounting) |
| R10 | plausibility-core has no dependencies | ✓ implemented | `crates/plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | Per-sample observe + tick/staleness, no I/O | ✓ implemented | `filter.rs:453 observe_into`, `:759 tick_into`, `missing_via_tick` test |
| R12 | Integer arithmetic; values only compared | ✓ implemented | `filter.rs` i64 ns, u32/u64 counts, EWMA `>> shift` (:561); floats only on max_step/summary sum |
| R13 | Seven hot-path checks | ✓ implemented | `filter.rs:508-558` CORRUPT/OVERFLOW/OUT_OF_ORDER/INFREQUENT/DELAYED + staleness MISSING + TOO_RAPID |
| R14 | Confidence = saturating subtraction of integer penalties | ✓ implemented | `verdict.rs:68-104` penalty/confidence_for_flags |
| R15 | Spike ladder windowed counts (budget/4×/16×/beyond) | ✓ implemented | `rung_for_count` filter.rs:112-123; escalate immediate, de-escalate one rung; global budget → TOO_RAPID |
| R16 | Dedup/summary exact counts, suppression visible | ✓ implemented | `flush_slot_pending` filter.rs:240-356; sketch from exponent/mantissa bits (`sketch_bucket` :124-141, no log) |
| R17 | Sampling keeps 1-in-N, next kept reports dropped | ✓ implemented | `filter.rs:709-739`; `sample_rung_suppressed_accounting` test |
| R18 | Bounded state + fail-open UNCHECKED beyond cap | ✓ implemented | `filter.rs:467-493` cap → UNCHECKED + counter; `cap_unchecked` test |
| R19 | Cold hazards UNCHECKED when no valid cold result | ✓ implemented | `cold_flags_for` filter.rs:227-239; `cold_flags_and_expiry` test |
| R20 | Threshold table versioned, immutable, swapped; version in verdict | ✓ implemented | `publish()` filter.rs:167-170 whole-table swap; `threshold_version` stamped in every record (single-threaded hot path; Arc atomic-pointer not needed at this stage) |
| R21 | Rust core passes golden corpus from the simulator | ✓ implemented | `do_verify` main.rs:566-626 regenerates, checks SHA-256 + counts, requires hot detections; `corpus/` + `manifest.json` committed |
| R22 | Latency benchmark for the hot path | ✓ implemented | `crates/plausibility-core/examples/latency.rs` |
| R23 | Native Go port (go/core), no cgo | ✗ missing | no go/ or *.go |
| R24 | Go verdicts identical to Rust | ✗ missing | no Go, no differential |
| R25 | Go wrapped as OTel Collector processor | ✗ missing | no go/processor |
| R26 | C ABI crate plausibility-ffi | ✗ missing | no plausibility-ffi crate |
| R27 | Visualisation (viz/ SPA + plausibility-viz) | ✗ missing | no viz/, no *.ts |
| R28 | Cold-path service plausibility-memory | ✗ missing | no plausibility-memory crate |
| R29 | ruVector cold path, hazards 2/4/9 | ✗ missing | no ruVector traits; cold flags static only |
| R30 | Hazard 10 canaries + CUSUM → DEGRADATION | ✗ missing | no CUSUM/canary code |
| R31 | Control-contract JSON Schema | ✗ missing | no schemas/ |
| R32 | Control filter plausibility-control (MCP proxy) | ✗ missing | no plausibility-control crate |
| R33 | Model filter plausibility-model | ✗ missing | no plausibility-model crate |
| R34 | Lean 4 executable model (spec/lean) | ✗ missing | no spec/ or *.lean |
| R35 | README build/run/test; tests exist and pass | ✓ implemented | `README.md` + `crates/*/README.md`; 39 tests green |
| R36 | Template clusters = one series; records carry effective id | ~ partial | `filter.rs:459` rep()+lazy retire + test, but records emit raw `sample.series` (:644) vs SPEC.md:192 effective id; no Rust/Go differential |
| R37 | plausibility-basic 14 scripted cases | ✗ missing | no plausibility-basic crate |
| R38 | Cold path flags stuck-at values | ✗ missing | cold path absent |
| R39 | Absent rules + planned drains | ✗ missing | no rules generator / drain gauges |
| R40 | Cold-path false-positive rules (ADR 19) | ✗ missing | cold path absent |
| R41 | Cold path over gRPC, fail-open | ✗ missing | no .proto / gRPC |
| R42 | Kubernetes packaging | ✗ missing | no Dockerfile/kustomize/Helm/workflow |
| R43 | Incident scenarios + viz amendments | ✗ missing | scenarios hardcoded; no viz |

## Build & Test

Not re-run (per skill: stored scores stand in for the toolchain).

```text
scores.json: test_coverage=1.0  code_quality=0.8333  defect_rate=0.9621
             maintainability=0.3581  idiomatic=0.8  token_efficiency=0.0505
```

- `test_coverage=1.0` ⇒ `cargo test` built and all 39 tests passed.
- 0 `#[ignore]` tests across the crates; no skipped/disabled tests.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Rust, source + tests) | 3,256 |
| Source files (crates+corpus+docs) | 72 |
| Crates | 2 (plausibility-core, plausibility-sim) |
| Dependencies (core) | 0 |
| Dependencies (sim) | serde_json, sha2 |
| Tests total / effective | 39 / 39 |
| Skip ratio | 0% |
| Corpus scenarios | 11 (clean + 10 hazards) |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] R6 — Scenarios hardcoded in Rust, no `scenarios/*.toml` (confirmed vs first eval)
2. [high] R23 — No native Go port of the hot path (milestone 3)
3. [high] R24 — No Rust/Go differential equivalence
4. [high] R28 — No cold-path service plausibility-memory
5. [high] R34 — No Lean 4 executable model

(20 high = unimplemented requirements R6, R23–R34, R37–R43; 2 medium = partials R5, R36.)

## Reproduce

```bash
cd <run_dir>
cat scores.json
sed -n '65,77p' crates/plausibility-sim/src/main.rs        # hardcoded SCENARIOS (R6)
find . -name '*.toml' -not -name Cargo.toml                # none → no TOML scenarios
find . \( -name '*.go' -o -name '*.lean' -o -name '*.ts' -o -name 'Dockerfile*' -o -name '*.proto' \)  # none → milestones 3-4 absent
grep -rcE '#\[test\]' crates --include='*.rs' | awk -F: '{s+=$2} END{print s}'   # 39
```
