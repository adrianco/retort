# Evaluation: effort=low language=rust model=claude-opus-5-5 prompt=neutral · rep 1

> **SECOND OPINION (re-check of a 0.9429 evaluation).** The first evaluator said **R34**
> (Lean 4 model under `spec/lean`) was not met. I looked for it before accepting that, and
> **R34 is genuinely missing**, so the first evaluator was right. I re-scored the full
> 35-item pinned checklist (`REQUIREMENTS.json`) and got **0.9429 (33/35)**: R27 is partial
> and R34 is missing. One correction to the earlier evidence for R27: `plausibility-viz` has
> **no server at all**. It is a CLI that writes a static HTML file. It is still partial.

## Summary

- **Factors:** language=rust, model=claude-opus-5-5, prompt=neutral, effort=low
- **Status:** ok (repair task; build + all tests pass)
- **Requirements:** 33/35 implemented, 1 partial (R27), 1 missing (R34)
- **Tests:** 86 test functions (75 Rust `#[test]` + 11 Go `func Test*`), all pass; 2 Go conditional skips (corpus-present → executed here)
- **Build:** pass — `test_coverage=1.0` from `scores.json` (build + all tests passed)
- **Lint:** pass — `code_quality=0.8333` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 6 items in `findings.jsonl` (0 critical, 1 high, 1 medium, 3 low, 1 info)

Stored scores (`scores.json`, not re-run per the skill): `test_coverage=1.0`,
`code_quality=0.8333`, `defect_rate=0.9841`, `maintainability=0.4070`,
`idiomatic=0.88`, `token_efficiency=0.0119`.

## R34 re-check (the reason this is a second opinion)

**Claim under review:** "No Lean 4 executable model of the hot path under spec/lean."

**Verdict: CONFIRMED missing.** What I checked:

- `find . -path ./target -prune -o \( -iname '*lean*' -o -name 'lakefile*' -o -name lean-toolchain -o -name spec \) -print` matched only `corpus/clean`, `scenarios/clean.toml` and `runs/clean`, which are name collisions on "clean". There are no `.lean` files, no lakefile, no `lean-toolchain` and no `spec/` directory.
- `grep -rni lean` over the sources (excluding target/ and logs) finds only the deviation notes: `SPEC.md:226-228` (`expected.jsonl` comes from the Rust reference, not a Lean model), `SPEC.md:296` (§13 "Lean model (ADR 9): not written. No Lean toolchain is installed here.") and `README.md:98`.
- What exists instead: the ADR 9 properties are property-tested in Rust (`crates/plausibility-core/tests/hot_path.rs`). That is a reasonable substitute, but R34 asks for a Lean model that generates the corpus, and that does not exist.

**Harness note (info, no score change):** the agent's claim "No Lean toolchain is installed here" was **true when it ran**. The run's files are timestamped 2026-12-13 ~16:07–16:35. `/opt/homebrew/bin/lean` (elan 4.5.0) was installed 2026-12-14 10:55, and the toolchain commit `62b06d6c` ("task-level toolchains + Lean 4 (elan)") landed 2026-12-14 10:58. So the agent could not have built R34 in this environment. Following CLAUDE.md ("suspect the harness before the model"), treat this miss as **environment-caused, not a capability limit**. Runs launched before the toolchain landed should not be compared with later runs on R34.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ | `crates/plausibility-core/src/verdict.rs` + round-trip tests |
| R2 | Per-hazard flag bits + UNCHECKED/SUMMARISED | ✓ | `SPEC.md` flag assignment, shared Rust/Go |
| R3 | Written hot-path spec | ✓ | `SPEC.md` (checks, ladder, penalties, defaults) |
| R4 | Deterministic sim, own PRNG | ✓ | `crates/plausibility-sim/src/prng.rs` (xoshiro/SplitMix), `rand` absent from Cargo.toml |
| R5 | Three-zone payment sim + observability | ✓ | `crates/plausibility-sim` |
| R6 | TOML scenarios, 10 single-hazard + clean | ✓ | `scenarios/` |
| R7 | Injectors for 10 hazards + ground truth | ✓ | `crates/plausibility-sim` |
| R8 | JSONL input, ADR 4 encoding | ✓ | `crates/plausibility-corpus` parse |
| R9 | Scorer (detection/FP/TTD) | ✓ | sim scorer |
| R10 | `plausibility-core`, no deps | ✓ | `crates/plausibility-core/Cargo.toml` |
| R11 | `observe` + `tick`, no I/O | ✓ | `core/src/lib.rs` |
| R12 | Integer hot-path arithmetic | ✓ | `core/src/lib.rs` |
| R13 | Seven hot-path checks | ✓ | `core/tests/hot_path.rs` |
| R14 | Saturating confidence penalties | ✓ | `core/src/lib.rs` |
| R15 | Spike ladder, windowed counts | ✓ | `core/src/lib.rs` |
| R16 | Dedup/summary exact counts | ✓ | `core/src/lib.rs` |
| R17 | Sampling keeps 1/N, counts dropped | ✓ | `core` tests |
| R18 | Bounded table, fail-open UNCHECKED | ✓ | `core` |
| R19 | Cold-path hazards UNCHECKED when stale | ✓ | `core` |
| R20 | Versioned table, atomic swap | ✓ | `core` |
| R21 | Rust passes golden corpus | ✓ | `corpus/MANIFEST.tsv`, `scripts/verify.sh`, `test_coverage=1.0` |
| R22 | Latency benchmark | ✓ | `core/examples/bench.rs`, `core/tests/no_alloc.rs` |
| R23 | Go core, no cgo | ✓ | `go/core` |
| R24 | Go ≡ Rust on same input | ✓ | `go/cmd/plausibility-conform`, `scripts/verify.sh` |
| R25 | Go OTel Collector processor | ✓ (deviation) | `go/processor/processor.go` attrs 21-32, panic recover 221/261; uses own OTLP model not pdata (SPEC §13) |
| R26 | `plausibility-ffi` C ABI + batch | ✓ | `crates/plausibility-ffi` + `include/plausibility.h` |
| R27 | Visualisation (SPA + WebSocket + replay) | ~ partial | `plausibility-viz/src/page.html` (SVG topology/canvas timeline/scoreboard); `src/main.rs:1-22` is a CLI that writes a static `view.html` for a recorded run, with **no HTTP server**, **no TypeScript SPA** and **no WebSocket** (SPEC §13) |
| R28 | Cold-path `plausibility-memory` service | ✓ | `crates/plausibility-memory` micro-batch ingest + published tables |
| R29 | ruVector pinned 36563ff, hazards 2/4/9 | ✓ **(fixed)** | `plausibility-memory/Cargo.toml:11` rev `36563ffdc72…`; `src/lib.rs` Coherence/zeroed (hz 2), `src/disagree.rs` (hz 4), minority-version (hz 9) |
| R30 | Hazard 10 canaries + CUSUM → DEGRADATION | ✓ | `plausibility-memory/src/drift.rs`, `lib.rs` DEGRADATION |
| R31 | Control contract JSON Schema | ✓ | `schemas/control-contract.schema.json` |
| R32 | `plausibility-control` MCP proxy gate | ✓ | `plausibility-control/src/lib.rs` Allow/Hold/Deny, permit/defer/deny gate |
| R33 | `plausibility-model` effect/error trend | ✓ | `plausibility-model/src/lib.rs` expected-effect + CUSUM |
| R34 | Lean 4 model under spec/lean | ✗ missing | no `spec/`, no `*.lean`; SPEC.md:296 §13 "not written" |
| R35 | README build/run/test + tests pass | ✓ | `README.md:35,70-74`; `test_coverage=1.0` |

## Build & Test

Per the skill, build/test were **not re-run** — scores are read from `scores.json`:

```text
test_coverage = 1.0     # build + all tests passed (86 test fns: 75 Rust + 11 Go)
code_quality  = 0.8333  # lint/quality
defect_rate   = 0.9841
```

Skipped tests: 2 Go conditional skips in `go/core/core_test.go:105,140`, both
guarding on a generated corpus that IS present in this archive, so they execute.

## Metrics

| Metric | Value |
|--------|-------|
| Crates (Rust) | 8 (`plausibility-core/-sim/-corpus/-memory/-control/-model/-viz/-ffi`) |
| Go packages | core, processor, cmd |
| Rust test functions | 75 |
| Go test functions | 11 |
| Conditional skips | 2 (corpus-guarded; run here) |
| test_coverage | 1.0 |

## Findings

Top 5 by severity (plus 1 info harness note) (full list in `findings.jsonl`):

1. [high] R34 — no Lean 4 model under spec/lean (CONFIRMED missing on re-check)
2. [medium] R27 — visualisation has no TypeScript SPA and no WebSocket live server (partial)
3. [low] R25 — Go processor emulates OTLP attributes rather than using Collector `pdata`
4. [low] Go corpus conformance test skips when corpus absent (`core_test.go:105`)
5. [low] Go random-stream differential test skips when streams absent (`core_test.go:140`)

## Reproduce

```bash
cd experiments/adrianco/experiment-106-plausibility-baseline/opus/runs/effort=low_language=rust_model=claude-opus-5-5_prompt=neutral/rep1
find . -name '*.lean' -not -path '*/target/*'      # R34: empty → no Lean model
ls -ld spec                                        # R34: No such file or directory
grep -n 'Lean model' SPEC.md                       # §13 documents the deviation
grep -n '36563ff' crates/plausibility-memory/Cargo.toml   # R29: ruVector pinned
find . -name '*.ts' | grep -v target               # R27: empty → no TS SPA
grep -rni websocket crates/plausibility-viz        # R27: empty → no WebSocket
grep -nE 'TcpListener|http' crates/plausibility-viz/src/main.rs  # R27: empty → no server
ls -la /opt/homebrew/bin/lean                      # toolchain installed after the run
cat scores.json                                    # test_coverage=1.0 (build+tests pass)
```
