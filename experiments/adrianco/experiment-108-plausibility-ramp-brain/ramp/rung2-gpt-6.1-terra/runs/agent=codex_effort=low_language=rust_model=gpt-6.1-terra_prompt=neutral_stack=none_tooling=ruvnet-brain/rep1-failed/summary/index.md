# Architecture summary — Plausibility prototype (rust, codex/gpt-6.1-terra, effort=low)

`run-summary` skill not invoked (not directly available this session); this is a hand
summary of a small 3-file codebase.

## Workspace layout

Cargo workspace with two members (`Cargo.toml` → `plausibility-core`, `plausibility-sim`).
No Go module, no FFI crate, no viz/cold/control/model crates. Milestones 1–2 only, partial.

## `plausibility-core` (dependency-free, `src/lib.rs`, 297 lines)

The hot path. No external dependencies (ADR 10).

- **`Verdict`** (lib.rs:16) — 16-byte record: `confidence u8, action u8, flags u16,
  suppressed u32, lag_ms u32, format_version u8, rung u8, threshold_version u16`.
  `to_bytes()` (lib.rs:40) serialises little-endian; `new()` masks flags to `0x0fff`
  (bits 12–15 zero) and computes confidence as `255 - 32·popcount(hazard bits)` by
  saturating subtraction.
- **Flag constants** (lib.rs:2–13) — one bit per hazard (bits 0–9) plus `UNCHECKED` (10)
  and `SUMMARISED` (11).
- **`Config`** (lib.rs:53) — thresholds/defaults matching SPEC.md (expected 1 s, stale 3 s,
  delay 500 ms, window 1 s, budget 100, global 10000, bounds ±1e12).
- **`Core`** (lib.rs:104) — bounded series table (`Vec<State>`, fixed `capacity`), global
  window counter, optional cold-result cache.
  - `observe(Sample) -> Verdict` (lib.rs:137): per-sample checks — DELAYED, CORRUPT
    (bounds + max_step), TOO_RAPID (global + per-series budget), OUT_OF_ORDER, INFREQUENT,
    OVERFLOW (counter decrease). Fail-open: series beyond capacity return `UNCHECKED` and
    increment `overflowed_series`. Spike-ladder rung chosen from windowed per-series count
    (budget/4×/16×), immediate escalation, one-rung-per-window de-escalation. Cold-path
    hazards default to `UNCHECKED` unless a valid cold result is present.
  - `tick(now, emit)` (lib.rs:229): emits one MISSING verdict per newly-stale series.

## `plausibility-sim` (`src/lib.rs` 159, `src/main.rs` 31)

- **`Rng`** (lib.rs:5) — in-crate SplitMix64-seeded xoshiro256** (no `rand` crate).
- **`run(seed, scenario)`** (lib.rs:94) — a minimal deterministic DES: a `BinaryHeap`
  priority queue drives 3 "zone" series over 20 s of 1 Hz samples. Only two scenarios are
  hardcoded (`clean`, `delay`); no scenario files, no payment topology, no injector set.
- **`score(...)`** (lib.rs:52) — detection / false-positive / time-to-detect over the ADR 12
  window (`end + 3× expected`), counting `1 + suppressed` and excluding derived injections.
- **`main.rs`** — CLI: `--scenario clean|delay --seed N`, prints score summary.

## Flow

`sim::run` synthesises samples → `core.observe` returns verdicts → `sim::score` compares
against the single hardcoded injection. No JSONL I/O, no golden corpus, no cross-language
differential. The README candidly lists everything from milestone 3 onward as unimplemented.
