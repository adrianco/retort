# Evaluation: a0-claude-haiku-5-5-low · rep 1 (SECOND OPINION)

## Summary

- **Factors:** language=rust, model=claude-haiku-5-5, agent=claude-code, effort=low, prompt=stage-rust, tooling=ruvnet-brain, stack=none
- **Status:** ok — build + all tests pass (`test_coverage=1.0`, `defect_rate=1.0` from scores.json)
- **Requirements:** 21/43 implemented, 3 partial (R5, R16, R36), 19 missing (fixed checklist from `../REQUIREMENTS.json`)
- **requirement_coverage:** 21/43 = **0.4884**
- **Tests:** 46 `#[test]` functions, 0 ignored/skipped; all pass (`test_coverage=1.0`)
- **Build:** pass (from scores.json; not re-run per skill §2)
- **Lint/quality:** `code_quality=0.8333`, `idiomatic=0.8`, `maintainability=0.5632` (from scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 22 items in `findings.jsonl` (0 critical, 1 high, 21 medium)

## Second-opinion verdict on the contested claim (R5)

The first evaluation scored `requirement_coverage=0.5116` and listed **R5** as NOT met. **I confirm the first evaluator was correct — R5 is not met.**

R5 requires the simulator to model *"the three-zone payment system with an observability path and controllers"*: customer load, API, fraud gateway and payment service replicated across zones a, b and c, with an agent/gateway observability path, emitting correlated metrics **and logs/traces** with diurnal load and noise (ADR 12, `docs/adr/0012-simulator.md:13`; `docs/DESIGN.md:282`).

What the run actually ships:
- Every scenario (`scenarios/clean.toml` and all `h0*`/`h10`) defines exactly **4 generic series**: `svc.throughput_rps.a` (id 1), `svc.requests_total.a` (id 2), `down.throughput_rps.b` (id 3), `svc.latency_ms.a` (id 4). Only **zones a and b** appear — no zone c — and **none** of the named payment components or controllers exist.
- `crates/plausibility-sim/src/generate.rs` emits **metric `Sample`s only** (the `Input` enum, lines 38–46, has `Config`/`Table`/`Sample`/`Tick`/`Retire`/`Flush`); a grep for `log|trace|span` in the sim crate returns nothing. **No logs or traces are emitted.**
- Diurnal load (`triangle()` wave, `generate.rs:157`) and per-series noise (`generate.rs:317`) **are** present, as the first evaluator noted.

So the simulator is a deterministic, correlated, diurnal 4-series stand-in — but not the specified three-zone payment topology with an observability path, controllers, and logs/traces. R5 is a milestone-1 (in-scope) requirement, so this is the one high-severity gap in otherwise-complete stage-1 work.

My full re-score lands at **21/43 = 0.4884**, one requirement below the first evaluation's 0.5116 — a single borderline call (treating R16's missing bucketed sketch and R36's Go-less clustering as *partial* rather than implemented). The overall picture is identical: milestones 1–2 (spec, simulator, Rust core) are built and tested; the Go port, cold path, control/model filters, Lean model, visualisation and k8s packaging (milestones 3–4) are not started, which is expected for a run the README labels *"Stage 1 of 3 (Rust)"*.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `verdict.rs:52-93` struct + `to_bytes`/`from_bytes`; round-trip test in `tests/hot_path.rs` |
| R2 | One flag bit per hazard + UNCHECKED + SUMMARISED | ✓ implemented | `verdict.rs:7-20` flag module; same bits used in SPEC.md §2 and table |
| R3 | Written hot-path spec (SPEC.md) | ✓ implemented | `SPEC.md` §1-8 (checks, ladder, penalties, defaults) |
| R4 | Deterministic DES, integer-ns, own PRNG | ✓ implemented | priority queue `(time,seq)` `generate.rs:121-131`; SplitMix64→xoshiro256** `rng.rs:1`; determinism test in `tests/sim.rs` |
| R5 | Three-zone payment topology + observability + logs/traces | ~ **partial** | generic 4-series (zones a,b only), metrics-only; see contested-claim section |
| R6 | Scenario TOML; ten single-hazard + clean | ✓ implemented | `scenarios/clean.toml` + `h01..h10.toml`; `scenario.rs` |
| R7 | Injector per hazard; ground-truth JSONL | ✓ implemented | all 10 `Hazard` variants `generate.rs:66-95`, applied in `make_sample`; `Injection` truth written (corpus `truth_sha256`) |
| R8 | JSON Lines, ADR 4 (NaN/Inf, ids >2^53 as strings) | ✓ implemented | `codec.rs:12-18` NaN/+Inf/-Inf; reader parses string ids `codec.rs:168` |
| R9 | Scorer: detection, FP, time-to-detect | ✓ implemented | `score.rs:67-143` (grace = 3× interval, derived excluded from FP, ttd = first flag − start) |
| R10 | plausibility-core, no dependencies | ✓ implemented | `crates/plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | observe + tick/staleness, no I/O | ✓ implemented | `filter.rs:417 observe`, `412 tick`, `640 fire_due` emits MISSING |
| R12 | Integer arithmetic; floats only compared/subtracted | ✓ implemented | i64 ns, u64 counts; float only in max_step subtraction + summary sum |
| R13 | Seven hot-path checks | ✓ implemented | `filter.rs:488-568` sets OUT_OF_ORDER/CORRUPT/OVERFLOW/INFREQUENT/DELAYED/TOO_RAPID + MISSING via tick |
| R14 | Confidence = saturating subtraction of penalties | ✓ implemented | `verdict.rs:39-50 confidence()` |
| R15 | Spike ladder budget/4×/16×/sample | ✓ implemented | `filter.rs:186 target()`, window logic `542-568`, global budget `475` |
| R16 | Dedup/summary exact + bucketed sketch | ~ **partial** | counts/suppression/SUMMARISED correct (`flush_agg`); no exponent/mantissa sketch in `Agg` (`filter.rs:92-104`) |
| R17 | Sampling 1-in-N, dropped count reported | ✓ implemented | `filter.rs:596-606` carry; `flush_carry:312-335`; accounting test |
| R18 | Bounded state, fail-open UNCHECKED | ✓ implemented | `filter.rs:429-456` passthrough_overflow + UNCHECKED |
| R19 | Cold hazards UNCHECKED without valid cold result | ✓ implemented | `filter.rs:571-575` |
| R20 | Versioned, immutable table; version in verdict | ✓ implemented | `table.rs:72-176` immutable build; `install_table` swap; version stamped (`make_verdict`) |
| R21 | Rust core passes golden corpus | ✓ implemented | `corpus/manifest.tsv` + `tests/sim.rs:207 the_committed_corpus_verifies` |
| R22 | Latency benchmark | ✓ implemented | `examples/bench.rs` (mean/p50/p99/p99.9) |
| R23 | Native Go port (go/core) | ✗ missing | no go/ directory |
| R24 | Go verdicts identical to Rust | ✗ missing | no Go code |
| R25 | OTel Collector processor (Go) | ✗ missing | no go/processor |
| R26 | plausibility-ffi C ABI | ✗ missing | not a workspace member |
| R27 | Visualisation (viz/ + server) | ✗ missing | no viz/ |
| R28 | Cold-path service plausibility-memory | ✗ missing | no crate |
| R29 | ruVector cold path (hazards 2,4,9) | ✗ missing | `score.rs:21-25` cold path "not included" |
| R30 | Hazard 10 canary + CUSUM | ✗ missing | no canary/CUSUM code |
| R31 | Control-contract JSON Schema | ✗ missing | no schemas/ |
| R32 | Control filter plausibility-control | ✗ missing | no crate |
| R33 | Model filter plausibility-model | ✗ missing | no crate |
| R34 | Lean 4 model (spec/lean) | ✗ missing | no spec/lean |
| R35 | README build/run/test; tests pass | ✓ implemented | `README.md` §Build/Run/Tests; 46 tests pass |
| R36 | Template cluster rep, identical Rust & Go | ~ **partial** | Rust: `table.rs:120-142`, `filter.rs:422-427`, `codec.rs:280`; no Go, no cluster corpus fixture |
| R37 | plausibility-basic (14 cases, traces) | ✗ missing | no crate |
| R38 | Cold-path stuck-at detection | ✗ missing | cold path absent |
| R39 | Absent rules / planned drains | ✗ missing | no rules/drain support |
| R40 | ADR-19 cold-path FP rules | ✗ missing | cold path absent |
| R41 | gRPC Batch cold path | ✗ missing | no protobuf/gRPC |
| R42 | Kubernetes packaging | ✗ missing | no Dockerfiles/kustomize/Helm |
| R43 | Incident scenarios + viz amendments | ✗ missing | no source_url/[[note]] fields; no viz |

## Build & Test

Not re-run (skill §2 — scores already computed and stored):

```text
scores.json: test_coverage=1.0  defect_rate=1.0  code_quality=0.8333
             idiomatic=0.8  maintainability=0.5632  token_efficiency=0.0063
```

```text
46 #[test] functions across crates/*/{src,tests}; 0 #[ignore]/#[cfg(ignore)].
test_coverage=1.0 ⇒ cargo build --workspace + cargo test --workspace succeeded.
```

## Metrics

| Metric | Value |
|--------|-------|
| Rust lines (src + tests) | 4309 |
| Source files (excl. target/.git/.swarm/corpus/logs) | 72 |
| Workspace crates | 2 (plausibility-core, plausibility-sim) |
| Dependencies (sim only; core has none) | 4 (serde, serde_json, toml, sha2) |
| Tests total | 46 |
| Tests effective (passed+failed) | 46 |
| Skip ratio | 0% |

## Findings

Top findings (full list in `findings.jsonl`):

1. **[high] R5** — Simulator is a generic 4-series stand-in, not the three-zone payment topology; no logs/traces, no zone c, no payment components/controllers.
2. **[medium] R16** — Summary records omit the ADR-6 bucketed sketch (counts/suppression otherwise exact).
3. **[medium] R36** — Template clustering done in Rust only; no Go port or cluster corpus fixture to prove Rust==Go.
4. **[medium] R23–R34, R37–R43** — Milestones 3–4 (Go port, FFI, viz, cold path, control/model filters, Lean, k8s) not started — expected for a "Stage 1 of 3 (Rust)" run.

## Reproduce

```bash
cd "experiments/adrianco/experiment-114-metaharness-develop-plausibility-v010/stages/rust/a0-claude-haiku-5-5-low/runs/agent=claude-code_effort=low_language=rust_model=claude-haiku-5-5_prompt=stage-rust_stack=none_tooling=ruvnet-brain/rep1"
cat scores.json
cat scenarios/clean.toml                       # 4 generic series, zones a/b only
grep -rniE "log|trace|span" crates/plausibility-sim/src/   # (nothing — metrics only)
grep -n "customer\|fraud\|payment\|zone" docs/adr/0012-simulator.md docs/DESIGN.md
find . -maxdepth 2 -type d                      # only crates/core + crates/sim
grep -rcE "#\[test\]" crates/*/tests/*.rs crates/*/src/*.rs
```
