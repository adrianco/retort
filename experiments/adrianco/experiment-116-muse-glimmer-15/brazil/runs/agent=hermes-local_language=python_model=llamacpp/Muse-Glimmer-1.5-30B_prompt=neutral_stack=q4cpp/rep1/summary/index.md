# Summary: Muse-Glimmer-1.5-30B · q4cpp · neutral · rep 1

- **Shape:** Python MCP server (FastMCP) over an in-memory stdlib data layer that loads six Kaggle CSVs; adds a `python -m soccer ask` CLI and a natural-language router.
- **Structure:** 8 source modules (`server.py` + `soccer/` package of 7) + 2 test files.
- **Interfaces:** 16 MCP tools, 2 MCP resources, 1 MCP prompt; 1 CLI subcommand (`ask`); ~20 exported query functions in `soccer.queries`.
- **Notable:** No third-party data stack — pure stdlib `csv` + dataclasses; cross-source match de-duplication within ±2 days; a hand-rolled NL router that answers the 22 sample questions. Real-data acceptance tests pin the known 2019 Brasileirão result (Flamengo 90 pts, 38 matches).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
