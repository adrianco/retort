# Evaluation: agent=codex effort=low language=rust model=gpt-6.1-terra prompt=neutral stack=none · rep 1

> **Second-opinion re-check.** A first evaluation scored `requirement_coverage=0.4286`
> and flagged R5, R8, R21, R23, R24 as missing. I independently searched the tree for
> each. **All five are genuinely absent — the first evaluator was correct on every one.**
> See the per-claim verdicts below.

## Summary

- **Factors:** language=rust, agent=codex, model=gpt-6.1-terra, effort=low, prompt=neutral, stack=none
- **Status:** failed (spec conformance — this is a REPAIR task requiring ALL 35 requirements; 15 are missing and 4 partial). Build + tests pass.
- **Requirements:** 16/35 implemented, 4 partial, 15 missing
- **Tests:** 4 passed / 0 failed / 0 skipped (4 effective) — `test_coverage=1.0` from scores.json
- **Build:** pass — `test_coverage=1.0`/`defect_rate=0.968` from scores.json (not re-run)
- **Lint:** pass — `code_quality=0.833` from scores.json
- **Architecture:** two-crate workspace (`plausibility-core` hot path + `plausibility-sim` driver); milestones 3–4 (Go port, cold path, control/model filters, viz, Lean, FFI) absent
- **Findings:** 19 items in `findings.jsonl` (0 critical, 6 high, 13 medium)

## Second-opinion verdicts on the five disputed claims

| ID | First eval said | My verdict | What I checked |
|----|----|----|----|
| R5 | missing | **CONFIRMED missing** | `plausibility-sim/src/main.rs:76-128` emits a fixed 3-series stream; no zones a/b/c, no components, no observability path, no controllers |
| R8 | missing | **CONFIRMED missing** | Samples built in-process (`main.rs:103-127`); no JSONL reader; only NaN use is a unit test (`lib.rs:384`); `find *.jsonl` → none |
| R21 | missing | **CONFIRMED missing** | No `input.jsonl`/`expected.jsonl`/manifest anywhere; `README.md:22` admits no golden-corpus generator |
| R23 | missing | **CONFIRMED missing** | No `.go`/`go.mod`/`go.sum`/`go/` in tree; workspace has only the two Rust crates |
| R24 | missing | **CONFIRMED missing** | No Go impl and no cross-language comparison test |

Burden-of-proof met: I searched for Go sources, JSONL corpus files, and JSONL/NaN/Inf
readers across the whole tree (excluding `target/`) and found none.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR-2 layout | ✓ implemented | `plausibility-core/src/lib.rs:14-52` struct + `bytes`/`from_bytes`; test `layout_and_checks` (lib.rs:366) round-trips & asserts size 16 |
| R2 | Flags: 10 hazards + UNCHECKED + SUMMARISED, written | ✓ implemented | `lib.rs:2-13` constants; `SPEC.md:3-9` fixes each bit (Go absence scored under R23) |
| R3 | SPEC.md: checks/ladder/penalties/defaults | ✓ implemented | `SPEC.md:1-30` covers all |
| R4 | Deterministic DES, integer-ns, own PRNG | ✓ implemented | `main.rs:4-28` SplitMix64-seeded xoshiro256**; `BinaryHeap` ordered by (time,seq,id); test `rng_reproducible` (main.rs:151) |
| R5 | Three-zone payment sim + observability + controllers | ✗ missing | `main.rs:76-128` fixed 3-series stream; no zones/components/controllers |
| R6 | Scenario TOMLs: seed/duration/load + 10 hazards + clean | ✓ implemented | `scenarios/` has 11 TOMLs (10 hazards + clean), each with seed/duration_seconds/load/hazard |
| R7 | Injector per hazard + ground-truth JSONL | ~ partial | `main.rs:111-124` injects ~8 hazards, not 9/10; ground truth is one line (main.rs:95) |
| R8 | JSONL input reader, ADR-4 encoding | ✗ missing | no JSONL/NaN/Inf reader; samples built in-process |
| R9 | Scorer: detection/FP/time-to-detect per ADR-12 | ~ partial | `main.rs:130-146` single-hazard score line, not per-hazard rates |
| R10 | `plausibility-core` no deps | ✓ implemented | `plausibility-core/Cargo.toml` has no `[dependencies]` |
| R11 | observe + tick/staleness, no I/O | ✓ implemented | `lib.rs:145-319` `observe`/`tick`/`flush`, no I/O |
| R12 | Integer arithmetic; values only compared | ✓ implemented | times i64, counts u64; only float ops are max_step sub (lib.rs:196) and summary sum (lib.rs:265) per ADR-5 |
| R13 | Seven hot-path checks | ✓ implemented | `lib.rs:189-245` missing/overflow/corrupt/ooo/too-rapid/infrequent/delayed; tested lib.rs:416 |
| R14 | Confidence = saturating integer penalties | ✓ implemented | `lib.rs:53-55` 255 − 32·popcount, saturating |
| R15 | Spike ladder windowed counts | ✓ implemented | `lib.rs:216-245` budget/4×/16×/sample, de-escalate 1 rung/window, global→TOO_RAPID |
| R16 | Dedup/summary exact counts + sketch | ~ partial | counts/sum/min/max/suppressed kept (lib.rs:261-272) but no bucketed sketch (README:27) |
| R17 | Sampling keeps 1-in-N, reports dropped | ✓ implemented | `lib.rs:274-296`; test `accounting_and_stale` sums 1+suppressed=inputs |
| R18 | Bounded state, fail-open UNCHECKED + count | ✓ implemented | `lib.rs:166-170` cap reached → `rejected++` + UNCHECKED; tested lib.rs:443 |
| R19 | Cold hazards UNCHECKED when no valid cold result | ✓ implemented | `lib.rs:211-215` UNCHECKED unless within cold_valid_until_ns |
| R20 | Versioned table, atomic swap, version in verdict | ~ partial | version stamped (lib.rs:348) but no atomic pointer swap; Config by value (lib.rs:133) |
| R21 | Golden corpus + conformance test | ✗ missing | no corpus files or manifest anywhere |
| R22 | Hot-path latency benchmark | ✓ implemented | `plausibility-core/examples/latency.rs` p99 over 100k series |
| R23 | Native Go port (`go/core`), no cgo | ✗ missing | no Go source anywhere |
| R24 | Go/Rust differential verdicts | ✗ missing | no Go impl, no comparison test |
| R25 | Go OTel Collector processor | ✗ missing | no go/processor; README:30 |
| R26 | C ABI crate `plausibility-ffi` | ✗ missing | not in workspace |
| R27 | Visualisation (viz/ SPA + plausibility-viz) | ✗ missing | no viz/ |
| R28 | Cold-path service `plausibility-memory` | ✗ missing | no crate |
| R29 | ruVector cold-path traits, hazards 2/4/9 | ✗ missing | no ruVector, no traits |
| R30 | Hazard-10 canaries + CUSUM → DEGRADATION | ✗ missing | DEGRADATION bit never raised |
| R31 | Control-contract JSON Schema | ✗ missing | no schemas/ |
| R32 | Control filter `plausibility-control` (MCP) | ✗ missing | no crate |
| R33 | Model filter `plausibility-model` | ✗ missing | no crate |
| R34 | Lean 4 model under spec/lean | ✗ missing | no spec/lean |
| R35 | README build/run/test + tests pass | ✓ implemented | `README.md:7-12` commands; `test_coverage=1.0` |

## Build & Test

Not re-run — read from `scores.json` (inline gate during `retort run`):

```text
test_coverage = 1.0    # cargo build + cargo test: all 4 tests pass
defect_rate   = 0.968
code_quality  = 0.833  # lint
idiomatic     = 0.72
maintainability = 0.230
```

Tests (all pass, 0 skipped): `plausibility-core` `layout_and_checks`,
`accounting_and_stale`, `capacity_overflow_and_local_hazards`;
`plausibility-sim` `rng_reproducible`.

## Metrics

| Metric | Value |
|--------|-------|
| Source files (Rust) | 3 (`lib.rs`, `main.rs`, `latency.rs`) |
| Lines of code (source) | ~632 |
| Crates in workspace | 2 (core + sim) |
| Dependencies | 0 (core); none in either Cargo.toml |
| Tests total | 4 |
| Tests effective | 4 |
| Skip ratio | 0% |
| Scenario TOMLs | 11 |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] R5 — No three-zone payment-system simulator with observability path and controllers
2. [high] R8 — No JSON Lines hot-path input reader with ADR-4 encoding
3. [high] R21 — No golden corpus (input.jsonl + expected.jsonl) nor conformance test
4. [high] R23 — No native Go port of the hot path (go/core)
5. [high] R24 — No Rust/Go differential verdict comparison

## Re-score

- **requirement_coverage = 16/35 = 0.4571** (implemented ÷ total; 4 partial and 15 missing excluded).
- This is close to the first evaluator's `0.4286`; my count credits one more as implemented
  (the repair added the `scenarios/` TOMLs the prior attempt lacked, satisfying R6).
- Verdict unchanged: this REPAIR run **fails** — milestones 3–4 are entirely absent and
  milestones 1–2 have gaps (R7, R9, R16, R20), even though the Rust hot path builds and
  its 4 tests pass.

## Reproduce

```bash
cd /Users/adriancockcroft/code/retort/experiments/adrianco/experiment-107-plausibility-ramp/ramp/rung3-gpt-6.1-terra/runs/agent=codex_effort=low_language=rust_model=gpt-6.1-terra_prompt=neutral_stack=none/rep1
find . -path ./target -prune -o \( -name '*.go' -o -name 'go.mod' \) -print   # R23/R24: none
find . -path ./target -prune -o -name '*.jsonl' -print                        # R21: none
grep -rniE 'NaN|\+Inf|-Inf|jsonl|BufRead' --include='*.rs' . | grep -v target # R8: only a test
cat scores.json                                                               # build/test/lint
```
