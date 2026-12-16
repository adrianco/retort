# Summary: a0-claude-haiku-5-5-low · stage-go · rep 1

- **Shape:** A "Plausibility" observability hot-path filter with a Rust reference core + deterministic simulator (seed, milestones 1–2) and, added this stage, a native Go port of the hot path wrapped as an OpenTelemetry Collector metrics processor (milestone 3).
- **Structure:** Rust workspace of 2 crates (`plausibility-core`, `plausibility-sim`, ~3.4k LOC incl. tests) + two Go modules (`plausibility/core`, `plausibility/processor`, ~3.1k LOC incl. tests); 11 TOML scenarios; an 11-scenario golden corpus with manifest.
- **Interfaces:** Go `core.Filter` API (`NewFilter`/`Observe`/`Tick`/`Flush`/`Register`/`Contains`); a `plausibility-go` CLI (`filter`); an OTel Collector `plausibility` metrics processor emitting 12 `plausibility.*` OTLP attributes; the Rust `plausibility-sim` CLI (run/generate/filter/score/compare/corpus).
- **Notable:** The Go core is a rule-for-rule port verified against the *same* golden corpus the Rust core produced (`go/core/corpus_test.go`, field-by-field, floats by bit pattern). Milestone 4 (FFI, cold path/ruVector, viz, control/model filters, Lean) is deliberately absent per the stage scope.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
