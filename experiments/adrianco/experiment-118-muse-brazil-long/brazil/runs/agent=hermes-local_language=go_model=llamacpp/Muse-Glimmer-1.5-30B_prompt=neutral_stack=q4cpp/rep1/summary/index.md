# Summary: agent=hermes-local language=go model=llamacpp/Muse-Glimmer-1.5-30B prompt=neutral stack=q4cpp · rep 1

- **Shape:** Go stdlib-only stdio JSON-RPC 2.0 MCP server over an in-memory store of Brazilian-soccer CSV data (no external dependencies).
- **Structure:** 7 source modules + 2 test files; ~1,540 source LOC, ~236 test LOC; zero third-party dependencies.
- **Interfaces:** MCP server with 5 handled methods and 12 tools (match/team/player/standings/stats/head-to-head + a natural-language `ask` tool); loads all 6 provided datasets.
- **Notable:** Thorough team-name normalization (accents, aliases, state suffixes, Atlético variants kept distinct); real-data integration test asserts per-file row counts; linear-scan queries, no index, read-only after load.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
