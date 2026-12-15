# Evaluation: agent=claude-code effort=low language=rust model=claude-sonnet-5-5 prompt=neutral stack=none tooling=ruvnet-brain · rep 1

> **Second opinion.** A first pass scored `requirement_coverage=0.9429` (33/35, R16 and R29 partial)
> but recorded no specific requirement findings in the archive. This re-check went to the code for
> each claimed gap and the previously-failing FEEDBACK items. **Conclusion: the first score is correct.**
> Nothing was wrongly marked missing (nothing was marked missing at all); R16 and R29 are genuine
> partials, confirmed below with file:line evidence. All five gaps the prior attempt's `FEEDBACK.md`
> listed are now present and tested.

## Summary

- **Factors:** language=rust, model=claude-sonnet-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none, tooling=ruvnet-brain
- **Status:** ok — REPAIR run; 7-crate Rust + 4-package Go workspace builds and all suites pass (`test_coverage=1.0` from scores.json)
- **Requirements:** 33/35 implemented, 2 partial (R16, R29), 0 missing
- **Tests:** 45 Rust `#[test]` + 11 Go `func Test*` pass / 0 failed / 0 disabled (`test_coverage=1.0`); one conditional corpus-absent guard in Go (not a disabled test)
- **Build:** pass (from `test_coverage=1.0`; not re-run per skill step 2)
- **Lint:** pass — `code_quality=0.8333` from scores.json
- **Architecture:** see `summary/index.md` (regenerated during the first pass; accurate)
- **Findings:** 3 items in `findings.jsonl` (0 critical, 0 high, 1 medium, 1 low, 1 info)

## Requirements

Pinned checklist from `REQUIREMENTS.json` (constant 35-item denominator).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `plausibility-core/src/lib.rs:63-96` to_bytes/from_bytes, 16 bytes, fields in order; HAZARD_MASK=0x03ff, bits 12-15 zero |
| R2 | One flag bit per hazard + UNCHECKED/SUMMARISED, written | ✓ implemented | `SPEC.md:12-23` bit table; `lib.rs:16-17` F_UNCHECKED=1<<10, F_SUMMARISED=1<<11; shared Rust/Go |
| R3 | Written hot-path SPEC (checks, ladder, penalties, defaults) | ✓ implemented | `SPEC.md:53-96` algorithm, `:26-29` penalties, `:47-51` defaults |
| R4 | Deterministic sim, integer-ns, own PRNG | ✓ implemented | `plausibility-sim/src/rng.rs` SplitMix64→xoshiro256** (+test); `sim.rs` BinaryHeap (time,seq) |
| R5 | Three-zone payment sim + observability + controllers | ✓ implemented | `sim.rs` zones a/b/c, api/fraud/payment, diurnal load + noise |
| R6 | TOML scenarios incl. ten single-hazard + clean | ✓ implemented | `scenarios/` 12 TOMLs incl. clean + one per hazard |
| R7 | Injector per hazard + ground-truth JSONL | ✓ implemented | `sim.rs` ten injectors; `corpus/*/ground_truth.jsonl` |
| R8 | JSONL input, ADR 4 encoding | ✓ implemented | `SPEC.md:36-40`; `sim/codec.rs`; NaN/±Inf + decimal string ids |
| R9 | Scorer: detection, FP, time-to-detect (ADR 12) | ✓ implemented | `sim/score.rs`; `SPEC.md:98-105` |
| R10 | `plausibility-core`, no deps | ✓ implemented | `plausibility-core/Cargo.toml` empty [dependencies] |
| R11 | `observe` + `tick`/staleness, no I/O | ✓ implemented | `lib.rs` observe→Verdict, tick emits missing |
| R12 | Integer arithmetic; values only compared | ✓ implemented | `lib.rs` i64 ns, u32/u64 counts, power-of-two shifts; floats only max_step + summary sum |
| R13 | Seven hot-path checks | ✓ implemented | `SPEC.md:62-71`; `lib.rs` + tests for hazards 1,3,4-bounds,5,6,7,8 |
| R14 | Confidence = saturating subtraction of penalties | ✓ implemented | `SPEC.md:26-29`; `lib.rs` 255 − Σpenalties saturating |
| R15 | Spike ladder windowed counts (budget/4x/16x/sample) | ✓ implemented | `SPEC.md:60-61`; `lib.rs` rung_for, de-escalate one rung/window, global_budget→TOO_RAPID |
| R16 | Dedup/summary exact + suppression visible | ~ partial | sum/min/max/last/SUMMARISED/suppressed/OR-ed flags present (`lib.rs:112-113,357,594-607`), **but bucketed sketch deferred** (`SPEC.md:80`) |
| R17 | Sampling 1-in-keep, dropped count reported | ✓ implemented | `lib.rs` keep_ctr + dropped record; accounting test |
| R18 | Bounded table, fail-open UNCHECKED + counter | ✓ implemented | `lib.rs:460,496` overflow → UNCHECKED, unchecked_overflow++ |
| R19 | Cold hazards UNCHECKED when no valid cold result | ✓ implemented | `SPEC.md:64`; `lib.rs` cold_required + cold_valid_until gating |
| R20 | Versioned immutable table, atomic swap, stamped | ✓ implemented | `lib.rs:752-761` poll_table; TableHandle AtomicPtr; threshold_version stamped |
| R21 | Rust core passes golden corpus | ✓ implemented | `corpus/` input+expected+ground_truth + `manifest.jsonl`; corpus test |
| R22 | Hot-path latency benchmark | ✓ implemented | bench in core; `go/core/bench_test.go` |
| R23 | Native Go port `go/core`, no cgo | ✓ implemented | `go/core/core.go` observe/tick/checks/ladder, pure Go |
| R24 | Go verdicts identical to Rust | ✓ implemented | `go/jsonl/corpus_test.go`; `scripts/differential.sh` (verify.sh: 500 streams, 0 differ) |
| R25 | Go wrapped as OTel processor, OTLP attrs, panic→UNCHECKED | ✓ implemented | `go/processor/processor.go:107-179`, `engine.go:17-20` plausibility.* attrs |
| R26 | `plausibility-ffi` C ABI with batch | ✓ implemented | `plausibility-ffi/src/lib.rs:41-90` pl_new/observe/observe_batch/tick/flush |
| R27 | Viz: topology/timeline/scoreboard + Rust server | ✓ implemented | `viz/src/app.ts` no-framework SPA; `plausibility-viz` WebSocket + static |
| R28 | `plausibility-memory` cold path + table publish | ✓ implemented | `plausibility-memory/src/lib.rs:177-205` Ring (drop+count), `:449-466` publish |
| R29 | ruVector behind traits, pinned, hazards 2/4/9 | ~ partial | `Topology` wraps ruvector_mincut@36563ff; **Coherence/Absence/Clusterer are dep-free stand-ins** (`lib.rs:88-127`). Hazards 2/4/9 detected (`:396-446`) |
| R30 | Hazard 10: canaries + two-sided CUSUM → DEGRADATION | ✓ implemented | `plausibility-memory/src/lib.rs:133-172` Cusum, `:304,362-443` canary + drift → F_DEGRADATION |
| R31 | Control-contract JSON Schema (ADR 13 fields) | ✓ implemented | `schemas/control-contract.schema.json` |
| R32 | `plausibility-control` MCP proxy allow/hold/deny + hazard flags | ✓ implemented | `plausibility-control/src/lib.rs:296-353` ten checks, mcp-gate permit/defer/deny→allow/hold/deny |
| R33 | `plausibility-model` expected-vs-observed + CUSUM | ✓ implemented | `plausibility-model/src/lib.rs` CUSUM on prediction error, eight model hazards |
| R34 | Lean 4 executable model → expected corpus | ✓ implemented | `spec/lean/Main.lean`, `Plausibility/Model.lean`; `scripts/lean-check.py` compares expected.jsonl |
| R35 | README build/run/test + tests pass | ✓ implemented | `README.md`; `test_coverage=1.0` |

## Build & Test

Not re-run — per `evaluate-run` skill step 2, stored mechanical scores stand in for the toolchain.

```text
scores.json (from retort run, inline gate)
test_coverage   = 1.0    => build + all tests passed
code_quality    = 0.8333 => lint/quality
defect_rate     = 0.8942
idiomatic       = 0.82
maintainability = 0.4587
```

Counts (grep, read-only): 45 Rust `#[test]` across `crates/`, 11 Go `func Test*` across `go/`. No `#[ignore]` in Rust. One Go `t.Skip` (`go/jsonl/corpus_test.go:16`) is a corpus-absent guard that does not fire — corpus is present.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code — Rust (`crates/`) | 3662 |
| Lines of code — Go (`go/`) | 1639 |
| Lines of code — TS + Lean | 254 |
| Files (no target/.git/node_modules/.swarm) | 141 |
| Cargo workspace crates | 7 |
| Go packages | 4 (core, jsonl, processor, cmd/corpus) |
| Rust tests | 45 |
| Go tests | 11 |
| Disabled/ignored tests | 0 (1 conditional corpus guard) |
| Scenarios | 12 TOML |
| Corpus scenarios | 12 (input+expected+ground_truth + manifest) |

## Findings

Full list in `findings.jsonl` (0 critical, 0 high):

1. [medium] R16 — summary records omit the ADR 5 bucketed quantile sketch (explicitly deferred in SPEC.md)
2. [low] R29 — only `Topology` wraps a real ruVector crate; Coherence/Absence/Clusterer are dep-free stand-ins (hazards 2/4/9 still detected)
3. [info] go/jsonl corpus test carries a corpus-absent skip guard (does not fire)

## Reproduce

```bash
cd "experiments/adrianco/experiment-108-plausibility-ramp-brain/ramp/rung3-claude-sonnet-5-5/runs/agent=claude-code_effort=low_language=rust_model=claude-sonnet-5-5_prompt=neutral_stack=none_tooling=ruvnet-brain/rep1"
cat scores.json                                   # stored mechanical scores (no re-run)
cat REQUIREMENTS.json                             # pinned 35-item checklist
grep -n "to_bytes\|from_bytes\|HAZARD_MASK" crates/plausibility-core/src/lib.rs   # R1
sed -n '80p' SPEC.md                              # R16 sketch deferral
sed -n '46,127p' crates/plausibility-memory/src/lib.rs   # R29 traits
# full build/test (optional, slow): scripts/verify.sh 500
```
