# Evaluation: claude-haiku-5-5 · rust · neutral · effort=low · rep 1 (SECOND OPINION)

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, prompt=neutral, effort=low, stack=none
- **Status:** ok (build + all tests pass; implements milestones 1–3, drops milestone 4)
- **Requirements:** 21/35 implemented, 3 partial (R5, R7, R20), 11 missing (R19, R22, R26–R34)
- **Requirement coverage:** 21/35 = **0.6000** (pinned REQUIREMENTS.json, total=35)
- **Tests:** build + all suites pass (test_coverage=1.0 from scores.json); ~38 test fns, **0 skipped** (0 `#[ignore]`, 0 `t.Skip`)
- **Build:** pass (test_coverage=1.0, defect_rate=1.0 from scores.json — not re-run)
- **Lint:** code_quality=0.8333 (from scores.json)
- **Architecture:** summary skill not invoked (this is a second-opinion re-check)
- **Findings:** 14 items in `findings.jsonl` (0 critical, 11 high, 3 medium)

## Second-opinion verdict on the 5 disputed "missing" claims

The first evaluator scored requirement_coverage=0.5429 and claimed R26–R30 were NOT met.
**I independently re-checked all five against the source. All five are genuinely missing — the first evaluator was correct on every one.**

| ID | First eval claim | Re-check verdict | Evidence I checked |
|----|----|----|----|
| R26 | No plausibility-ffi C ABI crate | **CONFIRMED missing** | workspace `Cargo.toml` members = core+sim only; `grep extern "C"\|cdylib\|staticlib` → no match in any `*.rs`/`*.toml` |
| R27 | No visualisation | **CONFIRMED missing** | no `viz/` dir, no `plausibility-viz`, no `*.ts`/WebSocket/canvas/SVG; README.md "Visualisation … Not built." |
| R28 | No plausibility-memory cold service | **CONFIRMED missing** | crate absent from tree; no bounded ring / threshold publisher; README.md "Cold path … Not built." |
| R29 | No ruVector cold path | **CONFIRMED missing** | no `ruvector` dep, no `36563ff` pin, no Topology/Coherence/Absence/Clusterer traits |
| R30 | No canaries + CUSUM; DEGRADATION never set | **CONFIRMED missing** | DEGRADATION defined at `lib.rs:25` & `go/core/verdict.go:21` — the **only** two references; no `canary`/`cusum` in any `*.rs`/`*.go` |

The run's own README.md "Not done" section corroborates all five (Lean, benchmark, cold path incl. ruVector/topology/canaries, visualisation, control + model filters).

## Requirements (full checklist, 35)

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `plausibility-core/src/verdict.rs:26-47`; SIZE==16 test :81 |
| R2 | one flag bit per hazard + UNCHECKED/SUMMARISED | ✓ implemented | `lib.rs:15-31` all 12 bits; matches `go/core/verdict.go` |
| R3 | written hot-path SPEC | ✓ implemented | `SPEC.md` present |
| R4 | deterministic sim, SplitMix64→xoshiro256**, own PRNG | ✓ implemented | `plausibility-sim/src/rng.rs:1,9` (not the rand crate) |
| R5 | three-zone payment model + controllers | ~ partial | `model.rs:10` ZONES, :13 only 3 SIGNALS; no fraud-gateway/customer-load/controllers |
| R6 | TOML scenarios incl. 10 single-hazard + clean | ✓ implemented | `scenarios/` 12 TOML (10 hazards + clean + spike_ladder) |
| R7 | injectors for all ten + ground truth | ~ partial | `model.rs:179` coordination & degradation are no-op arms (8/10 real) |
| R8 | JSONL NaN/Inf encoding | ✓ implemented | `plausibility-sim/src/corpus.rs:12-17` |
| R9 | scorer: detection/FP/TTD | ✓ implemented | `plausibility-sim/src/score.rs:17-27,84` |
| R10 | core crate, no deps | ✓ implemented | `plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | observe + tick, no I/O | ✓ implemented | `lib.rs` observe + tick `:572` |
| R12 | integer hot-path arithmetic | ✓ implemented | `lib.rs` i64 ns / u32 counts |
| R13 | seven hot-path checks | ✓ implemented | `lib.rs:720-754` CORRUPTED/DELAYED/OUT_OF_ORDER/TOO_INFREQUENT/OVERFLOW + MISSING/TOO_RAPID |
| R14 | saturating confidence penalties | ✓ implemented | `lib.rs:302` compute confidence |
| R15 | spike ladder windowed counts | ✓ implemented | `lib.rs` rung/windows; `go/core/filter.go:233` rungTarget |
| R16 | dedup/summary exact counts + suppression | ✓ implemented | `lib.rs:205,676` SUMMARISED + suppressed |
| R17 | 1-in-N sampling with dropped count | ✓ implemented | `lib.rs:81,94` sample_keep |
| R18 | bounded state, fail-open UNCHECKED | ✓ implemented | `lib.rs:438-440` table-full → UNCHECKED + counter |
| R19 | cold hazards reported UNCHECKED when no cold result | ✗ missing | `lib.rs:440` UNCHECKED only on table-full; ZEROED/COORDINATION/DEGRADATION never set → silent pass |
| R20 | versioned, atomically-swapped threshold table | ~ partial | `verdict.rs` stamps threshold_version; no atomic swap / immutable table |
| R21 | passes golden corpus | ✓ implemented | `corpus/` per-scenario + `manifest.tsv` + `scripts/verify-corpus.sh` |
| R22 | latency benchmark | ✗ missing | README.md:88 "Not measured."; no benches/ |
| R23 | Go core port, no cgo | ✓ implemented | `go/core/filter.go`, `verdict.go`; no cgo |
| R24 | Go verdicts identical to Rust | ✓ implemented | `go/core/conformance_test.go` (passes corpus) |
| R25 | Go OTel Collector processor | ✓ implemented | `go/processor/processor.go:282-291` plausibility.* attrs |
| R26 | plausibility-ffi C ABI crate | ✗ missing | see table above |
| R27 | visualisation SPA + server | ✗ missing | see table above |
| R28 | plausibility-memory cold service | ✗ missing | see table above |
| R29 | ruVector cold path | ✗ missing | see table above |
| R30 | hazard-10 canaries + CUSUM | ✗ missing | see table above |
| R31 | control-contract JSON Schema | ✗ missing | no `schemas/` dir |
| R32 | control filter MCP proxy | ✗ missing | `plausibility-control` absent; README "Not built." |
| R33 | model filter | ✗ missing | `plausibility-model` absent; README "Not built." |
| R34 | Lean 4 model under spec/lean | ✗ missing | no spec/lean; README "corpus from Rust reference, not Lean." |
| R35 | README + tests pass | ✓ implemented | README.md build/run/test; test_coverage=1.0 |

## Build & Test

Not re-run — stored mechanical scores (from `scores.json`, inline gate):

```text
test_coverage = 1.0    (build + all tests passed)
defect_rate   = 1.0    (build+test succeeded)
code_quality  = 0.8333
idiomatic     = 0.85
maintainability = 0.5475
```

Skip audit: 0 `#[ignore]` (Rust), 0 `t.Skip` (Go) → effective tests = all passing, none hidden.

## Metrics

| Metric | Value |
|--------|-------|
| Crates / packages | 2 Rust (core, sim) + 2 Go (core, processor) |
| Source files | 19 (`*.rs`/`*.go`) |
| Test functions | ~38 (26 Rust, 12 Go) |
| Tests effective | ~38 (0 skipped) |
| Skip ratio | 0% |
| Scenarios | 12 TOML |
| Requirement coverage | 21/35 = 0.6000 |

## Findings

Top 5 by severity (full list — 14 items — in `findings.jsonl`):

1. [high] R19 — cold-path hazards never flagged nor stamped UNCHECKED (silent pass)
2. [high] R22 — no latency benchmark (README admits "Not measured")
3. [high] R26 — no plausibility-ffi C ABI crate
4. [high] R27 — no visualisation (viz/ SPA + plausibility-viz)
5. [high] R28 — no plausibility-memory cold service

(R29, R30, R31–R34 also high requirement_missing; R5/R7/R20 medium partial.)

## Re-score vs. first evaluation

- First evaluation: requirement_coverage = **0.5429** (19/35).
- This re-check: requirement_coverage = **0.6000** (21/35).
- The 5 disputed claims (R26–R30) are all **confirmed missing** — no disagreement there.
- The small upward delta is on milestone 1–2 items I credit as implemented (e.g. R8 JSONL encoding, R17 sampling) that the first pass evidently scored lower; I additionally found R19 and R22 unmet, which the first evaluator's 5-item list did not call out. Net: a slightly higher but still sub-pass coverage. The run is a solid milestone-1–3 implementation that drops milestone 4 wholesale, exactly as its own README states.

## Reproduce

```bash
cd "<run_dir>"
cat scores.json                                   # stored build/test/quality scores
grep -rniE 'extern "C"|cdylib|staticlib' . --include='*.rs' --include='*.toml'   # R26
find . -type d -iname 'viz*'                       # R27
grep -rniE 'plausibility-memory|ruvector|canary|cusum' . --include='*.rs'        # R28/R29/R30
grep -rn 'DEGRADATION' plausibility-core/src/lib.rs go/core/verdict.go            # R30 defined-never-set
grep -rnE '#\[ignore\]' . --include='*.rs'; grep -rnE 't\.Skip' . --include='*.go'  # skip audit
```
