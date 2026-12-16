# Architecture summary — plausibility (stage 1: Rust hot path + simulator)

A Cargo workspace of two crates. This is stage 1 of a 3-stage build; only
milestones 1–2 of TASK.md are in scope (per `prompts/stage-rust.md`).

## Crates / modules

### `plausibility-core` — the reference hot path (no dependencies)
- `verdict.rs` — 16-byte little-endian `Verdict` (confidence, action, flags,
  suppressed, lag_ms, format_version, rung, threshold_version), the flag-bit
  assignment (10 hazards + UNCHECKED + SUMMARISED), `Action` enum, the penalty
  table and `confidence()` (saturating subtraction). Encode/decode with
  validation of reserved bits / format / rung.
- `record.rs` — `Record` (per emitted record) and `Summary` (finite count, sum,
  min, max, `Sketch`); `Sink` trait (any `FnMut(&Record)`).
- `sketch.rs` — fixed 32-slot quantile sketch keyed from IEEE-754 bits (no log),
  exact counts with an `unbucketed` overflow counter.
- `table.rs` — versioned, immutable `Table` of per-series `Thresholds`, ladder
  knobs (budget, dedup/summarise factors, sample_keep, missing/infrequent
  factors, penalties, cold validity), `rung_for()`, and full `validate()`.
- `engine.rs` — `Engine` with `observe()` / `tick()` / `finish()`. Fixed-capacity
  open-addressed series table allocated once (bounded state, fail-open UNCHECKED
  on overflow). Implements the 7 hot-path checks, the spike ladder
  (pass/dedup/summarise/sample rungs), confidence stamping, cold-path UNCHECKED,
  and threshold-version stamping.

### `plausibility-sim` — simulator, scorer, golden corpus
- `rng.rs` — in-crate SplitMix64-seeded xoshiro256** PRNG (not the `rand` crate).
- `scenario.rs` — `Hazard` enum (10 hazards ↔ flag bits) + TOML scenario parsing.
- `model.rs` — discrete-event simulator: 3 zones × 3 signals, `BinaryHeap` ordered
  by `(time, creation-order)`, integer triangle-wave load + noise, injectors for
  all 10 hazards, ground-truth planning (incl. derived out-of-order after delay).
- `jsonio.rs` — JSON Lines codecs (ADR 4): NaN/+Inf/-Inf as strings, series ids as
  decimal strings; input events, output records, table, ground truth.
- `replay.rs` — feeds an input stream through `plausibility-core`, emits verdict JSONL.
- `score.rs` — detection rate, false-positive rate and time-to-detect per hazard;
  derived injections excluded from FP; records counted as `1 + suppressed`.
- `corpus.rs` — golden corpus: regenerate + SHA-256 manifest, deterministic re-gen check.
- `main.rs` — CLI: run / run-all / generate / replay / score / corpus build|verify.

## Data flow

scenario.toml → `model::generate` → input.jsonl (+ ground_truth.jsonl)
  → `replay` through `Engine` → expected.jsonl (verdict records)
  → `score` vs ground truth → scorecard. `corpus` hashes all of it into a manifest.

## Not built in this stage (milestones 3–4, deferred by the prompt)
Go port, OTel processor, FFI crate, visualisation, cold-path memory service,
ruVector cold path, control/model filters, Lean model. SPEC.md §14 lists these
as "not yet specified (later stages)".
