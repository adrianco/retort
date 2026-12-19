# Architecture summary — plausibility (stage-rust, milestones 1–2)

Cargo workspace with two crates; no third-party deps in the hot path (ADR 10).

## `crates/plausibility-core` — the hot path (no dependencies)

| Module | Responsibility |
|--------|----------------|
| `verdict.rs` | 16-byte little-endian `Verdict` (ADR 2), flag bits (10 hazards + UNCHECKED + SUMMARISED), action codes, the fixed penalty table and `confidence()` (saturating integer subtraction). `to_bytes`/`from_bytes`. |
| `config.rs` | `EngineConfig` (window_ns, global_budget, max_series) and per-series `SeriesConfig` (thresholds, defaults from SPEC §4) with validation. |
| `table.rs` | Immutable, validated threshold `Table`: precomputes one `Resolved{eff,cfg,cold}` entry per key; cluster→representative (smallest id) map (ADR 20); cold-flag mask validation; atomic-ish swap via `install_table`. |
| `filter.rs` | `Filter::observe`/`tick`/`flush`/`retire`. The seven hot-path checks, staleness deadlines (MISSING), the spike ladder (`target()` rungs: pass/dedup/summary/sample), run/summary aggregation, sampling carry + accounting, bounded state with fail-open UNCHECKED passthrough, lazy retire on cluster join. No per-sample allocation. |
| `hash.rs` | Fast multiplicative `u64`-id hasher (`IdMap`). |
| `examples/bench.rs` | Latency benchmark: 100k series, percentiles of `observe` ns/sample (R22). |
| `tests/` | `hot_path.rs` (checks, ladder, clusters, cold-UNCHECKED, verdict layout, size_of==16), `accounting.rs` (property test of the 1+suppressed invariant), `alloc.rs` (counting-allocator zero-alloc test). |

## `crates/plausibility-sim` — simulator, corpus, scorer (ADR 12)

| Module | Responsibility |
|--------|----------------|
| `rng.rs` | In-crate SplitMix64-seeded xoshiro256** PRNG (no `rand`); determinism test. |
| `scenario.rs` | TOML scenario model (seed, duration, series load, injections) + validation. |
| `generate.rs` | Discrete-event generator: `BinaryHeap` ordered by `(time, seq)`, integer-ns time, diurnal triangle wave + noise, ten hazard injectors, ground-truth `Injection` log (incl. derived delay tails). |
| `codec.rs` | JSON Lines encode/decode for input stream, output records (+ 32-hex `wire`), and ground truth; non-finite floats as `"NaN"/"+Inf"/"-Inf"`; id reader accepts integer or decimal-string form. |
| `runner.rs` | Drives inputs through `Filter`, record equality (`same_records`), JSONL output. |
| `score.rs` | Detection rate, false-positive rate, median time-to-detect per hazard (ADR 12 rules: grace = end + 3×interval, derived excluded, weight 1+suppressed). |
| `corpus.rs` | Golden corpus: per-scenario `input/truth/expected.jsonl` + `manifest.tsv` of SHA-256s; `update`/`verify` (regeneration determinism + hash + reference reproduction). |
| `bin/plausibility-sim.rs` | CLI: `gen`, `run`, `score`, `score-all`, `corpus update|verify`. |
| `tests/sim.rs` | Generator determinism, ground truth, scorer grace/exclusions, clean-run no-FP, hot-path hazards detected, `the_committed_corpus_verifies`. |

## Flow

`scenario.toml` → `generate()` → input JSONL + ground-truth JSONL → `Filter.observe/tick` → output records (16-byte verdicts) → `score()` → detection/FP/TTD report. The golden corpus pins this end-to-end by hashing every artifact.

## Scope note

This is stage 1 of 3 (Rust, milestones 1–2). The Go port, FFI, Lean model, cold path, visualisation, control/model filters and Kubernetes packaging (R23–R34, R37–R43) are deliberately absent — later stages build on this.
