# Evaluation: agent=codex effort=low language=rust model=gpt-6.1-terra prompt=neutral stack=none · rep 1

> **SECOND OPINION.** This re-checks a prior evaluation that scored
> `requirement_coverage=0.3714` and claimed R5, R6, R8, R21, R22 were missing.
> I went and looked for each implementation in the code. **All five claims are
> CONFIRMED missing** — the first evaluator did not miss an existing
> implementation on any of them. See the per-claim verdicts below. My full
> re-score lands at **14/35 implemented (0.4000)**, one requirement above the
> first evaluation; the difference is elsewhere in the checklist (noted inline),
> not in the five contested items.

## Summary

- **Factors:** language=rust, agent=codex, model=gpt-6.1-terra, effort=low, prompt=neutral, stack=none
- **Status:** ok (build + tests pass) — but the spec is only ~40% implemented; this is milestone-1/2 partial work
- **Requirements:** 14/35 implemented, 4 partial, 17 missing (pinned list in `../../REQUIREMENTS.json`)
- **Tests:** 3 passed / 0 failed / 0 skipped (3 effective) — from `test_coverage=1.0`
- **Build:** pass — from `scores.json` `test_coverage=1.0` (build + tests ran green); not re-run
- **Lint:** pass — `code_quality=0.7222` from `scores.json`
- **Architecture:** `run-summary` skill not available in this environment; architecture summarised inline below
- **Findings:** 21 items in `findings.jsonl` (0 critical, 17 high, 4 medium)

## Second-opinion verdicts on the five contested claims

| ID | First evaluator said | My re-check | Verdict |
|----|----|----|----|
| R5 | no three-zone sim, no components/observability/controllers | `plausibility-sim/src/main.rs:55-66` emits 3 bare series `100.0+rng%10`; no zones, components, agent/gateway path, diurnal load, controllers | **CONFIRMED missing** |
| R6 | `scenarios/` empty, scenarios are CLI strings | `scenarios/` is empty; `main.rs:36-52` matches an `--scenario` string, no TOML loader | **CONFIRMED missing** |
| R8 | no JSONL reader with ADR-4 encoding | `rg` over `*.rs` finds no stdin/read_line/from_str/BufRead/serde; samples built in-process (`main.rs:81-88`); no NaN/±Inf string or >2^53 decimal-id handling | **CONFIRMED missing** |
| R21 | no golden corpus, no conformance test | `find` shows no `*.jsonl`/input/expected files (only the ADR doc); README says it is "not the ... golden-corpus generator" | **CONFIRMED missing** |
| R22 | no latency benchmark | no `benches/`, no `criterion`/`#[bench]`/`black_box` in any `*.rs`/`*.toml`; README says "has not been benchmarked" | **CONFIRMED missing** |

The burden of proof for a "missing" claim is on the claim; I searched for each
and found genuine absence, not an overlooked implementation.

## Requirements (full re-score, 35 pinned)

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR-2 layout | ✓ implemented | `plausibility-core/src/lib.rs:14-39` struct + `bytes()`, `#[repr(C)]`, size test `lib.rs:342` (encode-only; no decode round-trip) |
| R2 | one flag bit per hazard + UNCHECKED/SUMMARISED, written | ✓ implemented | `lib.rs:2-13`; assignment written in `SPEC.md` |
| R3 | written hot-path spec (checks/ladder/penalties/defaults) | ✓ implemented | `SPEC.md` covers all |
| R4 | deterministic DES over integer-ns with own PRNG | ✓ implemented | `main.rs:4-28` in-crate SplitMix64→xoshiro256**, `BinaryHeap` keyed by `(time_ns,id)` `main.rs:54-59`, reproducibility test `main.rs:130` |
| R5 | three-zone payment sim + observability + controllers | ✗ missing | `main.rs:55-66` — 3 bare series, no topology |
| R6 | TOML scenarios with ten single-hazard scenarios | ✗ missing | `scenarios/` empty; `main.rs:36-52` string match |
| R7 | injector per hazard + ground-truth log | ~ partial | `main.rs:89-102` injects hazards 1-8 + ground-truth line `main.rs:73`; 9/10 fall through |
| R8 | JSONL hot-path input reader, ADR-4 encoding | ✗ missing | no reader anywhere |
| R9 | scorer: detection/FP rate + time-to-detect per hazard | ~ partial | `main.rs:107-124` raw counts for one hazard per run, not rates |
| R10 | `plausibility-core` crate, no deps | ✓ implemented | `plausibility-core/Cargo.toml` has no `[dependencies]` |
| R11 | per-sample `observe` + `tick`/staleness, no I/O | ✓ implemented | `lib.rs:130` observe, `lib.rs:273` tick emits MISSING |
| R12 | integer arithmetic for time/rate/window/count | ✓ implemented | i64 ns, u64 counts; floats only on value compare/sum (`lib.rs:163-170,239`) |
| R13 | seven hot-path checks | ✓ implemented | CORRUPT/OVERFLOW/OUT_OF_ORDER/INFREQUENT/DELAYED/TOO_RAPID `lib.rs:163-219`, MISSING `lib.rs:280` |
| R14 | confidence by saturating integer subtraction | ✓ implemented | `lib.rs:40-42` |
| R15 | windowed spike ladder (budget/4x/16x/beyond) + global TOO_RAPID | ✓ implemented | `lib.rs:190-219`; de-escalation ≤1/window `lib.rs:197` |
| R16 | dedup/summary exact counts, suppression visible | ~ partial | `lib.rs:222-271` merges sum/min/max/suppressed + SUMMARISED; **no bucketed sketch** (README confirms) |
| R17 | sampling 1-in-N, next kept reports dropped | ✓ implemented | `lib.rs:248-269`; accounting test `main.rs`/`lib.rs:356-373` |
| R18 | bounded table, fail-open UNCHECKED + counted | ✓ implemented | `lib.rs:142-146` |
| R19 | cold hazards (2,4-cross,9,10) UNCHECKED without valid cold result | ✓ implemented | `lib.rs:185-189` |
| R20 | versioned immutable table, atomic swap, version in verdict | ~ partial | version stamped `lib.rs:323`; **no atomic swap** of immutable table |
| R21 | golden corpus + conformance test | ✗ missing | no corpus files |
| R22 | hot-path latency benchmark | ✗ missing | no benches/criterion |
| R23 | native Go port `go/core`, no cgo | ✗ missing | no `go/` dir |
| R24 | Go verdicts identical to Rust | ✗ missing | no Go impl |
| R25 | Go OTel Collector processor | ✗ missing | no `go/processor` |
| R26 | C ABI crate `plausibility-ffi`, batch calls | ✗ missing | no FFI crate (Verdict is `#[repr(C)]` only) |
| R27 | visualisation web view + `plausibility-viz` | ✗ missing | no `viz/`, no server |
| R28 | cold-path service `plausibility-memory` | ✗ missing | no crate |
| R29 | ruVector cold path (hazards 2,4,9), pinned commit | ✗ missing | no ruVector, no traits |
| R30 | hazard 10 canaries + CUSUM | ✗ missing | DEGRADATION only via static cold_flags |
| R31 | control-contract JSON Schema | ✗ missing | no `schemas/` |
| R32 | control filter `plausibility-control` (MCP proxy) | ✗ missing | no crate |
| R33 | model filter `plausibility-model` | ✗ missing | no crate |
| R34 | Lean 4 executable model under `spec/lean` | ✗ missing | no `spec/` |
| R35 | README build/run/test + tests pass | ✓ implemented | `README.md`; 3 tests pass (`test_coverage=1.0`) |

**Coverage = 14 implemented / 35 = 0.4000.** (Partials and missing both count as
not-fully-implemented, matching the pinned-list convention.)

## Build & Test

Not re-run — stored mechanical scores used per the skill:

```text
scores.json: test_coverage=1.0  code_quality=0.7222  defect_rate=0.9612
             maintainability=0.2835  idiomatic=0.72  token_efficiency=0.0499
```

`test_coverage=1.0` ⇒ `cargo build` + `cargo test` ran green. 3 `#[test]`
functions (`rng_reproducible`, `layout_and_checks`, `accounting_and_stale`); no
`#[ignore]`, 0 skipped.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 515 (core 378, sim 137) |
| Rust source files | 2 |
| External dependencies | 0 (core: none; sim: path dep on core only) |
| Tests total | 3 |
| Tests effective | 3 |
| Skip ratio | 0% |
| Build duration | not re-run (stored score used) |

## Architecture (inline — `run-summary` unavailable)

Two-crate Cargo workspace. `plausibility-core` is the dependency-free hot path:
a fixed-layout 16-byte `Verdict`, a `Config` of defaults, and a `Core` holding a
bounded `Vec<State>` (linear scan by series id) that exposes `observe`, `tick`
and `flush`, each taking an `emit` callback so the core allocates nothing per
sample. It implements the seven hot-path checks, the integer confidence penalty,
the windowed spike ladder with dedup/summary/sample rungs, fail-open UNCHECKED
on table overflow, and a staleness tick that emits MISSING once per episode.
`plausibility-sim` is a ~137-line driver: an in-crate xoshiro256** PRNG, a
`BinaryHeap` of pre-generated `(time_ns, id)` events for 3 series over 30
seconds, per-scenario single-hazard injection, and a crude scorer that prints
JSONL verdicts plus one summary line. Everything past milestone 2 (Go port, FFI,
viz, cold path, control/model filters, Lean model, golden corpus, benchmark) is
absent, as the README itself states.

## Findings

Top 5 by severity (full list in `findings.jsonl` — 17 high, 4 medium):

1. [high] R5 — no three-zone payment-system simulator (`main.rs:55-66`)
2. [high] R6 — scenarios are CLI strings, `scenarios/` empty (`main.rs:36-52`)
3. [high] R8 — no JSONL hot-path input reader with ADR-4 encoding
4. [high] R21 — no golden corpus or conformance test
5. [high] R22 — no hot-path latency benchmark

## Reproduce

```bash
cd "experiments/adrianco/experiment-107-plausibility-ramp/ramp/rung3-gpt-6.1-terra/runs/agent=codex_effort=low_language=rust_model=gpt-6.1-terra_prompt=neutral_stack=none/rep1"
cat scores.json                                             # stored build/test/lint scores
cat ../../REQUIREMENTS.json                                 # pinned 35-item checklist
rg -ni 'stdin|read_line|from_str|BufRead|serde' -g '*.rs' . # R8: no JSONL reader
find . -name benches -type d -not -path '*/target/*'        # R22: no benches
find . -not -path '*/target/*' -name '*.jsonl'              # R21: no corpus
ls scenarios/                                               # R6: empty
```
