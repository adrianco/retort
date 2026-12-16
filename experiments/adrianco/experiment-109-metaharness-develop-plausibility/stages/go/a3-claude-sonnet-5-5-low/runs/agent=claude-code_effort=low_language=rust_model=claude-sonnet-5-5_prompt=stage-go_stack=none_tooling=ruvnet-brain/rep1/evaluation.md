# Evaluation: a3-claude-sonnet-5-5-low · rep 1 (SECOND OPINION)

## Summary

- **Factors:** language=rust, model=claude-sonnet-5-5, agent=claude-code, effort=low, prompt=stage-go, tooling=ruvnet-brain
- **Status:** ok — `test_coverage=1.0` from `scores.json` (build + all tests pass)
- **Requirements:** 25/35 implemented, 1 partial (R25), 9 missing (R26–R34)
- **Tests:** pass (test_coverage=1.0); 1 skipped (`TestDifferentialAgainstRust`, gated on Rust release binary)
- **Build:** pass — not re-run (read from `scores.json`)
- **Lint:** code_quality=0.83; idiomatic=0.0 flagged as a likely scorer artifact
- **Architecture:** see `summary/index.md`
- **Findings:** 12 items in `findings.jsonl` (0 critical, 1 high, 1 medium, 9 low, 1 info)

## Second-opinion verdict on the re-checked claim (R25)

The first evaluation claimed R25's fail-open clause was not met: *"the Go OTel processor never recovers from panics / passes data UNCHECKED."* **I went to the code and confirm the substance of that claim, with one correction.**

- **OTLP-attributes half — IMPLEMENTED and tested.** `SetVerdictAttributes` (`go/processor/processor.go:290-313`) attaches all seven required attributes — `plausibility.confidence`, `.flags`, `.action`, `.suppressed`, `.lag_ms`, `.rung`, `.threshold_version` (plus format_version, record_kind and aggregate totals). `TestVerdictsAsAttributes` (`processor_test.go:88`) asserts the clean/delayed/NaN cases, and `TestProcessorMatchesCore` (`processor_test.go:198`) checks the processor's verdicts equal the core's over 2000 random samples.
- **Panic-recovery half — GENUINELY MISSING.** `grep -rn "recover(" go/` returns nothing; `grep -rni recover go/` returns nothing. `ConsumeMetrics` → `judge` (`processor.go:148-221`) runs `core.Filter.Observe` inside `RemoveIf` closures with **no deferred `recover()`**, so a panic in the hot path propagates and aborts the Collector pipeline instead of failing open UNCHECKED (ADR 7). *(The core does implement fail-open `FlagUnchecked` for over-capacity series and cold-path hazards — `go/core/filter.go:217,317` — but that is R18/R19, not the processor-level panic guard R25 asks for.)*
- **Correction to the first evaluator:** it attributed the phrase *"recovers from panics by passing data UNCHECKED"* to a **doc comment at `processor.go:1-3`**. The package doc (`processor.go:1-4`) makes no such claim — that phrasing comes from R25's `how_to_verify` text / ADR 7. The code neither does it nor claims to.

**Conclusion: R25 is `partial`** — the primary, substantive deliverable (verdicts as OTLP attributes) is complete and tested; only the panic-recovery resilience clause is absent. This does not count toward `requirement_coverage`. The first evaluator's bottom line stands.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1–R22 | Rust core + simulator (milestones 1–2) | ✓ implemented | `crates/plausibility-{core,sim}`, `scenarios/` (11 TOML), `corpus/`, `benches/`; test_coverage=1.0 |
| R23 | Native Go port of hot path, no cgo | ✓ implemented | `go/core/*.go` — Observe/Tick, checks, ladder, sketch; no cgo |
| R24 | Go verdicts identical to Rust | ✓ implemented | golden-corpus test + `TestProcessorMatchesCore`; `TestDifferentialAgainstRust` skips w/o release binary |
| R25 | OTel processor: verdicts as OTLP attrs **+ recover from panics UNCHECKED** | ~ partial | attrs done & tested (`processor.go:290-313`); **no `recover()` anywhere in `go/`** |
| R26 | C ABI crate plausibility-ffi | ✗ missing | only two crates; no `extern "C"` (milestone 4, out of scope for stage-go) |
| R27 | Visualisation (viz/ SPA + server) | ✗ missing | no viz/ (out of scope) |
| R28 | Cold-path plausibility-memory | ✗ missing | no such crate (out of scope) |
| R29 | ruVector cold path (hazards 2,4,9) | ✗ missing | no ruVector dep, no traits (out of scope) |
| R30 | Hazard 10 canaries + CUSUM | ✗ missing | no cusum/canary (out of scope) |
| R31 | Control-contract JSON Schema | ✗ missing | no *.schema.json (out of scope) |
| R32 | Control filter plausibility-control | ✗ missing | no such crate (out of scope) |
| R33 | Model filter plausibility-model | ✗ missing | no such crate (out of scope) |
| R34 | Lean 4 model under spec/lean | ✗ missing | no spec/lean (out of scope) |
| R35 | README + tests exist and pass | ✓ implemented | `README.md`; test_coverage=1.0 |

Milestone 4 (R26–R34) was **explicitly out of scope** for the stage-go prompt, so these are filed `low` severity — but they are genuinely absent, so they still reduce raw `requirement_coverage` (which measures completeness against the fixed 35-item denominator, not scope).

## Build & Test

Scores read from `scores.json` (inline eval gate; not re-run per the evaluate-run skill):

```text
test_coverage=1.0    build + all tests pass
code_quality=0.8333
defect_rate=0.9747   build+test succeeded
maintainability=0.4349
idiomatic=0.0        (likely scorer artifact — contradicts code_quality & the source)
token_efficiency=0.0429
```

## Metrics

| Metric | Value |
|--------|-------|
| Rust source+test LOC | 3389 (18 files) |
| Go source+test LOC | 2278 (10 files) |
| Skipped tests | 1 (`TestDifferentialAgainstRust`) |
| test_coverage | 1.0 |

## Findings

Top 5 by severity (full list in `findings.jsonl`):

1. [high] R25 — OTel processor emits verdict attributes but never recovers from panics (fail-open clause missing)
2. [medium] `TestDifferentialAgainstRust` skips unless the Rust release binary is built
3. [low] R26 — no C ABI crate plausibility-ffi (out of scope)
4. [low] R27 — no visualisation (out of scope)
5. [low] R28 — no cold-path plausibility-memory (out of scope)

## Reproduce

```bash
cd <run_dir>
grep -rn "recover(" go/            # => nothing: no panic guard
grep -rni recover go/              # => nothing
sed -n '288,313p' go/processor/processor.go   # SetVerdictAttributes: all 7 attrs
sed -n '1,4p' go/processor/processor.go       # package doc makes no panic claim
find crates -iname '*ffi*'; find . -type d -iname viz; find . -iname '*.schema.json'  # all empty
grep -rn 't\.Skip' go --include='*.go'        # core_test.go:150
```
