# Rust reference (`crates/`)

A two-crate Cargo workspace (`Cargo.toml`, resolver 2). `plausibility-core` is the
normative reference; `plausibility-sim` exercises it.

## `crates/plausibility-core` — the hot path

Dependency-free (`#![forbid(unsafe_code)]`), no allocation per sample. Public surface
(`src/lib.rs`): `Filter`, `Record`, `RecordKind`, `Sample`, `Sink`, `Stats`, `Sketch`,
`ThresholdTable`, `SeriesConfig`, `Kind`, `ColdMode`, `Verdict`, `Action`, `Rung`,
`confidence`, `flags`, `series_id`.

| file | lines | contents |
| --- | --- | --- |
| `src/filter.rs` | 815 | the `Filter` state machine: `observe`, `tick`, `flush`, aggregates, spike ladder, bounded state, staleness timer |
| `src/verdict.rs` | 219 | flag bits, 16-byte verdict encode/decode, confidence, action/rung enums |
| `src/sketch.rs` | 127 | 16-slot bit-indexed quantile sketch |
| `src/table.rs` | 113 | threshold table + per-series config and defaults; budget derivation |
| `src/lib.rs` | 27 | re-exports; `series_id` (64-bit FNV-1a over the UTF-8 name) |

`tests/hot_path.rs` (342) covers each hot hazard, every ladder rung, de-escalation,
dedup, global budget, cardinality-cap fail-open, cold-path expiry, and a randomised
property test (accounting, `SUMMARISED ⇔ suppressed > 0`, confidence soundness, that
the hot path never sets cold bits). `tests/no_alloc.rs` (52) uses a counting global
allocator to prove `observe`, `tick`, `flush` allocate nothing. `benches/latency.rs`
(53) is the 100 000-series latency benchmark.

## `crates/plausibility-sim` — simulator, scorer, corpus (ADR 12)

A binary crate that simulates a three-zone payment system, injects hazards on a
script, runs the reference hot path, and scores against ground truth.

| file | lines | contents |
| --- | --- | --- |
| `src/sim.rs` | 372 | discrete-event simulator over integer ns; model series + injectors |
| `src/jsonl.rs` | 353 | JSON Lines reader/writer (NaN/±Inf as strings; ids/seq as decimal strings) |
| `src/corpus.rs` | 169 | golden-corpus manifest update/verify |
| `src/score.rs` | 158 | detection / time-to-detect / false-positive scoring |
| `src/scenario.rs` | 157 | scenario TOML parsing, hazard injectors, glob matching |
| `src/main.rs` | 147 | CLI: `run`, `all`, `generate`, `filter`, `score`, `compare`, `corpus` |
| `src/rng.rs` | 80 | SplitMix64-seeded xoshiro256** PRNG (in-crate, platform-independent) |
| `src/sha256.rs` | 75 | SHA-256 for manifest hashes |
| `src/lib.rs` | 10 | module wiring |

`tests/sim.rs` (120): determinism, JSON round-trip (including NaN/Inf), every hot
hazard detected in its scenario with false-positive rate ≤ 0.1 %, all four rungs
reached in the burst scenario, and `corpus verify`.

### The model system (SPEC.md 8.1)

`customer.load_rps` plus, for each of `api`/`fraud`/`payment` × zones `a`/`b`/`c`:
`requests`, `errors` (counters, 1 s), `latency_ms` (gauge, 1 s, [0,60000], step 5000),
`cpu_pct` (gauge, 5 s, [0,100], step 60). Diurnal load; event jitter ±2 %; path lag
20–40 ms. Ticks every `tick_ms`, then a `flush`. Injectors map each scenario to one
hazard (drop, zero, counter wrap, NaN/bounds corruption, extra lag, rate multiply,
keep-1-in-N, unit change, rising lag). A `delayed` injection also emits a *derived*
`out_of_order` ground-truth row for its backlog.
