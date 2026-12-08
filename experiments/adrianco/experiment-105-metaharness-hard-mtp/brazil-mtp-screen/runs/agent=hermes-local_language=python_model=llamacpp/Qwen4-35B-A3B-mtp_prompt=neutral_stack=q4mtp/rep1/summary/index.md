# Run Summary: Brazilian Soccer MCP Server

## Surface

An MCP (Model Context Protocol) server over Brazilian club-football data. It loads
six Kaggle CSVs (five match datasets spanning Brasileirão 2003–2023, Copa do Brasil,
Libertadores, plus a 10k-match extended-stats file; and an 18,207-row FIFA player
database) into an in-memory, indexed store, normalises team names across the datasets'
differing conventions, and exposes 17 typed MCP tools plus a rule-based natural-language
`ask` tool. Tools answer match lookups, team W/L/D records, head-to-head, league
standings computed from results, player search, and aggregate statistics.

## Architecture at a glance

- `normalization.py` — canonical team registry, competition/date parsing, derby edges.
- `data_store.py` — six CSV loaders → ~23,954 matches + 18,207 players, indexed.
- `knowledge_graph.py` — nodes/edges (PLAYED_IN / RIVAL_OF / PLAYS_FOR).
- `queries.py` — 16 query functions (the data layer the tools wrap).
- `nl_query.py` — rule-based NL intent router over the query engine.
- `server.py` — `MCPServer` wiring, 17 `@server.tool()` definitions, stdio entry point.
- `tests/` — 12 files, 260 tests (BDD/GWT, ground-truth assertions, MCP protocol
  in-process + real stdio JSON-RPC roundtrip, performance budgets).

See `modules.md` for the module table.
