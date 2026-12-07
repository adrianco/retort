# Summary: agent=claude-code effort=low language=rust model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

- **Shape:** Rust MCP server (JSON-RPC 2.0 over stdio) over an in-memory CSV-backed query engine for Brazilian soccer data.
- **Structure:** 13 source modules + 4 test files (1 shared fixture module); ~2745 LOC; 2 external deps (`csv`, `serde_json`).
- **Interfaces:** 4 MCP protocol methods + 8 MCP tools; 1 CLI binary with `--data-dir`/env override; no HTTP.
- **Notable:** Clean separation (load → model → query → render → mcp); team-name normalisation (accent/case folding, state-code splitting, 19-entry alias table) to reconcile spellings across 5 match files; standings/records computed from matches, not hardcoded; tool errors returned in-band.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
