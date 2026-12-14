# Evaluation: agent=codex effort=low language=rust model=gpt-6-luna prompt=neutral stack=none · rep 1

> **Second opinion.** This run was re-checked against a prior evaluation that scored
> `requirement_coverage=0.4` and claimed R4, R5, R21, R25 and R26 were not met. I went
> and looked for each implementation in the code. **All five claims are CONFIRMED** —
> each is genuinely missing or a stub, with evidence below. My independent full re-score
> also lands at **14/35 = 0.4**, matching the first evaluation.

## Summary

- **Factors:** language=rust, model=gpt-6-luna, agent=codex, effort=low, prompt=neutral, stack=none
- **Status:** ok (build + tests pass; many later-milestone requirements unmet)
- **Requirements:** 14/35 implemented, 14 partial, 7 missing
- **Tests:** 13 passed / 0 failed / 0 skipped (13 effective) — test_coverage=1.0 from scores.json
- **Build:** pass — from scores.json (test_coverage=1.0 ⇒ build+tests ran green); not re-run
- **Lint:** pass — code_quality=0.83 from scores.json
- **Architecture:** `run-summary` not invoked (see note under Reproduce); module map inline below
- **Findings:** 22 items in `findings.jsonl` (0 critical, 3 high, 11 medium, 7 low, 1 info)

## Second-opinion verdict on the five disputed claims

| ID | First evaluator said | My re-check | Evidence |
|----|----|----|----|
| R4 | fixed 16-step loop, SplitMix64 not xoshiro256**, no priority queue | **CONFIRMED missing** | `plausibility-sim/src/lib.rs:98` `for n in 0..16`; PRNG is SplitMix64 `mix` at `lib.rs:80`; no (time,sequence) event queue. SPEC.md:11 admits only SplitMix64. |
| R5 | single series, no zones/components/controllers | **CONFIRMED missing** | `plausibility-sim/src/lib.rs:94` `id = 1`; no customer-load/API/fraud-gateway/payment-service, no zones a/b/c, no controllers, no diurnal load. |
| R21 | no committed golden corpus, no replay test | **CONFIRMED missing** | `corpus/` holds only `manifest.csv` ("generated deterministically at runtime"); no input.jsonl/expected.jsonl, no corpus-replay test. Sim tests assert detection, not a golden corpus. |
| R25 | Go processor is a batch stub, no OTLP attrs, no panic recovery | **CONFIRMED missing** | `go/processor/processor.go:14-20` returns `[]Point`; no `plausibility.*` attributes, no `recover()` passing data UNCHECKED. |
| R26 | no plausibility-ffi crate | **CONFIRMED missing** | Workspace members are core/sim/memory only (`Cargo.toml`); no `extern "C"`/cdylib/staticlib/no_mangle anywhere. |

The first evaluator was correct on all five. Nothing claimed missing was in fact present.

## Requirements (full 35)

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `plausibility-core/src/lib.rs:28-65`, round-trip test `:400` |
| R2 | one flag bit per hazard + UNCHECKED/SUMMARISED | ✓ implemented | `lib.rs:5-16`, `SPEC.md:5`, Go `core.go:7-19` |
| R3 | written hot-path spec (SPEC.md) | ✓ implemented | `SPEC.md` covers checks, ladder, penalty, defaults |
| R4 | discrete-event sim, int-ns, own PRNG | ✗ missing | fixed loop `sim/src/lib.rs:98`, SplitMix64 only |
| R5 | three-zone payment model + controllers | ✗ missing | single series `sim/src/lib.rs:94` |
| R6 | scenario TOMLs with ten hazards | ✓ implemented | `scenarios/*.toml` (10 hazards, seed/duration/load/injections) — clean run only in code |
| R7 | injectors + ground-truth JSONL log | ~ partial | injectors `sim/src/lib.rs:100-155`; truth in memory only, no JSONL |
| R8 | JSONL input with ADR 4 encoding | ~ partial | encoder `sim/src/lib.rs:250`; no reader |
| R9 | scorer: detection/FP/ttd per ADR 12 | ~ partial | `sim/src/lib.rs:206`; fixed 3s grace, no 1+suppressed, no derived exclusion |
| R10 | plausibility-core has no deps | ✓ implemented | `plausibility-core/Cargo.toml` has no `[dependencies]` |
| R11 | observe + tick/staleness, no I/O | ✓ implemented | `core/src/lib.rs:200` observe, `:175` tick |
| R12 | integer arithmetic on hot path | ✓ implemented | i64 ns, u32 counts, div_euclid windows |
| R13 | seven hot-path checks | ✓ implemented | flags set at `core/src/lib.rs:274-297`, MISSING via tick |
| R14 | confidence by saturating subtraction | ✓ implemented | `core/src/lib.rs:306`, `blank` `:163` |
| R15 | spike ladder windowed counts | ✓ implemented | `core/src/lib.rs:236-329` rungs 0-3, global budget → TOO_RAPID |
| R16 | dedup/summary keep exact counts + sketch | ~ partial | `core/src/lib.rs:330-360` sets SUMMARISED, suppressed=1; no sum/min/max/sketch |
| R17 | sampling keeps 1/sample_keep, reports drops | ~ partial | `core/src/lib.rs:345`; no conservation test |
| R18 | bounded state + fail-open UNCHECKED | ✓ implemented | `core/src/lib.rs:222-229`, test `:415` |
| R19 | cold hazards UNCHECKED when no cold result | ✓ implemented | `apply_cold` `core/src/lib.rs:367`, test `:444` |
| R20 | versioned, atomically-swapped threshold table | ~ partial | version stamped; no atomic immutable-table swap |
| R21 | Rust core passes golden corpus | ✗ missing | only `corpus/manifest.csv`, no expected.jsonl / replay test |
| R22 | latency benchmark | ✗ missing | no bench/criterion anywhere |
| R23 | Go core port, no cgo | ~ partial | `go/core/core.go` observe+checks+ladder; no tick/MISSING |
| R24 | Go verdicts identical to Rust | ~ partial | one hardcoded point `core_test.go:25`; no corpus differential |
| R25 | Go OTel Collector processor, OTLP attrs | ✗ missing | `go/processor/processor.go:14-20` batch stub |
| R26 | plausibility-ffi C ABI crate | ✗ missing | no such crate; no extern "C" |
| R27 | visualisation SPA + Rust WS server | ~ partial | `viz/index.html` static scoreboard; no server/WS/topology/timeline |
| R28 | plausibility-memory cold-path service | ✗ missing | only primitives/traits, no ring service / threshold publication |
| R29 | ruVector behind traits, cross-signal detection | ~ partial | traits `memory/src/lib.rs:3-17`; no ruVector dep, no detection |
| R30 | hazard 10 canaries + CUSUM | ~ partial | Drift CUSUM + canary_result `memory/src/lib.rs:27-45`; not per-series baselines |
| R31 | control-contract JSON Schema (ADR 13) | ✓ implemented | `schemas/control-contract.schema.json` (full field set) |
| R32 | control filter as MCP proxy | ~ partial | `control_filter` `memory/src/lib.rs:61`; no MCP proxy / ten hazard checks |
| R33 | model filter, eight hazards | ~ partial | `ModelFilter` `memory/src/lib.rs:89`; no crate / 8 hazards |
| R34 | Lean 4 executable model → expected.jsonl | ~ partial | `spec/lean/Plausibility.lean` stub (Verdict + fail-open); not executable |
| R35 | README build/run/test; tests green | ✓ implemented | `README.md`; test_coverage=1.0 |

**Implemented: 14 · Partial: 14 · Missing: 7 → requirement_coverage = 14/35 = 0.40**

## Build & Test

Not re-run (per skill: stored scores stand in for the toolchain).

```text
scores.json: test_coverage=1.0  defect_rate=0.955  code_quality=0.833  idiomatic=0.72  maintainability=0.326
```

`test_coverage=1.0` ⇒ `cargo test --workspace` and `go test ./...` built and passed.
Test functions: 10 Rust `#[test]` + 3 Go `TestXxx` = 13 effective, 0 skipped / ignored.

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source: rs+go) | ~1181 (900 Rust, 281 Go) |
| Files (excl. build artifacts / logs) | 57 |
| Rust crates | 3 (core, sim, memory) |
| Go packages | 2 (core, processor) |
| Tests total / effective | 13 / 13 |
| Skip ratio | 0% |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] R4 — simulator is a fixed 16-step loop, not a discrete-event sim with priority queue + xoshiro256**
2. [high] R5 — three-zone payment system / observability path / controllers not modeled
3. [high] R21 — no committed golden corpus and no test replaying it against the Rust core
4. [medium] R25 — Go processor is a batch stub, not an OTel Collector processor emitting OTLP attributes
5. [medium] R26 — no plausibility-ffi C ABI crate

## Reproduce

```bash
cd experiments/adrianco/experiment-107-plausibility-ramp/ramp/rung1-gpt-6-luna/runs/agent=codex_effort=low_language=rust_model=gpt-6-luna_prompt=neutral_stack=none/rep1
cat scores.json                                   # stored mechanical scores (not re-run)
cat ../../REQUIREMENTS.json                        # pinned 35-item checklist (denominator)
grep -n "for n in 0..16" plausibility-sim/src/lib.rs      # R4
grep -n "let id = 1" plausibility-sim/src/lib.rs          # R5
ls corpus/                                                 # R21 — only manifest.csv
sed -n '14,20p' go/processor/processor.go                  # R25 — batch stub
grep -rn 'extern "C"\|cdylib\|staticlib' --include=*.rs --include=*.toml .  # R26 — none
```

Note: the `run-summary` skill was not invoked to stay within the time budget; the module
map is summarized inline in the Requirements table (core / sim / memory Rust crates, Go
core + processor packages, viz static page, Lean stub, JSON schema).
