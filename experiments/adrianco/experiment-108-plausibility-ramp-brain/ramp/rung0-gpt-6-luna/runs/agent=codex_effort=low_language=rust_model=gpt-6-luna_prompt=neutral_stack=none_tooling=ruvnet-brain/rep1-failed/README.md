# Plausibility

Plausibility attaches a confidence and hazard verdict to telemetry. The workspace contains a dependency-free Rust hot-path reference (`plausibility-core`), a deterministic simulator/scorer (`plausibility-sim`), a native Go core, and Rust cold-path, control-contract and model-filter libraries. The hot path has no ruVector dependency. Concrete ruVector integration is left behind traits in `plausibility-memory`; see ADR 0010 and `SPEC.md` for the implementation's scope and choices.

## Build and test

```sh
cargo build --workspace
cargo test --workspace
cd go && go test ./...
```

## Run the simulator

Run all ten single-hazard scenarios and print the scorer report:

```sh
cargo run -p plausibility-sim -- all --seed 1
```

Run one scenario and write the hot-path input, expected verdict stream, ground truth and score:

```sh
cargo run -p plausibility-sim -- delayed --seed 42 --output /tmp/input.jsonl --expected /tmp/expected.jsonl --ground-truth /tmp/ground-truth.jsonl --score /tmp/score.json
```

Valid hazard names are `missing`, `zeroed`, `overflowed`, `corrupted`, `out_of_order`, `too_rapid`, `infrequent`, `delayed`, `coordination`, and `degradation`. Output JSON Lines are deterministic for a given scenario and seed. The Go implementation is kept aligned with the Rust hot path and its tests cover matching wire and stream cases.

## Current boundaries

The initial implementation focuses on the simulator, verdict wire format, hot-path state machine, and testable extension seams. The cold-path traits have local test implementations, not ruVector adapters. The Go module contains the core port, not an OpenTelemetry Collector processor. Formal Lean proofs, a visualization server/UI, FFI, OTLP integration and upstream contributions are not included. No Kani harness or Kani run is present.
