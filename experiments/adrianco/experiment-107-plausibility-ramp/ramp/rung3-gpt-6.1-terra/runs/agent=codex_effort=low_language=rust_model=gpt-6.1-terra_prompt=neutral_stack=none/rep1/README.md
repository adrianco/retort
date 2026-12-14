# Plausibility (work in progress)

This workspace contains an initial dependency-free Rust stream checker and a
small deterministic simulation driver. It is not a complete implementation of
the system described in `docs/` and is not ready for production use.

```sh
cargo build
cargo test
cargo run -p plausibility-sim -- --scenario rapid
cargo run --release -p plausibility-core --example latency
```

The simulator writes JSON Lines to stdout. Supported scenario names are
`clean`, `missing`, `zeroed`, `overflow`, `corrupt`, `out-of-order`, `rapid`,
`infrequent`, `delayed`, `coordination` and `degradation`. Scenario files live
in `scenarios/`; pass a file path to `--scenario` to select one directly.
The current parser reads seed, duration and hazard; the load field is reserved
and does not yet control the generated traffic. Cold-path scenarios
currently label ground truth but do not implement the cold-path injectors or
checks. The driver is a small fixed synthetic stream, not the specified full
payment-system simulator or a golden-corpus generator.

`SPEC.md` records current choices. The core supplies fixed-size verdicts,
bounded series storage, local checks, a basic ladder, and a staleness tick.
The table uses a preallocated hash index, the tick scans all series, and summary
records have no quantile sketch. The included benchmark measures latency but
does not establish the release latency or detection targets. In particular,
sampling only preserves counts and flags, not exact sums for dropped samples.
There is no Collector processor, Go implementation, Lean model, C ABI,
ruVector cold path, control or model filter, visualisation, or OTLP export.
