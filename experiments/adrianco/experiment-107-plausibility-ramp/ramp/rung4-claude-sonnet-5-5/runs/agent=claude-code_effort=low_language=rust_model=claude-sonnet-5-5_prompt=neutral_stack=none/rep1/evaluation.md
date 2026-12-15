# Evaluation: rung4-claude-sonnet-5-5 · claude-code · effort=low · rust · neutral · rep 1

**SECOND OPINION** — a re-check of a prior evaluation that scored
`requirement_coverage = 0.8286` (29/35) and flagged R29, R33, R34 as not met.
This pass independently looked for each implementation in the code. **All three
first-evaluator claims are CONFIRMED** (genuinely not fully met); the 29/35
count is upheld.

## Summary

- **Factors:** language=rust, model=claude-sonnet-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok (repair task; whole-workspace `cargo test` green)
- **Requirements:** 29/35 implemented, 6 partial, 0 missing
- **Tests:** passing (test_coverage=1.0 from scores.json — build + all tests ran green); 58 Rust `#[test]`, 15 Go `Test*`; 1 conditional Go skip, 0 Rust `#[ignore]`
- **Build:** pass (not re-run — test_coverage=1.0 in scores.json)
- **Lint:** pass — code_quality=0.8333 (from scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 7 items in `findings.jsonl` (0 critical, 3 high, 3 medium, 1 low)

## Second-opinion verdict on the three disputed requirements

| ID | First evaluator said | Re-check verdict | Decisive evidence |
|----|----|----|----|
| R29 | Not met: no ruVector, no topology graph | **CONFIRMED not met** | `plausibility-cold/Cargo.toml:6` deps = plausibility-core only, no ruVector pinned at 36563ff; `plausibility-cold/src/lib.rs:3`; hazards 2/9 are `zeroed()`/`version_mismatch()` (lib.rs:74,79) over caller arrays; no Topology/Coherence/Absence/Clusterer traits, no graph |
| R33 | Not met: module not crate, 3 of 8 hazards | **CONFIRMED not met** | No `plausibility-model` crate (members: core/sim/cold/control/ffi/viz); filter at `plausibility-control/src/model.rs:7-14` has only Mismatch/Degradation/MissingInput; expected-vs-observed + CUSUM present (model.rs:56-84) but 5 of 8 hazards unmapped |
| R34 | Not met: no executable emitting expected.jsonl | **CONFIRMED not met** | `spec/lean/Plausibility.lean` (59 lines) proves encoding/confidence/ladder only; `main` (line 58-59) prints a diagnostic, not expected.jsonl; `spec/lean/README.md:8-9` lists both items as "Open" |

For each, the implementation was searched for before accepting it as absent. The
distinctive machinery each requirement asks for (ruVector pinned + topology
graph; a `plausibility-model` crate with all 8 hazards; a Lean observe/tick
state machine emitting the corpus) is genuinely absent. Partial credit is denied
because the requirement's defining feature — not merely a stub — is missing.
The agent itself lists all three honestly under `SPEC.md §8 "Deviations and open
items"`.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict layout | ✓ | `plausibility-core/src/lib.rs:55-80` encode/decode + round-trip tests |
| R2 | One flag bit per hazard + UNCHECKED/SUMMARISED | ✓ | `SPEC.md:15-31`; shared Rust/Go bits |
| R3 | Written hot-path SPEC.md | ✓ | `SPEC.md` §1–§6 |
| R4 | Deterministic DES, in-crate PRNG | ✓ | `plausibility-sim/src/rng.rs:1` SplitMix64→xoshiro256** |
| R5 | Three-zone payment sim | ✓ | `plausibility-sim/` components/zones |
| R6 | TOML scenarios incl. 10 single-hazard | ✓ | 12 `scenarios/*.toml` |
| R7 | Injectors + ground-truth JSONL | ✓ | `plausibility-sim/` injectors; corpus h01–h10 |
| R8 | JSONL input with ADR-4 encoding | ✓ | `go/core/jsonl.go`, sim emitters |
| R9 | Scorer: detection/FP/TTD | ✓ | `plausibility-sim/` scorer |
| R10 | `plausibility-core` no deps | ✓ | `plausibility-core/Cargo.toml` empty [dependencies] |
| R11 | observe + tick staleness | ✓ | `plausibility-core/src/lib.rs` observe/tick |
| R12 | Integer hot-path arithmetic | ✓ | i64 ns, pow-2 EWMA shifts |
| R13 | Seven hot checks | ✓ | `SPEC.md:56-72`; core + tests |
| R14 | Saturating-subtraction confidence | ✓ | `SPEC.md:38`; core |
| R15 | Spike ladder windowed counts | ✓ | `SPEC.md:76-88`; core |
| R16 | Dedup/summary exact + sketch | ~ partial | exact stats yes; no exponent/mantissa sketch (SPEC.md:105) |
| R17 | Sampling 1-in-keep + dropped count | ✓ | ladder rung-3 disposition |
| R18 | Bounded table + fail-open UNCHECKED | ✓ | `SPEC.md:49-54`; core |
| R19 | Cold hazards UNCHECKED when stale | ✓ | `plausibility-cold` test `expired_cold_results_are_unchecked_not_passed` |
| R20 | Versioned/immutable/atomic-swap thresholds | ~ partial | version stamped (lib.rs:371); no atomic swap (SPEC.md:106) |
| R21 | Rust passes golden corpus | ✓ | `corpus/manifest.tsv`, corpus tests |
| R22 | Hot-path latency benchmark | ✓ | bench in core |
| R23 | Native Go port, no cgo | ✓ | `go/core/core.go` |
| R24 | Go verdicts identical to Rust | ✓ | `scripts/diff.sh`, `go/cmd/plcmp` |
| R25 | OTel Collector processor | ✓ | `go/processor/processor.go` |
| R26 | `plausibility-ffi` C ABI batch | ✓ | 7 `extern "C"` in `plausibility-ffi/src/lib.rs` |
| R27 | Viz SPA + Rust WS server | ✓ | `viz/src/app.ts`, `plausibility-viz/src/main.rs` |
| R28 | `plausibility-memory` + bounded ring | ~ partial | no crate, no ring; set_cold only |
| R29 | ruVector traits + topology graph | ✗/partial | **confirmed not met** — see above |
| R30 | Canaries + two-sided CUSUM → DEGRADATION | ✓ | `plausibility-cold/src/lib.rs` Canary + Cusum, tests |
| R31 | Control contract JSON Schema | ✓ | `schemas/control-contract.schema.json` |
| R32 | Control filter MCP proxy allow/hold/deny | ✓ | `plausibility-control/src/filter.rs` |
| R33 | `plausibility-model`, 8 hazards | ~ partial | **confirmed not met** — see above |
| R34 | Lean executable emits expected.jsonl | ~ partial | **confirmed not met** — see above |
| R35 | README + green tests | ✓ | `README.md`; test_coverage=1.0 |

## Build & Test

Not re-run — scores read from `scores.json` per the evaluate-run skill:

```text
test_coverage = 1.0     # build + all tests ran green (whole workspace)
code_quality  = 0.8333
defect_rate   = 0.9677
idiomatic     = 0.82
```

Skip/disabled check: Rust `#[ignore]` = 0; Go `t.Skip` = 1 (`go/core/corpus_test.go:19`, a conditional corpus guard — corpus present so it does not fire).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (rs/go/ts/lean) | 4,982 |
| Files (no artifacts) | 149 |
| Workspace crates | 6 + Go module |
| Rust tests | 58 `#[test]` |
| Go tests | 15 `Test*` |
| Skips (effective-excluded) | 1 conditional |
| Requirement coverage | 29/35 = 0.8286 |

## Findings

Top items (full list in `findings.jsonl`):

1. [high] R29 — cold path has no ruVector dependency and no topology graph
2. [high] R34 — Lean model does not model observe/tick nor emit expected.jsonl
3. [high] R33 — model filter is a control-crate module mapping 3 of 8 ADR-15 hazards
4. [medium] R28 — no plausibility-memory service / bounded ring
5. [medium] R20 — threshold table not immutable / not atomically swapped
6. [medium] R16 — summary records lack the bucketed sketch
7. [low] test-skip-1 — Go corpus_test skips when corpus absent

## Reproduce

```bash
cd <run_dir>
cat scores.json                                   # stored build/test/lint scores
cat plausibility-cold/Cargo.toml                  # R29: no ruVector dep
sed -n '1,90p' plausibility-cold/src/lib.rs       # R29: cross-signal functions, no graph
sed -n '1,30p' plausibility-control/src/model.rs  # R33: 3 ModelFlag variants, module not crate
cat spec/lean/Plausibility.lean spec/lean/README.md  # R34: no observe/tick, no expected.jsonl
grep -c '^\(  "id"\)' REQUIREMENTS.json            # 35 pinned requirements
```
