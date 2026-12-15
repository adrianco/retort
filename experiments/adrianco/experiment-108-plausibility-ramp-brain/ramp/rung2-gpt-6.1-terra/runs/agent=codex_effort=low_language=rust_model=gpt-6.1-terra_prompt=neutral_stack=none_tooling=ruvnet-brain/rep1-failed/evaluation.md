# Evaluation: agent=codex effort=low language=rust model=gpt-6.1-terra prompt=neutral stack=none tooling=ruvnet-brain · rep 1

> **Second opinion.** This re-checks a prior evaluation that scored
> `requirement_coverage = 0.3714` and claimed R5, R6, R7, R8 and R16 were not met.
> I verified each disputed claim against the source. **All five hold: the
> implementations are genuinely absent.** The first evaluator was correct, and
> the full re-score lands at the same 13/35 = 0.3714.

## Summary

- **Factors:** language=rust, model=gpt-6.1-terra, agent=codex, effort=low, prompt=neutral, stack=none, tooling=ruvnet-brain
- **Status:** ok (builds and tests pass) — but a milestone-2 prototype; 20 of 35 spec requirements unimplemented
- **Requirements:** 13/35 implemented, 2 partial, 20 missing
- **Tests:** 5 passed / 0 failed / 0 skipped (5 effective) — `test_coverage=1.0` from scores.json
- **Build:** pass (`test_coverage=1.0` ⇒ build + tests ran green; not re-run per skill step 2)
- **Lint:** pass — `code_quality=0.8333` from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 22 items in `findings.jsonl` (20 high, 2 medium)

## Second-opinion verdict on the five disputed claims

| ID | First evaluator said | My re-check | Verdict |
|----|----|----|----|
| R5 | three-zone topology not modelled | sim/lib.rs:94-134 emits 3 bare zone series of `100.0+(rng%10)`; no components, zones a/b/c, observability path, diurnal load, logs/traces. README admits it. | **Confirmed missing** |
| R6 | no TOML scenarios, only hardcoded | no `scenarios/`, no `*.toml` except Cargo manifests; main.rs:24 accepts only `clean`/`delay`. | **Confirmed missing** |
| R7 | one injector, no ground-truth JSONL | sim/lib.rs:106-114 hardcodes a single DELAYED injection; no other injectors; nothing writes JSONL ground truth. | **Confirmed missing** |
| R8 | no JSONL hot-path stream | no JSONL reader; samples built in-memory (sim/lib.rs:115-132); no NaN/±Inf or >2^53 id handling. | **Confirmed missing** |
| R16 | no dedup/summary, suppression never surfaced | core/lib.rs:33 always `suppressed=0`; SUMMARISED (lib.rs:13) declared but never set; SPEC.md:26 says "no suppression or aggregation occurs". | **Confirmed missing** |

The first evaluator did not invent any of these. The burden-of-proof default (claims that something is missing are usually the error) does not rescue this run — the gaps are real and, in several cases, admitted verbatim in the run's own README.md and SPEC.md.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `plausibility-core/src/lib.rs:15-52`; `to_bytes` LE, bits 12-15 masked (`&0x0fff`), `wire` test asserts bytes + `size_of==16` (lib.rs:256-263). No decode round-trip, but layout+encode correct. |
| R2 | one flag bit per hazard + UNCHECKED/SUMMARISED, written | ✓ implemented | `plausibility-core/src/lib.rs:2-13`; documented in SPEC.md. |
| R3 | written hot-path SPEC.md | ✓ implemented | `SPEC.md` covers checks, ladder, penalty (−32/hazard), defaults. |
| R4 | deterministic DES, integer-ns time, in-crate PRNG | ✓ implemented | `plausibility-sim/src/lib.rs:4-29` SplitMix64→xoshiro256** (not `rand`); BinaryHeap PQ (line 96); determinism test (line 138). |
| R5 | three-zone payment topology + observability | ✗ missing | see table above — `plausibility-sim/src/lib.rs:94-134`. |
| R6 | TOML scenarios + ten single-hazard scenarios | ✗ missing | no `scenarios/`; `plausibility-sim/src/main.rs:24`. |
| R7 | ten injectors + ground-truth JSONL | ✗ missing | `plausibility-sim/src/lib.rs:106-114`. |
| R8 | JSONL hot-path stream, ADR 4 encoding | ✗ missing | no reader; `plausibility-sim/src/lib.rs:115-132`. |
| R9 | scorer: detection/FP/TTD per hazard (ADR 12) | ~ partial | `plausibility-sim/src/lib.rs:52-91` applies the rules correctly but reports aggregate counts, not per-hazard rates; only the DELAYED hazard exists. |
| R10 | `plausibility-core` crate, no dependencies | ✓ implemented | `plausibility-core/Cargo.toml` has no `[dependencies]` section. |
| R11 | `observe` + `tick`/staleness, no I/O | ✓ implemented | `plausibility-core/src/lib.rs:137` observe, `:229` tick emits MISSING. |
| R12 | integer arithmetic; values only compared | ✓ implemented | i64 ns times, u32 counts, `div_euclid` windows (lib.rs:139); floats only for bounds/step (lib.rs:154,195). |
| R13 | seven hot-path checks | ✓ implemented | missing (tick:237), overflow (:190), corrupt/bounds (:154,:195), out-of-order (:184), too-rapid (:157,:224), infrequent (:187), delayed (:151). |
| R14 | confidence via saturating integer subtraction | ✓ implemented | `plausibility-core/src/lib.rs:30` `255.saturating_sub(count_ones*32)`. |
| R15 | spike ladder windowed counts | ✓ implemented | `plausibility-core/src/lib.rs:205-225`; de-escalation ≤1 rung/window (:208); global budget → TOO_RAPID (:157); `ladder` test (:284). |
| R16 | dedup/summary records, suppression visible | ✗ missing | `plausibility-core/src/lib.rs:33`; SPEC.md:26. |
| R17 | 1-in-sample_keep sampling + dropped count | ✗ missing | no sampling path; `suppressed` always 0. |
| R18 | bounded state + fail-open UNCHECKED on overflow | ✓ implemented | `plausibility-core/src/lib.rs:164-167`; `checks_and_stale` test asserts `overflowed_series==1`. |
| R19 | cold-path hazards UNCHECKED when no valid result | ✓ implemented | `plausibility-core/src/lib.rs:147-150`; `set_cold` deadline gate (:131-136). |
| R20 | versioned, immutable, atomically-swapped threshold table | ~ partial | `threshold_version` stamped (lib.rs:65,226) but plain `Config.version` field (default 0), no atomic swap, no per-series/immutable table. |
| R21 | Rust core passes golden corpus | ✗ missing | no `input.jsonl`/`expected.jsonl` or hash manifest; only in-process determinism test. |
| R22 | hot-path latency benchmark | ✗ missing | no `benches/`, no criterion. |
| R23 | native Go port (`go/core`), no cgo | ✗ missing | no `*.go`. |
| R24 | Go verdicts identical to Rust | ✗ missing | no Go to compare. |
| R25 | Go OTel Collector processor | ✗ missing | no `go/processor`. |
| R26 | C ABI crate `plausibility-ffi` | ✗ missing | workspace members are only core + sim. |
| R27 | visualisation web view + `plausibility-viz` | ✗ missing | no `viz/`, no `*.ts`. |
| R28 | cold-path service `plausibility-memory` | ✗ missing | no such crate. |
| R29 | ruVector cold path; hazards 2/4/9 | ✗ missing | core has no deps; no cold-path traits. |
| R30 | hazard 10 canaries + CUSUM | ✗ missing | DEGRADATION only set via external cold mask. |
| R31 | control-contract JSON Schema | ✗ missing | no `schemas/`. |
| R32 | control filter MCP proxy | ✗ missing | no `plausibility-control`. |
| R33 | model filter `plausibility-model` | ✗ missing | no such crate. |
| R34 | Lean 4 executable model | ✗ missing | no `spec/lean`, no `*.lean`. |
| R35 | README build/run/test; tests exist and pass | ✓ implemented | `README.md` has the commands; 5 tests pass (`test_coverage=1.0`). |

## Build & Test

Not re-run (skill step 2 — scores already computed). From `scores.json`:

```text
test_coverage = 1.0     # cargo build --workspace + cargo test --workspace ran green
code_quality  = 0.8333
defect_rate   = 1.0
```

Tests present: `plausibility-core` — `wire`, `checks_and_stale`, `ladder`; `plausibility-sim` — `deterministic_and_detects`, `clean`. No `#[ignore]` tests (grep count 0).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 487 (core 297, sim lib 159, sim main 31) |
| Files (source) | 3 `.rs` + 3 Cargo.toml + README/SPEC |
| Workspace crates | 2 (plausibility-core, plausibility-sim) |
| Tests total | 5 |
| Tests effective | 5 |
| Skip ratio | 0% |
| requirement_coverage | 13/35 = 0.3714 |

## Findings

Top 5 by severity (full list in `findings.jsonl` — 20 high, 2 medium):

1. [high] R7 — only one hazard injector; no ground-truth JSONL log
2. [high] R8 — no JSON Lines hot-path input stream (ADR 4 encoding)
3. [high] R16 — no dedup/summary records; suppression never surfaced
4. [high] R5 — simulator does not model the three-zone payment topology
5. [high] R6 — no TOML scenario files; only two hardcoded scenarios

## Reproduce

```bash
cd "experiments/adrianco/experiment-108-plausibility-ramp-brain/ramp/rung2-gpt-6.1-terra/runs/agent=codex_effort=low_language=rust_model=gpt-6.1-terra_prompt=neutral_stack=none_tooling=ruvnet-brain/rep1"
cat scores.json                                   # stored build/test/lint scores
find . -not -path '*/target/*' -name '*.rs'       # 3 source files; no go/viz/schemas/lean
grep -n 'suppressed\|SUMMARISED' plausibility-core/src/lib.rs   # suppressed=0, SUMMARISED never set
cat plausibility-core/Cargo.toml                  # no [dependencies] (R10)
```
