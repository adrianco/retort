Plausibility - stage 1 of 3 (Rust)

Milestones 1-2 only: SPEC.md, the deterministic simulator, and the Rust
reference hot path `plausibility-core`. No Go port, FFI crate, Lean model,
or cold path yet - those are later stages. The hot path has no dependencies
(ADR 0010) and never touches ruVector.

Layout
  SPEC.md                 Hot-path specification v1 (flag bits, penalties,
                          thresholds, ladder, clusters, scoring rules)
  crates/plausibility-core/
    Hot path: seven checks, spike ladder, template clusters (ADR 0020),
    16-byte verdict, bounded state, hand-rolled JSON codec. No deps.
  crates/plausibility-sim/
    Deterministic simulator (SplitMix64/xoshiro256**, no rand), the ten
    single-hazard scenarios + clean run, ground truth, scorer, golden
    corpus generation/verification.
  corpus/                 Golden corpus: 11 scenarios (seed 42, 120 s)
                          + manifest.json / manifest.csv with SHA-256 pins.
  docs/                   Design docs and ADRs (the source specification)

Build
  cargo build
  cargo build --release

Run the simulator
  cargo run -p plausibility-sim -- gen clean            # one scenario
  cargo run -p plausibility-sim -- gen missing --seed 7 --duration-s 60 --out /tmp/missing
  cargo run -p plausibility-sim -- gen-all              # all 11 -> corpus/
  cargo run -p plausibility-sim -- verify               # regenerate + hash check + score
  cargo run -p plausibility-sim -- score corpus/clean/input.jsonl corpus/clean/expected.jsonl corpus/clean/truth.jsonl

Tests
  cargo test                                             # 12 unit + 18 core integration + 9 sim

Latency benchmark (hot path, no allocation per sample via *_into)
  cargo run --release --example latency -p plausibility-core
  # 200,000 samples across 1,000 series: mean ~367 ns/sample, p99 ~666 ns
  # (release build, target < 1 us at p99; debug builds are ~30 us - use --release)

Notes
  - Hazards ZEROED, COORDINATION and DEGRADATION are cold-path checks
    (ADR 0010); the simulator records them in ground truth and the scorer
    reports them as cold-only. The hot path only surfaces them via
    cold_flags in the threshold table.
  - The golden corpus is regenerable from the simulator; edit the simulator
    or SPEC.md and regenerate with `gen-all` - do not edit corpus/ by hand.
