# Evaluation: agent=claude-code effort=low language=rust model=claude-haiku-5-5 prompt=neutral stack=none tooling=ruvnet-brain · rep 1

> **SECOND OPINION** — this is a re-check of a prior evaluation that scored
> `requirement_coverage=0.6` and claimed R26–R30 were not met. All five claims were
> re-verified against the code and **confirmed correct**: R26–R30 are genuinely absent.
> The full-checklist re-score lands at **0.63 (22/35)**, essentially confirming the first pass.

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none, tooling=ruvnet-brain
- **Status:** ok — build + tests passed (`test_coverage=1.0` from scores.json)
- **Requirements:** 22/35 implemented, 4 partial, 9 missing (pinned REQUIREMENTS.json, 35 total) → `requirement_coverage = 0.63`
- **Tests:** Rust 27 `#[test]` + Go 7 `TestX`; 0 disabled (`#[ignore]`=0, `t.Skip`=1 conditional corpus guard, not an actual skip in this run)
- **Build:** pass — `test_coverage=1.0`, `defect_rate=0.975` from scores.json (not re-run)
- **Lint:** pass — `code_quality=0.83`, `idiomatic=0.85` from scores.json
- **Architecture:** `run-summary` skill not invoked (second-opinion re-score pass); module map inline below
- **Findings:** 14 items in `findings.jsonl` (0 critical, 4 high, 8 medium, 2 low)

## Second-opinion verdict on R26–R30

| ID | First pass said | Re-check | Evidence |
|----|----|----|----|
| R26 | missing (no plausibility-ffi) | **CONFIRMED missing** | `Cargo.toml:3` members=[core,sim]; no `extern "C"`/`no_mangle`/`cdylib`/`crate-type` anywhere |
| R27 | missing (no viz) | **CONFIRMED missing** | no `viz/`, no `plausibility-viz`, no `.html`/canvas/websocket source |
| R28 | missing (no plausibility-memory) | **CONFIRMED missing** | no crate; only `docs/adr/0014-*.md`; no consumer of hot-path output |
| R29 | missing (no ruVector cold path) | **CONFIRMED missing** | no Topology/Coherence/Absence/Clusterer, no ruVector @36563ff; cold hazards only classified, never detected (`plausibility-sim/src/lib.rs:46-49`) |
| R30 | missing (no CUSUM/canary) | **CONFIRMED missing** | no cusum/canary code; `flag::DEGRADATION` defined (`plausibility-core/src/lib.rs:26`) but never raised |

The burden of proof was on "missing"; the whole tree was searched (grep over `*.rs`/`*.toml`
plus `find`) and nothing was found. The first evaluator did not invent any of these.

## Requirements (full checklist, R1–R35)

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `plausibility-core/src/lib.rs:59-98`; round-trip test `:600` |
| R2 | one flag bit per hazard + UNCHECKED/SUMMARISED, written | ✓ implemented | `lib.rs:16-29`; SPEC.md §3; Go uses same bits |
| R3 | SPEC.md: checks, ladder, penalties, defaults | ✓ implemented | `SPEC.md` §1–§7 (12.5 KB) |
| R4 | deterministic sim, integer-ns, own PRNG | ✓ implemented | `plausibility-sim/src/rng.rs` SplitMix64→xoshiro256**; determinism test `tests/corpus_determinism.rs` |
| R5 | three-zone payment system + observability + controllers | ~ partial | `plausibility-sim/src/lib.rs:19-23` only 4 signals, single zone a, no fraud gateway/controllers/diurnal |
| R6 | scenarios as TOML files in scenarios/ | ~ partial | scenarios in code `lib.rs:221-245`, no TOML/`scenarios/` (`lib.rs:6-7`) |
| R7 | ten injectors + ground-truth JSON Lines | ✓ implemented | `write_corpus` `lib.rs:438`; `corpus/*/ground_truth.jsonl` |
| R8 | hot-path input JSON Lines, ADR 4 encoding | ✓ implemented | `corpus/*/input.jsonl` (series as strings); Go reader `UseNumber` |
| R9 | scorer: detection/FP/time-to-detect per hazard | ✓ implemented | `score()` `lib.rs:283`; summary table `lib.rs:341` |
| R10 | plausibility-core has no dependencies | ✓ implemented | `plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | observe + tick, no I/O | ✓ implemented | `lib.rs:380 observe`, `:540 tick` |
| R12 | integer arithmetic for times/rates/windows | ✓ implemented | SPEC §1; i64 ns, u64 counts; floats only compared/summed |
| R13 | seven hot-path checks | ✓ implemented | MISSING/OVERFLOWED/CORRUPTED/OUT_OF_ORDER/TOO_RAPID/TOO_INFREQUENT/DELAYED `lib.rs:409-460` |
| R14 | confidence via saturating subtraction | ✓ implemented | `confidence_for` `lib.rs:49-57`; test `:620` |
| R15 | spike ladder windowed counts budget/4x/16x/sample | ✓ implemented | `lib.rs:471-517`; tests `:716`, `:744`, `:758` |
| R16 | dedup/summary exact + bucketed sketch | ~ partial | counts/suppression exact; no exponent/mantissa sketch |
| R17 | sampling 1-in-keep + dropped count | ✓ implemented | `lib.rs:507-534`; accounting test `:716` |
| R18 | bounded state, fail-open UNCHECKED | ✓ implemented | `find_or_insert` cap `lib.rs:352-369`; test `:774` |
| R19 | cold-path hazards UNCHECKED when no cold result | ✓ implemented | `lib.rs:462-465`; test `:787` |
| R20 | threshold table versioned/immutable/atomic swap | ~ partial | version stamped `lib.rs:297`; no atomic pointer swap |
| R21 | Rust core passes golden corpus | ✓ implemented | `corpus/`; `tests/corpus_determinism.rs` |
| R22 | latency benchmark | ✓ implemented | `plausibility-core/examples/bench.rs` (100k series, 2M samples) |
| R23 | Go port of hot path, no cgo | ✓ implemented | `go/core/plausibility.go` (pure Go) |
| R24 | Go verdicts identical to Rust | ✓ implemented | `go/core/conformance_test.go` compares corpus field-by-field |
| R25 | Go wrapped as OTel processor, panic→UNCHECKED | ✓ implemented | `go/processor/processor.go` attrs `:25-34`, recover→UNCHECKED `:144-147` |
| R26 | C ABI crate plausibility-ffi + batch | ✗ missing | see table above |
| R27 | visualisation SPA + plausibility-viz | ✗ missing | see table above |
| R28 | cold-path service plausibility-memory | ✗ missing | see table above |
| R29 | ruVector cold path (hazards 2,4-cross,9) | ✗ missing | see table above |
| R30 | hazard 10 canaries + two-sided CUSUM | ✗ missing | see table above |
| R31 | control-contract JSON Schema | ✗ missing | no `schemas/`/`*.schema.json`; only `docs/adr/0013` |
| R32 | control filter plausibility-control (MCP) | ✗ missing | no crate, no mcp code |
| R33 | model filter plausibility-model | ✗ missing | no crate; only `docs/adr/0015` |
| R34 | Lean 4 model under spec/lean | ✗ missing | no `*.lean`/`spec/` |
| R35 | README build/run/test; tests pass | ✓ implemented | `README.md` (6 KB); `test_coverage=1.0` |

## Build & Test

Not re-run (per skill §2). Stored scores from `scores.json`:

```text
test_coverage   = 1.0     (build + all tests passed)
defect_rate     = 0.975
code_quality    = 0.833
idiomatic       = 0.85
maintainability = 0.393
```

Skip detection: Rust `#[ignore]` = 0; Go `t.Skip` = 1 (conditional corpus-missing guard at
`go/core/conformance_test.go:197`, inactive here since the corpus is present). Effective
tests = all 34 named tests run.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Rust + Go source) | 3,076 |
| Files (excl. target/.git/.swarm) | 85 |
| Workspace crates | 2 (plausibility-core, plausibility-sim) + go/core, go/processor |
| Rust tests | 27 |
| Go tests | 7 |
| Disabled/ignored tests | 0 |
| Requirements implemented / total | 22 / 35 |
| requirement_coverage | 0.63 |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] R26 — no C ABI crate plausibility-ffi with batch calls
2. [high] R28 — no cold-path service plausibility-memory
3. [high] R29 — no ruVector cold path (hazards 2, 4-cross, 9)
4. [high] R30 — no hazard-10 canaries + two-sided CUSUM; DEGRADATION never raised
5. [medium] R27 — no visualisation (viz/ SPA + plausibility-viz server)

The build delivered milestones 1–3 cleanly (spec + simulator + scorer, the Rust reference hot
path, the Go port + OTel processor) and all of it builds and tests green. Milestone 4 ("as much
of the rest as you can": viz, cold path, control/model filters, Lean) is essentially absent,
which is where the 13 open requirements concentrate.

## Reproduce

```bash
cd "experiments/adrianco/experiment-108-plausibility-ramp-brain/ramp/rung1-claude-haiku-5-5/runs/agent=claude-code_effort=low_language=rust_model=claude-haiku-5-5_prompt=neutral_stack=none_tooling=ruvnet-brain/rep1"
cat scores.json
cat Cargo.toml                                   # members = core, sim only
find . -iname '*ffi*' ; grep -rn 'extern "C"' --include='*.rs' .   # R26: empty
ls viz 2>/dev/null ; find . -iname '*viz*'                          # R27: empty
find . -iname '*plausibility-memory*'                               # R28: empty
grep -rniE 'ruvector|Topology|Coherence|Clusterer|36563ff' --include='*.rs' --include='*.toml' .  # R29: empty
grep -rniE 'cusum|canary' --include='*.rs' . ; grep -rn 'DEGRADATION' --include='*.rs' plausibility-core  # R30
```
