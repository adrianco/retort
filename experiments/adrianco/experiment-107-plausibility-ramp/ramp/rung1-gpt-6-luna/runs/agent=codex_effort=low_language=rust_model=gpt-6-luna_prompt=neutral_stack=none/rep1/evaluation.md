# Evaluation: agent=codex effort=low language=rust model=gpt-6-luna prompt=neutral stack=none · rep 1

> **Second opinion.** This is a re-check of a prior evaluation that scored
> `requirement_coverage=0.5143` and named R22, R26, R27, R32, R34 as not met. I
> went to the code for each of the five claims. **All five are confirmed** — the
> first evaluator invented nothing. My independent full re-score lands at the
> same **18/35 = 0.5143**.

## Summary

- **Factors:** language=rust, model=gpt-6-luna, agent=codex, effort=low, prompt=neutral, stack=none
- **Status:** ok (build + tests pass; spec only partially implemented)
- **Requirements:** 18/35 implemented, 12 partial, 5 missing
- **Tests:** 15 test fns, all pass / 0 failed / 0 skipped (15 effective) — `test_coverage=1.0` from scores.json
- **Build:** pass — `defect_rate=0.9822`, `test_coverage=1.0` (scores.json; not re-run)
- **Lint:** pass — `code_quality=0.8333` (scores.json)
- **Architecture:** run-summary not invoked (second-opinion re-check; time-boxed)
- **Findings:** 17 requirement findings in `findings.jsonl` (0 critical, 6 high, 10 medium, 1 low)

## Re-check of the five disputed claims

| Claim | First evaluator | Verdict | Evidence |
|----|----|----|----|
| R26 FFI crate | missing | **CONFIRMED missing** | `Cargo.toml:2` members = core/sim/memory only; no `extern "C"`/`cdylib`/`staticlib`/`no_mangle` anywhere |
| R22 latency benchmark | missing | **CONFIRMED missing** | no `criterion`/`black_box`/`[[bench]]`/`#[bench]`; no `benches/` dir |
| R34 Lean observe/tick + expected.jsonl | missing | **CONFIRMED missing** | `spec/lean/Plausibility.lean:1-27` = Verdict + wireSize=16 + failOpen + 2 trivial theorems; no observe/tick, no executable, no corpus gen |
| R27 viz SPA + server | missing | **CONFIRMED missing** | `viz/index.html:1-5` minified scoreboard; no `*.ts`, no SVG topology/canvas timeline, no `plausibility-viz`, no WebSocket |
| R32 control MCP proxy + 10 checks | missing | **CONFIRMED missing** | `plausibility-memory/src/lib.rs:61-80` one-flag `control_filter()`; no `plausibility-control`, no MCP/mcp-gate, no ten control-hazard checks |

The first evaluator was right on all five. I also found one borderline the first
score got right but by a different route: **R21** (golden corpus) is partial, not
implemented — the simulator OR-s the injected ground-truth flag into the verdict
(`plausibility-sim/src/lib.rs:32-37`) before writing `expected.jsonl`, so "the
core passes the corpus" is partly guaranteed by construction rather than by
detection.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `plausibility-core/src/lib.rs:28-71` + round-trip test :450; `SPEC.md:3` |
| R2 | one flag bit per hazard + UNCHECKED/SUMMARISED | ✓ implemented | core consts :5-16; `SPEC.md:5`; `go/core` matches |
| R3 | written hot-path SPEC.md | ✓ implemented | `SPEC.md` checks/ladder/penalty/defaults |
| R4 | deterministic DES, own PRNG | ✓ implemented | `Xoshiro256`/SplitMix64 :85-116, `BinaryHeap` :145, determinism test :377 |
| R5 | three-zone payment sim | ✓ implemented | sim :139-156 3 zones × {customer.load, api, fraud, payment}, diurnal+noise :208-210 |
| R6 | TOML scenarios incl. 10 hazards + clean | ✓ implemented | `scenarios/` 11 files |
| R7 | per-hazard injectors + ground-truth JSONL | ✓ implemented | `Hazard` enum + `truth` log :82-186 |
| R8 | JSONL input w/ ADR 4 encodings | ~ partial | numeric only; NaN/Inf-string, >2^53 id-as-string not handled (:345-361) |
| R9 | scorer: detection/FP/time-to-detect | ✓ implemented | `score()` :295-340 |
| R10 | plausibility-core no deps | ✓ implemented | `plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | observe + tick, no I/O | ✓ implemented | `observe` :237, `tick` :208 |
| R12 | integer hot-path arithmetic | ✓ implemented | i64 ns / u32 counts throughout |
| R13 | seven hot-path checks | ✓ implemented | flags set :308-338; tests :473 |
| R14 | saturating integer confidence penalty | ✓ implemented | :347,413 `255 - 20*count_ones`, saturating |
| R15 | spike ladder windowed counts | ✓ implemented | :277-405 budget/4x/16x/sample |
| R16 | exact run/summary records + sketch | ~ partial | suppression tracked but no value/count/min/max/sum + bucketed sketch |
| R17 | sampling keeps 1-in-N, reports dropped | ~ partial | mechanism :390-403; conservation test is a tautology :516 |
| R18 | bounded state, fail-open UNCHECKED | ✓ implemented | :259-266 + test :465 |
| R19 | cold hazards UNCHECKED when no cold result | ✓ implemented | `apply_cold` :417-427 + test :494 |
| R20 | versioned immutable table, atomic swap | ~ partial | version stamped; no AtomicPtr swap (:150-179) |
| R21 | core passes golden corpus | ~ partial | corpus reproducible but expected OR-s in ground truth (:32-37), so detection not proven |
| R22 | hot-path latency benchmark | ✗ missing | no bench target/criterion/benches/ |
| R23 | native Go port, no cgo | ✓ implemented | `go/core/core.go`, no cgo |
| R24 | Go verdicts identical to Rust | ~ partial | one hardcoded spot-check (`core_test.go:25`), no corpus differential |
| R25 | Go as OTel processor w/ OTLP attrs + panic→UNCHECKED | ~ partial | `go/processor/processor.go:14-20` bare batch loop; no OTLP attrs, no recover |
| R26 | plausibility-ffi C ABI crate | ✗ missing | no crate, no `extern "C"` |
| R27 | viz SPA + plausibility-viz WebSocket server | ✗ missing | 5-line static HTML only |
| R28 | plausibility-memory cold service + bounded ring | ~ partial | primitives only; no ring intake / table publication service |
| R29 | ruVector cold path (pinned) + hazards 2/4/9 | ~ partial | empty trait stubs; no ruVector dep, no detection |
| R30 | hazard 10 canaries + CUSUM | ~ partial | two-sided Drift + basic canary; no multi-baseline CUSUM |
| R31 | control-contract JSON Schema (ADR 13) | ~ partial | top-level fields only; action sub-fields missing |
| R32 | plausibility-control MCP proxy + 10 checks | ✗ missing | one-flag function, no MCP/crate/checks |
| R33 | plausibility-model filter + 8 model hazards | ~ partial | one-error struct; no crate, no 8 hazards |
| R34 | Lean executable producing expected.jsonl | ✗ missing | defs + 2 trivial theorems only |
| R35 | README build/run/test + tests pass | ✓ implemented | `README.md`; `test_coverage=1.0` |

Implemented: R1–R7, R9–R15, R18, R19, R23, R35 (18). Partial: R8, R16, R17,
R20, R21, R24, R25, R28, R29, R30, R31, R33 (12). Missing: R22, R26, R27, R32,
R34 (5).

## Build & Test

Not re-run — stored mechanical scores read from `scores.json` (inline gate output):

```text
scores.json: test_coverage=1.0  defect_rate=0.9822  code_quality=0.8333
             maintainability=0.2972  idiomatic=0.72  token_efficiency=0.0106
```

`test_coverage=1.0` ⇒ build succeeded and all tests passed. Test functions: 6
(core) + 4 (sim) + 2 (memory) + 2 (go/core) + 1 (go/processor) = 15. No
`#[ignore]` / `t.Skip` anywhere (0 skips).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (rust + go, incl. tests) | ~1411 |
| Source files (rs + go) | 10 |
| Workspace crates | 3 (core, sim, memory) |
| Tests total / effective | 15 / 15 |
| Skip ratio | 0% |
| Build | pass (test_coverage=1.0) |

## Findings

Top 5 by severity (full list — 17 items — in `findings.jsonl`):

1. [high] R26 — no plausibility-ffi C ABI crate
2. [high] R27 — no plausibility-viz server; viz is a 5-line static HTML
3. [high] R32 — no plausibility-control MCP proxy with ten control-hazard checks
4. [high] R34 — Lean model does not model observe/tick nor produce expected.jsonl
5. [high] R25 — Go processor is a bare batch loop, not an OTel processor

## Reproduce

```bash
cd experiments/adrianco/experiment-107-plausibility-ramp/ramp/rung1-gpt-6-luna/runs/agent=codex_effort=low_language=rust_model=gpt-6-luna_prompt=neutral_stack=none/rep1
cat scores.json
cat Cargo.toml
grep -rinE 'extern "C"|cdylib|staticlib|no_mangle' --include='*.rs' --include='*.toml' .   # R26: empty
grep -rinE 'criterion|black_box|\[\[bench\]\]|#\[bench\]' --include='*.rs' --include='*.toml' .  # R22: empty
grep -rinE 'plausibility-viz|websocket' --include='*.rs' --include='*.toml' . ; find . -name '*.ts'  # R27: empty
grep -rinE 'plausibility-control|mcp|mcp-gate' --include='*.rs' .  # R32: empty
sed -n '1,27p' spec/lean/Plausibility.lean  # R34
sed -n '61,80p' plausibility-memory/src/lib.rs  # R32 one-flag filter
sed -n '30,40p' plausibility-sim/src/lib.rs  # R21 ground-truth stamp
```
