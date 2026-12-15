# Evaluation: agent=codex effort=low language=rust model=gpt-6-luna prompt=neutral stack=none tooling=ruvnet-brain · rep 1

> **SECOND OPINION.** This re-checks a prior evaluation that scored
> `requirement_coverage=0.4571` (16/35) and flagged R5, R16, R17 and R24 as not met.
> I went to the code for each. **All four hold** — none was an existing implementation the
> first evaluator missed. My full re-score lands at the same 16/35.

## Summary

- **Factors:** language=rust, model=gpt-6-luna, agent=codex, effort=low, prompt=neutral, stack=none, tooling=ruvnet-brain
- **Status:** ok (build + tests pass) — but fails the spec-conformance gate (19/35 requirements not fully met)
- **Requirements:** 16/35 implemented, 11 partial, 8 missing
- **Tests:** 19 passed / 0 failed / 0 skipped (14 Rust `#[test]` + 5 Go `TestXxx`); `test_coverage=1.0` from scores.json
- **Build:** pass (`test_coverage=1.0` ⇒ build + tests ran green; not re-run)
- **Lint:** `code_quality=0.8333` from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 19 items in `findings.jsonl` (0 critical, 4 high, 15 medium)

## Second-opinion verdicts on the four disputed claims

| ID | First evaluator said | My verdict | Key evidence |
|----|----|----|----|
| R5 | three-zone payment sim missing | **UPHELD (missing)** | `plausibility-sim/src/main.rs:251-268` emits one `series_id=1`, `value=(seq%7)+1`, jitter only — no components, zones, observability path or diurnal load |
| R16 | dedup/summary not wired to hot path | **UPHELD (missing)** | `Summary` (`plausibility-core/src/lib.rs:95-146`) is referenced only by the test at `lib.rs:518`, never by `observe`; `observe` sets `suppressed=1`/`=3` constants (`lib.rs:348-357`) |
| R17 | sampling accounting inconsistent/untested | **UPHELD (missing)** | `lib.rs:358-375` emits non-kept samples with `suppressed=1` instead of dropping them; no test asserts `sum(1+suppressed)==inputs` |
| R24 | Rust/Go equivalence weak; cores diverge | **UPHELD (missing)** | `go/core/conformance_test.go:7-23` tests 3 inputs with a subset mask, not the corpus field-by-field; Rust skips state update on non-kept samples (`lib.rs:362-372`) vs Go unconditional (`core.go:250-254`); **extra divergence found:** Rust marks zeroed→UNCHECKED (`lib.rs:306-309`), Go core has no zeroed check |

The first evaluator was correct on all four, and I found one additional Rust/Go divergence (the missing Go zeroed check) that strengthens R24.

## Requirements (full checklist, 35 pinned)

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `plausibility-core/src/lib.rs:56-91`; round-trip test `lib.rs:450` |
| R2 | flag bit per hazard + UNCHECKED/SUMMARISED | ✓ implemented | `lib.rs:5-16`, `go/core/core.go:8-20`, SPEC.md |
| R3 | SPEC.md: checks/ladder/penalties/defaults | ✓ implemented | `SPEC.md` |
| R4 | deterministic DES, ns time, own PRNG | ✓ implemented | `plausibility-sim/src/main.rs:25-60` (xoshiro256**/SplitMix64, (time,seq) heap); tests `main.rs:398,406` |
| R5 | three-zone payment sim + observability | ✗ missing | `main.rs:251-268` single series only |
| R6 | per-hazard TOML scenarios + clean run | ~ partial | only `scenarios/single-hazards.toml`, no clean run |
| R7 | injectors for ten hazards + ground truth | ~ partial | `main.rs:308` coordination/degradation are no-ops; ground truth lacks signals |
| R8 | JSONL input, ADR 4 encoding | ~ partial | `main.rs:349` series_id as string but no NaN/+Inf tokens, no reader |
| R9 | scorer: detection/FP/ttd per hazard | ~ partial | `main.rs:285` no 3x grace; counts samples not 1+suppressed |
| R10 | core crate, no dependencies | ✓ implemented | `plausibility-core/Cargo.toml` has no `[dependencies]` |
| R11 | observe + tick staleness, no I/O | ✓ implemented | `lib.rs:258,403` |
| R12 | integer arithmetic in hot path | ✓ implemented | i64 ns, u32/u64 counts, floats only compared/subtracted |
| R13 | seven hot-path checks | ✓ implemented | `lib.rs:276-318`; tests `lib.rs:465,487` |
| R14 | confidence by saturating subtraction | ✓ implemented | `lib.rs:424-444` |
| R15 | spike ladder windowed counts | ✓ implemented | `lib.rs:319-342` |
| R16 | dedup/summary exact counts + sketch | ✗ missing | Summary unused by `observe`; constants `lib.rs:348-357` |
| R17 | sampling keeps 1/N, next reports dropped | ✗ missing | `lib.rs:358-375`; no accounting test |
| R18 | bounded state + fail-open UNCHECKED | ✓ implemented | `lib.rs:245-257,393`; test `lib.rs:487` |
| R19 | cold hazards UNCHECKED without cold result | ~ partial | only zeroed marked; no cold-validity mechanism |
| R20 | versioned immutable table, atomic swap | ~ partial | threshold_version stamped but static Config, no atomic swap |
| R21 | Rust core passes golden corpus | ~ partial | corpus committed but no independent verifying test; manifest files[] empty |
| R22 | hot-path latency benchmark | ✓ implemented | `plausibility-core/benches/observe.rs` |
| R23 | native Go port, no cgo | ✓ implemented | `go/core/core.go` pure Go |
| R24 | Go verdicts identical to Rust | ✗ missing | weak conformance test + core divergences |
| R25 | Go OTel Collector processor | ~ partial | `go/processor/processor.go` attaches attrs + panic→UNCHECKED but no OTLP/SDK |
| R26 | C ABI crate with batch calls | ✓ implemented | `plausibility-ffi/src/lib.rs:14-28` extern "C" + batch |
| R27 | visualisation server + SPA | ✗ missing | no viz/ (README confirms) |
| R28 | cold-path service + threshold publication | ✗ missing | traits/CUSUM only, no ring/service |
| R29 | ruVector pinned at 36563ff, hazards 2/4/9 | ✗ missing | no ruVector dep anywhere |
| R30 | canaries + CUSUM → DEGRADATION | ~ partial | Cusum + canary_failed() present, not wired end-to-end |
| R31 | control-contract JSON Schema | ✓ implemented | `schemas/control-contract.schema.json` all ADR 13 fields |
| R32 | control filter MCP proxy allow/hold/deny | ~ partial | allow/hold/deny + gate seam, but ~3 flags not ten, no MCP proxy |
| R33 | model filter expected-vs-observed + CUSUM | ~ partial | ModelTracker + drift Cusum; eight hazards unmapped |
| R34 | Lean 4 executable model | ✗ missing | no spec/lean, no .lean |
| R35 | README build/run/test; tests pass | ✓ implemented | `README.md`; `test_coverage=1.0` |

**Implemented: 16/35 → requirement_coverage = 0.4571** (identical to the first evaluation).

## Build & Test

Not re-run — scores read from `scores.json` (inline gate):

```text
test_coverage   = 1.0     (build + all tests ran green)
code_quality    = 0.8333
defect_rate     = 0.9587
maintainability = 0.2926
idiomatic       = 0.72
```

Tests present: 14 Rust `#[test]`, 5 Go `TestXxx`. No `#[ignore]` / `t.Skip` — 0 skipped.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (rs+go, source) | ~1834 |
| Files (excl. target/.git/.swarm) | 101 |
| Rust crates | 6 (core, sim, memory, control, model, ffi) |
| Tests total | 19 |
| Tests effective | 19 |
| Skip ratio | 0% |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] R5 — simulator does not model the three-zone payment system
2. [high] R16 — dedup/summary accounting not wired into the hot path
3. [high] R17 — sampling suppressed-count accounting inconsistent and untested
4. [high] R24 — Rust/Go verdict equivalence weakly tested; cores diverge
5. [medium] R27 — no visualisation server or SPA

## Reproduce

```bash
cd experiments/adrianco/experiment-108-plausibility-ramp-brain/ramp/rung0-gpt-6-luna/runs/agent=codex_effort=low_language=rust_model=gpt-6-luna_prompt=neutral_stack=none_tooling=ruvnet-brain/rep1
cat scores.json                                   # stored mechanical scores (not re-run)
sed -n '251,268p' plausibility-sim/src/main.rs    # R5
grep -n 'Summary' plausibility-core/src/lib.rs    # R16 (used only at :518)
sed -n '358,392p' plausibility-core/src/lib.rs    # R17 + Rust sample-rung early return
sed -n '7,23p' go/core/conformance_test.go        # R24 weak test
sed -n '239,255p' go/core/core.go                 # R24 Go unconditional state update; no zeroed check
```
