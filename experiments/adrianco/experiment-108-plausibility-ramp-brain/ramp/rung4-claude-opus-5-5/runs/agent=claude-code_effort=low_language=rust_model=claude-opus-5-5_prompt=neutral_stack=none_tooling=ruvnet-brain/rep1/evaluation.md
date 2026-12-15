# Evaluation: rung4 claude-opus-5-5 (effort=low, prompt=neutral, tooling=ruvnet-brain) · rep 1

> **SECOND-OPINION re-evaluation.** A first evaluation scored
> `requirement_coverage=0.9714` and flagged R34 (Lean model) as not met. This pass
> re-checked that claim against the code and **confirms it** (see Requirements, R34).
> No other requirement was found to be over- or under-credited on spot-check.

## Summary

- **Factors:** language=rust, model=claude-opus-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none, tooling=ruvnet-brain
- **Status:** ok (REPAIR run; prior attempt failed, this attempt succeeded)
- **Requirements:** 34/35 implemented, 1 partial (R34), 0 missing
- **Tests:** build + all tests pass (`test_coverage=1.0` from `scores.json`); 1 skipped (Go Lean-table differential when `lean` absent)
- **Build:** pass — from stored `scores.json` (`test_coverage=1.0`, `defect_rate=0.9825`); not re-run per skill
- **Lint:** `code_quality=0.8333` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 2 items in `findings.jsonl` (0 critical, 1 high, 1 medium)

## Requirements

Scored against the pinned `REQUIREMENTS.json` (fixed denominator = 35).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout, round-trip | ✓ implemented | `plausibility-core` verdict encode/decode + reserved-bit rejection (summary/index.md) |
| R2 | Flag bits per hazard + UNCHECKED/SUMMARISED | ✓ implemented | SPEC.md flag assignment, shared Rust/Go |
| R3 | Written hot-path SPEC.md | ✓ implemented | `SPEC.md` (13 KB) covers checks/ladder/penalties/defaults |
| R4 | Deterministic sim, in-crate xoshiro256** | ✓ implemented | `plausibility-sim` SplitMix64→xoshiro256**, PQ ordered (time,seq) |
| R5 | Three-zone payment sim + observability | ✓ implemented | `plausibility-sim` components across zones a/b/c |
| R6 | TOML scenarios incl. ten single-hazard | ✓ implemented | `scenarios/` (17 entries) |
| R7 | Injectors + ground-truth JSONL | ✓ implemented | ten injectors, ground-truth log |
| R8 | JSONL input w/ ADR 4 encoding | ✓ implemented | NaN/Inf + big-id string handling |
| R9 | Scorer: detection/FP/TTD per hazard | ✓ implemented | `plausibility-sim` scorer |
| R10 | `plausibility-core` no dependencies | ✓ implemented | `crates/plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | `observe` + `tick`/staleness, no I/O | ✓ implemented | `observe`/`tick` entry points (summary/index.md) |
| R12 | Integer hot-path arithmetic | ✓ implemented | i64 ns, u32/u64 counts, pow2-shift EWMAs |
| R13 | Seven hot-path checks | ✓ implemented | hazards 1,3,4(bounds),5,6,7,8 flagged |
| R14 | Saturating-subtraction confidence | ✓ implemented | start 255, saturating penalties |
| R15 | Spike ladder pass/dedup/summarise/sample | ✓ implemented | windowed counts, immediate escalate / 1-rung de-escalate |
| R16 | Exact dedup/summary + suppression | ✓ implemented | runs + bucketed summary sketch, OR-ed flags |
| R17 | Sampling 1-in-N reports dropped | ✓ implemented | suppressed accounting |
| R18 | Bounded state, fail-open UNCHECKED | ✓ implemented | fixed series table, overflow→UNCHECKED + counter |
| R19 | Cold-path hazards UNCHECKED w/o table | ✓ implemented | property test over absent/expired table |
| R20 | Versioned, atomic-swap threshold table | ✓ implemented | atomic pointer swap, threshold_version stamped |
| R21 | Rust core passes golden corpus | ✓ implemented | `corpus/manifest.tsv` per-scenario hashes; `scripts/verify-corpus.sh` |
| R22 | Hot-path latency benchmark | ✓ implemented | `plausibility-sim bench` subcommand |
| R23 | Native Go port, no cgo | ✓ implemented | `go/core` observe/tick, no cgo |
| R24 | Go verdicts identical to Rust | ✓ implemented | `go/core/corpus_test.go` differential vs expected.jsonl |
| R25 | OTel Collector processor | ✓ implemented | `go/processor`, panic-safe UNCHECKED |
| R26 | C ABI `plausibility-ffi` batch | ✓ implemented | `pl_observe_batch`/`pl_tick`/`pl_flush`/`pl_apply_cold` |
| R27 | Viz SPA + Rust WS server | ✓ implemented | `viz/` TS SPA (SVG/canvas/WS), `plausibility-viz` server |
| R28 | Cold-path `plausibility-memory` | ✓ implemented | bounded ring intake, versioned table publish |
| R29 | ruVector pinned 36563ff, hazards 2/4/9 | ✓ implemented | `crates/plausibility-memory/Cargo.toml:15-16` rev `36563ffdc72bccdfcc7560093b5bf740e5bcc9fe` |
| R30 | Canaries + two-sided CUSUM → DEGRADATION | ✓ implemented | `plausibility-drift` |
| R31 | Control-contract JSON Schema | ✓ implemented | `schemas/control-contract.schema.json` |
| R32 | Control filter MCP proxy allow/hold/deny | ✓ implemented | `plausibility-control` gate-kernel mapping |
| R33 | Model filter expected-vs-observed + CUSUM | ✓ implemented | `plausibility-model` |
| R34 | Lean executable model of hot path → expected.jsonl | ~ **partial** | **see below** |
| R35 | README build/run/test; tests green | ✓ implemented | `README.md` + `test_coverage=1.0` |

### R34 — second-opinion verdict: first evaluator was CORRECT (partial, not fully met)

The requirement asks for "A Lean project [that] models observe/tick and is compiled
to an executable that produces expected.jsonl; any proofs … count as a bonus."

What exists (`spec/lean/Plausibility.lean`): an executable Lean 4 model of the **pure
decision functions only** — the confidence penalty fold (`confidence`), the rung ladder
(`rungTarget`/`escalate`/`deescalate`), and aggregate accounting — with real proofs
(`confidence_le_255`, `confidence_missing`, `rungTarget_mono`, `absorb_all`, …). Its
`def main` prints exactly two tables: `confidence f …` for all 4096 flag words and
`rung c b …`. Go tests against this output (`go/core/lean_test.go`).

What is missing versus the requirement's core:
- **No observe/tick/flush state machine in Lean.** `spec/lean/README.md:24-28` ("Open")
  states this explicitly and calls it "the main gap" against ADR 4.
- **Lean does not produce `expected.jsonl`.** The golden corpus's `expected.jsonl` is
  written by the **Rust** reference, not Lean
  (`crates/plausibility-sim/src/bin/plausibility-sim.rs:96,115,142`).

So the proofs bonus is present and the model is executable, but the central deliverable
(Lean generating the expected corpus via the full state machine) is absent. **Partial**
is the correct classification. The first evaluation's claim is confirmed with no
overstatement.

## Build & Test

Per `evaluate-run` the toolchain was **not** re-run; stored scores were read:

```text
scores.json: test_coverage=1.0  defect_rate=0.9825  code_quality=0.8333
             maintainability=0.3885  idiomatic=0.86  token_efficiency=0.1144
```

`test_coverage=1.0` ⇒ build succeeded and all tests executed and passed.

## Metrics

| Metric | Value |
|--------|-------|
| Source files (excl. target/pkg/out) | 105 |
| Rust files / LOC | 23 / 5117 |
| Go files / LOC | 9 / 1873 |
| Rust `#[test]` fns | 48 |
| Go `Test*` fns | 13 |
| Skipped tests | 1 (Go Lean-table differential; `lean` toolchain-gated) |
| Rust `#[ignore]` | 0 |

## Findings

Full list in `findings.jsonl`:

1. **[high]** R34 — Lean model covers only the decision tables, not observe/tick, and does not produce `expected.jsonl` (CONFIRMED).
2. **[medium]** `go/core/lean_test.go:16` skips the Go↔Lean differential when `lean` is absent.

## Reproduce

```bash
cd <run_dir>
cat scores.json                                   # stored build/test/lint scores
cat spec/lean/Plausibility.lean | grep -n 'def main'   # prints only confidence/rung tables
grep -n 'expected.jsonl' crates/plausibility-sim/src/bin/plausibility-sim.rs  # Rust writes it
grep -rn '36563ff' crates/plausibility-memory/Cargo.toml                       # R29 pin
```
