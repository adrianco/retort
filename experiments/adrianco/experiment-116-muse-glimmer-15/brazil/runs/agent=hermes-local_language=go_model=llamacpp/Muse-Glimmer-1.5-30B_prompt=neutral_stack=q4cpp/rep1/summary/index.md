# Summary: go · llamacpp/Muse-Glimmer-1.5-30B · neutral · q4cpp · rep 1

- **Shape:** Go stdlib-only MCP server (JSON-RPC 2.0 over stdio) with an in-memory store over six Kaggle CSVs.
- **Structure:** 7 source modules + 2 test files (~1,977 source LOC, ~327 test LOC).
- **Interfaces:** 8 MCP methods, 14 tools, 2 resources, 1 prompt; no HTTP/CLI surface beyond stdio + `-data`/`-version` flags.
- **Notable:** Zero external dependencies. Cross-file match dedup (±48h window) so standings are not double-counted — live-verified 2019 Brasileirão: Flamengo champion, 90 pts. Natural-language `ask` front end routes to typed queries and refuses to invent answers it can't route.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
