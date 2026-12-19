# Evaluation: a1-claude-haiku-5-5-low / stage-lean · rep 1

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=stage-lean, tooling=ruvnet-brain
- **Status:** ok — build + all tests pass (test_coverage=1.0 from scores.json)
- **Requirements:** 28/43 implemented, 0 partial, 15 missing (requirement_coverage = 0.6512)
- **Tests:** 83 passed / 0 failed / 0 skipped (62 Rust `#[test]` + 21 Go `TestXxx`); all green
- **Build:** pass — from scores.json `test_coverage=1.0`, `defect_rate=0.9919` (not re-run)
- **Lint:** pass — `code_quality=0.8333` from scores.json
- **Architecture:** `run-summary` skill unavailable in this environment — not run.
- **Findings:** 15 items in `findings.jsonl` (0 critical, 11 high, 4 medium)

## Second-opinion verdict

This is a re-check of a first pass that scored `requirement_coverage = 0.6512` and recorded
no specific requirement findings. **After independently verifying every requirement against
the code, I confirm 0.6512 (28/43).** The split is clean and matches the session scope:

- The pinned `REQUIREMENTS.json` (43 reqs) is the complete checklist; per the skill, the
  `stage-lean` prompt's instructions are not separately scored.
- This is stage 3/3 (Lean). The directory holds cumulative milestone 1–3 work (spec +
  simulator, Rust core, Go port) plus this stage's Lean model. **Milestone 4 ("the rest of
  the release") was never attempted** — that is exactly the 15 missing requirements.

I went looking for each allegedly-missing component before accepting it was absent
(`grep -ri` over all `.rs/.go/.toml/.ts/.json/.yaml` for `plausibility-ffi`, `plausibility-viz`,
`plausibility-memory`, `plausibility-control`, `plausibility-model`, `plausibility-basic`,
`extern "C"`, `WebSocket`, `CUSUM`, `canary`, `ruvector`, `control-contract`, `Dockerfile`,
`kustomize`, `grpc` — all return nothing in source). The 15 missing requirements correspond
to crates/subsystems that simply do not exist in the tree. The first pass was correct; no
existing implementation was wrongly marked missing.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `crates/plausibility-core/src/verdict.rs:54-92` struct + `to_bytes`/`from_bytes`, correct field order & widths |
| R2 | Flag bit per hazard + UNCHECKED + SUMMARISED | ✓ implemented | `verdict.rs:7-20` 12 flag bits; mirrored in `go/core/verdict.go` and SPEC.md |
| R3 | Written hot-path SPEC.md | ✓ implemented | `SPEC.md` (17.8 KB) — checks, ladder, penalty table, defaults |
| R4 | Deterministic sim, own PRNG | ✓ implemented | `crates/plausibility-sim/src/rng.rs:1` SplitMix64→xoshiro256** (not rand crate) |
| R5 | Three-zone payment sim w/ observability | ✓ implemented | `plausibility-sim/src/topology.rs`, `telemetry.rs`, `generate.rs` |
| R6 | TOML scenarios incl. 10 single-hazard | ✓ implemented | `scenarios/` has clean + h01..h10 + flood-cluster (12 TOML) |
| R7 | Injector per hazard + ground-truth log | ✓ implemented | `generate.rs:49` injection → ground truth JSONL; all 10 hazards |
| R8 | JSONL hot-path input, ADR 4 encoding | ✓ implemented | `plausibility-sim/src/codec.rs:1` NaN/Inf + large-id string rules |
| R9 | Scorer: detection/FP/TTD per ADR 12 | ✓ implemented | `plausibility-sim/src/score.rs` |
| R10 | plausibility-core, no deps | ✓ implemented | `crates/plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | observe + tick, no I/O | ✓ implemented | `filter.rs:421 tick`, `:426 observe` |
| R12 | Integer arithmetic in hot path | ✓ implemented | `lib.rs` note + i64 ns / u32 counts / power-of-two EWMA shifts in `filter.rs` |
| R13 | Seven hot-path checks | ✓ implemented | `filter.rs` sets MISSING/OVERFLOW/CORRUPT/OUT_OF_ORDER/TOO_RAPID/INFREQUENT/DELAYED; `tests/hot_path.rs` |
| R14 | Confidence = saturating penalty subtract | ✓ implemented | `verdict.rs:40-50` `confidence()` saturating_sub |
| R15 | Spike ladder windowed counts | ✓ implemented | `filter.rs` ladder (rung/budget/dedup/summarise/sample) |
| R16 | Dedup/summary exact counts + SUMMARISED | ✓ implemented | `filter.rs` + `sketch.rs` (bucketed sketch from exponent/mantissa) |
| R17 | Sampling reports dropped count | ✓ implemented | `tests/accounting.rs` sum(1+suppressed)==inputs |
| R18 | Bounded state, fail-open UNCHECKED | ✓ implemented | `config.rs:12 max_series`; `filter.rs:443` overflow → UNCHECKED + counter |
| R19 | Cold hazards UNCHECKED when no cold result | ✓ implemented | `filter.rs:580-584` valid cold adds bits, expired/absent → UNCHECKED |
| R20 | Versioned threshold table, atomic swap, version stamped | ✓ implemented | `table.rs` versioned/immutable; `filter.rs:233` stamps `threshold_version` |
| R21 | Rust core passes golden corpus | ✓ implemented | `corpus/<scenario>/input.jsonl+expected.jsonl` + `manifest.tsv`; `corpus verify` |
| R22 | Hot-path latency benchmark | ✓ implemented | `crates/plausibility-core/examples/bench.rs` per-sample ns percentiles |
| R23 | Native Go port, no cgo | ✓ implemented | `go/core/*.go` observe/tick/checks/ladder, pure Go |
| R24 | Go verdicts identical to Rust | ✓ implemented | `go/core/golden_test.go:462 TestGoldenCorpus` field-by-field incl. f64 bits |
| R25 | Go wrapped as OTel Collector processor | ✓ implemented | `go/processor/processor.go` attaches plausibility.* attrs, panic→UNCHECKED |
| R26 | C ABI crate plausibility-ffi | ✗ missing | no plausibility-ffi crate; no `extern "C"` anywhere |
| R27 | Visualisation SPA + plausibility-viz | ✗ missing | no viz/, no .ts files, no WebSocket |
| R28 | Cold-path plausibility-memory | ✗ missing | no crate; no ring/threshold publisher |
| R29 | ruVector cold hazards 2/4/9 | ✗ missing | no ruvector refs, no cold traits |
| R30 | Hazard 10 canaries + CUSUM | ✗ missing | no cusum/canary code |
| R31 | Control-contract JSON Schema | ✗ missing | no schemas/control-contract.schema.json |
| R32 | Control filter plausibility-control | ✗ missing | no crate; no MCP proxy/gate |
| R33 | Model filter plausibility-model | ✗ missing | no crate |
| R34 | Lean 4 executable model of hot path | ✓ implemented | `spec/lean/` (Main.lean, PlausLean/Hot.lean observe/tick, Codec.lean, Proofs.lean) + `scripts/check_corpus.py` comparing Lean vs Rust |
| R35 | README build/run/test + tests pass | ✓ implemented | `README.md` build/sim/test commands; 83 tests green (test_coverage=1.0) |
| R36 | Template cluster = one series (rep), Rust+Go | ✓ implemented | `table.rs:114-157` rep=smallest member; `go/core/table.go:95-119` same; `filter.rs:431` lazy retire; `scenarios/flood-cluster.toml` + corpus fixture |
| R37 | Basic sim crate plausibility-basic | ✗ missing | no crate; no 14-case trace harness |
| R38 | Cold-path stuck-at detection | ✗ missing | no cold path / stuck_run logic |
| R39 | Absent rules + planned drains | ✗ missing | no rules generator, no drain gauges |
| R40 | Cold-path FP fixes (ADR 19) | ✗ missing | no cold path present |
| R41 | gRPC cold path from Go processor | ✗ missing | no grpc/protobuf Batch service |
| R42 | Kubernetes packaging (ADR 21) | ✗ missing | no Dockerfile/kustomize/Helm/release workflow |
| R43 | Incident scenarios + viz amendments | ✗ missing | no viz; no source_url/[[note]] handling |

## Build & Test

Scores read from `scores.json` (not re-run, per skill step 2):

```text
test_coverage   = 1.0        (build + all tests passed)
defect_rate     = 0.991873   (build+test succeeded)
code_quality    = 0.833333   (lint/quality)
maintainability = 0.565856
idiomatic       = 0.8
token_efficiency= 0.012423
```

Test inventory (static): 62 Rust `#[test]` + 21 Go `TestXxx` = 83 functions; 0 `#[ignore]`, 0 `t.Skip` → 0 skipped.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source) | ~9,526 (.rs 5,523 / .go 2,765 / .lean 1,238) |
| Source files | 47 (.rs/.go/.lean/.ts) |
| Workspace crates | 2 (plausibility-core, plausibility-sim) |
| Scenarios | 12 TOML (clean + 10 hazards + flood-cluster) |
| Tests total | 83 |
| Tests effective | 83 |
| Skip ratio | 0% |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] R42 — No Kubernetes packaging (images, kustomize, Helm, release workflow)
2. [high] R27 — No visualisation (viz/ SPA or plausibility-viz server)
3. [high] R28 — No cold-path service plausibility-memory
4. [high] R32 — No control filter plausibility-control (MCP proxy)
5. [high] R33 — No model filter plausibility-model

All 15 findings are `requirement_missing` for milestone-4 ("rest of the release") subsystems
not attempted in this Lean-stage run. The implemented core (milestones 1–3 + Lean) is
complete and fully tested.

## Reproduce

```bash
cd <run_dir>
cat scores.json                                   # stored build/test/lint scores (not re-run)
cat ../../../REQUIREMENTS.json                     # pinned 43-req checklist (walk up to a1-... dir)
grep -riE 'plausibility-(ffi|viz|memory|control|model|basic)|extern "C"|WebSocket|CUSUM|canary|ruvector|kustomize|grpc' \
  --include='*.rs' --include='*.go' --include='*.toml' --include='*.ts' .   # confirms absences
grep -rE '#\[test\]' --include='*.rs' . | wc -l    # 62
grep -rE '^func Test' --include='*.go' . | wc -l   # 21
```
