Plausibility - stage 1 of 3 (Rust)

Milestones 1-2 only: SPEC.md, the deterministic simulator, and the Rust
reference hot path `plausibility-core`. No Go port, FFI crate, Lean model,
or cold path yet - those are later stages. The hot path has no dependencies
(ADR 0010) and never touches ruVector.

Layout
  SPEC.md                 Hot-path specification v1 (flag bits, penalties,
                          thresholds, ladder, clusters) and simulator/scoring
                          rules (section 7).
  crates/plausibility-core/
    Hot path: seven checks, spike ladder, template clusters (ADR 0020),
    16-byte verdict, bounded state, hand-rolled JSON codec. No deps.
  crates/plausibility-sim/
    Deterministic simulator. Library modules: rng (SplitMix64/xoshiro256**),
    hazards (catalogue and injector effects), scenario (TOML loader),
    model (customer load, API/payment/fraud replicas, observability path,
    controllers, priority-queue scheduler), score (ground-truth scorer),
    corpus (generation, manifest, verify).
  scenarios/              One TOML file per scenario: clean run plus one
                          single-hazard run for each of the ten hazards.
  corpus/                 Golden corpus generated from scenarios/ (seed 42,
                          120 s), plus manifest.json / manifest.csv with
                          SHA-256 pins for each scenario file and output.
  docs/                   Design docs and ADRs (the source specification).

Build
  cargo build                 # debug
  cargo build --release       # release (use for the latency benchmark)

Run the simulator (from the repository root)
  cargo run -p plausibility-sim -- list                      # the scenarios
  cargo run -p plausibility-sim -- gen missing               # one scenario -> corpus/missing/
  cargo run -p plausibility-sim -- gen scenarios/delayed.toml --seed 7 --duration-s 60 --out /tmp/delayed
  cargo run -p plausibility-sim -- gen-all                   # all scenarios -> corpus/ + manifest
  cargo run -p plausibility-sim -- verify                    # regenerate, hash-check, score
  cargo run -p plausibility-sim -- score corpus/missing/input.jsonl corpus/missing/expected.jsonl corpus/missing/truth.jsonl

Output per scenario (corpus/<name>/): input.jsonl (hot-path stream),
truth.jsonl (ground truth), expected.jsonl (core output), actions.jsonl
(controller actions), topology.json (declared components, edges and
controller contracts). The score is printed as JSON.

Adding a scenario: write scenarios/<name>.toml (name must equal the file
stem; see SPEC section 7 for the schema and hazard parameters), then run
gen-all and verify.

Tests
  cargo test --workspace
  # plausibility-core: 12 unit + 18 integration (hot path)
  # plausibility-sim: 5 unit + 19 integration (scenario files, validation,
  #   model behaviour, determinism, scoring of every scenario, golden corpus)

Latency benchmark (hot path, no allocation per sample via *_into)
  cargo run --release --example latency -p plausibility-core
  # 200,000 samples across 1,000 series: mean ~361 ns/sample, p99 ~625 ns
  # (release build, target < 1 us at p99; debug builds are ~30 us - use --release)

Notes
  - Hazards ZEROED, COORDINATION and DEGRADATION are cold-path checks
    (ADR 0010); the simulator records them in ground truth and the scorer
    reports them as cold-only. The hot path only surfaces them via
    cold_flags in the threshold table.
  - The golden corpus is regenerable from scenarios/; do not edit corpus/ by
    hand. Edit a scenario file, the simulator, or SPEC.md, then run gen-all and
    verify.
