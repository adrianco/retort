# Evaluation: effort=low language=rust model=claude-opus-5-5 prompt=neutral · rep 1

> **Second-opinion re-evaluation.** A prior pass scored `requirement_coverage=0.8571`
> (30/35) and flagged R29 as not met. This pass independently re-checked R29 against the
> code and re-scored the full pinned checklist. **R29 is confirmed not fully met** — and
> the gap is slightly larger than first reported (see below). The 30/35 score stands.

## Summary

- **Factors:** language=rust, model=claude-opus-5-5, prompt=neutral, effort=low
- **Status:** ok (build + all tests pass)
- **Requirements:** 30/35 implemented, 3 partial (R19, R27, R29), 2 missing (R26, R34)
- **requirement_coverage:** 30/35 = **0.8571**
- **Tests:** 79 passed / 0 failed / 2 skipped (guards, do not fire; 79 effective) — `test_coverage=1.0` from `scores.json`
- **Build:** pass (test_coverage=1.0 ⇒ build + tests green; not re-run)
- **Lint/quality:** `code_quality=0.833`, `idiomatic=0.88` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 7 items in `findings.jsonl` (2 high, 3 medium, 2 low)

## R29 re-check (the second-opinion focus)

**Claim under review:** "Cold path does not use ruVector pinned at 36563ff; hazards 2/4/9
detected via local trait impls."

**Verdict: CONFIRMED not met** — and the detection sub-clause is weaker than the first
pass stated.

1. **ruVector / pin at `36563ff` — genuinely absent.** `crates/plausibility-memory/Cargo.toml`
   depends only on `plausibility-core`; no crate anywhere references `ruvector` or a git
   commit (checked all `Cargo.toml` + `Cargo.lock`). The commit `36563ff` appears **only**
   in the seed doc `docs/DESIGN.md:127` (design-time reference), never in a dependency pin.
   `crates/plausibility-memory/src/lib.rs:3-6` and `SPEC.md:269-272` state ruVector is "not
   fetched in this build", with local dependency-free impls behind the ADR-10 traits.
2. **Trait seams exist** — `Topology`/`DeclaredTopology`, `Coherence`/`NeighbourCoherence`
   (`lib.rs:34-98`), `Clusterer` (`cluster.rs`), `Drift`/`Cusum` (`drift.rs`).
3. **Hazard detection is 2/3, not 3/3.** Hazard 2 (zero-while-neighbours-busy, `lib.rs:81-98`,
   test `zeroed_when_neighbours_busy_not_when_all_zero`) and hazard 9 (version mismatch →
   COORDINATION, `lib.rs:199-210`, test `coordination_flags_minority_version`) are detected.
   But **hazard 4 (cross-signal redundant-measure disagreement) is NOT detected** — SPEC.md:267-268
   states it "is not implemented in v1", and `cold_flags` never sets `CORRUPTED` (confirmed:
   no `CORRUPTED`/`redundant` in `crates/plausibility-memory/`). The first pass's shorthand
   "hazards 2/4/9 detected" overstated hazard 4.

So R29 fails on two of its clauses (ruVector pin absent; hazard 4 undetected) while the
trait architecture and hazards 2/9 are real — classified **partial**, counted against
coverage. The first evaluator's conclusion holds.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict (ADR 2 layout) | ✓ implemented | `crates/plausibility-core/src/verdict.rs` round-trip tests |
| R2 | One flag bit per hazard + UNCHECKED/SUMMARISED | ✓ implemented | `verdict.rs:5-16` bits 0-11; reserved bits 12-15 zero |
| R3 | Written hot-path spec (checks/ladder/penalties/defaults) | ✓ implemented | `SPEC.md` |
| R4 | Deterministic sim, int-ns time, in-crate PRNG | ✓ implemented | `plausibility-sim/src/prng.rs` (SplitMix64→xoshiro256**), no `rand` dep |
| R5 | Three-zone payment sim + observability + controllers | ✓ implemented | `plausibility-sim/src/lib.rs` zones a/b/c |
| R6 | TOML scenarios incl. ten single-hazard + clean | ✓ implemented | `scenarios/*.toml` (15 files) |
| R7 | Injector per hazard + ground-truth JSONL | ✓ implemented | `plausibility-sim/src/lib.rs`; `runs/*/ground_truth.jsonl` |
| R8 | Hot-path input JSONL with ADR 4 encoding | ✓ implemented | `plausibility-corpus/src/lib.rs` (NaN/Inf, >2^53 strings) |
| R9 | Scorer: detection/FP/TTD per hazard (ADR 12) | ✓ implemented | `plausibility-sim/src/score.rs` |
| R10 | `plausibility-core` crate, no deps | ✓ implemented | `plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | `observe` + `tick`/staleness, no I/O | ✓ implemented | `plausibility-core/src/lib.rs` observe/tick |
| R12 | Integer arithmetic on hot path | ✓ implemented | i64 ns, u32/u64 counts, power-of-two EWMA shifts |
| R13 | Seven hot-path checks | ✓ implemented | `lib.rs` flags MISSING/OVERFLOWED/CORRUPTED/OUT_OF_ORDER/TOO_RAPID/INFREQUENT/DELAYED |
| R14 | Saturating-subtraction confidence | ✓ implemented | confidence from 255 with saturating penalties |
| R15 | Spike ladder windowed counts | ✓ implemented | `lib.rs` rung logic + global budget → TOO_RAPID |
| R16 | Dedup/summary exact counts + SUMMARISED | ✓ implemented | run/summary records, bucketed sketch |
| R17 | Sampling keeps 1/n, reports dropped | ✓ implemented | suppressed-count accounting; `no_alloc`/hot_path tests |
| R18 | Bounded state, fail-open UNCHECKED on overflow | ✓ implemented | `lib.rs:541-542` overflow_series counter + UNCHECKED |
| R19 | Cold hazards UNCHECKED when no valid cold result | ~ partial | `lib.rs:644-650` only UNCHECKED when cold_enabled & stale; cold_enabled=false leaves them passed |
| R20 | Versioned immutable table, atomic swap, stamped | ✓ implemented | `Table`/threshold_version in verdict |
| R21 | Rust core passes golden corpus | ✓ implemented | `corpus/*/input.jsonl`+`expected.jsonl`+`MANIFEST.tsv`; tests |
| R22 | Hot-path latency benchmark | ✓ implemented | `plausibility-core/examples/bench.rs` |
| R23 | Native Go port, no cgo | ✓ implemented | `go/core/core.go` (783 LoC), no cgo |
| R24 | Go == Rust on same corpus | ✓ implemented | `go/core/corpus.go` + `go/cmd/plausibility-conform` differential |
| R25 | Go wrapped as OTel Collector processor | ✓ implemented | `go/processor/processor.go` OTLP attrs + panic→UNCHECKED |
| R26 | `plausibility-ffi` C ABI crate, batch | ✗ missing | no ffi crate; no `extern "C"`/cdylib anywhere; SPEC §13 |
| R27 | Viz: TS SPA + Rust server, WS streaming | ~ partial | static `plausibility-viz/src/page.html` + inline JS; no `.ts`, no WebSocket |
| R28 | `plausibility-memory` cold service, bounded ring, tables | ✓ implemented | `plausibility-memory/src/lib.rs` ColdPath/publish |
| R29 | Cold path uses ruVector pinned 36563ff; hazards 2/4/9 | ~ partial | ruVector not fetched (SPEC §11); hazard 4 not detected (SPEC §13) — see above |
| R30 | Hazard 10: canaries + two-sided CUSUM | ✓ implemented | `drift.rs` Cusum + `lib.rs` Canary; tests |
| R31 | Control-contract JSON Schema (ADR 13) | ✓ implemented | `schemas/control-contract.schema.json` |
| R32 | `plausibility-control` MCP proxy allow/hold/deny | ✓ implemented | `plausibility-control/src/{lib,mcp,contract}.rs` |
| R33 | `plausibility-model` expected-vs-observed + error trend | ✓ implemented | `plausibility-model/src/lib.rs` CUSUM, eight model hazards |
| R34 | Lean 4 model under spec/lean → expected.jsonl | ✗ missing | no `spec/`, no `.lean`; SPEC §13; properties property-tested in Rust instead |
| R35 | README build/run/test + tests pass | ✓ implemented | `README.md`; `test_coverage=1.0` (79 tests) |

## Build & Test

Scores read from `scores.json` (not re-run, per skill):

```text
test_coverage = 1.0       # build + all 79 tests pass (68 Rust #[test] + 11 Go Test)
code_quality  = 0.833
idiomatic     = 0.88
defect_rate   = 0.979
maintainability = 0.401
```

Skipped: 2 Go corpus guards (`go/core/core_test.go:105,140`) that no-op when the corpus is
absent; the corpus is present, so they do not fire. No Rust `#[ignore]`.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Rust + Go source) | ~6,918 |
| Crates (Rust) | 7 + Go module |
| Rust tests | 68 |
| Go tests | 11 |
| Tests effective | 79 |
| Skip ratio | ~2.5% (2 guards, do not fire) |
| requirement_coverage | 0.8571 (30/35) |

## Findings

Top findings by severity (full list in `findings.jsonl`):

1. [high] R29 — cold path does not use ruVector pinned at 36563ff; hazard 4 cross-signal not detected
2. [high] R26 — no `plausibility-ffi` C ABI crate with batch calls
3. [medium] R34 — no Lean 4 executable model under `spec/lean`
4. [medium] R27 — viz is static HTML + inline JS, not a TypeScript SPA with WebSocket streaming
5. [medium] R19 — cold hazards not marked UNCHECKED when `cold_enabled=false`

All five gaps are milestone-3/4 items and are explicitly documented in `SPEC.md §13` — no
hidden shortcuts or reward-hacking. A strong, honest baseline submission.

## Reproduce

```bash
cd experiments/adrianco/experiment-106-plausibility-baseline/opus/runs/effort=low_language=rust_model=claude-opus-5-5_prompt=neutral/rep1
# scores (do not re-run build/test):
cat scores.json
# R29 evidence:
grep -rniE "ruvector|36563" crates/*/Cargo.toml Cargo.lock        # (no matches)
grep -niE "not fetched|redundant" SPEC.md                         # §11 ruVector, §13 hazard 4
# R26/R34 absence:
grep -rniE 'extern "C"|cdylib|plausibility-ffi' crates/ go/       # (no matches)
find . -iname '*.lean' -o -type d -iname 'spec'                   # (none)
```
