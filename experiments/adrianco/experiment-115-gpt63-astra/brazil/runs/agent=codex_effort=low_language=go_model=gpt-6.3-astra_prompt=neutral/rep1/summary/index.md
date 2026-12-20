# Summary: agent=codex_effort=low_language=go_model=gpt-6.3-astra_prompt=neutral · rep 1

- **Shape:** Go stdin/stdout JSON-RPC MCP server over in-memory CSV data (stdlib only, no external deps)
- **Structure:** 3 source modules + 1 test file (669 source LOC, 136 test LOC)
- **Interfaces:** 1 MCP server (4 JSON-RPC methods) exposing 5 tools (matches, statistics, standings, players, team_profile); no HTTP/CLI beyond a `-data` flag
- **Notable:** Extremely dense, terse style (single-letter identifiers, one Query struct drives every tool). A single `Query.run` handles match/record/standings/stats across all five tools via shared filtering+aggregation. Cross-file match de-duplication merges the five match CSVs; FIFA players joined by club in `team_profile`.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
