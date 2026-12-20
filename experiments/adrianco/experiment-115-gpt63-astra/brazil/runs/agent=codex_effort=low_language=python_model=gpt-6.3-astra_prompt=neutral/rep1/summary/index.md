# Summary: agent=codex effort=low language=python model=gpt-6.3-astra prompt=neutral · rep 1

- **Shape:** Stdlib-only Python MCP server (line-delimited JSON-RPC over stdio) backed by in-memory CSV data loaded at import.
- **Structure:** 2 source modules (`soccer.py`, `server.py`) + 1 test module (`test_soccer.py`, 6 tests); no third-party dependencies.
- **Interfaces:** 4 MCP methods (initialize/ping/tools/list/tools/call) exposing 4 tools (`matches`, `statistics`, `search_players`, `standings`) whose schemas are reflected from signatures.
- **Notable:** Extremely terse/dense style (1-letter names, one-liner comprehensions); all 6 provided CSVs loaded and merged with heuristic club-name normalization; several hardcoded data-cleaning adjustments (cup-final dates, season fixups).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
