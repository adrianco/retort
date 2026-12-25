# Summary: a1-claude-haiku-5-5-low · rep 1 (Plausibility, Rust stage)

- **Shape:** Rust workspace with two crates — a zero-dependency hot-path filter (`plausibility-core`) and a deterministic discrete-event simulator + golden-corpus generator (`plausibility-sim`).
- **Structure:** 8 core source modules + 1 example (bench), 6 sim source modules; 2 integration test files (hot_path.rs, sim.rs) plus in-module unit tests; 54 `#[test]` functions, 0 ignored.
- **Interfaces:** Library API `Filter::observe/tick/flush/publish` returning 16-byte `Verdict` records; a `plausibility-sim` CLI (gen / gen-all / verify / score); 11 TOML scenario files; a hashed golden corpus (11 scenarios).
- **Notable:** Hand-rolled zero-dependency JSON parser in the core crate to honour the "no dependencies" rule (ADR 10); integer-only hot path with power-of-two-shift EWMA; this is a REPAIR run that fixed the predecessor's two gaps (TOML scenarios R6, richer simulator model R5).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
