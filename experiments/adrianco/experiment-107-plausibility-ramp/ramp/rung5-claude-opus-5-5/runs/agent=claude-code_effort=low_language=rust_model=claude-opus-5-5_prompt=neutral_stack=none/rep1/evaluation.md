# Evaluation: rung5-claude-opus-5-5 · agent=claude-code effort=low language=rust prompt=neutral stack=none · rep 1

> **SECOND OPINION.** This re-checks a first evaluation that scored
> `requirement_coverage=0.9714` (34/35) with R29 as the only non-met (partial)
> requirement and recorded no specific requirement findings. I verified R29 in
> the code and spot-checked the 34 claimed-implemented requirements. **The first
> evaluation holds: 34/35, R29 partial.** Evidence below.

## Summary

- **Factors:** language=rust, model=claude-opus-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok — repair run; builds and all tests pass (`test_coverage=1.0`, `defect_rate=0.987` from scores.json)
- **Requirements:** 34/35 implemented, 1 partial (R29), 0 missing
- **Tests:** 63 Rust `#[test]` + 13 Go `Test*` = 76 functions, 0 Rust `#[ignore]`, 1 benign conditional Go skip (does not fire — corpus present)
- **Build:** pass — `test_coverage=1.0` from scores.json (not re-run)
- **Lint:** pass — `code_quality=0.833` from scores.json (not re-run)
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 1 medium, 2 low, 1 info)

## Second-opinion verification of the contested requirement

**R29 — "Cold path uses ruVector behind small traits, pinned to a git commit, and detects hazards 2, 4 and 9."**

Confirmed **partial**, not missing:

- **Not met (the ruVector half):** no Cargo.toml anywhere declares a ruVector
  dependency and nothing pins `36563ff` (`grep -ri 'ruvector\|36563ff' --include=Cargo.toml` → 0 hits). `crates/plausibility-memory/Cargo.toml` depends only on `plausibility-core`. The four ruVector roles are local dependency-free traits — `Topology` (lib.rs:33), `Coherence` (:68), `Absence` (:83), plus the HNSW cluster role (cluster.rs). The deviation is documented at `SPEC.md:253-256` ("ruVector cannot be fetched in this build environment").
- **Met (the detection half):** hazards 2 (zero-while-peers-active via `ZeroWhilePeersActive`), 4 (redundant-measure disagreement via `RatioCoherence`), and 9 (version mismatch via `set_version`/`TopologyMut`) are detected.

So the requirement is half-satisfied → `partial`, severity medium. The first
evaluator was **correct**.

## Spot-check of claimed-implemented requirements (sample)

| ID | Check | Result |
|----|----|----|
| R1 | 16-byte verdict, ADR 2 layout | ✓ `plausibility-core/src/lib.rs:85` `struct Verdict` (confidence u8, action, flags u16, suppressed u32, lag_ms, format_version, rung, threshold_version u16); `to_bytes`→`[u8;16]` (:99), `from_bytes` round-trip (:112); test at tests.rs:21 |
| R2 | one flag bit per hazard + UNCHECKED/SUMMARISED | ✓ lib.rs:9-17 bit assignments (MISSING..COORDINATION), written in SPEC.md, reused in Go |
| R10 | core crate has no dependencies | ✓ `plausibility-core/Cargo.toml` `[dependencies]` empty |
| R22 | latency benchmark | ✓ `[[bench]] name="latency"` in core Cargo.toml |
| R23 | Go hot path, no cgo | ✓ `go/core/core.go:430 Observe`, `:583 Tick` |
| R26 | C ABI batch calls | ✓ `plausibility-ffi/src/lib.rs:56 plaus_observe_batch` (extern "C") |
| R27 | viz SPA + WebSocket | ✓ `plausibility-viz/src/lib.rs:45-108` RFC6455 WS (/ws, Sec-WebSocket-Accept); `viz/src/app.ts:165 new WebSocket` |
| R31 | control-contract schema fields | ✓ `schemas/control-contract.schema.json` has controller_id, kind, min_confidence, blast_radius_limit, conflicts_with, effects, low_confidence_policy hold/fallback/escalate |
| R34 | Lean executable hot-path model | ✓ `spec/lean/HotPath.lean` (348 LOC) + `Plausibility.lean` (135) |
| R35 | README build/run/test + tests pass | ✓ README.md has build/run/test sections; test_coverage=1.0 |

No claimed-implemented requirement was found missing. The headline verdict
format, dependency-free core, Go parity port, FFI, viz, schema, and Lean model
are all genuinely present.

## Build & Test

Not re-run (per skill §2 — stored scores stand in):

```text
scores.json: test_coverage=1.0  defect_rate=0.9871  code_quality=0.8333
             maintainability=0.4947  idiomatic=0.72  token_efficiency=0.0200
```

`test_coverage=1.0` ⇒ build + all tests passed. 63 Rust `#[test]` + 13 Go
`Test*`; 0 `#[ignore]`; one conditional `t.Skip` at go/corpus/corpus_test.go:68
that does not fire (corpus/differential_small is present).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Rust, crates/) | 3,645 |
| Lines of code (Go, go/) | 1,587 |
| Source files (excl. target/.lake/summary) | 157 |
| Rust tests | 63 |
| Go tests | 13 |
| Ignored/disabled tests | 0 |
| Conditional skips (not firing) | 1 |

## Findings

Full list in `findings.jsonl`:

1. [medium] R29 — cold path does not use ruVector pinned at 36563ff (local-impl traits instead; hazards 2/4/9 still detected)
2. [low] SPEC.md:286 claims viz uses SSE but code uses WebSocket (stale doc line; R27 satisfied)
3. [low] Go differential corpus test conditionally skips when corpus absent (does not fire)
4. [info] Unusually complete for a low-effort repair run (all 4 milestones, Lean model, WS viz)

## Reproduce

```bash
cd "<run_dir>"
cat scores.json
grep -ri 'ruvector\|36563ff' --include=Cargo.toml .          # 0 hits → R29 partial
grep -n 'struct Verdict\|to_bytes\|from_bytes' crates/plausibility-core/src/lib.rs
grep -rn 'func.*Observe\|func.*Tick' go/core/core.go
wc -l spec/lean/HotPath.lean
```
