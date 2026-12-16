# Plausibility

A filter for observability data that attaches a 16-byte confidence verdict to every
sample (see `docs/PRFAQ.md`, `docs/DESIGN.md`, `docs/adr/`). This repository is at
**milestones 1 and 2**:

| path | what |
| --- | --- |
| `SPEC.md` | the normative verdict format and hot-path rules, simulator and scoring rules |
| `crates/plausibility-core` | Rust reference hot path: seven checks, spike ladder, 16-byte verdict, bounded state; no dependencies, no allocation per sample |
| `crates/plausibility-sim` | deterministic simulator, JSON Lines stream, reference runner, scorer, corpus tooling |
| `scenarios/` | the ten single-hazard scenarios plus a clean run |
| `corpus/manifest.tsv` | the golden corpus manifest (hashes; files are regenerated) |

Not yet built: the Go port, FFI crate, cold path (ruVector), visualisation, Lean model.
The hot path deliberately depends on nothing, including ruVector (ADR 10).

## Build

Requires a stable Rust toolchain (tested with cargo 1.100).

```sh
cargo build --release
```

## Run the simulator

```sh
# one scenario: simulate, run the hot path, score against ground truth
cargo run --release -p plausibility-sim -- run --scenario scenarios/06-too-rapid.toml --out out

# all scenarios (exit code 1 if any hot-path hazard is undetected)
cargo run --release -p plausibility-sim -- all --out out
```

`out/<scenario>/` then holds `input.jsonl` (the hot-path input stream),
`ground_truth.jsonl`, `output.jsonl` (verdict records) and `score.json`.

Other commands:

```sh
plausibility-sim generate --scenario <f.toml> --out <dir>   # input + ground truth only
plausibility-sim filter <input.jsonl> [--out <file>]        # reference hot path over a stream
plausibility-sim score --truth <gt.jsonl> --output <out.jsonl>
plausibility-sim compare <expected.jsonl> <actual.jsonl>    # field-by-field conformance
plausibility-sim corpus update [--write]                    # rewrite manifest (and files)
plausibility-sim corpus verify                              # regenerate and check
```

(`cargo run --release -p plausibility-sim -- <command>` or `target/release/plausibility-sim`.)

## Tests

```sh
cargo test                # all unit, property, no-allocation and corpus tests
cargo bench -p plausibility-core   # latency benchmark, 100 000 series
```

What the tests cover:

* `plausibility-core/src/*`: verdict layout and decoding, confidence, sketch.
* `plausibility-core/tests/hot_path.rs`: each hot-path hazard (1, 3, 4, 5, 6, 7, 8),
  every ladder rung, de-escalation, dedup, global budget, cardinality cap fail-open,
  cold-path expiry, and a randomised property test of accounting (`Σ(1 + suppressed)`
  equals samples in), `SUMMARISED ⇔ suppressed > 0`, confidence soundness and that
  the hot path never sets cold-path flags.
* `plausibility-core/tests/no_alloc.rs`: a counting global allocator proves
  `observe`, `tick` and `flush` allocate nothing.
* `plausibility-sim/tests/sim.rs`: determinism, JSON round-trip (including NaN/Inf),
  every hot hazard detected in its scenario with false-positive rate ≤ 0.1 %, all four
  rungs reached in the burst scenario, and `corpus verify`.

Benchmark on the development machine (Apple silicon, release): p50 41 ns, p99 125 ns
per `observe` at 100 000 series, against the 1 µs target.

## Current scores

`plausibility-sim all`: all seven hot-path hazards detected (time to detect 0.5–5.3 s),
0 false positives across all scenarios. Zeroed, coordination and degradation are
cold-path hazards and are reported as `n/a` until the cold path exists.

## Changing behaviour

A change to hot-path behaviour starts in `SPEC.md`, then the code, then
`plausibility-sim corpus update`; the changed manifest rows are committed with it.
