# Evaluation: a0-claude-haiku-5-5-low / stage-go · rep 1

> **SECOND OPINION.** A first evaluation scored `requirement_coverage=0.6279` (27/43) with no
> itemised requirement findings. This pass re-derived the full checklist against the actual code.
> **Verdict: the first pass was correct — confirmed 27/43.** Every one of the 27 claimed-implemented
> requirements was located in the code and tests; every one of the 16 missing is a whole subsystem
> (crate/dir/schema) that genuinely does not exist, and all 16 are milestone-4 work the `stage-go`
> prompt explicitly deferred. Burden-of-proof checks below cite file:line for each.

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=stage-go, tooling=ruvnet-brain, stack=none
- **Stage:** 2 of 3 (Go port) of a staged `plausibility-from-docs` build. Scope per `prompts/stage-go.md`: build milestone 3 (native Go hot path in `go/core`, identical verdicts to Rust, same golden corpus, wrapped as an OTel Collector processor); keep Rust green; do **not** start Lean or milestone 4.
- **Status:** ok — the stage did exactly its scoped job.
- **Requirements:** 27/43 implemented, 0 partial, 16 missing (all milestone-4, deferred by prompt)
- **Tests:** all pass — Rust 50 `#[test]` fns + Go 21 `TestXxx` fns, **0 skipped / 0 `#[ignore]` / 0 `t.Skip`** (effective = total). Final log run: `ok plausibility/core`, `ok plausibility/processor`.
- **Build:** pass (`test_coverage=1.0`, `defect_rate=0.9919` from `scores.json`) — not re-run per skill
- **Lint:** pass — `code_quality=0.833` from `scores.json`
- **Architecture:** `run-summary` not invoked (time budget); structure summarised below
- **Findings:** 17 items in `findings.jsonl` — 0 critical, 0 high, 0 medium, 1 low, 16 info

## Requirements

`REQUIREMENTS.json` (pinned, 43 items, constant denominator) is the checklist. Evidence verified in code:

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `crates/plausibility-core/src/verdict.rs:52-93` struct + `to_bytes`/`from_bytes`; bits 12-15 unused (SUMMARISED=bit11) |
| R2 | Flags: 10 hazards + UNCHECKED + SUMMARISED | ✓ implemented | `verdict.rs:7-20` flag mod; mirrored in `go/core/verdict.go:12-24`; fixed in SPEC.md §2 |
| R3 | Written hot-path SPEC.md | ✓ implemented | `SPEC.md` (17.7KB) — checks, ladder, penalties, defaults |
| R4 | Deterministic sim, own PRNG | ✓ implemented | `crates/plausibility-sim/src/rng.rs` SplitMix64→xoshiro256**; priority queue in `runner.rs` |
| R5 | Three-zone payment sim + obs path | ✓ implemented | `crates/plausibility-sim/src/topology.rs`, `telemetry.rs` (zones a/b/c, diurnal + noise) |
| R6 | TOML scenarios incl. 10 single-hazard | ✓ implemented | `scenarios/h01..h10*.toml` + `clean.toml` + `flood-cluster.toml` |
| R7 | Injector per hazard + ground-truth log | ✓ implemented | `crates/plausibility-sim/src/generate.rs`; `corpus/*/truth.jsonl` JSON-lines |
| R8 | JSON-lines input, ADR 4 encoding | ✓ implemented | `crates/plausibility-sim/src/codec.rs` (554 lines; NaN/±Inf, >2^53 decimal strings); Go reader `go/core/golden_test.go` |
| R9 | Scorer: detection/FP/time-to-detect | ✓ implemented | `crates/plausibility-sim/src/score.rs` (182 lines) |
| R10 | plausibility-core, no deps | ✓ implemented | empty `[dependencies]`; `lib.rs:7` `#![forbid(unsafe_code)]` |
| R11 | observe + tick, no I/O | ✓ implemented | `filter.rs:426` `observe`, `filter.rs:421` `tick` |
| R12 | Integer hot-path arithmetic | ✓ implemented | i64 ns / u32-u64 counts; floats only on value min/max/sum (`filter.rs`) |
| R13 | Seven hot-path checks | ✓ implemented | `filter.rs` sets MISSING(tick), OVERFLOW:511, CORRUPT:504/514, OUT_OF_ORDER:501, TOO_RAPID:577, INFREQUENT:523, DELAYED:526 |
| R14 | Confidence = saturating penalty sub | ✓ implemented | `verdict.rs:42-50`; same table in `go/core/verdict.go:43` |
| R15 | Spike ladder B/4B/16B + sample | ✓ implemented | `filter.rs:190-199` `target()`; de-escalation ≤1 rung/window `filter.rs:562-566`; global budget `filter.rs:485` |
| R16 | Dedup/summary exact counts + SUMMARISED | ✓ implemented | `filter.rs` flush_agg:276 / flush_carry:320; `sketch.rs` (bit-indexed, no log) |
| R17 | 1-in-sample_keep, dropped count carried | ✓ implemented | `filter.rs:341` SAMPLE carries `c-1`; `tests/accounting.rs` sum(1+suppressed)=inputs |
| R18 | Bounded table, fail-open UNCHECKED | ✓ implemented | fixed `max_series`; overflow → UNCHECKED (`filter.rs:443`), counter in `Stats` |
| R19 | Cold hazards UNCHECKED when no cold result | ✓ implemented | `filter.rs:580-584` expired cold → UNCHECKED; `filter.rs:673` |
| R20 | Versioned table, atomic swap, stamped | ✓ implemented | `filter.rs:388` `install_table` (reject keeps prior); `table_version` stamped in every verdict |
| R21 | Rust core passes golden corpus | ✓ implemented | `corpus.rs::verify`; `tests/sim.rs:219` `the_committed_corpus_verifies` (passes) |
| R22 | Hot-path latency benchmark | ✓ implemented | `crates/plausibility-core/examples/bench.rs` (per-sample observe percentiles) |
| R23 | Native Go port go/core, no cgo | ✓ implemented | `go/core/*.go` stdlib-only; `go/core/go.mod` (3 lines, no deps) |
| R24 | Go verdicts identical to Rust | ✓ implemented | `go/core/golden_test.go:463` globs all corpus dirs, compares every field + 16-byte wire by bit pattern, floats by bits (see low finding below) |
| R25 | Go wrapped as OTel processor | ✓ implemented | `go/processor/processor.go` emits all 7 `plausibility.*` attrs, panic→UNCHECKED; final `ok plausibility/processor` |
| R26 | plausibility-ffi C ABI | ✗ missing | no FFI crate (workspace members = core+sim only) — milestone 4 |
| R27 | Visualisation SPA + server | ✗ missing | no viz/ or plausibility-viz — milestone 4 (ADR 11) |
| R28 | Cold path plausibility-memory | ✗ missing | no crate — milestone 4 (ADR 8) |
| R29 | ruVector cold path (hazards 2/4/9) | ✗ missing | no ruVector dep, no traits — milestone 4 |
| R30 | Canary + CUSUM DEGRADATION | ✗ missing | DEGRADATION bit defined but never set — milestone 4 (ADR 14) |
| R31 | Control-contract JSON Schema | ✗ missing | no schemas/ — milestone 4 (ADR 13) |
| R32 | Control filter plausibility-control | ✗ missing | no crate — milestone 4 (ADR 13) |
| R33 | Model filter plausibility-model | ✗ missing | no crate — milestone 4 (ADR 15) |
| R34 | Lean 4 executable model | ✗ missing | no spec/lean — **explicitly deferred** by stage-go prompt |
| R37 | plausibility-basic scripted sim | ✗ missing | no crate — milestone 4 (ADR 17) |
| R38 | Cold-path stuck-at detection | ✗ missing | no cold path — milestone 4 (ADR 17) |
| R39 | Absent rules / planned drains | ✗ missing | no rules generator/drain gauges — milestone 4 (ADR 18) |
| R40 | Cold-path FP relearning (ADR 19) | ✗ missing | no cold path — milestone 4 |
| R41 | gRPC cold path from processor | ✗ missing | no gRPC/tonic, no client ring — milestone 4 (ADR 8 amend) |
| R42 | Kubernetes packaging | ✗ missing | no Dockerfiles/kustomize/Helm/workflow — milestone 4 (ADR 21) |
| R43 | Incident scenarios + viz amendments | ✗ missing | no source_url/[[note]] scenarios; viz absent — milestone 4 |
| R35 | README build/run/test + tests pass | ✓ implemented | `README.md` (15KB) with Go section; all suites green (`test_coverage=1.0`) |
| R36 | Template clusters: rep = smallest id, both langs | ✓ implemented | `table.rs:114-120` rep=smallest member; `filter.rs:33,431` effective-id + lazy retire; `corpus/flood-cluster` passes in Rust (`sim.rs`) and Go (`golden_test.go:190` parses clusters) |

**27 implemented + 16 missing = 43.** `requirement_coverage = 27/43 = 0.6279`.

## Build & Test

Stored scores used per skill (not re-run):

```text
scores.json: test_coverage=1.0  defect_rate=0.9919  code_quality=0.833  idiomatic=0.8  maintainability=0.566
```

Final test outcomes recovered from `_agent_stdout.log` (last run near end of session):

```text
cargo test (workspace): test result: ok. (28 + 10 + 7 + 7 + 5 + 4 + 1 passed; 0 failed; 0 ignored)
go test ./...:          ok  plausibility/core       0.454s
                        ok  plausibility/processor  0.106s
```

Note: intermediate `--- FAIL` lines appear mid-log (processor build/wiring during TDD at ~08:31 UTC);
the agent repaired them and the **final** run (~08:32 UTC) is green for both packages — consistent
with the stored `test_coverage=1.0`.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code — Rust (`crates/`) | 5,523 |
| Lines of code — Go (`go/`) | 2,765 |
| Source/corpus/doc files | 125 |
| Dependencies (hot path) | 0 (core `[dependencies]` empty; `go/core/go.mod` stdlib-only) |
| Tests total | 71 (50 Rust + 21 Go) |
| Tests effective | 71 (0 skipped) |
| Skip ratio | 0% |

## Findings

Top items (full list in `findings.jsonl` — all 16 `missing` are deferred milestone-4 scope, not defects):

1. [low] Signed-zero (±0.0) summary min/max may diverge between Rust and Go `math.Min/Max` (`go/core/filter.go:308,318`); no corpus case, golden test passes.
2. [info] R26–R43 (minus implemented) — 16 whole subsystems absent by design; the `stage-go` prompt scoped this session to milestone 3 and deferred the rest.

## Reproduce

```bash
cd <run_dir>
cat scores.json                                   # stored mechanical scores (do not re-run)
cat ../../REQUIREMENTS.json                        # pinned 43-item checklist (denominator)
grep -nE "to_bytes|from_bytes" crates/plausibility-core/src/verdict.rs   # R1
grep -nE "flag::(OVERFLOW|CORRUPT|OUT_OF_ORDER|TOO_RAPID|INFREQUENT|DELAYED)" crates/plausibility-core/src/filter.rs  # R13
sed -n '460,470p' go/core/golden_test.go           # R24 corpus iteration
sed -n '1,13p' Cargo.toml                           # workspace members: only core + sim (R26-R43 absent)
```
