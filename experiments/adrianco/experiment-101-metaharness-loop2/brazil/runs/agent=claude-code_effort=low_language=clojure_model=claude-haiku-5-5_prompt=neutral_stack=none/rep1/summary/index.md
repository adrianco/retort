# Summary: agent=claude-code effort=low language=clojure model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

- **Shape:** Clojure MCP server (JSON-RPC 2.0 over stdio, cheshire + data.csv) answering Brazilian-soccer questions over six Kaggle CSVs.
- **Structure:** 7 source modules + 5 test files (25 deftests), clean layering: `data` (load) → `normalize`/`query`/`players` (pure logic) → `format` → `mcp` (transport) → `core` (entry).
- **Interfaces:** 10 MCP tools, 2 CLI aliases (`:run`, `:test`); no HTTP.
- **Notable:** Strong data-engineering for a `low` effort run — orientation-independent match de-duplication across overlapping sources, dominant-state inference for stateless team names, and accent/affix/alias folding for the many team-name spellings. Tests run against both a hand-built fixture and the real datasets (e.g. asserting Flamengo won the 2019 Brasileirão with 90 points).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
