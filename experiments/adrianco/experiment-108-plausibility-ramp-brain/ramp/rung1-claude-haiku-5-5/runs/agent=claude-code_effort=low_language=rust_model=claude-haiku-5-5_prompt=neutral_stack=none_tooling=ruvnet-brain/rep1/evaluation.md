# Evaluation: agent=claude-code effort=low language=rust model=claude-haiku-5-5 prompt=neutral stack=none tooling=ruvnet-brain · rep 1

> **SECOND OPINION** — re-check of a prior evaluation that scored
> `requirement_coverage=0.8571` and flagged R27, R32, R33, R34 as not met.
> **Verdict: the first evaluator was correct on all four.** Each was looked for in
> the code (not just by directory name) and is genuinely absent. See per-claim
> evidence below. Re-scored coverage is unchanged at **30/35 = 0.8571**.

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none, tooling=ruvnet-brain
- **Status:** ok (repair task; build + tests pass, spec not fully implemented)
- **Requirements:** 30/35 implemented, 1 partial (R6), 4 missing (R27, R32, R33, R34)
- **Tests:** pass (test_coverage=1.0 from scores.json ⇒ build + all tests ran green); 42 Rust `#[test]` fns + 7 Go `TestXxx` fns; 0 real skips (one conditional corpus guard)
- **Build:** pass — derived from test_coverage=1.0 (not re-run per skill)
- **Lint:** pass — code_quality=0.8333 from scores.json
- **Architecture:** see `summary/index.md` / `summary/modules.md`
- **Findings:** 6 items in `findings.jsonl` (0 critical, 4 high, 1 medium, 1 low)

## Second-opinion re-check of the four contested claims

| ID | First eval said | Re-check verdict | Evidence |
|----|----|----|----|
| R27 | missing (no viz) | **CONFIRMED missing** | No `viz/`, no `plausibility-viz` crate, zero `*.ts`/`*.html`, no WebSocket/HTTP server (grep `websocket\|axum\|warp\|hyper\|<svg\|canvas` → only `observe`). README.md:89 "Not started". |
| R32 | missing (no control filter) | **CONFIRMED missing** | No `plausibility-control`; grep `mcp\|control-hazard\|allow.*hold.*deny\|mcp-gate` over `*.rs` empty. Only `schemas/control-contract.schema.json` (that's R31). README.md:95 "Not started". |
| R33 | missing (no model filter) | **CONFIRMED missing** | No `plausibility-model`; `expected_effects`/`controller` appear only in the R31 schema (`control-contract.schema.json:52`). The CUSUM in `plausibility-memory/src/drift.rs` is hazard-10 lag drift (R30), not model prediction-error. README.md:96 "Not started". |
| R34 | missing (no Lean model) | **CONFIRMED missing** | No `spec/` dir, no `*.lean`. SPEC.md:213 "not built yet"; README.md:90 "Not started"; README.md:100-101 expected corpus comes from the Rust core, so the oracle is not independent. |

The burden of proof was on "missing"; I searched for each by concept (not just by
directory name) across all `*.rs`/`*.go`/`*.ts`/`*.json` and found no implementation.
The project's own README "Status against the milestones" table independently
declares all four "Not started", matching the code.

## Requirements (full checklist, 35)

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict (ADR 2 layout) | ✓ | `plausibility-core/src/lib.rs` `Verdict`; `tests/properties.rs:93` reserved bits zero |
| R2 | flags: 10 hazards + UNCHECKED + SUMMARISED | ✓ | `plausibility-core/src/lib.rs:15` flag bits; shared with Go core |
| R3 | written hot-path spec (SPEC.md) | ✓ | SPEC.md (checks, ladder, penalties, defaults) |
| R4 | deterministic sim, in-crate PRNG | ✓ | `plausibility-sim/src/rng.rs` xoshiro256**/SplitMix64; `tests/corpus_determinism.rs` |
| R5 | three-zone payment sim + controllers | ✓ | `plausibility-sim/src/lib.rs` (components/zones, metrics) |
| R6 | scenarios are TOML files | ~ partial | scenarios in Rust `scenarios()`, not `scenarios/*.toml`; corpus/ has all 11 (README.md:106 departure) |
| R7 | injector per hazard + ground-truth log | ✓ | `plausibility-sim/src/lib.rs` injectors; `ground_truth_line` JSONL |
| R8 | JSONL input, ADR 4 encoding | ✓ | `plausibility-sim/src/lib.rs` `input_line` |
| R9 | scorer: detection/FP/TTD (ADR 12) | ✓ | `plausibility-sim/src/lib.rs` `score`/`scoreboard` |
| R10 | plausibility-core no deps | ✓ | `plausibility-core/Cargo.toml` empty [dependencies] |
| R11 | observe + tick, no I/O | ✓ | `Filter::observe`/`Filter::tick` |
| R12 | integer hot-path arithmetic | ✓ | i64 ns, u32/u64 counts, power-of-two EWMA shifts |
| R13 | seven hot-path checks | ✓ | `plausibility-core/src/lib.rs`; `tests/properties.rs` |
| R14 | confidence by saturating subtraction | ✓ | `confidence_for` starts 255, saturating |
| R15 | spike ladder windowed counts | ✓ | four-rung ladder in core |
| R16 | dedup/summary exact counts + SUMMARISED | ✓ | core records carry count/suppressed; flags OR-ed |
| R17 | sampling keeps 1-in-N + dropped count | ✓ | `tests/properties.rs` counts conserved |
| R18 | bounded series table, fail-open UNCHECKED | ✓ | fixed cap; `plz_unchecked_samples` counter |
| R19 | cold hazards UNCHECKED without valid result | ✓ | `plausibility-memory` COLD_MASK / cold_outcome |
| R20 | versioned table, atomic swap, stamped | ✓ | `plausibility-memory/src/table.rs`; threshold_version in verdict |
| R21 | passes golden corpus | ✓ | `corpus/<11 scenarios>`; `tests/corpus_determinism.rs` |
| R22 | hot-path latency benchmark | ✓ | `plausibility-core/examples/bench.rs` (p50 41ns/p99 125ns) |
| R23 | native Go port, no cgo | ✓ | `go/core/plausibility.go` |
| R24 | Go verdicts identical to Rust | ✓ | `go/core/conformance_test.go` TestGoldenCorpus |
| R25 | Go OTel Collector processor | ✓ | `go/processor/processor.go` emits `plausibility.*`, panic→UNCHECKED |
| R26 | C ABI ffi with batch | ✓ | `plausibility-ffi/src/lib.rs` `plz_observe_batch` |
| R27 | visualisation SPA + viz server | ✗ missing | see re-check table above |
| R28 | cold-path plausibility-memory | ✓ | `plausibility-memory/src/service.rs` ring + published tables |
| R29 | ruVector behind traits, pinned 36563ff | ✓ | `plausibility-memory/Cargo.toml` ruvector-graph rev 36563ff; `traits.rs` |
| R30 | hazard 10 canaries + CUSUM | ✓ | `plausibility-memory/src/drift.rs` Cusum; `service.rs:194` |
| R31 | control-contract JSON Schema | ✓ | `schemas/control-contract.schema.json` |
| R32 | control filter plausibility-control | ✗ missing | see re-check table above |
| R33 | model filter plausibility-model | ✗ missing | see re-check table above |
| R34 | Lean 4 model under spec/lean | ✗ missing | see re-check table above |
| R35 | README build/run/test; tests pass | ✓ | README.md; test_coverage=1.0 |

## Build & Test

Not re-run (per evaluate-run skill). Stored scores from `scores.json`:

```text
test_coverage   = 1.0     ⇒ build + all tests ran and passed
code_quality    = 0.8333  ⇒ lint/quality pass
defect_rate     = 0.9756  ⇒ build+test succeeded
maintainability = 0.4243
idiomatic       = 0.85
```

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (rs + go, source) | 4015 |
| Source/doc files (rs/go/json/md, no target) | 57 |
| Rust crates | 4 (core, sim, ffi, memory) |
| Go modules | 2 (core, processor) |
| Rust tests | 42 `#[test]` fns |
| Go tests | 7 `TestXxx` fns |
| Real skips | 0 (1 conditional corpus guard) |

## Findings

Top items by severity (full list in `findings.jsonl`):

1. [high] R27 — no visualisation (viz SPA + plausibility-viz WebSocket server)
2. [high] R32 — no control filter crate plausibility-control (MCP proxy)
3. [high] R33 — no model filter crate plausibility-model
4. [high] R34 — no Lean 4 executable model under spec/lean
5. [medium] R6 — scenarios are Rust code, not TOML files
6. [low] Go TestGoldenCorpus skips when corpus absent

## Reproduce

```bash
cd <run_dir>
cat Cargo.toml                                   # workspace members: core, sim, ffi, memory
find . -type d \( -name viz -o -name 'plausibility-control' -o -name 'plausibility-model' -o -name lean \) -not -path '*/target/*'
find . -name '*.lean' -o -name '*.ts' | grep -v target
grep -rniE "websocket|axum|warp|hyper|<svg|canvas" --include='*.rs' . | grep -v target
grep -rniE "mcp|control.?hazard|allow.*hold.*deny|mcp.?gate" --include='*.rs' . | grep -v target
grep -rniE "expected_effect|prediction|plausibility-model|plausibility-control" . | grep -v target
cat scores.json
```
