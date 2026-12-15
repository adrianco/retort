# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| plausibility-core/src/lib.rs | Dependency-free, no-alloc hot path: 16-byte verdict wire format, seven hot-path checks, spike ladder, bounded per-series state | `Verdict` (`to_bytes`/`from_bytes`), `Config`, `Sample`, `Missing`, `Core` (`new`, `observe`, `tick`, `cardinality_overflow`), `Action`, `Rung`, `FLAG_*` consts |
| plausibility-sim/src/main.rs | Deterministic single-hazard simulator and scorer; emits input/expected/ground-truth/score JSONL per scenario | `main`; CLI `plausibility-sim <hazard\|all> [--seed --scenario-dir --output --expected --ground-truth --score --quiet]`; internal `Rng` (xoshiro256**/SplitMix64), `Event`, `Injection`, `Score` |
| go/core/core.go | Native Go port of the hot path, kept in sync with SPEC.md flag bits, thresholds and op order | `Verdict` (`Bytes`), `Config`, `DefaultConfig`, `Input`, `Core` (`New`, `Observe`, `Tick`), `MissingRecord`, `Action`/`Rung` consts, flag consts |
| plausibility-memory/src/lib.rs | Cold-path trait seams and dependency-free fallback algorithms (no ruVector) | traits `Topology`, `Coherence`, `Absence`, `Forecast`, `Clusterer`, `Gate`, `Drift`; `Cusum`; `cross_signal_flags`, `cold_unavailable_flags`, `canary_failed` |
| plausibility-control/src/lib.rs | Local control-contract evaluation with a gate adapter seam | `Contract`, `SignalRequirement`, `ActionContract`, `LowConfidencePolicy`, `Request`, `Result`, `Decision`, `GateAdapter`, `ContractGate::evaluate` |
| plausibility-model/src/lib.rs | Expected-effect tracker for controller model checks (uses `Cusum`) | `ExpectedEffect`, `Direction`, `Prediction`, `ModelTracker` (`begin`, `observe`) |
| plausibility-core/Cargo.toml | Crate manifest for the hot-path core (no dependencies) | — |
| plausibility-sim/Cargo.toml | Crate manifest; depends on `plausibility-core` | — |
| plausibility-memory/Cargo.toml | Crate manifest; depends on `plausibility-core` | — |
| plausibility-control/Cargo.toml | Crate manifest (no dependencies) | — |
| plausibility-model/Cargo.toml | Crate manifest; depends on `plausibility-memory` | — |
| Cargo.toml | Workspace manifest listing the five crates | — |
| go/go.mod | Go module `plausibility` (go 1.27) | — |
| go/core/core_test.go | Go unit tests: wire/hot-path conformance, order/wrap/fail-open, missing timer | `TestVerdictWireAndHotPathConformance`, `TestOrderWrapAndBoundedFailOpen`, `TestMissingTimer` |
| go/core/conformance_test.go | Go golden-corpus test (hardcoded shared stream-edge cases) | `TestGoldenCorpus` |
| plausibility-core/src/lib.rs (tests) | Inline Rust unit tests for core | `wire_is_16_byte_little_endian_roundtrip`, `detects_order_lag_and_counter_wrap`, `bounded_state_fails_open_and_tick_reports_missing` |
| plausibility-sim/src/main.rs (tests) | Inline Rust unit tests for simulator | `rng_is_seeded_and_repeatable`, `event_priority_is_time_then_sequence` |
| scenarios/single-hazards.toml | Deterministic v1 schedule: seed, duration, interval, jitter, injection window, 10 hazard names | — |
| schemas/control-contract.schema.json | JSON Schema (draft 2020-12) for the control contract | — |
| corpus/manifest.json | Corpus manifest; `files` empty, notes the generate command | — |
| corpus/<hazard>/{input,expected,ground-truth}.jsonl, score.json | Generated golden corpus for 10 hazards (sim output, not hand-written) | — |

Notes:
- Test files are inline `#[cfg(test)]` modules in the Rust crates plus two Go `_test.go` files; there are no standalone test modules beyond those listed.
- `docs/` (PRFAQ, DESIGN, 16 ADRs) is the provided specification, not generated code; `SPEC.md` and `README.md` are agent-written prose.
