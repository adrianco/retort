# Evaluation: Muse-Glimmer-1.5-30B · rust · hermes-local · rep 1 (SECOND OPINION)

## Summary

- **Factors:** language=rust, model=llamacpp/Muse-Glimmer-1.5-30B, agent=hermes-local, prompt=stage-lean, stack=q4cpp, tooling=ruvnet-brain, effort=default
- **Status:** ok (build + tests pass; `test_coverage=1.0`, `defect_rate=1.0` from scores.json)
- **Requirements:** 28/43 implemented, 0 partial, 15 missing (requirement_coverage = 0.6512)
- **Tests:** build+tests green (test_coverage=1.0); 2 conditional `t.Skip` guards in Go (do not fire — corpus present); 0 Rust `#[ignore]`
- **Build:** pass (from scores.json, not re-run)
- **Lint:** code_quality=0.8333 (from scores.json)
- **Architecture:** run-summary skill not available in this session — skipped
- **Findings:** 17 items in `findings.jsonl` (15 high requirement_missing, 2 info skipped_test)

## Second-opinion verdict on the five disputed claims

The first evaluation (requirement_coverage=0.6512) flagged R26–R30 as NOT met. I went and looked for each
implementation in the code. **All five are genuinely absent — the first evaluator was correct on every one.**

| Claim | First evaluator | Re-check verdict | Evidence I checked |
|----|----|----|----|
| R26 C ABI `plausibility-ffi` | missing | **CONFIRMED missing** | Workspace members = core/stream/sim only (Cargo.toml); `rg 'extern "C"'` → 0 hits in source; `rg 'cdylib\|staticlib'` → docs only |
| R27 viz SPA + `plausibility-viz` | missing | **CONFIRMED missing** | No `viz/` dir; no `crates/plausibility-viz`; `rg -i 'plausibility-viz\|websocket'` → only docs/adr/0011,0017 |
| R28 cold-path `plausibility-memory` | missing | **CONFIRMED missing** | No `crates/plausibility-memory`; `rg -i plausibility-memory` → docs only; hot path only passes cold hazards UNCHECKED (`crates/plausibility-core/src/filter.rs:434-437`) |
| R29 ruVector cold path (haz 2/4/9) | missing | **CONFIRMED missing** | `rg -i ruvector` in crates/ → only the "section intentionally empty" comment at `crates/plausibility-core/Cargo.toml:9`; no Topology/Coherence/Absence/Clusterer traits; hazards 2/4/9 never detected |
| R30 hazard-10 canary + CUSUM | missing | **CONFIRMED missing** | `rg -i 'cusum\|canary'` → 0 hits in crates/go/ (docs only); DEGRADATION flag defined (`verdict.rs:28`, `go/core/verdict.go:17`) and injected by the simulator (`crates/plausibility-sim/src/hazards.rs:72`) but never raised by a detector |

No correction to the first evaluation: the five claimed-missing requirements are missing. The re-scored
requirement_coverage is unchanged at **28/43 = 0.6512**.

## Requirements (full checklist, R1–R43)

Milestones 1–3 (spec, simulator, Rust core, Go port) plus the Lean model and README are implemented; the
rest of the first release (milestone 4: viz, cold path, control/model filters, k8s) is absent.

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict | ✓ implemented | `crates/plausibility-core/src/verdict.rs` (layout + round-trip tests) |
| R2 | per-hazard flags + UNCHECKED/SUMMARISED | ✓ implemented | `verdict.rs:9-30`; SPEC.md flag table; mirrored in `go/core/verdict.go` |
| R3 | written hot-path spec | ✓ implemented | SPEC.md (checks, ladder, penalty table, defaults) |
| R4 | deterministic DES + own PRNG | ✓ implemented | `crates/plausibility-sim/src/prng.rs` SplitMix64→xoshiro256**; `des.rs` |
| R5 | three-zone payment model | ✓ implemented | `crates/plausibility-sim/src/model.rs` (zones a/b/c) |
| R6 | TOML scenarios incl. 10 hazards + clean | ✓ implemented | `scenarios/` 11 files (clean + 10 hazards) |
| R7 | injectors + ground-truth log | ✓ implemented | `crates/plausibility-sim/src/hazards.rs`; corpus `truth.jsonl` |
| R8 | JSONL hot-path input, ADR 4 encoding | ✓ implemented | `crates/plausibility-stream`; corpus input.jsonl uses NaN/+Inf, string ids |
| R9 | scorer (detection/FP/TTD) | ✓ implemented | `crates/plausibility-sim/src/score.rs` |
| R10 | `plausibility-core` no deps | ✓ implemented | `crates/plausibility-core/Cargo.toml` empty [dependencies] |
| R11 | observe + tick, no I/O | ✓ implemented | `crates/plausibility-core/src/filter.rs` |
| R12 | integer arithmetic on times/rates | ✓ implemented | `filter.rs` (i64 ns, u32/u64, shift EWMAs) |
| R13 | seven hot-path checks | ✓ implemented | `verdict.rs:9-24` flags; `filter.rs` checks + tests |
| R14 | saturating-subtraction confidence | ✓ implemented | `verdict.rs:54-64` penalty table, confidence_for |
| R15 | spike ladder windowed counts | ✓ implemented | `filter.rs` ladder; SPEC.md rungs |
| R16 | dedup/summary exact counts + sketch | ✓ implemented | `crates/plausibility-core/src/sketch.rs`, `record.rs` |
| R17 | sampling counts dropped | ✓ implemented | `filter.rs` + `tests/properties.rs` accounting |
| R18 | bounded state + fail-open UNCHECKED | ✓ implemented | `filter.rs:381` cap → UNCHECKED + counter |
| R19 | cold hazards UNCHECKED when no cold result | ✓ implemented | `filter.rs:434-437` cold_valid_at → UNCHECKED |
| R20 | versioned atomic threshold table | ✓ implemented | `crates/plausibility-core/src/config.rs` (version stamped) |
| R21 | Rust core passes golden corpus | ✓ implemented | `crates/plausibility-sim/tests/corpus.rs` + `corpus/manifest.tsv` |
| R22 | latency benchmark | ✓ implemented | `crates/plausibility-core/benches/observe.rs` |
| R23 | native Go port, no cgo | ✓ implemented | `go/core/` (filter.go, verdict.go) |
| R24 | Go verdicts identical to Rust | ✓ implemented | `go/stream/stream_test.go:41` reads `corpus/expected.jsonl` + manifest |
| R25 | Go OTel Collector processor | ✓ implemented | `go/processor/processor.go:69` stamps plausibility.* attrs; panic recover → UNCHECKED (:147) |
| R26 | C ABI `plausibility-ffi` | ✗ missing | see second-opinion table |
| R27 | viz SPA + `plausibility-viz` | ✗ missing | see second-opinion table |
| R28 | cold-path `plausibility-memory` | ✗ missing | see second-opinion table |
| R29 | ruVector cold path (haz 2/4/9) | ✗ missing | see second-opinion table |
| R30 | hazard-10 canary + CUSUM | ✗ missing | see second-opinion table |
| R31 | control-contract JSON Schema | ✗ missing | no schemas/ dir; no *.schema.json |
| R32 | `plausibility-control` MCP proxy | ✗ missing | crate absent (docs only) |
| R33 | `plausibility-model` filter | ✗ missing | crate absent (docs only) |
| R34 | Lean 4 executable model | ✓ implemented | `spec/lean/` (Main.lean emits expected.jsonl) |
| R35 | README build/run/test + tests pass | ✓ implemented | README.md:53-236; test_coverage=1.0 |
| R36 | template cluster as one series | ✓ implemented | `filter.rs:29,367` representative/lazy-retire; corpus `clusters` in table |
| R37 | `plausibility-basic` 14-case loop | ✗ missing | crate absent (docs only) |
| R38 | cold-path stuck-at detection | ✗ missing | cold path absent; `rg stuck` docs only |
| R39 | absent rules / planned drains | ✗ missing | no rules generator / drain gauges |
| R40 | cold-path false-positive fixes (ADR 19) | ✗ missing | cold path absent |
| R41 | gRPC cold path from Go processor | ✗ missing | no .proto/tonic/grpc |
| R42 | Kubernetes packaging | ✗ missing | no Dockerfiles/kustomize/helm/workflow |
| R43 | incident scenarios + viz amendments | ✗ missing | viz absent |

Implemented: R1–R25, R34, R35, R36 = **28**. Missing: R26–R33, R37–R43 = **15**. Total = 43.

## Build & Test

Scores read from `scores.json` (not re-run, per skill step 2):

```text
test_coverage   = 1.0     (build + all tests passed — test gate PASS)
defect_rate     = 1.0     (build+test succeeded)
code_quality    = 0.8333
maintainability = 0.5476
idiomatic       = 0.0     (scoring artifact, not a conformance signal)
token_efficiency= 0.0472
```

## Metrics

| Metric | Value |
|--------|-------|
| Rust crates | 3 (core, stream, sim) |
| Go packages | 3 (core, processor, stream) |
| Lean project | spec/lean (executable model) |
| Scenarios | 11 (clean + 10 hazards) |
| Corpus scenarios | 11 (input/expected/truth.jsonl each) |
| Rust `#[ignore]` | 0 |
| Go `t.Skip` (conditional guards) | 2 (do not fire) |
| Requirement coverage | 28/43 = 0.6512 |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] R26 — No C ABI crate plausibility-ffi with batch calls
2. [high] R27 — No visualisation (viz SPA + plausibility-viz server)
3. [high] R28 — No cold-path service plausibility-memory
4. [high] R29 — No ruVector cold-path detection of hazards 2/4/9
5. [high] R30 — No hazard-10 canary + CUSUM degradation detection

(R31–R33, R37–R43 are the remaining 10 high requirement_missing findings; 2 info skipped_test guards.)

## Reproduce

```bash
cd <run_dir>
cat scores.json
rg 'extern "C"' crates go                       # R26: none
ls viz 2>/dev/null; rg -i plausibility-viz crates go   # R27: none
rg -i plausibility-memory crates go              # R28: none
rg -i ruvector crates go                         # R29: comment only
rg -i 'cusum|canary' crates go                   # R30: none
find . -name '*.schema.json' -not -path '*/target/*'   # R31: none
find . \( -iname 'Dockerfile*' -o -iname 'kustomization*' \) -not -path '*/target/*'  # R42: none
```
