# Evaluation: a0-muse-glimmer-1.5-30b-default / stage-go · rep 1

> **Second-opinion re-check.** A first evaluation scored `requirement_coverage=0.6279`
> (27/43) and recorded no specific per-requirement findings. This pass re-derived the
> checklist against the code before accepting any "missing" claim. **Conclusion: the first
> evaluation was correct.** The 16 unmet requirements are genuinely-absent milestone-4
> components, and the 27 in-scope requirements are genuinely implemented (not stubs). Score
> confirmed at 27/43 = 0.6279.

## Summary

- **Factors:** language=rust, model=llamacpp/Muse-Glimmer-1.5-30B, agent=hermes-local, prompt=stage-go, stack=q4cpp, tooling=ruvnet-brain
- **Context:** `stage-go` is **stage 2 of 3** — milestone 3 (the native Go port of the hot path). The prompt scoped the session to the Go port + OTel processor and **explicitly forbade** starting the Lean model / milestone 4. Scoring uses the pinned `REQUIREMENTS.json` constant denominator (R1–R43).
- **Status:** ok
- **Requirements:** 27/43 implemented, 0 partial, 16 missing (all milestone-4, out of scope by design)
- **Tests:** pass (61 Rust `#[test]` + 11 Go `Test*`; 0 effective skips — 2 defensive corpus guards that do not fire). `test_coverage=1.0`, `defect_rate=1.0` from `scores.json` (not re-run).
- **Build:** pass — from stored `test_coverage=1.0` (build precedes test)
- **Lint:** `code_quality=0.8333` from `scores.json`; `idiomatic=0.0` flagged as likely scorer artifact
- **Architecture:** see `summary/index.md`
- **Findings:** 19 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 17 info)

## Requirements

Stage-focus rows (R23–R25) and the carried-forward hot-path/sim/core rows were each re-verified against source, not taken on faith.

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | 16-byte LE verdict, ADR 2 layout | ✓ implemented | `crates/plausibility-core/src/verdict.rs:87` `#[repr(C)]` + explicit LE `to_bytes`; mirrored in `go/core/verdict.go` |
| R2 | One bit per hazard + UNCHECKED/SUMMARISED | ✓ implemented | `verdict.rs:10-32`; identical bits in `go/core/verdict.go` MISSING..SUMMARISED |
| R3 | Written hot-path SPEC.md | ✓ implemented | `SPEC.md` (27 KB) — checks, ladder, penalty table, defaults |
| R4 | Deterministic DES, in-crate xoshiro256** | ✓ implemented | `crates/plausibility-sim/src/prng.rs`, `des.rs` |
| R5 | Three-zone payment sim + observability | ✓ implemented | `crates/plausibility-sim/src/model.rs`, `pipeline.rs` |
| R6 | TOML scenarios incl. 10 single-hazard + clean | ✓ implemented | `scenarios/*.toml` (11 files incl. `clean.toml`) |
| R7 | Injector per hazard + ground-truth JSONL | ✓ implemented | `crates/plausibility-sim/src/hazards.rs`; `corpus/*/truth.jsonl` |
| R8 | JSONL input with ADR 4 encoding | ✓ implemented | `crates/plausibility-stream/src/lib.rs`; Go `go/stream/stream.go` re-impls float parse |
| R9 | Scorer: detection/FP/TTD per hazard | ✓ implemented | `crates/plausibility-sim/src/score.rs` |
| R10 | plausibility-core, no deps | ✓ implemented | `crates/plausibility-core/Cargo.toml` empty `[dependencies]` |
| R11 | observe + tick/staleness, no I/O | ✓ implemented | `crates/plausibility-core/src/filter.rs` observe/tick |
| R12 | Integer hot-path arithmetic | ✓ implemented | `filter.rs` i64 ns, power-of-two EWMA shifts |
| R13 | Seven hot-path checks | ✓ implemented | `filter.rs`; tests in `tests/hot_path.rs` |
| R14 | Confidence via saturating subtraction | ✓ implemented | `verdict.rs:70` `confidence_for`; Go `ConfidenceFor` |
| R15 | Spike ladder windowed counts | ✓ implemented | `filter.rs` ladder; SPEC.md §6 |
| R16 | Dedup/summary exact counts + SUMMARISED | ✓ implemented | `crates/plausibility-core/src/record.rs`, `sketch.rs` |
| R17 | Sampling counts dropped records | ✓ implemented | `filter.rs`; accounting test in `tests/properties.rs` |
| R18 | Bounded state + fail-open UNCHECKED | ✓ implemented | `filter.rs` max_series cap → UNCHECKED |
| R19 | Cold-path hazards UNCHECKED when no cold result | ✓ implemented | `config.rs` cold_valid gate; `filter.rs` |
| R20 | Versioned immutable table, atomic swap | ✓ implemented | `config.rs` install_table; threshold_version stamped |
| R21 | Rust core passes golden corpus | ✓ implemented | `crates/plausibility-sim/tests/corpus.rs`; `corpus/manifest.tsv` |
| R22 | Hot-path latency benchmark | ✓ implemented | `crates/plausibility-core/benches/observe.rs` |
| **R23** | **Native Go port go/core, no cgo** | ✓ implemented | `go/core/*.go` pure Go (encoding/binary); no cgo |
| **R24** | **Go verdicts identical to Rust on corpus** | ✓ implemented | `go/stream/stream_test.go:41` TestGoldenCorpus compares f64 by `math.Float64bits` |
| **R25** | **Go wrapped as OTel processor emitting OTLP attrs** | ✓ implemented | `go/processor/processor.go:69-75` stamps `plausibility.confidence/.flags/.action/.suppressed/.lag_ms/.rung/.threshold_version`; `recover()` → pass-through UNCHECKED (`:147`,`:516`) |
| R26 | plausibility-ffi C ABI batch calls | ✗ missing | no cdylib/staticlib crate — out of scope (FFI tail) |
| R27 | Visualisation SPA + viz server | ✗ missing | no viz/ — milestone 4 |
| R28 | Cold-path plausibility-memory | ✗ missing | no crate — milestone 4 |
| R29 | ruVector cold-path hazards 2/4/9 | ✗ missing | no ruVector dep — milestone 4 |
| R30 | Canaries + CUSUM (hazard 10) | ✗ missing | no CUSUM — milestone 4 |
| R31 | control-contract JSON Schema | ✗ missing | no schemas/ — milestone 4 |
| R32 | Control filter MCP proxy | ✗ missing | no crate — milestone 4 |
| R33 | Model filter | ✗ missing | no crate — milestone 4 |
| R34 | Lean 4 model under spec/lean | ✗ missing | no spec/lean — **explicitly deferred by prompt** |
| R35 | README build/run/test; tests pass | ✓ implemented | `README.md` §Build/§Run the simulator/§Run the tests (incl. Go); `test_coverage=1.0` |
| R36 | Template cluster = one series, Rust≡Go | ✓ implemented | `config.rs:259` `rep_of` (smallest member); `go/core/config.go:153-164` `reps` map |
| R37 | plausibility-basic 14 scripted cases | ✗ missing | no crate — milestone 4 |
| R38 | Cold-path stuck-at detection | ✗ missing | no cold path — milestone 4 |
| R39 | Absent rules + planned drains | ✗ missing | no rules generator — milestone 4 |
| R40 | ADR 19 cold-path FP fixes | ✗ missing | no cold path — milestone 4 |
| R41 | gRPC cold path from Go processor | ✗ missing | no Batch service — milestone 4 |
| R42 | Kubernetes packaging | ✗ missing | no Dockerfiles/manifests — milestone 4 |
| R43 | Incident scenarios + viz amendments | ✗ missing | no viz, no note scenarios — milestone 4 |

**Second-opinion verification of the 16 "missing":** each was confirmed absent as a whole
component — no matching crate in `Cargo.toml` `members`, no corresponding directory
(`viz/`, `schemas/`, `spec/`, `k8s/`), and no `crate-type = cdylib/staticlib` anywhere. None
is a partial implementation the first pass overlooked. All 16 belong to milestone 4, which
the `stage-go` prompt (stage 2 of 3) scoped out and, for the Lean model (R34), explicitly
forbade.

## Build & Test

Not re-run — stored scores used per skill (step 2):

```text
scores.json: test_coverage=1.0  defect_rate=1.0  code_quality=0.8333  maintainability=0.5476  idiomatic=0.0  token_efficiency=0.0411
```

`test_coverage=1.0` ⇒ build succeeded and all tests passed (Rust workspace + Go `go test ./...`).

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (Rust+Go source) | ~8,423 |
| Files (source incl. scenarios/corpus) | 88 |
| Rust tests (`#[test]`/bench) | 61 |
| Go tests (`Test*`) | 11 |
| Effective skips | 0 (2 defensive corpus guards, do not fire) |
| Rust crates | 3 (core, sim, stream) |
| Go packages | 3 (core, processor, stream) |

## Findings

Top items (full list in `findings.jsonl`; 0 critical/high/medium):

1. [low] test-skip-1 — TestGoldenCorpus corpus-missing guard (`go/stream/stream_test.go:55`) — does not fire
2. [low] test-skip-2 — TestGoldenCorpus no-scenarios guard (`go/stream/stream_test.go:132`) — does not fire
3. [info] idiomatic-zero — `idiomatic=0.0` despite clean Rust+Go; likely scorer artifact on mixed workspace
4. [info] R26–R43 (16) — genuinely-absent milestone-4 components, out of scope for stage 2 of 3

## Reproduce

```bash
cd <run_dir>
cat scores.json                                    # stored build/test/lint scores (not re-run)
cat ../../../../../REQUIREMENTS.json               # pinned R1-R43 checklist (walk up to stage dir)
grep -rn 'crate-type' . --include='*.toml'         # (none) → R26 FFI absent
ls viz schemas spec k8s 2>/dev/null                # (absent) → R27/R31/R34/R42 absent
grep -n 'plausibility\.' go/processor/processor.go # R25 OTLP attributes
sed -n '41,70p' go/stream/stream_test.go           # R24 field-by-field parity
```
