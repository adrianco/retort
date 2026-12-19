# Summary: a2-claude-haiku-5-5-medium · rep 1

- **Shape:** Rust workspace implementing the Plausibility hot path (`plausibility-core`, zero-dependency) plus a deterministic discrete-event simulator, scorer and golden corpus (`plausibility-sim`). Milestones 1–2 of a three-stage build.
- **Structure:** 2 crates, 7 core source modules + 3 core test files, 11 sim source modules + 2 sim test files; ~5.5k LOC of Rust. 1 CLI binary, 1 benchmark example.
- **Interfaces:** no HTTP (viz deferred); 6 CLI subcommands; a zero-dependency library API (`Filter::observe/tick/install_table`, `Verdict`, `Sketch`); 16-byte verdict and JSON-Lines schemas.
- **Notable:** in-crate SplitMix64→xoshiro256** PRNG; integer-only hot-path arithmetic with a bit-keyed (no-logarithm) bucket sketch; template-cluster resolution with lazy retire (ADR 20); a sha256-pinned golden corpus verified by a test; honest "Not yet" section in the README listing deferred stages.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
