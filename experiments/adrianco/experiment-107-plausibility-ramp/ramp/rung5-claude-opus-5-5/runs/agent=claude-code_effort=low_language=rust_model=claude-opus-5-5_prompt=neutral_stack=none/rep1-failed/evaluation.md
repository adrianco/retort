# Evaluation: rung5-claude-opus-5-5 · agent=claude-code effort=low language=rust model=claude-opus-5-5 prompt=neutral stack=none · rep 1

> **SECOND OPINION.** This re-checks a prior evaluation that scored
> `requirement_coverage=0.8857` and claimed **R29** and **R34** were not met.
> Both claims were re-verified against the code. **The first evaluator was
> correct on both** — but under-counted the rest: 33 of 35 requirements are
> implemented (not 31), so the honest coverage is **0.9429**.

## Summary

- **Factors:** language=rust, model=claude-opus-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok
- **Requirements:** 33/35 implemented, 2 partial (R29, R34), 0 missing
- **Tests:** ~75 passed / 0 failed / 1 conditional-skip (`test_coverage=1.0` from scores.json ⇒ build + all tests pass)
- **Build:** pass — from `scores.json` (`test_coverage=1.0`, `defect_rate=0.987`); not re-run per skill §2
- **Lint:** pass — `code_quality=0.833` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 2 medium, 1 low)

## Re-check of the two contested requirements

### R29 — Cold path uses ruVector behind small traits, pinned to 36563ff, detects hazards 2/4/9

**First evaluator: NOT met. Re-check: CONFIRMED partial — first evaluator correct.**

- The ruVector dependency is genuinely absent. `crates/plausibility-memory/Cargo.toml`
  `[dependencies]` lists only `plausibility-core`. A repo-wide grep for
  `ruvector`/`36563ff` finds hits only in `docs/` and in source *comments/doc-strings*
  (`lib.rs:1`, `state.rs:21`), never a `ruvector = { git=…, rev="36563ff" }` entry.
- `lib.rs:1-3` states outright: each ruVector role is "a trait here with a small
  dependency-free implementation; the ruVector crate can be substituted behind the
  trait." `SPEC.md:253` records that ruVector cannot be fetched in this build
  environment — so this half is an **environment-imposed** deviation, not a capability gap.
- The other half of R29 **is** fully implemented: traits `Topology` (`lib.rs:33`),
  `Coherence` (`lib.rs:68`), `Absence` (`lib.rs:83`), `Clusterer` (`cluster.rs`); and
  hazards 2/4/9 are detected — `ZEROED` zero-while-peers-active (`lib.rs:187`),
  `CORRUPTED` redundant-measure disagreement (`lib.rs:192`), `COORDINATION`
  majority-version mismatch (`lib.rs:199`).

Verdict: **partial** (counts as not-implemented for coverage). Architecture and detection
done; the literal pinned ruVector dependency is absent (and unfetchable here).

### R34 — Lean 4 executable model producing expected.jsonl

**First evaluator: NOT met. Re-check: CONFIRMED partial — first evaluator correct.**

- `spec/lean/Plausibility.lean` models flags/confidence (`:26`), the spike ladder
  `ladderTarget` (`:62`) and `escalate` (`:88`), and accounting `run`/`flush`
  (`:105-131`), and *proves* `confidence_le_255`, `missing_zero`, `hazard_lowers`,
  `target_le_3`/`target_monotone`/`under_budget_pass`, `rollover_*`, `escalate_ge_target`
  and `accounting`.
- But the requirement's core ask — "compiled to an executable that produces
  expected.jsonl" — is **not done**. `spec/lean/README.md:20-24` lists "Full executable
  model of SPEC.md §6–§9 … compiled to a native binary producing the corpus
  expected.jsonl" under **"Open (not yet proved)"**, and says the Rust reference produces
  `expected.jsonl` instead. The proofs the requirement calls "a bonus" are present; the
  executable is absent.

Verdict: **partial** (counts as not-implemented for coverage).

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `plausibility-core/src/lib.rs:99 to_bytes [u8;16]`, `:112 from_bytes`; roundtrip test `tests.rs:14` |
| R2 | One flag bit per hazard + UNCHECKED/SUMMARISED, written assignment | ✓ implemented | `core/src/lib.rs:9-18` flag consts; SPEC.md fixes bits; same in Go `processor.go` |
| R3 | Written hot-path SPEC.md | ✓ implemented | `SPEC.md` (16 sections, 16KB) — checks, ladder, penalties, defaults |
| R4 | Deterministic sim, integer-ns, in-crate PRNG | ✓ implemented | `sim/src/rng.rs:1` SplitMix64→xoshiro256** (no rand crate; no `rand` in any Cargo.toml); seed test `:40` |
| R5 | Three-zone payment sim with observability path | ✓ implemented | `sim/src/lib.rs`; scenarios model zones a/b/c; `summary/modules.md` |
| R6 | Scenario TOML files, 10 single-hazard + clean | ✓ implemented | `scenarios/single_01..10_*.toml` + `clean.toml` + 4 extra |
| R7 | Injector per hazard + ground-truth JSONL | ✓ implemented | 10 single-hazard scenarios; sim writes ground truth; `corpus/*/` |
| R8 | JSONL hot-path input, ADR 4 encoding | ✓ implemented | `plausibility-io/src/json.rs` (hand-rolled JSON, NaN/Inf, >2^53 as strings) |
| R9 | Scorer: detection/FP/time-to-detect per ADR 12 | ✓ implemented | `sim/src/score.rs` |
| R10 | `plausibility-core` no dependencies | ✓ implemented | `core/Cargo.toml` empty `[dependencies]`; golden test enforces it |
| R11 | `observe` + `tick` hot path, no I/O | ✓ implemented | `core/src/lib.rs` observe→Verdict; Go `core.go:583 Tick` |
| R12 | Integer arithmetic on hot path | ✓ implemented | i64 ns, u32/u64 counts, power-of-two EWMA shifts (`core/src/lib.rs`) |
| R13 | Seven hot-path checks | ✓ implemented | `core/src/lib.rs` + `tests.rs` (15 tests) cover hazards 1,3,4-bounds,5,6,7,8 |
| R14 | Confidence = saturating subtraction | ✓ implemented | `core/src/lib.rs`; matches Lean `confidence` model |
| R15 | Spike ladder windowed counts | ✓ implemented | `core/src/lib.rs`; Lean `ladderTarget` mirrors it |
| R16 | Dedup/summary exact counts, suppression visible | ✓ implemented | `core/src/lib.rs` run/summary records; accounting tested |
| R17 | Sampling keeps 1/N, reports dropped | ✓ implemented | `core/src/lib.rs`; accounting test (sum of 1+suppressed == inputs) |
| R18 | Bounded state, fail-open UNCHECKED over cap | ✓ implemented | fixed max_series table; UNCHECKED + counter (ADR 7) |
| R19 | Cold hazards UNCHECKED when no valid cold result | ✓ implemented | `memory/src/lib.rs` validity deadlines; UNCHECKED default |
| R20 | Versioned immutable threshold table, atomic swap | ✓ implemented | `core/src/lib.rs` atomic pointer; threshold_version in verdict |
| R21 | Rust core passes golden corpus | ✓ implemented | `sim/tests/golden.rs` (2 tests); `corpus/*/expected.jsonl` + MANIFEST; `test_coverage=1.0` |
| R22 | Hot-path latency benchmark | ✓ implemented | `core/benches/latency.rs` (`[[bench]] harness=false`) |
| R23 | Native Go port, no cgo | ✓ implemented | `go/core/core.go` observe/tick, no cgo |
| R24 | Go verdicts identical to Rust | ✓ implemented | `go/corpus/corpus_test.go:35 TestGoldenCorpus` reproduces every expected.jsonl |
| R25 | Go OTel Collector processor, OTLP attrs, panic→UNCHECKED | ✓ implemented | `go/processor/processor.go:24-32` plausibility.* attrs; `:7` recover→UNCHECKED |
| R26 | C ABI crate with batch calls | ✓ implemented | `ffi/src/lib.rs` extern "C" `plaus_*`; batch observe; `plausibility.h` |
| R27 | Viz: topology/timeline/scoreboard, Rust server | ✓ implemented | `viz/index.html` (no framework); `plausibility-viz` WebSocket/SSE + replay |
| R28 | `plausibility-memory` cold service, bounded ring, versioned tables | ✓ implemented | `memory/src/ring.rs` bounded ring (drop+count); `publish()` versioned tables |
| R29 | Cold path on ruVector pinned 36563ff, hazards 2/4/9 | ~ partial | traits + hazards 2/4/9 done (`lib.rs:187/192/199`); **no ruVector dep** (`Cargo.toml`, `lib.rs:1-3`, `SPEC.md:253`) |
| R30 | Hazard 10: canaries + two-sided CUSUM → DEGRADATION | ✓ implemented | `memory/src/drift.rs:1` two-sided CUSUM (hi/lo); canary checks `lib.rs:203-207` |
| R31 | Control contract JSON Schema, ADR 13 fields | ✓ implemented | `schemas/control-contract.schema.json` |
| R32 | `plausibility-control` MCP proxy allow/hold/deny | ✓ implemented | `control/src/lib.rs:29 Decision{Allow,Hold,Deny}`; `mcp.rs:24` gate→forward; `Gate` permit/defer/deny |
| R33 | `plausibility-model` expected vs observed + CUSUM | ✓ implemented | `model/src/lib.rs:101-108` expected vs observed; `:29` per-ctl CUSUM error |
| R34 | Lean executable producing expected.jsonl | ~ partial | proofs done (`Plausibility.lean`); **no executable emitting expected.jsonl** (`README.md:20-24` Open) |
| R35 | README build/run/test; tests pass | ✓ implemented | `README.md` (4.9KB); `test_coverage=1.0` ⇒ suites green |

## Build & Test

Not re-run (skill §2 — scores already computed). From `scores.json`:

```text
test_coverage   = 1.0    ⇒ build + all tests passed
defect_rate     = 0.987
code_quality    = 0.833
maintainability = 0.494
idiomatic       = 0.72
```

~62 Rust `#[test]` + ~13 Go `func Test*`. One conditional skip:
`go/corpus/corpus_test.go:68` (`t.Skip` when the differential corpus dir is absent —
`corpus/differential_small/` exists here, so it does not fire).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (rs/go/ts/lean/html, source) | ~7,404 |
| Files (excl. build artifacts, logs) | ~142 |
| Rust crates | 8 |
| Go packages | 4 |
| Tests total | ~75 |
| Tests effective | ~75 (1 conditional skip) |
| Skip ratio | ~1% |

## Findings

Top items (full list in `findings.jsonl`):

1. [medium] R29 — cold path isolates ruVector roles behind traits but does not depend on ruVector pinned at 36563ff (unfetchable in this environment)
2. [medium] R34 — Lean model proves hot-path properties but is not compiled to an executable producing expected.jsonl
3. [low] test-skip-1 — Go differential corpus test skips when the corpus dir is absent

## Reproduce

```bash
cd "<run_dir>"
cat scores.json                                   # build/test/lint signal (not re-run)
grep -rin "ruvector\|36563ff" --include="*.toml" crates/   # R29: no pinned dep
sed -n '20,24p' spec/lean/README.md                        # R34: executable listed Open
cat crates/plausibility-memory/Cargo.toml                  # R29: deps = plausibility-core only
```
