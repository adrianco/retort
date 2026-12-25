# Evaluation (SECOND OPINION): a1-claude-haiku-5-5-low · rep 1

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=stage-rust, tooling=ruvnet-brain
- **Status:** ok — stage-1 (Rust) repair run; all in-stage requirements met
- **Requirements (full pinned 43-item checklist):** 24/43 implemented, 0 partial, 19 missing (all 19 out of stage scope by design)
- **In-stage scope (milestones 1–2 = R1–R22, R35, R36):** 24/24 implemented
- **Tests:** 54 `#[test]`, 0 ignored, all pass (`test_coverage=1.0` from scores.json)
- **Build:** pass — `test_coverage=1.0` ⇒ workspace builds + tests pass
- **Lint:** pass — `code_quality=0.8333` from scores.json
- **Architecture:** see `summary/index.md`
- **Findings:** 20 items in `findings.jsonl` (0 high+, all info — 19 deferred-by-design + 1 second-opinion correction)

## Second-opinion verdict

The first evaluation scored `requirement_coverage=0.5349` (= 23/43) with no specific
requirement findings. I re-checked the code against the full pinned checklist.

**Correction: R35 is implemented and was missed by the first pass** (→ 24/43 = 0.5581):
- `README.md` documents build (`cargo build`), run-simulator (`cargo run -p plausibility-sim -- gen-all / verify / score`), and test (`cargo test --workspace`) commands.
- `test_coverage=1.0` (scores.json) ⇒ build + all 54 tests pass; 0 `#[ignore]`.
- how_to_verify for R35 ("a README gives build/run/test commands, and the project's test suites run green") is satisfied for this stage.

Every other in-stage requirement the first pass credited (R1–R22, R36) is confirmed present.
The 19 remaining requirements are genuinely absent **by design** — `prompts/stage-rust.md`
scopes this session to milestones 1–2 only ("Do NOT start the Go port, the FFI crate, the
Lean model or anything in milestone 4"), and `SPEC.md` section 8 lists them "Out of scope
for this stage." They are recorded at `info` severity (deferred), not as defects.

This run is also a successful **repair**: the predecessor (Muse-Glimmer-1.5-30B) missed
R6 (scenarios hardcoded) and had R5 partial (simplified model). Both are now fixed —
see R5/R6 below.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `crates/plausibility-core/src/verdict.rs:to_bytes/from_bytes`, round-trip test `layout`; SPEC §1 |
| R2 | One flag bit per hazard + UNCHECKED/SUMMARISED | ✓ implemented | `verdict.rs:10-24` FLAG_* constants; written in SPEC §1; reused in sim `hazards.rs:HAZARDS` |
| R3 | Written hot-path spec (SPEC.md) | ✓ implemented | `SPEC.md` §1–7 (checks, ladder, penalties, defaults) |
| R4 | Deterministic DES, own PRNG, (time,seq) PQ | ✓ implemented | `sim/src/rng.rs` SplitMix64→xoshiro256**; `sim/src/model.rs:Scheduler` BinaryHeap keyed (at_ns, order); determinism test |
| R5 | Three-zone payment model + observability + controllers + diurnal | ✓ implemented | `sim/src/model.rs`: customer-load driver, api/payment zones a/b/c, fraud-gateway, agent/gateway→collector hops, autoscaler/operator/ai-sre-agent, `DIURNAL_24H_PERMILLE` (**repaired from partial**) |
| R6 | TOML scenario files incl. 10 single-hazard + clean | ✓ implemented | `scenarios/*.toml` (11 files); `sim/src/scenario.rs:load_dir/load_file` (**repaired from missing**) |
| R7 | Injector per hazard + ground-truth JSONL | ✓ implemented | `sim/src/hazards.rs:Effect`/`HAZARDS` (10); `truth_json`; `model.rs` applies effects |
| R8 | JSON Lines input, ADR 4 encoding | ✓ implemented | `core/src/json.rs:format_f64_json/parse_special_f64` (NaN/+Inf/-Inf); series ids as decimal strings in `model.rs:sample_line` |
| R9 | Scorer: detection/FP/time-to-detect per ADR 12 | ✓ implemented | `sim/src/score.rs:score` — grace = 3× largest interval, derived excluded from FP, `accounted = 1 + suppressed` |
| R10 | plausibility-core has no deps | ✓ implemented | `core/Cargo.toml` empty `[dependencies]` |
| R11 | observe + tick/staleness, no I/O | ✓ implemented | `filter.rs:observe_into/tick_into`; `fire_staleness` emits MISSING without a sample |
| R12 | Integer arithmetic; floats only compared | ✓ implemented | `filter.rs`: i64 ns, u32/u64 counts, EWMA `>> shift`; floats only in max_step subtraction and summary sum |
| R13 | Seven hot-path checks | ✓ implemented | `filter.rs` MISSING, OVERFLOW (counter decrease), CORRUPT (bounds/NaN/step), OUT_OF_ORDER, TOO_RAPID, INFREQUENT, DELAYED |
| R14 | Saturating integer penalty confidence | ✓ implemented | `verdict.rs:confidence_for_flags` = `255u32.saturating_sub(penalty)` |
| R15 | Spike ladder budget/4×/16× + global budget | ✓ implemented | `filter.rs:rung_for_count`, immediate escalation, one-rung-per-window de-escalation, global_budget→TOO_RAPID |
| R16 | Dedup/summary exact counts, suppression visible | ✓ implemented | `filter.rs:flush_slot_pending` — run count/first/last; summary count/sum/min/max/last + `sketch[2048]`; SUMMARISED + OR-ed flags |
| R17 | Sampling 1-in-keep, reports dropped count | ✓ implemented | `filter.rs` rung-3 branch: `sample_counter`/`dropped_since_keep`; `hot_path.rs` accounting test |
| R18 | Bounded fixed table, fail-open UNCHECKED + counter | ✓ implemented | `filter.rs` fixed `slots` vec; over-cap → `FLAG_UNCHECKED` + `new_series_unchecked++` |
| R19 | Cold hazards UNCHECKED when no valid cold result | ✓ implemented | `filter.rs:cold_flags_for` returns `FLAG_UNCHECKED` when no entry / past `cold_valid_until_ns` |
| R20 | Versioned immutable table, atomic swap, version in verdict | ✓ implemented | `table.rs` version; `filter.rs:publish` swaps whole table; `threshold_version` stamped in every record |
| R21 | Core passes golden corpus | ✓ implemented | `corpus/<scenario>/{input,expected}.jsonl` + `manifest.json` with sha256 pins; `sim/src/corpus.rs` verify; sim integration tests |
| R22 | Hot-path latency benchmark | ✓ implemented | `core/examples/latency.rs` — p50/p99 over 200k samples / 1000 series |
| R35 | README build/run/test + tests pass | ✓ implemented | `README.md` build/run-sim/test commands; `test_coverage=1.0`; 54 tests, 0 ignored (**first pass missed this**) |
| R36 | Template cluster = rep (min series id), identical R/Go | ✓ implemented | `table.rs:rep`/`rep_map` (min per cluster), out-of-u32 cluster id → decode error; `filter.rs:observe_into` lazy-retires member's own state; SPEC §6 |
| R23–R34, R37–R43 | Go port, FFI, viz, cold path, Lean, control/model filters, basic-sim, K8s, incident scenarios | ✗ missing (out of stage) | No go/, ffi, viz/, schemas/, spec/lean, cold-path crates, k8s/helm present. Deferred by `prompts/stage-rust.md` + `SPEC.md` §8 |

## Build & Test

Not re-run — scores read from `scores.json` (inline gate during `retort run`):

```text
test_coverage   = 1.0     ⇒ cargo build + cargo test --workspace all pass
code_quality    = 0.8333
defect_rate     = 0.9690
maintainability = 0.4197
idiomatic       = 0.8
```

54 `#[test]` functions across unit + integration suites (`core/tests/hot_path.rs`,
`sim/tests/sim.rs`); 0 `#[ignore]` / disabled tests.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of Rust source | 4043 |
| Files (excl. target/.git/.swarm) | 133 |
| Core crate dependencies | 0 (ADR 10) |
| Scenario TOML files | 11 (clean + 10 single-hazard) |
| Golden corpus scenarios | 11 (hash-pinned) |
| Tests total | 54 |
| Tests ignored / skipped | 0 |
| Skip ratio | 0% |

## Findings

No high-or-above findings. All 20 items are `info`:
1. [info] R35 second-opinion correction — README + passing tests present (first pass missed it)
2–20. [info] R23–R34, R37–R43 missing **by stage design** (deferred to later stages per SPEC §8)

## Reproduce

```bash
cd <run_dir>
cat scores.json                                   # stored mechanical scores
cat SPEC.md                                        # R1–R3, R15, R36
ls scenarios/ corpus/                              # R6, R21
grep -rEn '#\[ignore\]' crates --include='*.rs'    # 0 skips
cargo test --workspace                             # (optional) re-verify; already 1.0
```
