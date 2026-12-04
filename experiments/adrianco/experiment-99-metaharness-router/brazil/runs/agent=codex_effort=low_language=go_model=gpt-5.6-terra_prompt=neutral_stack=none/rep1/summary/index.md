# Summary: agent=codex effort=low language=go model=gpt-5.6-terra prompt=neutral stack=none · rep 1

- **Shape:** Dependency-free Go stdio JSON-RPC MCP server over the Kaggle CSVs, single file (`main.go`), in-memory query engine.
- **Structure:** 1 source module + 1 test file (3 test functions), zero external dependencies.
- **Interfaces:** stdio MCP (`initialize`/`tools/list`/`tools/call`) exposing 6 tools: `search_matches`, `team_stats`, `head_to_head`, `search_players`, `standings`, `competition_stats`.
- **Notable:** Hand-rolled RFC4180 CSV parser and accent/suffix team-name normalization, standings computed from matches. Code is extremely compact (multiple statements per line, terse names) — idiomatic score 0.3.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
