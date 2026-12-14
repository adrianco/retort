# Plausibility

This workspace contains a dependency-free Rust reference hot path, a deterministic simulator and scorer, and cold-path building blocks. The wire format, flag allocation, hot checks, penalties, defaults, and simulator assumptions are documented in [SPEC.md](SPEC.md).

## Build and test

```sh
cargo build --workspace --offline
cargo test --workspace --offline
```

Go source is in `go/core` and `go/processor`. Run its suite with `cd go && go test ./...` when the Go build cache is available. The Go hot path is native and does not use cgo.

## Simulator and corpus

```sh
cargo run -p plausibility-sim -- all 42
cargo run -p plausibility-sim -- delayed 42
cargo run -p plausibility-sim -- clean 42
cargo run -p plausibility-sim -- generate-corpus 1
```

The simulator uses an integer-nanosecond discrete-event queue, a SplitMix64-seeded xoshiro256** generator, and scenarios for each sensor hazard plus a clean run. It models three zones and customer-load, API, fraud, and payment signals. `corpus/<scenario>/` contains input and expected JSON Lines; the simulator test replays every committed file against a fresh deterministic run. `corpus/manifest.csv` records record counts and SHA-256 hashes. Series IDs are decimal strings; special IEEE values use `"NaN"`, `"+Inf"`, and `"-Inf"`.

`scenarios/` contains the TOML scenario descriptions and `plausibility-sim` exposes simulation, ground truth, and scoring APIs. The command line prints per-hazard detection, false-positive rate, and time to detect.
