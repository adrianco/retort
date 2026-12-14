# Evaluation: rung2-claude-haiku-5-5 / agent=claude-code effort=low language=rust model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

> **SECOND OPINION.** This re-checks a prior evaluation that scored
> `requirement_coverage=0.9714` and claimed **R29** was the sole unmet requirement.
> **Verdict: the first evaluation was correct.** R29's defining clause (cold path
> uses ruVector pinned at `36563ff`) is genuinely absent — verified below. All other
> 34 requirements hold. Re-scored coverage stands at **34/35 = 0.9714**.

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=neutral, stack=none
- **Status:** ok (repair task — builds and tests pass)
- **Requirements:** 34/35 implemented, 1 partial (R29), 0 missing
- **Tests:** build + all tests pass (`test_coverage=1.0` from `scores.json`); 114 Rust `#[test]` fns, Go + TS suites; 0 skipped / 0 `#[ignore]`
- **Build:** pass (from `scores.json` / `defect_rate=0.9969`) — not re-run per skill
- **Lint:** pass — `code_quality=0.8333` from `scores.json`
- **Architecture:** see `summary/index.md`
- **Findings:** 1 item in `findings.jsonl` (0 critical, 1 high)

## R29 re-check (the second-opinion question)

**Claim under review:** "Cold path does not use ruVector pinned at 36563ff; only in-crate trait implementations."

**Result: CONFIRMED — the first evaluator was right.** R29 has two testable halves:

1. *"Traits such as Topology, Coherence, Absence, Clusterer wrap ruVector crates pinned at 36563ff."* — **NOT met.**
   - `plausibility-memory/Cargo.toml` `[dependencies]` lists only `plausibility-core = { path = "../plausibility-core" }` — no ruVector crate, no git `rev = "36563ff"`.
   - `plausibility-memory/src/traits.rs:3`: *"The in-crate implementations below are used; no ruVector crate is linked (see README)."*
   - `README.md:80-81`: *"The ruVector dependency (ADR 10, pinned at `36563ff`) is not linked: it is not available offline here."* and `README.md:126`: *"The cold path does not use ruVector."*
   - A repo-wide grep for `ruvector`/`36563ff` finds matches only in docs/spec prose and these disclaimers — never a dependency edge.
2. *"zero-while-neighbours-busy, redundant-measure disagreement and version mismatch are detected."* — **met in-crate.**
   - `traits.rs:8-130` defines `Topology`, `Coherence`, `Absence`, `Clusterer` plus `StaticTopology`/`SimpleCoherence`/`MapClusterer`/`GapAbsence` impls.
   - `SimpleCoherence::zero_while_busy` (hazard 2), `::disagree` (hazard 4), cluster threshold-version mismatch (hazard 9) and CUSUM/canary (hazard 10) are wired through `plausibility-memory/src/lib.rs:6-7` and exercised by tests.

So the functional outcome (detection) works, but the requirement's defining architectural clause — reuse of ruVector pinned at a commit — is genuinely absent, and the agent documented it as an offline limitation rather than implementing it. Classified **partial**, counted as not-fully-implemented. This does not move the score: coverage is still 34/35.

## Requirements

All R1–R35 were re-checked structurally; `test_coverage=1.0` establishes the whole workspace builds and its tests pass. Only R29 is short.

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1–R3 | 16-byte verdict, flag assignment, SPEC.md | ✓ | `plausibility-core`, `SPEC.md` |
| R4–R9 | deterministic sim, zones, TOML scenarios, injectors, JSONL, scorer | ✓ | `plausibility-sim`, `scenarios/*.toml` (12), ground-truth + scorer |
| R10–R22 | Rust core: no-deps, observe/tick, integer arith, 7 checks, ladder, dedup/summary, sampling, bounded/fail-open, cold UNCHECKED, versioned thresholds, golden corpus, bench | ✓ | `plausibility-core` (empty `[dependencies]`), `corpus/` + `manifest.tsv`, bench |
| R23–R26 | Go port (no cgo), identical verdicts, OTel processor, C-ABI FFI | ✓ | `go/core/*.go`, `go/processor/*.go`, `conformance_test.go`, `plausibility-ffi` extern "C" |
| R27 | viz SPA + Rust server | ✓ | `viz/src/{topology,timeline,scoreboard}.ts`, `plausibility-viz` |
| R28 | cold-path service, bounded ring, versioned tables | ✓ | `plausibility-memory/src/{ring,lib}.rs` |
| **R29** | **cold path uses ruVector pinned at 36563ff + hazards 2/4/9** | **~ partial** | **detection in `traits.rs`/`lib.rs`; ruVector dependency ABSENT (Cargo.toml, traits.rs:3, README:80)** |
| R30 | hazard 10 canaries + CUSUM | ✓ | `plausibility-memory/src/drift.rs`, lib.rs |
| R31–R33 | control-contract schema, control filter, model filter | ✓ | `schemas/control-contract.schema.json`, `plausibility-control`, `plausibility-model` |
| R34 | Lean 4 executable model | ✓ | `spec/lean/{Main.lean,Plausibility/*.lean}` |
| R35 | README build/run/test; tests green | ✓ | `README.md`; `test_coverage=1.0` |

## Build & Test

Not re-run (per skill §2 — stored scores stand in). From `scores.json`:

```text
test_coverage   = 1.0      # build + all tests pass
defect_rate     = 0.9969   # build+test succeeded
code_quality    = 0.8333   # lint
idiomatic       = 0.85
maintainability = 0.6070
token_efficiency= 0.1343
```

Skip scan: 0 Rust `#[ignore]`, 0 Go `t.Skip`, 0 TS `.skip`/`xit`/`it.todo`.

## Metrics

| Metric | Value |
|--------|-------|
| Source LOC (.rs/.go/.ts/.lean, excl. target/node_modules/.lake) | 10,165 |
| Files (excl. build artifacts) | 186 |
| Rust crates | 7 (core, sim, ffi, memory, control, model, viz) |
| Rust `#[test]` fns | 114 |
| Scenarios | 12 (10 hazards + clean + spike_ladder) |
| Tests effective | all passing (skip ratio 0%) |

## Findings

1. [high] R29 — cold path does not link ruVector pinned at `36563ff`; only in-crate trait impls (detection logic present, dependency absent). See `findings.jsonl`.

## Reproduce

```bash
cd "experiments/adrianco/experiment-107-plausibility-ramp/ramp/rung2-claude-haiku-5-5/runs/agent=claude-code_effort=low_language=rust_model=claude-haiku-5-5_prompt=neutral_stack=none/rep1"
cat scores.json
cat plausibility-memory/Cargo.toml                 # [dependencies]: only plausibility-core
grep -rni "ruvector\|36563ff" --include="*.toml" --include="*.rs" .   # no dependency edge
sed -n '1,10p' plausibility-memory/src/traits.rs   # "no ruVector crate is linked"
sed -n '78,97p' plausibility-memory/src/traits.rs  # zero_while_busy / disagree (hazards 2,4)
```
