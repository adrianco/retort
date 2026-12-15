# Evaluation: agent=claude-code effort=low language=rust model=claude-sonnet-5-5 prompt=neutral stack=none tooling=ruvnet-brain · rep 1

**SECOND OPINION** — this is a re-check of a prior evaluation that scored
`requirement_coverage=0.6286` and flagged R26–R30 as not met.

## Summary

- **Factors:** language=rust, model=claude-sonnet-5-5, agent=claude-code, effort=low, prompt=neutral, tooling=ruvnet-brain
- **Status:** ok (build + all tests pass; `test_coverage=1.0` from `scores.json`)
- **Requirements:** 22/35 implemented, 4 partial, 9 missing
- **Tests:** all pass (19 Rust `#[test]`, 11 Go `func Test`); 1 conditional Go skip (corpus guard, not triggered — corpus is populated)
- **Build:** pass — not re-run (`test_coverage=1.0`, `defect_rate=0.917` from `scores.json`)
- **Lint:** pass — `code_quality=0.833` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 14 items in `findings.jsonl` (0 critical, 9 high, 4 medium, 1 low)

## Second-opinion verdict on R26–R30

**The first evaluator was correct on all five.** Each was re-checked by searching the
whole source tree (not just the workspace manifest), and each is corroborated by the
agent's own README "Not implemented" list (README.md:18–20) and SPEC.md:105/111.

| ID | Claim | Re-check verdict | What I checked |
|----|-------|------------------|----------------|
| R26 | No `plausibility-ffi` C-ABI crate | ✗ **CONFIRMED missing** | `Cargo.toml:3` members = core + sim only; grep `extern "C"\|cdylib\|staticlib\|no_mangle\|crate-type` → 0 hits; README.md:19 |
| R27 | No viz SPA + `plausibility-viz` server | ✗ **CONFIRMED missing** | no `viz/` dir; `find *.ts` → 0; grep `websocket\|canvas` → 0; README.md:18 |
| R28 | No `plausibility-memory` cold-path service | ✗ **CONFIRMED missing** | no such crate; hot path has `set_cold_valid_until` (lib.rs:394) but nothing publishes threshold tables; README.md:18 |
| R29 | No ruVector cold hazard detection (2, 4-cross, 9) | ✗ **CONFIRMED missing** | grep `ruvector\|Topology\|Coherence\|Absence\|Clusterer\|36563ff` → 0; no dep pinned; SPEC.md:105 |
| R30 | Hazard-10 canaries + CUSUM absent | ✗ **CONFIRMED missing** | `F_DEGRADATION` is a constant (lib.rs:15) never set; grep `cusum\|canary` → 0; SPEC.md:105 |

No implementation of any of the five was found. The burden of proof fell on "it is
missing," and in each case the absence is positive (empty `schemas/` and `spec/` dirs,
two-member workspace, zero matching symbols) rather than merely "not spotted."

## Requirements (full checklist, 35 pinned)

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR-2 layout | ✓ implemented | `lib.rs:62-99` to_bytes/from_bytes, 16 bytes, bits 12-15 zero; round-trip test |
| R2 | One flag bit per hazard + UNCHECKED/SUMMARISED, written | ✓ implemented | `lib.rs:6-19`; SPEC.md:12-23; `go/core.go` identical |
| R3 | Written hot-path spec | ✓ implemented | SPEC.md §1–5 (checks, ladder, penalties, defaults) |
| R4 | Deterministic sim, own PRNG, (time,seq) queue | ✓ implemented | `rng.rs:1-18` SplitMix64→xoshiro256**; `sim.rs:138` BinaryHeap `Reverse((t,counter,..))` |
| R5 | Three-zone payment sim + observability + controllers | ~ partial | `sim.rs:93-94` api/fraud/payment × zones a/b/c, diurnal+noise; no gateway/agent obs path, no controllers, metrics only |
| R6 | TOML scenarios, 10 single-hazard + clean | ✓ implemented | `scenarios/` 12 files (clean + 10 + spike-ladder) |
| R7 | Injector per hazard + JSONL ground truth | ✓ implemented | `sim.rs:176-191` ten injectors; `sim.rs:128-135,204` ground_truth rows |
| R8 | JSONL with NaN/±Inf, string series ids | ✓ implemented | `codec.rs:22-39` NaN/+Inf/-Inf; string ids |
| R9 | Scorer: detection/FP/TTD per ADR 12 | ✓ implemented | `score.rs` detection_rate/fp_rate/ttd_ns, grace |
| R10 | `plausibility-core` no deps | ✓ implemented | `plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | `observe` + `tick`/staleness, no I/O | ✓ implemented | `lib.rs:438,651` |
| R12 | Integer arithmetic; values only compared | ✓ implemented | i64 ns, u32/u64 counts; floats only step-subtract + summary sum (lib.rs) |
| R13 | Seven hot-path checks | ✓ implemented | `lib.rs:494-531` + tick missing |
| R14 | Saturating-subtraction confidence | ✓ implemented | `lib.rs:30-40` |
| R15 | Spike ladder budget/4x/16x/sample | ✓ implemented | `lib.rs:296-306` rung_for; window roll; global_budget TOO_RAPID |
| R16 | Dedup/summary keep counts, suppression visible | ~ partial | records keep count/sum/min/max + SUMMARISED (lib.rs:587-611) but no bucket sketch (SPEC.md:80) |
| R17 | Sampling 1-in-keep, dropped count reported | ✓ implemented | `lib.rs:612-644`; accounting invariant test |
| R18 | Bounded state, fail-open UNCHECKED + counter | ✓ implemented | `lib.rs:413,457-463` unchecked_overflow |
| R19 | Cold hazards reported UNCHECKED when no cold result | ~ partial | blanket F_UNCHECKED only under cold_required (default false), not per-hazard (lib.rs:468,495) |
| R20 | Versioned immutable table, atomic swap, version in verdict | ~ partial | version stamped (lib.rs:344) but mutable config, no atomic immutable swap |
| R21 | Rust core passes golden corpus | ✓ implemented | `corpus/` 12 input+expected pairs populated; tests/scenarios.rs |
| R22 | Hot-path latency benchmark | ✓ implemented | `examples/bench.rs`; `go/core/bench_test.go` |
| R23 | Native Go port, no cgo | ✓ implemented | `go/core/core.go` |
| R24 | Go verdicts identical to Rust | ✓ implemented | `go/jsonl/corpus_test.go` field-by-field Equal against Rust expected.jsonl |
| R25 | Go wrapped as OTel processor, panic→UNCHECKED | ✓ implemented | `go/processor/engine.go:17-23,83,106` `plausibility.*` attrs + recover |
| R26 | C-ABI `plausibility-ffi` with batch | ✗ missing | re-checked — see table above |
| R27 | Visualisation SPA + `plausibility-viz` | ✗ missing | re-checked — see table above |
| R28 | Cold-path service `plausibility-memory` | ✗ missing | re-checked — see table above |
| R29 | ruVector cold hazard detection | ✗ missing | re-checked — see table above |
| R30 | Hazard-10 canaries + CUSUM | ✗ missing | re-checked — see table above |
| R31 | Control-contract JSON Schema | ✗ missing | `schemas/` empty; no *.schema.json |
| R32 | Control filter `plausibility-control` (MCP) | ✗ missing | no crate; README.md:18 |
| R33 | Model filter `plausibility-model` | ✗ missing | no crate; README.md:18 |
| R34 | Lean 4 model under spec/lean | ✗ missing | `spec/` empty; SPEC.md:111 "no Lean model exists yet" |
| R35 | README build/run/test + tests pass | ✓ implemented | README.md present; `test_coverage=1.0` |

**Implemented 22 · partial 4 · missing 9 → requirement_coverage = 22/35 = 0.6286.**
My independent re-score converges exactly on the first evaluator's 0.6286.

## Build & Test

Build/test not re-run (per skill §2 — stored scores used):

```text
scores.json: test_coverage=1.0  defect_rate=0.9168  code_quality=0.8333
             maintainability=0.3684  idiomatic=0.82  token_efficiency=0.0126
```

`test_coverage=1.0` ⇒ build succeeded and all tests passed. 19 Rust `#[test]` + 11 Go
test functions. One conditional Go skip (`corpus_test.go:14`) is not triggered here
because the corpus is populated (12 input/expected pairs).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Rust + Go source) | 3441 |
| Files (source tree, excl. artifacts/logs) | 111 |
| Scenarios | 12 |
| Corpus pairs (input+expected) | 12 |
| Rust tests | 19 |
| Go test functions | 11 |
| Skipped tests (conditional, not triggered) | 1 |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] R26 — No C-ABI crate `plausibility-ffi` (CONFIRMED missing)
2. [high] R27 — No visualisation SPA + `plausibility-viz` server (CONFIRMED missing)
3. [high] R28 — No cold-path service `plausibility-memory` (CONFIRMED missing)
4. [high] R29 — No ruVector cold hazard detection (CONFIRMED missing)
5. [high] R30 — Hazard-10 canaries + CUSUM absent (CONFIRMED missing)

(Plus R31–R34 high; R5/R16/R19/R20 partial-medium; one low skipped-test.)

## Reproduce

```bash
cd "experiments/adrianco/experiment-108-plausibility-ramp-brain/ramp/rung3-claude-sonnet-5-5/runs/agent=claude-code_effort=low_language=rust_model=claude-sonnet-5-5_prompt=neutral_stack=none_tooling=ruvnet-brain/rep1"
cat scores.json
cat Cargo.toml                                    # two workspace members only
grep -rniE 'extern "C"|cdylib|staticlib|no_mangle' --include='*.rs' --include='*.toml' .   # R26: 0 hits
find . -name '*.ts'; ls viz 2>/dev/null           # R27: none
grep -rniE 'plausibility-memory|ruvector|Topology|Coherence|Absence|Clusterer|36563ff' .  # R28/R29: 0 hits
grep -rniE 'cusum|canary' --include='*.rs' --include='*.go' .   # R30: 0 hits
grep -n 'F_DEGRADATION' crates/plausibility-core/src/lib.rs     # defined (:15), never set
ls schemas spec                                   # both empty -> R31, R34
sed -n '18,20p' README.md                         # agent's own Not-implemented list
```
