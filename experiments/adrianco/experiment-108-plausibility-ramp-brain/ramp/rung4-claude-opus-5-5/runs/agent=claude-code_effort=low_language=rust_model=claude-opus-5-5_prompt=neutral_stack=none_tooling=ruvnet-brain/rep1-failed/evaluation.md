# Evaluation: rung4 claude-opus-5-5 (low) · rust · neutral · tooling=ruvnet-brain · rep 1

> **Second-opinion re-evaluation.** A first pass scored requirement_coverage=0.9429
> (33/35 implemented, 2 partial) but recorded no specific requirement findings. This
> re-check verified every requirement against the source. Result: the build is real and
> substantially complete, but the first pass was too generous — **R28 and R30 are
> partial, not implemented**, so coverage is **30/35 = 0.8571**, not 0.9429. No
> requirement is missing. (The first pass's R20/R22 were correctly implemented; an
> intermediate reviewer who scoped only to `plausibility-core` wrongly flagged them —
> R22's hot-path latency benchmark is the sim `bench` subcommand, R20's atomically
> swapped versioned table is the `plausibility-memory` publisher.)

## Summary

- **Factors:** language=rust, model=claude-opus-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none, tooling=ruvnet-brain
- **Status:** ok
- **Requirements:** 30/35 implemented, 5 partial (R16, R27, R28, R30, R34), 0 missing
- **Tests:** build + full suite green (test_coverage=1.0 from scores.json); 59 test/bench fns (45 Rust + 14 Go), 1 skipped (lean toolchain guard)
- **Build:** pass (test_coverage=1.0, defect_rate=0.982 from scores.json — not re-run per skill contract)
- **Lint/quality:** code_quality=0.833, idiomatic=0.86 (from scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 6 items in `findings.jsonl` (0 critical, 0 high, 4 medium, 2 low)

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR-2 layout | ✓ implemented | `crates/plausibility-core/src/lib.rs:122-167`; round-trip + reserved-bit reject `src/tests.rs:24` |
| R2 | One flag bit per hazard + UNCHECKED/SUMMARISED | ✓ implemented | `core/src/lib.rs:19-34`; Go mirror `go/core/core.go:14-28`; `SPEC.md:56-74` |
| R3 | Written hot-path spec (SPEC.md) | ✓ implemented | `SPEC.md` §1-11 (checks, ladder, penalty table, defaults) |
| R4 | Deterministic DES, in-crate xoshiro256** PRNG | ✓ implemented | `sim/src/lib.rs:249` (BinaryHeap by (time,order)); `sim/src/prng.rs:27`; determinism test `tests/scenarios.rs:10` |
| R5 | Three-zone payment sim, observability path | ✓ implemented | `sim/src/lib.rs:73-112` (api/fraud/payment × a,b,c); diurnal/noise/correlation `:271-308`. Observability path modeled via event→arrival lag + cold-path interface, not a dual stream |
| R6 | TOML scenarios, one per hazard + clean | ✓ implemented | `scenarios/01..10-*.toml` + `scenarios/clean.toml`; parsed `sim/src/lib.rs:116-157` |
| R7 | Ten injectors + JSON-Lines ground truth | ✓ implemented | injectors `sim/src/lib.rs:314-344`; truth JSONL `bin/plausibility-sim.rs:57`, `GroundTruth` `lib.rs:182` |
| R8 | JSON-Lines input, ADR-4 encoding | ✓ implemented | `sim/src/jsonl.rs:19-51` (NaN/±Inf; ids as decimal strings); confirmed in `out/04-corrupted/input.jsonl` |
| R9 | Scorer: detection rate, FP, TTD per hazard | ✓ implemented | `sim/src/score.rs:51-107`; window end+3×period `lib.rs:218`; weighted 1+suppressed; derived excluded from FP |
| R10 | `plausibility-core` with no deps | ✓ implemented | `core/Cargo.toml` empty `[dependencies]` |
| R11 | `observe` + `tick` staleness, no I/O | ✓ implemented | `core/src/lib.rs:544` observe, `:769` tick emits MISSING; `#![no_std]`, `#![forbid(unsafe_code)]` |
| R12 | Integer hot-path arithmetic, values compared | ✓ implemented | i64 ns, u32/u64 counts, shift EWMAs `lib.rs:387-401`; only float ops are max_step `:654` and summary sum `:756` |
| R13 | The seven hot-path checks | ✓ implemented | flags set `lib.rs:613-660,780`; tests `tests.rs:65-110`, `scenarios.rs:21` |
| R14 | Saturating-subtraction confidence | ✓ implemented | `confidence()` from 255 `lib.rs:59-69`; test `tests.rs:46` |
| R15 | Spike ladder windowed counts | ✓ implemented | `rung_target` `lib.rs:106-118`; window/global budget `:550-613`; test `tests.rs:113` |
| R16 | Dedup/summary exact + bucketed sketch | ~ partial | exact count/sum/min/max + SUMMARISED/suppressed present `lib.rs:209,759`; **no exponent/mantissa sketch** anywhere |
| R17 | Sampling keeps 1-in-N, counts dropped | ✓ implemented | `lib.rs:762-764`; tests `tests.rs:120`, `scenarios.rs:48` |
| R18 | Bounded series table, fail-open UNCHECKED | ✓ implemented | cap at construction `lib.rs:464-477`; over-cap UNCHECKED+counted `:560-586`; test `tests.rs:145` |
| R19 | Cold hazards UNCHECKED without valid result | ✓ implemented | `COLD_MASK` `lib.rs:34`; `cold_bits` UNCHECKED when expired `:493-499`; tests `tests.rs:155` |
| R20 | Versioned immutable table, atomic swap; version in verdict | ✓ implemented | version stamped in every verdict `lib.rs:537-799`; `ThresholdPublisher` RwLock<Arc<_>> swap `memory/src/lib.rs:158-174` |
| R21 | Rust core passes golden corpus | ✓ implemented | `sim/src/jsonl.rs:233` drives real core; `corpus/manifest.tsv` + `scripts/verify-corpus.sh` |
| R22 | Hot-path latency benchmark | ✓ implemented | `bin/plausibility-sim.rs:179` `cmd_bench` — 20M observe calls over 10k series, ns/sample |
| R23 | Native Go port, no cgo | ✓ implemented | `go/core/core.go:452` Observe, `:626` Tick, ladder `:76`; no `import "C"` in `go/` |
| R24 | Go verdicts identical to Rust (f64 by bits) | ✓ implemented | `go/core/corpus_test.go:30` differential vs Rust-generated corpus; `feq` bit-compare `jsonl.go:237` |
| R25 | Go OTel Collector processor, panic→UNCHECKED | ✓ implemented | real `processor.NewFactory`/`consumer.Metrics`/`component.Config` `go/processor/processor.go:70`; 7 attrs `:186`; recover→markUnchecked `:253-360` |
| R26 | `plausibility-ffi` C ABI with batch | ✓ implemented | `ffi/Cargo.toml:9` cdylib/staticlib; `pl_observe_batch` `src/lib.rs:130`; test `:191` |
| R27 | Viz: topology/timeline/scoreboard, Rust server | ~ partial | server + SVG topology + canvas timeline + replay present, but SPA is inline HTML+JS (not TypeScript) and streams over SSE (not WebSocket) — `viz/assets/index.html:185`, README.md:130 |
| R28 | Cold-path service, bounded ring, versioned tables | ~ partial | micro-batches + versioned tables + cold_flags + deadlines present `memory/src/lib.rs:362`; **no bounded ring with oldest-dropped-and-counted** |
| R29 | Cold path on ruVector (pinned), hazards 2/4/9 | ✓ implemented | ruVector pinned `36563ff` `memory/Cargo.toml:14`; Topology/Coherence/Clusterer traits; hazards 2/4/9 `lib.rs:243-281` |
| R30 | Hazard 10: canaries + two-sided CUSUM | ~ partial | canary value+lag + CUSUM-on-lag → DEGRADATION `memory/src/lib.rs:285-296`; **no interval/order check, no CUSUM on interval/hazard-rate** |
| R31 | Control contract JSON Schema (ADR 13) | ✓ implemented | `schemas/control-contract.schema.json` — all ADR-13 fields incl. low_confidence_policy hold/fallback/escalate |
| R32 | Control filter MCP proxy allow/hold/deny | ✓ implemented | `control/src/lib.rs:461-507` McpProxy; 10 control-hazard flags `:278-455`; gate on cognitum-gate-kernel `:130-184` |
| R33 | Model filter: expected vs observed, CUSUM trend | ✓ implemented | `model/src/lib.rs:137-206`; 8 model hazards `:16-28`; CUSUM prediction error `:195` |
| R34 | Lean 4 executable model → expected.jsonl | ~ partial | Lean models decision tables + proofs only `spec/lean/Plausibility.lean:17-130`; **no observe/tick state machine, does not emit expected.jsonl** |
| R35 | README build/run/test; tests exist and pass | ✓ implemented | `README.md:32-83`; tests across all crates + go; suite green per scores.json |

## Build & Test

Not re-run — per the evaluate-run skill, mechanical scores are read from the archive's inline gate:

```text
scores.json: test_coverage=1.0  defect_rate=0.9822  code_quality=0.8333  idiomatic=0.86  maintainability=0.3786
# test_coverage=1.0 ⇒ build succeeded and the full Rust+Go suite ran green.
```

Skip scan: 1 skip — `go/core/lean_test.go:16` (skips the Lean-table differential when `lean` is not on PATH). No Rust `#[ignore]`.

## Metrics

| Metric | Value |
|--------|-------|
| Source LOC (Rust + Go, excl. target) | 6,899 |
| Files (excl. build/_judge/.swarm artifacts) | 172 |
| Rust crates | 8 |
| Test/bench functions | 59 (45 Rust + 14 Go) |
| Skipped tests | 1 (toolchain guard) |
| ruVector dependency | pinned `36563ff` (cold path only) |

## Findings

Full list in `findings.jsonl` (0 critical, 0 high, 4 medium, 2 low):

1. [medium] R16 — summary records lack the exponent/mantissa bucketed sketch
2. [medium] R28 — cold path has no bounded ring with oldest-dropped-and-counted intake
3. [medium] R30 — hazard-10 canary (no interval/order) and CUSUM (lag only) coverage incomplete
4. [medium] R34 — Lean models only decision tables, not observe/tick, and does not emit expected.jsonl
5. [low] R27 — viz SPA is inline HTML+JS over SSE, not TypeScript over WebSocket
6. [low] test-skip — Go Lean-table test skips when `lean` toolchain is absent

All five partials are spec-shape shortfalls on an otherwise genuine, well-tested, dependency-disciplined build; the README's "Deviations and limits" section pre-declares most of them. None is a stub or a fabricated pass.

## Reproduce

```bash
cd "<run_dir>"
cat scores.json                                   # mechanical scores (not re-run)
cat crates/plausibility-core/Cargo.toml           # R10: empty [dependencies]
grep -n 'struct Verdict' crates/plausibility-core/src/lib.rs   # R1
sed -n '179,197p' crates/plausibility-sim/src/bin/plausibility-sim.rs  # R22 bench
sed -n '158,174p' crates/plausibility-memory/src/lib.rs        # R20 publisher
sed -n '355,384p' crates/plausibility-memory/src/lib.rs        # R28 run_cold (no ring)
sed -n '283,296p' crates/plausibility-memory/src/lib.rs        # R30 canary + CUSUM
grep -n 'def main' spec/lean/Plausibility.lean                 # R34 prints tables, no expected.jsonl
```
