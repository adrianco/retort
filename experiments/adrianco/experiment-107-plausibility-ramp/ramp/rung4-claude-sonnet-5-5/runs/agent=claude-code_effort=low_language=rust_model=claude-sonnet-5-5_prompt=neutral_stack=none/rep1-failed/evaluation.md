# Evaluation: agent=claude-code effort=low language=rust model=claude-sonnet-5-5 prompt=neutral stack=none · rep 1

> **SECOND OPINION.** A first evaluation scored `requirement_coverage=0.6857` (24/35) and
> recorded no specific requirement findings. Re-checking the full pinned checklist against the
> code, I find **26/35 fully implemented** — the first pass undercounted by ~2, missing existing
> implementations (the expected direction of error). Re-scored coverage = **0.7429 (26/35)**.
> No requirement the first pass might have called "missing" is actually missing beyond the eight
> partials and the one genuinely-absent crate (R26) documented below, each cited to file:line.

## Summary

- **Factors:** language=rust, agent=claude-code, model=claude-sonnet-5-5, effort=low, prompt=neutral, stack=none
- **Status:** ok (build + all tests pass)
- **Requirements:** 26/35 implemented, 8 partial, 1 missing (coverage 0.7429, partials excluded from numerator per file-run-issues convention)
- **Tests:** pass (test_coverage=1.0 from scores.json) — 54 Rust `#[test]` + 15 Go `func Test*`; 0 unconditional skips, 1 guarded `t.Skip`
- **Build:** pass — from scores.json (not re-run)
- **Lint/quality:** code_quality=0.8333, idiomatic=0.82, maintainability=0.4797, defect_rate=0.9706 (all from scores.json)
- **Architecture:** `run-summary` skill unavailable in this environment — not generated
- **Findings:** 11 items in `findings.jsonl` (0 critical, 2 high, 7 medium, 1 low, 1 info)

## Requirements

Pinned list: `../../REQUIREMENTS.json` (35 requirements, R1–R35, constant denominator).

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `plausibility-core/src/lib.rs:46-83`; round-trip test `tests/checks.rs:25` |
| R2 | One flag bit per hazard + UNCHECKED/SUMMARISED, written | ✓ implemented | `lib.rs:5-22`, `go/core/core.go:10-26`, `SPEC.md:13-31` (same assignment) |
| R3 | Written hot-path spec (checks/ladder/penalties/defaults) | ✓ implemented | `SPEC.md:56-97` |
| R4 | Deterministic DES, int-ns, own PRNG (not rand) | ✓ implemented | `plausibility-sim/src/rng.rs` SplitMix64→xoshiro256**, pinned values `rng.rs:60`; BinaryHeap PQ `sim.rs:7`; `properties.rs:deterministic_replay` |
| R5 | Three-zone payment system + observability + controllers | ✓ implemented | `sim.rs:29-45` api/fraud/payment × zones a,b,c × 4 metrics + canary; source/path injectors |
| R6 | TOML scenarios, ten single-hazard + clean | ✓ implemented | `scenarios/` clean + h01..h10 + spike_ladder |
| R7 | Injector per hazard + ground-truth JSONL | ✓ implemented | `sim.rs:142-193` source/path injectors; `Truth::to_json` `sim.rs:67`; `corpus/*/truth.jsonl` |
| R8 | Input JSONL, ADR 4 encoding (NaN/±Inf, string ids) | ✓ implemented | `json.rs:33-60` NaN/+Inf/-Inf; series carried as decimal string (SPEC.md:100) |
| R9 | Scorer: detection, FP rate, time-to-detect per hazard | ✓ implemented | `score.rs:1,75-87` detected/ttd_sum/fp_rate; grace + derived-exclusion |
| R10 | `plausibility-core` no deps | ✓ implemented | `plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | `observe` + `tick`/staleness, no I/O | ✓ implemented | `lib.rs:406` observe, `lib.rs:630` tick emits MISSING |
| R12 | Integer arithmetic; only float = max_step sub + sum | ✓ implemented | i64 ns, u32 counts, div_euclid windows; floats only at `lib.rs:525`,`:680` |
| R13 | Seven hot-path checks | ✓ implemented | `lib.rs:476-537`; `tests/checks.rs` |
| R14 | Confidence = saturating int penalties from 255 | ✓ implemented | `lib.rs:33-43` PENALTY + `confidence()` |
| R15 | Spike ladder windowed counts + global TOO_RAPID | ✓ implemented | `rung_for` `lib.rs:242`; immediate escalate `:469`; de-escalate ≤1/window `:454-461`; global `:535` |
| R16 | Dedup/summary exact + suppression + bucketed sketch | ~ partial | counts/SUMMARISED/suppressed present `lib.rs:375-403`; **sketch missing** (SPEC.md:105) |
| R17 | Sampling 1-in-keep + dropped count; accounting test | ✓ implemented | `lib.rs:580-593`; `properties.rs:accounting_never_loses_a_sample` |
| R18 | Bounded table, fail-open UNCHECKED + counted | ✓ implemented | `lib.rs:313` cap, `:423` unchecked_series++ |
| R19 | Cold-path hazards UNCHECKED when no valid cold result | ✓ implemented | `lib.rs:538-545`; `plausibility-cold` test `expired_cold_results_are_unchecked_not_passed` |
| R20 | Threshold table versioned/immutable/atomic swap | ~ partial | version stamped `lib.rs:371`; **no atomic swap / per-series** (SPEC.md:106) |
| R21 | Rust core passes golden corpus | ✓ implemented | `plausibility-sim/tests/corpus.rs`; `corpus/` 20 input/expected pairs + `manifest.tsv` |
| R22 | Latency benchmark | ✓ implemented | `plausibility-core/examples/bench.rs` (ns/sample over 5M samples) |
| R23 | Native Go port, no cgo | ✓ implemented | `go/core/core.go` (mirrors Rust, `import "math"` only) |
| R24 | Go verdicts identical to Rust | ✓ implemented | `go/core/corpus_test.go` field-by-field vs Rust-generated expected; `scripts/diff.sh` 200 streams |
| R25 | Go OTel Collector processor, OTLP attrs, panic→UNCHECKED | ✓ implemented | `go/processor/processor.go:34-41` attrs; panic recovery `engine.panics` |
| R26 | C ABI crate `plausibility-ffi` w/ batch | ✗ missing | no cdylib/staticlib, no `extern "C"` anywhere; not a workspace member |
| R27 | Visualisation: TS SPA + plausibility-viz WebSocket server | ~ partial | static HTML/SVG of recorded run `plausibility-sim/src/viz.rs`; **no SPA/WebSocket/topology/canvas/server** |
| R28 | Cold-path service, bounded ring, versioned tables | ~ partial | ingest+publish cold flags w/ validity `plausibility-cold/src/lib.rs:107,127`; **no bounded ring, no versioned tables, not a service** |
| R29 | ruVector behind traits pinned to 36563ff; hazards 2/4/9 | ~ partial | hazard 2/4/9 detect fns `lib.rs:68-81` + tests; **ruVector absent/unpinned, only Drift seam** |
| R30 | Hazard 10 canaries + two-sided CUSUM → DEGRADATION | ✓ implemented | `plausibility-cold/src/lib.rs` Canary + Cusum; tests `canary_failure…`, `lag_baseline_drift…` |
| R31 | Control-contract JSON Schema (ADR 13 fields) | ✓ implemented | `schemas/control-contract.schema.json` (controller/signals/actions/effects/low_confidence_policy) |
| R32 | Control filter as MCP proxy allow/hold/deny + 10 checks | ~ partial | in-process `decide()` allow/hold/deny + 7 cflags `filter.rs:7-15`; **not MCP, no mcp-gate, 7/10 checks** |
| R33 | Model filter `plausibility-model`, 8 model hazards | ~ partial | expected-vs-observed + CUSUM + tests `model.rs`; **3 flags not 8, module of control crate** |
| R34 | Lean 4 executable model producing expected.jsonl | ~ partial | proves verdict/confidence/ladder subset `spec/lean/`; **no full observe/tick, no expected.jsonl gen** |
| R35 | README build/run/test; tests pass | ✓ implemented | `README.md` build/run/test sections; test_coverage=1.0 |

## Build & Test

Not re-run — scores read from `scores.json` (inline gate during `retort run`):

```text
scores.json: test_coverage=1.0  code_quality=0.8333  defect_rate=0.9706
             maintainability=0.4797  idiomatic=0.82   token_efficiency=0.0141
```

`test_coverage=1.0` ⇒ `cargo test` + `go test ./...` built and all tests passed.
Rust `#[test]` = 54, Go `func Test*` = 15. Unconditional skips: 0 (`#[ignore]` = 0).
One guarded `t.Skip` (`go/core/corpus_test.go:19`) fires only when the corpus is absent;
`corpus/` ships 20 input/expected pairs so the differential test runs here.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (rs/go/lean/ts, source + tests) | 4537 |
| Source/doc files (excl. target/docs/logs) | 57 |
| Workspace crates | 4 (core, sim, cold, control) + Go module |
| Rust tests (`#[test]`) | 54 |
| Go tests (`func Test*`) | 15 |
| Golden-corpus scenarios | 20 (input+expected+truth each) |
| Unconditional skipped/ignored tests | 0 |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] R26 — `plausibility-ffi` C ABI crate entirely absent (no `extern "C"`/cdylib).
2. [high] R27 — visualisation is a static HTML/SVG dump, not the ADR 11 TS SPA + WebSocket server.
3. [medium] R34 — Lean models only a subset; does not generate `expected.jsonl` (Rust does).
4. [medium] R32 — control filter is in-process `decide`, not an MCP proxy via mcp-gate; 7/10 checks.
5. [medium] R29 — ruVector not integrated/pinned; only a `Drift` seam, no topology traits.

Note the honest self-report: `SPEC.md:103-107` (§8 Deviations) and `README.md` "Status against
the task" both list exactly these gaps, which matches the code. This is milestone-4 "as much as
you can" work (R27–R34) left partial, plus the one M3 FFI crate (R26) skipped.

## Reproduce

```bash
cd "experiments/adrianco/experiment-107-plausibility-ramp/ramp/rung4-claude-sonnet-5-5/runs/agent=claude-code_effort=low_language=rust_model=claude-sonnet-5-5_prompt=neutral_stack=none/rep1"
cat scores.json                                   # stored build/test scores (not re-run)
cat ../../REQUIREMENTS.json                        # pinned 35-requirement checklist
grep -rn 'extern "C"\|cdylib' . --include='*.rs'   # R26: empty → FFI crate absent
grep -rn 'WebSocket\|topology\|canvas' . --include='*.rs'  # R27: empty → no SPA/WS
sed -n '103,108p' SPEC.md                          # author's deviation list
```
