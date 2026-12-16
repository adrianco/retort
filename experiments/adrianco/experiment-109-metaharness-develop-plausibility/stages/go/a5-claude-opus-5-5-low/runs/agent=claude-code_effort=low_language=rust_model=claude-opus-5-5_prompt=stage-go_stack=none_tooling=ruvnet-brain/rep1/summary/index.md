# Architecture summary (inline — `run-summary` skill not invocable in this session)

Stage-go run of the **Plausibility** project. Rust reference (milestones 1–2) was
already present; this session added milestone 3 (the Go port + OTel processor).

## Modules

- **`crates/plausibility-core`** (Rust, no deps) — the reference hot path: 16-byte
  verdict (`verdict.rs`), the seven hot-path checks + spike ladder (`filter.rs`),
  bucketed sketch (`sketch.rs`), versioned threshold table (`table.rs`); benches +
  no-alloc test.
- **`crates/plausibility-sim`** (Rust) — deterministic simulator (xoshiro256**/SplitMix64
  PRNG, `rng.rs`), TOML scenarios, JSONL stream (`jsonl.rs`), scorer (`score.rs`),
  golden-corpus tooling (`corpus.rs`, `sha256.rs`).
- **`go/core`** (Go, no cgo/deps) — native port mirroring the Rust core: `verdict.go`
  (16-byte LE record, flags, confidence), `filter.go` (checks + ladder), `sketch.go`,
  `table.go`. `go/core/stream` reads/writes the corpus JSONL and compares records
  **by f64 bit pattern** (`stream.go`).
- **`go/processor`** (Go) — OpenTelemetry Collector processor wrapping `go/core`,
  attaching `plausibility.*` attributes to gauge/sum data points; background ticker
  for missing-update verdicts.

## Conformance flow

Rust simulator → `corpus/*/{input,expected}.jsonl` (hashed in `corpus/manifest.tsv`)
→ Go `TestGoldenCorpus` reproduces every `expected.jsonl` field-by-field, and
`TestDifferentialAgainstRust` runs 300 random edge-case streams through both the Go
port and the Rust `plausibility-sim filter` binary, requiring bit-identical output.

See `README.md` for build/run/test commands.
