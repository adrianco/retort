# Summary: hermes-local · rust · Muse-Glimmer-1.5-30B (q4cpp) · neutral · rep 1

- **Shape:** Zero-dependency Rust MCP (JSON-RPC 2.0 over stdio) server over the 6 Brazilian-soccer CSVs, with an in-tree CSV parser, JSON parser/serializer, and a deterministic natural-language query router.
- **Structure:** 7 source modules + 1 integration test file (14 tests); ~3,000 LoC; no external crates.
- **Interfaces:** 10 MCP tools, 6 JSON-RPC methods, ~30 exported query/format functions; no HTTP/CLI subcommands (stdio only).
- **Notable:** Carefully handles the dataset's known traps — team-name canonicalisation (state suffixes, accents, full club names; Atletico-MG ≠ Atletico-PR), multi-format dates, and de-duplication of fixtures repeated across the overlapping Brasileirão source files (source-priority + date/team key) to avoid inflated season counts.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
