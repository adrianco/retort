# Summary: agent=claude-code effort=low language=rust model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

- **Shape:** Multi-crate Rust workspace implementing the "Plausibility" observability system — a no-dependency hot-path filter (16-byte verdict, seven checks, spike ladder) with a deterministic discrete-event simulator, a native Go port + OTel Collector processor, a cold-path threshold service, control/model filters, a C-ABI crate, a vanilla-TS viz SPA, and a Lean 4 executable model.
- **Structure:** 7 Rust crates (33 `.rs` source/test/bench files), a Go module (`go/core` + `go/processor`, 8 `.go` files), a TypeScript SPA (`viz/`, 6 `.ts` files), a Lean 4 model (`spec/lean/`, 6 `.lean` files); plus 12 TOML scenarios, a JSON Schema, and a generated golden corpus.
- **Interfaces:** hot-path library API (`observe`/`tick`/`drain`), 6 `plausibility-sim` CLI modes, 9 `extern "C"` FFI functions, an OTel metrics processor, a static-file + WebSocket viz server, and a `plausibility-memory` / `plausibility-viz` / Lean `plausmodel` CLI each. No HTTP REST routes.
- **Notable:** Rust and Go hot paths are deliberately kept byte-identical (verified against a shared golden corpus); the task is a "repair" run (TASK.md + FEEDBACK.md) covering 35 requirements (R1–R35). Dependency-free hot path uses integer arithmetic and power-of-two-shift EWMAs; viz and WebSocket/SHA1/base64 are hand-rolled with no crates.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
