# Summary: agent=hermes-local language=go model=llamacpp/Muse-Glimmer-1.5-30B prompt=neutral stack=q4cpp · rep 1

- **Shape:** Go MCP server (JSON-RPC 2.0 over stdio, stdlib only) over an in-memory store built from 6 Brazilian-soccer CSV datasets.
- **Structure:** 5 source modules (mcp, data, stats, normalize, ask), 3 test files (19 test functions), 0 third-party dependencies.
- **Interfaces:** 13 MCP tools (match/team/player/competition/stats queries + a natural-language `ask`); 1 CLI flag (`-data`); no HTTP.
- **Notable:** Heavy team-name normalization (accent folding, state-suffix stripping, alias table, UF disambiguation for same-named clubs) and cross-source fixture dedup — the two hard problems the spec's "data quality notes" call out — are both addressed. Stdlib-only, no MCP SDK.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
