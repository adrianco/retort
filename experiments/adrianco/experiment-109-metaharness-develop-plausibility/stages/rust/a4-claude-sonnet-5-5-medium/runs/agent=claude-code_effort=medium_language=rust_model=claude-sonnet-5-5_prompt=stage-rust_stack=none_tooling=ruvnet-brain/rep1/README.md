# Plausibility

Telemetry that tells controllers when not to believe it. Design: `docs/PRFAQ.md`, `docs/DESIGN.md`, `docs/adr/`.
Exact behaviour: **`SPEC.md`**. This repository currently holds milestones 1 and 2 (Rust): the specification, the
deterministic simulator with ground truth and scorer, the golden corpus manifest, and the `plausibility-core` hot path.

| path | what |
|---|---|
| `crates/plausibility-core` | the hot path: seven checks, spike ladder, 16-byte verdict, bounded state. **No dependencies** (ADR 10). Binaries `pcore-replay`, `pcore-bench` |
| `crates/plausibility-sim` | simulator (`plausibility-sim`), scorer, corpus tools. Depends only on the core |
| `scenarios/` | scenario files: ten single-hazard scenarios, `clean-run`, `ladder-storm` |
| `corpus/MANIFEST.tsv` | golden corpus manifest: SHA-256 of scenario, input and expected output per scenario and seed |
| `SPEC.md` | verdict format, flag bits, penalties, thresholds, hot-path rules, wire formats |

## Build

```sh
cargo build --release
```

## Run the simulator

```sh
S=./target/release/plausibility-sim
$S list                                   # scenarios
$S run missing                            # generate, run the Rust core, print the score report
$S run delayed --seed 7 --out out/delayed # also write input.jsonl, truth.jsonl, output.jsonl
$S gen too-rapid --out out/tr             # only the input stream and ground truth
$S all                                    # every scenario, combined score
$S score --truth out/delayed/truth.jsonl --output out/delayed/output.jsonl
```

Scenarios are read from `./scenarios` (or `--scenarios DIR` / `$PLAUSIBILITY_SCENARIOS`). The same scenario and seed always give
byte-identical files. The report lists, per hazard, injections, detected, detection rate and time to detect, and the false-positive
rate. Hazards 2, 9 and 10 need the cold path (milestone 5) and show 0 % with the hot path alone.

Replay any input stream through the core yourself: `./target/release/pcore-replay out/delayed/input.jsonl out.jsonl`.

## Golden corpus

```sh
$S corpus verify                    # regenerate every row twice, check determinism and hashes (CI runs this)
$S corpus update                    # rewrite the manifest after an explained spec/simulator/scenario change
$S corpus export --out out/corpus   # materialise <scenario>/<seed>/{input,expected,truth}.jsonl for other implementations
```

`expected.jsonl` currently comes from the Rust core; the Lean model will take over that role (ADR 4).

## Tests and benchmark

```sh
cargo test                # core unit/property/no-allocation tests, simulator and scorer tests, corpus verify
cargo test --release      # same, much faster for the simulator tests
cargo run --release -p plausibility-core --bin pcore-bench            # 100 000 series, 4 M samples
cargo run --release -p plausibility-core --bin pcore-bench -- 100000 10000000
```

What the tests cover: each of the seven checks, the ladder (escalation, one-rung-per-window decay, dedup/summary/sample records),
the 16-byte layout, the series cap, cold-flag expiry, accounting (every sample is represented exactly once), no hazard hidden by
suppression, determinism, wire round-trips, **zero allocations** after construction (counting global allocator), simulator
determinism, >= 95 % detection per hot-path hazard, <= 0.1 % false positives, all four ladder rungs reached by `ladder-storm`, and the
corpus manifest.

## Latency (Apple silicon laptop, release build, 100 000 active series, per call including the clock read)

```
latency ns: mean=78 p50=83 p90=125 p99=208 p99.9=375
```

Target: p99 < 1 us. Re-run `pcore-bench` on your own hardware; results vary with cache size.

## Not yet built

Go port and Collector processor (milestone 3), Lean model, FFI crate, visualisation, cold path and the control/model filters.
The hot path never depends on ruVector; the cold path (milestone 5) will.
