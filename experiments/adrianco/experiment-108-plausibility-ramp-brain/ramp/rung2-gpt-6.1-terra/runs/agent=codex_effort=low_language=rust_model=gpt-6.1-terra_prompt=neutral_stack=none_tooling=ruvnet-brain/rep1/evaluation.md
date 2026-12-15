# Evaluation: agent=codex effort=low language=rust model=gpt-6.1-terra prompt=neutral stack=none tooling=ruvnet-brain · rep 1

## Summary

- **Factors:** language=rust, model=gpt-6.1-terra, agent=codex, effort=low, prompt=neutral, tooling=ruvnet-brain
- **Status:** ok (builds, tests pass) — but substantially incomplete against the 35-requirement spec
- **Requirements:** 15/35 implemented, 3 partial, 17 missing
- **Tests:** build + all tests pass (test_coverage=1.0 from scores.json); 0 skipped/ignored
- **Build:** pass (test_coverage=1.0, defect_rate=1.0 from scores.json)
- **Lint:** pass — code_quality=0.8333 from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 20 items in `findings.jsonl` (0 critical, 9 high, 11 medium)

## Second-opinion verdict

This is a re-check of a prior evaluation that scored requirement_coverage=0.4286 and flagged R5, R6, R7, R8, R21 as missing. I read the implementation for each claim. **All five are CONFIRMED missing — the first evaluator was correct on every one.** The project README itself (README.md) candidly lists the same gaps.

| Claim | Verdict | Evidence I checked |
|----|----|----|
| R5 three-zone payment topology | ✗ missing (confirmed) | `plausibility-sim/src/lib.rs:94-134` — 3 bare `zone` series `0..3`, value `100+rng%10`; no customer/API/fraud-gateway/payment-service, no zones a/b/c, no observability path, no diurnal/correlated signals |
| R6 TOML scenario files | ✗ missing (confirmed) | no `scenarios/` dir, no `*.toml` beyond `Cargo.toml`; `main.rs:24` accepts only `clean`\|`delay` |
| R7 ten injectors + ground-truth JSONL | ✗ missing (confirmed) | `lib.rs:106-114` pushes one `DELAYED` injection only; nine other hazards have no injector; no JSONL ground truth written |
| R8 JSONL hot-path input (ADR 4) | ✗ missing (confirmed) | no JSONL reader; samples built in-process `lib.rs:118-124`; no `NaN`/`±Inf`/`>2^53` string-id handling |
| R21 golden corpus / conformance | ✗ missing (confirmed) | no `input.jsonl`/`expected.jsonl`, no hash manifest; only check is in-process re-run `lib.rs:138-153` |

My independent full re-score reproduces requirement_coverage = 15/35 = **0.4286**, identical to the prior evaluation.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `plausibility-core/src/lib.rs:15-65` struct + to/from_bytes; test `wire` asserts size==16, round-trip, bits 12-15 masked |
| R2 | one bit per hazard + UNCHECKED/SUMMARISED, written | ✓ implemented | `plausibility-core/src/lib.rs:2-13`; `SPEC.md:4-5` fixes the assignment |
| R3 | written hot-path spec | ✓ implemented | `SPEC.md` covers checks, ladder, penalties, defaults |
| R4 | deterministic DES, integer-ns, own PRNG | ✓ implemented | `plausibility-sim/src/lib.rs:4-29` SplitMix64→xoshiro256**, `BinaryHeap` by `(time,zone)`; test `deterministic_and_detects` |
| R5 | three-zone payment topology | ✗ missing | `plausibility-sim/src/lib.rs:94-134` — 3 bare zone series only |
| R6 | TOML scenarios, ten single-hazard | ✗ missing | no `scenarios/`, no TOML; `main.rs:24` |
| R7 | ten injectors + ground-truth JSONL | ✗ missing | `lib.rs:106-114` one injector; no JSONL log |
| R8 | JSONL hot-path input, ADR 4 encoding | ✗ missing | in-process samples `lib.rs:118-124`; no encoding rules |
| R9 | scorer: detection/FP rate, TTD per hazard | ~ partial | `lib.rs:52-91` follows ADR-12 window/counting but raw counts only, no per-hazard rates, one hazard |
| R10 | plausibility-core, no deps | ✓ implemented | `plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | observe + tick/staleness, no I/O | ✓ implemented | `lib.rs:150-254` observe()->Verdict, tick() emits MISSING |
| R12 | integer arithmetic for time/count/window | ✓ implemented | i64 ns, u32/u64 counts, `div_euclid` windows; floats only on value compares/max_step/sum |
| R13 | seven hot-path checks | ✓ implemented | `lib.rs:164-238` sets DELAYED/CORRUPT/TOO_RAPID/OUT_OF_ORDER/INFREQUENT/OVERFLOW; MISSING via tick |
| R14 | confidence via saturating integer penalties | ✓ implemented | `lib.rs:31` `255.saturating_sub(count_ones*32)` |
| R15 | spike ladder windowed counts | ~ partial | rung logic `lib.rs:224-238` present; Ladder stage not window-aware, not wired in (`SPEC.md:25`) |
| R16 | dedup/summary exact counts, suppression visible | ✓ implemented | `lib.rs:313-362` Output/merge; bucket sketch from float bits; test `accounting_and_flags_survive_all_rungs` |
| R17 | sampling 1-in-keep, dropped count reported | ✓ implemented | `lib.rs:378-417` + accounting test sums `1+suppressed`==inputs |
| R18 | bounded state, fail-open UNCHECKED | ✓ implemented | `lib.rs:176-180` overflow→UNCHECKED + `overflowed_series`; test asserts |
| R19 | cold-path hazards UNCHECKED without valid result | ✓ implemented | `lib.rs:160-163` cold flags only if `arrival<=valid_until`, else UNCHECKED |
| R20 | versioned threshold table, atomic swap | ~ partial | `lib.rs:239` stamps version; no atomic pointer swap of immutable table |
| R21 | golden corpus / conformance | ✗ missing | no input/expected jsonl, no manifest; only in-process re-run `lib.rs:138-153` |
| R22 | latency benchmark | ✗ missing | no `benches/`, no criterion/#[bench] |
| R23 | native Go port, no cgo | ✗ missing | no `go/` directory |
| R24 | Go verdicts identical to Rust | ✗ missing | no Go code |
| R25 | Go OTel Collector processor | ✗ missing | no `go/processor` |
| R26 | C ABI crate with batch calls | ✓ implemented | `plausibility-ffi` cdylib/staticlib, `plausibility_observe_batch` extern "C"; test `batch` |
| R27 | visualisation web view + Rust server | ✗ missing | no `viz/`, no plausibility-viz |
| R28 | cold-path service plausibility-memory | ✗ missing | no such crate |
| R29 | ruVector cold path, hazards 2/4/9 | ✗ missing | no ruVector dep, no traits |
| R30 | hazard 10 canaries + CUSUM | ✗ missing | no canary/CUSUM code |
| R31 | control contract JSON Schema | ✗ missing | no `schemas/` |
| R32 | control filter MCP proxy | ✗ missing | no plausibility-control |
| R33 | model filter plausibility-model | ✗ missing | no such crate |
| R34 | Lean 4 executable model | ✗ missing | no `spec/lean` |
| R35 | README build/run/test, tests pass | ✓ implemented | `README.md` gives cargo build/test/run commands; test_coverage=1.0 |

## Build & Test

Scores read from `scores.json` (not re-run, per skill):

```text
test_coverage   = 1.0     # build + all tests pass
defect_rate     = 1.0     # build+test succeeded
code_quality    = 0.8333
maintainability = 0.2908
idiomatic       = 0.72
token_efficiency= 0.0358
```

No skipped or `#[ignore]`d tests found.

## Metrics

| Metric | Value |
|--------|-------|
| Rust crates | 3 (plausibility-core, plausibility-sim, plausibility-ffi) |
| Source files (.rs) | 4 |
| Core dependencies | 0 (dependency-free hot path — ADR 10 honoured) |
| Tests (Rust) | 6 unit/integration (`wire`, `checks_and_stale`, `ladder`, `accounting_and_flags_survive_all_rungs`, `deterministic_and_detects`, `clean`, `batch`) |
| Skipped/ignored | 0 |
| Requirement coverage | 15/35 = 0.4286 |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] R5 — simulator does not model the three-zone payment system
2. [high] R6 — no TOML scenario files; only two hardcoded scenarios
3. [high] R7 — only one hazard injector; no ground-truth JSONL log
4. [high] R8 — no JSON Lines hot-path input stream (ADR 4 encoding)
5. [high] R21 — no golden corpus or conformance test for the Rust core

## Reproduce

```bash
cd "$RUN_DIR"
# scores (do not re-run build/test):
cat scores.json
# confirm the five second-opinion claims:
sed -n '94,134p' plausibility-sim/src/lib.rs      # R5: 3 bare zones, R7: one injector
sed -n '24,27p'  plausibility-sim/src/main.rs      # R6: only clean|delay
find . -name '*.toml' -not -path '*/target/*'      # R6: no scenario TOML
find . \( -name '*.jsonl' \) -not -path '*/target/*'  # R8/R21: no JSONL corpus
sed -n '138,153p' plausibility-sim/src/lib.rs      # R21: only in-process determinism check
for d in benches go viz schemas spec plausibility-memory plausibility-control plausibility-model; do test -e "$d" && echo "EXISTS $d" || echo "absent $d"; done
```
