# Evaluation: rung0-gpt-6-luna · agent=codex effort=low language=rust model=gpt-6-luna prompt=neutral stack=none tooling=ruvnet-brain · rep 1

> **SECOND OPINION.** This re-checks a prior evaluation that scored
> `requirement_coverage=0.4` and claimed R5, R16 and R25 were not met. I went to
> the code for each. **All three claims are confirmed** — the implementations are
> genuinely absent, and the project's own `README.md` "Current boundaries" section
> admits R25 (and R26/R27/R29/R34). The first evaluator was correct on all three,
> and the full re-score lands at the same `requirement_coverage=0.40` (14/35).

## Summary

- **Factors:** language=rust, model=gpt-6-luna, agent=codex, effort=low, prompt=neutral, stack=none, tooling=ruvnet-brain
- **Status:** failed (conformance gate) — build + tests pass, but 14/35 requirements implemented; 7 core requirements entirely missing
- **Requirements:** 14/35 implemented, 14 partial, 7 missing
- **Tests:** pass (test_coverage=1.0 from scores.json ⇒ `cargo test --workspace` + `go test ./...` build and pass); 0 skipped/ignored tests
- **Build:** pass — from scores.json (defect_rate=0.985, test_coverage=1.0); not re-run
- **Lint:** pass — code_quality=0.833 from scores.json; not re-run
- **Architecture:** see `summary/index.md`
- **Findings:** 21 items in `findings.jsonl` (0 critical, 7 high, 14 medium)

## Second-opinion verdict on the three disputed claims

| Claim | First eval | Re-check | Evidence |
|----|----|----|----|
| R5 — three-zone payment sim | missing | **CONFIRMED missing** | `plausibility-sim/src/main.rs:250-268` emits a single hard-coded `series_id=1` with a `(seq%7)+1` sawtooth; no components, zones, observability path, diurnal load or correlated series |
| R16 — dedup/summary keep exact counts/stats/sketch | missing | **CONFIRMED missing** | `plausibility-core/src/lib.rs:291-300` uses fixed `suppressed=1`/`3`; `Verdict` (lib.rs:45-55) carries no aggregate fields; no sketch; merged flags never OR-ed. Go port identical (`go/core/core.go:230-238`) |
| R25 — Go OTel Collector processor | missing | **CONFIRMED missing** | `go/` has only `go.mod` + `go/core/`; no `go/processor`, zero otlp/opentelemetry refs; `README.md` "Current boundaries" admits it |

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR-2 layout | ✓ implemented | `plausibility-core/src/lib.rs:57-88` + roundtrip test :393-406 |
| R2 | Flags: 10 hazards + UNCHECKED + SUMMARISED, written | ✓ implemented | `SPEC.md`; Rust lib.rs:5-16, Go core.go:7-20 |
| R3 | Written hot-path spec (SPEC.md) | ✓ implemented | `SPEC.md` covers checks, ladder, penalties, defaults |
| R4 | Deterministic DES, integer-ns, own PRNG | ✓ implemented | `plausibility-sim/src/main.rs:25-60` (heap + xoshiro256**/SplitMix64), test :398 |
| R5 | Three-zone payment-system model | ✗ missing | single series_id=1 sawtooth, main.rs:250-268 |
| R6 | Per-hazard TOML scenarios + clean run | ~ partial | one combined `scenarios/single-hazards.toml`, no clean run |
| R7 | Injector per hazard + ground-truth log | ~ partial | 8 real injectors; coordination/degradation faked (main.rs:308,326-329) |
| R8 | JSONL input per ADR-4 encoding | ~ partial | no NaN/Inf string encoding, no reader (main.rs:349) |
| R9 | Scorer: detection/FP rates + ADR-12 grace | ~ partial | raw counts only, no grace window, no rates (main.rs:356-363) |
| R10 | `plausibility-core` no deps | ✓ implemented | `plausibility-core/Cargo.toml` has no `[dependencies]` |
| R11 | observe + tick, no I/O | ✓ implemented | lib.rs:200 `observe`, :346 `tick` |
| R12 | Integer arithmetic; floats only compared | ✓ implemented | times i64, counts u32/u64; value only compared/subtracted |
| R13 | Seven hot-path checks | ✓ implemented | lib.rs:218-261, tested :407-428 |
| R14 | Saturating integer confidence penalties | ✓ implemented | lib.rs:367-387 |
| R15 | Spike ladder windowed counts | ✓ implemented | lib.rs:262-285, global :259-261 |
| R16 | Dedup/summary exact counts + sketch | ✗ missing | fixed suppressed=1/3, no stats/sketch, no flag OR (lib.rs:291-300) |
| R17 | Sampling 1-in-N accounting | ~ partial | mechanism present (lib.rs:301-318), no accounting test |
| R18 | Bounded state, fail-open UNCHECKED | ✓ implemented | lib.rs:191-198, test :430-448 |
| R19 | Cold hazards UNCHECKED when no cold result | ~ partial | only zeroing (lib.rs:249-252); no validity concept |
| R20 | Versioned/atomic threshold table | ~ partial | version stamped only; no atomic swap |
| R21 | Rust core passes golden corpus | ~ partial | circular generation, files:[] no hashes, no replay test |
| R22 | Hot-path latency benchmark | ✗ missing | no benches/criterion |
| R23 | Native Go port, no cgo | ✓ implemented | `go/core/core.go`, pure Go |
| R24 | Go ≡ Rust verdicts (differential) | ~ partial | 3 flag-bit cases only (conformance_test.go), no corpus/field compare |
| R25 | Go OTel Collector processor | ✗ missing | no go/processor, no OTLP |
| R26 | `plausibility-ffi` C ABI batch | ✗ missing | no crate |
| R27 | Visualisation SPA + viz server | ✗ missing | no viz/ |
| R28 | `plausibility-memory` cold service | ~ partial | traits only, no ring/table-publish service |
| R29 | ruVector behind traits, pinned 36563ff | ~ partial | no ruVector dep; hazard-9 not detected |
| R30 | Canaries + two-sided CUSUM → DEGRADATION | ~ partial | Cusum present, canary checks not wired |
| R31 | Control-contract JSON Schema (ADR-13) | ✓ implemented | `schemas/control-contract.schema.json` |
| R32 | Control filter as MCP proxy | ~ partial | gate seam, not an MCP proxy; not ten checks |
| R33 | Model filter, eight model hazards | ~ partial | tracker present, eight hazards not mapped |
| R34 | Lean 4 executable model | ✗ missing | no spec/lean |
| R35 | README build/run/test + green tests | ✓ implemented | `README.md`; test_coverage=1.0 |

## Build & Test

Not re-run — scores read from `scores.json` (inline gate during `retort run`):

```json
{"code_quality": 0.833, "token_efficiency": 0.0041, "test_coverage": 1.0,
 "defect_rate": 0.985, "maintainability": 0.346, "idiomatic": 0.72}
```

`test_coverage=1.0` ⇒ the workspace builds and all Rust + Go tests pass. 0 skipped
or `#[ignore]`/`t.Skip` tests found. The run therefore passes the mechanical test
gate but fails the **conformance gate**: only 14 of 35 pinned requirements are
implemented, with 7 (R5, R16, R22, R25, R26, R27, R34) entirely absent.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Rust + Go, source) | ~1645 |
| Source files (code/config/doc, excl. corpus/docs/summary) | 25 |
| Rust crates | 5 (core, sim, memory, control, model) |
| Go packages | 1 (core) |
| Tests total | 11 (`#[test]`/`func Test*`) |
| Skipped / ignored tests | 0 |
| Dependencies (hot path) | 0 (R10 satisfied) |

## Findings

Top 5 by severity (full list — 21 items — in `findings.jsonl`):

1. [high] R5 — simulator models a single sawtooth series, not the three-zone payment system
2. [high] R16 — dedup/summary records keep no exact counts, stats or bucketed sketch
3. [high] R25 — no OpenTelemetry Collector processor wrapping the Go core
4. [high] R22 — no hot-path latency benchmark
5. [high] R26 — no `plausibility-ffi` C ABI crate

## Reproduce

```bash
cd "experiments/adrianco/experiment-108-plausibility-ramp-brain/ramp/rung0-gpt-6-luna/runs/agent=codex_effort=low_language=rust_model=gpt-6-luna_prompt=neutral_stack=none_tooling=ruvnet-brain/rep1"
cat scores.json                                   # stored mechanical scores (build+test gate)
cat ../../../REQUIREMENTS.json                    # pinned 35-item checklist
sed -n '250,268p' plausibility-sim/src/main.rs    # R5: single hard-coded series
sed -n '286,335p' plausibility-core/src/lib.rs    # R16: fixed suppressed=1/3, no stats
find go -type f; grep -rin otlp go                # R25: only go/core, no processor
```
