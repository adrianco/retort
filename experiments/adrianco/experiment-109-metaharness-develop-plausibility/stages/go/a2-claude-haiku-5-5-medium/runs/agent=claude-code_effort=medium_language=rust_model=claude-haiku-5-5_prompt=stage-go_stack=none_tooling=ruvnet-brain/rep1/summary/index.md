# Summary: claude-haiku-5-5 · effort=medium · prompt=stage-go · tooling=ruvnet-brain · rep 1

- **Shape:** Rust + Go monorepo implementing the "Plausibility" telemetry hot path — a dependency-free, zero-per-sample-allocation stream judge (`plausibility-core`), a deterministic simulator/scorer/golden-corpus tool (`plausibility-sim`), a byte-identical native Go port (`go/core`), and an OpenTelemetry Collector metrics processor (`go/processor`).
- **Structure:** ~33 source files across 4 modules/crates; 9 test files (24 Rust test fns + 2 benches-worth, 41 Go Test/Benchmark fns) plus 11 TOML scenarios and a generated golden corpus.
- **Interfaces:** 0 HTTP routes; 2 CLIs (`plausibility-sim` with 8 subcommands, `plausibility-filter`); library APIs in Rust and Go centred on `Filter::observe/tick/flush` and a 16-byte verdict codec; OTel processor emitting `plausibility.*` attributes.
- **Notable:** All four milestones from the task were attempted and the Rust↔Go verdict parity is enforced by differential + golden-corpus tests. Hot path preallocates all state and avoids per-sample allocation (checked by `no_alloc.rs`); the two ports deliberately use different staleness-timer data structures (Rust timer wheel vs Go binary heap) while preserving identical output ordering. No external crates in the hot path, as required by ADR 10.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
