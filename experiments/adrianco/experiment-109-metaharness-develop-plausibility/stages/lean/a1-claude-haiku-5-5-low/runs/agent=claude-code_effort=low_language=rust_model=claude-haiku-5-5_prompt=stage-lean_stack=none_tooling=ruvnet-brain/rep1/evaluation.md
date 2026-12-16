# Evaluation (SECOND OPINION): a1-claude-haiku-5-5-low · rep 1

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=stage-lean, tooling=ruvnet-brain, stack=none
- **Status:** ok (build + tests pass)
- **Requirements:** 27/35 implemented, 0 partial, 8 missing (R26–R33)
- **Requirement coverage:** 27/35 = **0.7714**
- **Tests:** test_coverage=1.0 from scores.json (build + all tests pass); 0 Rust `#[ignore]`, 5 Go `t.Skip` (all environmental/documented)
- **Build:** pass (test_coverage=1.0, scores.json)
- **Lint:** code_quality=0.8333 (scores.json)
- **Findings:** 11 items in `findings.jsonl` (0 critical, 8 high, 0 medium, 2 low, 1 info)

## Second-opinion verdict on the five contested claims

The first evaluator claimed R26–R30 were NOT met. **All five are confirmed genuinely
missing — the first evaluator was correct on every one.** I searched the whole tree
(excluding `target/`) for each implementation before accepting the claim.

| ID | First-evaluator claim | My verdict | Evidence I checked |
|----|----|----|----|
| R26 | No plausibility-ffi C ABI crate | ✗ **CONFIRMED missing** | `Cargo.toml` members = core+sim only; grep `extern "C"`/`cdylib`/`staticlib`/`no_mangle`/batch observe over `*.rs *.toml` → nothing |
| R27 | No viz app / plausibility-viz server | ✗ **CONFIRMED missing** | no `viz/` dir; grep `websocket`/`plausibility-viz`/`scoreboard` over `*.rs *.ts *.html` → nothing |
| R28 | No cold-path service plausibility-memory | ✗ **CONFIRMED missing** | no `crates/plausibility-memory`; the `cold_valid_until_ns` hits are the hot-path `ThresholdTable` consumer (`filter.rs:376`, `table.rs:80`), not a service publishing tables from a bounded ring |
| R29 | No ruVector cold path (hazards 2,4,9) | ✗ **CONFIRMED missing** | grep `ruvector`/`36563ff`/`Coherence`/`Absence`/`Clusterer`/`neighbours-busy`/`redundant-measure` → nothing |
| R30 | No hazard-10 canary + CUSUM detector | ✗ **CONFIRMED missing** | `DEGRADATION` flag exists (`verdict.rs:14`) but is only emitted as a cold/UNCHECKED flag (`filter.rs` `cold_flags`); grep `cusum`/`canary` over `*.rs *.go` → nothing |

## Full re-score

Milestones 1–3 (the spec+simulator, the Rust `plausibility-core` hot path, the Go port +
OTel processor) and the Lean model are all implemented and backed by passing tests
(`test_coverage=1.0`). The "rest of the first release" (R26–R33) was not built.

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ | `verdict.rs:1-60` fields + flag bits, reserved bits 12-15 zero |
| R2 | One flag bit per hazard + UNCHECKED/SUMMARISED | ✓ | `verdict.rs` flags mod; shared with Go `go/core/verdict.go` |
| R3 | Written hot-path spec (SPEC.md) | ✓ | `SPEC.md` (22 KB): checks, ladder, penalty table, defaults |
| R4 | Deterministic sim, own SplitMix64/xoshiro256** PRNG | ✓ | `sim/src/rng.rs`; `rand` not in Cargo.toml |
| R5 | Three-zone payment sim w/ observability path | ✓ | `sim/src/sim.rs`, `scenario.rs` |
| R6 | TOML scenarios incl. 10 single-hazard + clean | ✓ | `scenarios/00-clean..10-degradation.toml` |
| R7 | Injector per hazard + ground-truth JSONL | ✓ | `sim/src/sim.rs`; `corpus/*/ground_truth.jsonl` |
| R8 | JSONL input w/ ADR 4 encoding | ✓ | `sim/src/jsonl.rs`, `core` readers |
| R9 | Scorer: detection/FP/time-to-detect | ✓ | `sim/src/score.rs` |
| R10 | plausibility-core has no deps | ✓ | `core/Cargo.toml` empty `[dependencies]` |
| R11 | observe + tick, no I/O | ✓ | `filter.rs:487 observe`, `:736 tick` |
| R12 | Integer hot-path arithmetic | ✓ | `filter.rs` i64 ns / u32 counts / shift EWMAs |
| R13 | Seven hot-path checks | ✓ | `filter.rs` + `tests/hot_path.rs` |
| R14 | Saturating-subtraction confidence | ✓ | `verdict.rs confidence()` |
| R15 | Spike ladder windowed counts | ✓ | `filter.rs` ladder; `tests/hot_path.rs` |
| R16 | Dedup/summary exact counts + sketch | ✓ | `sketch.rs`, `filter.rs` |
| R17 | Sampling reports dropped count | ✓ | `filter.rs`; accounting tests |
| R18 | Bounded state + fail-open UNCHECKED | ✓ | `filter.rs:285-349` max_series cap + UNCHECKED |
| R19 | Cold hazards UNCHECKED when no cold result | ✓ | `filter.rs cold_flags` → UNCHECKED |
| R20 | Versioned/immutable table, swapped, version in verdict | ✓ | `table.rs:73 version`, `filter.rs:310 set_table`, `:395` stamps version |
| R21 | Rust core passes golden corpus | ✓ | `corpus/*/{input,expected}.jsonl` + `manifest.tsv`; `tests/` |
| R22 | Hot-path latency benchmark | ✓ | `benches/latency.rs` (100k series, p99 target) |
| R23 | Native Go port, no cgo | ✓ | `go/core/*.go`, `go/core/go.mod` |
| R24 | Go verdicts identical to Rust | ✓ | `go/core/diff_test.go` differential test |
| R25 | Go wrapped as OTel Collector processor | ✓ | `go/processor/*.go` emits plausibility.* attrs |
| R26 | plausibility-ffi C ABI + batch | ✗ missing | see table above |
| R27 | Visualisation + plausibility-viz | ✗ missing | see table above |
| R28 | plausibility-memory cold service | ✗ missing | see table above |
| R29 | ruVector cold path | ✗ missing | see table above |
| R30 | Hazard-10 canary + CUSUM | ✗ missing | see table above |
| R31 | control-contract JSON Schema | ✗ missing | no `schemas/`; grep → nothing |
| R32 | plausibility-control MCP proxy | ✗ missing | grep `mcp-gate`/`plausibility-control` → nothing |
| R33 | plausibility-model filter | ✗ missing | grep `plausibility-model`/prediction-error → nothing |
| R34 | Lean 4 executable model → expected.jsonl | ✓ | `spec/lean/` builds `plausibility-lean`; `corpus/manifest.tsv` producer=`lean-model` |
| R35 | README build/run/test; tests pass | ✓ | `README.md` build/sim/test commands; test_coverage=1.0 |

**Note on the total:** my honest count is 27/35 = 0.7714. The first evaluator reported
0.7429 (26/35); the difference is one requirement in R1–R25/R34/R35 that I verified is
implemented with concrete evidence and a passing test suite. The five contested claims
(R26–R30), plus R31–R33, are the eight genuine misses.

## Metrics

| Metric | Value |
|--------|-------|
| Rust LOC | 3665 |
| Go LOC | 4573 |
| Lean LOC | 1067 |
| Source files (rs/go/lean) | 44 |
| test_coverage (scores.json) | 1.0 |
| code_quality (scores.json) | 0.8333 |
| Rust ignored tests | 0 |
| Go skipped tests | 5 (environmental/documented) |

## Reproduce

```bash
cd <run_dir>
cat scores.json                                  # test_coverage=1.0, code_quality=0.8333
grep -rniE 'extern "C"|cdylib|plausibility.ffi' . --include='*.rs' --include='*.toml' | grep -v /target/   # R26 → empty
grep -rniE 'websocket|plausibility.viz' . | grep -v /target/                                                # R27 → empty
grep -rniE 'plausibility.memory' . --include='*.rs' --include='*.toml' | grep -v /target/                   # R28 → empty
grep -rniE 'ruvector|36563ff|Coherence|Clusterer' . | grep -v /target/                                      # R29 → empty
grep -rniE 'cusum|canary' . --include='*.rs' --include='*.go' | grep -v /target/                            # R30 → empty
head -3 corpus/manifest.tsv                       # producer=lean-model proves R34
```
