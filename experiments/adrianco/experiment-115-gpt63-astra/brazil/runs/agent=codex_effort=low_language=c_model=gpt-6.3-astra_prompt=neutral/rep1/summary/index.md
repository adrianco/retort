# Summary: agent=codex effort=low language=c model=gpt-6.3-astra prompt=neutral · rep 1

- **Shape:** Single-file C MCP server (JSON-RPC over stdio) backed by in-memory SQLite; exposes one read-only `soccer_query` SQL tool over the bundled Kaggle CSVs.
- **Structure:** 2 source modules (`soccer.c` 290 LoC + `graph.sql` 43 LoC), 1 test file (`test.py`, 35 assertions), Makefile; ~415 source LoC total.
- **Interfaces:** 4 MCP methods (`initialize`/`ping`/`tools/list`/`tools/call`) + 1 tool (`soccer_query`) + one-shot CLI; SQLite schema with `raw`/`players`/`matches`/`games` tables and `records`/`standings`/`derbies` views.
- **Notable:** Unusually compact, strongly sandboxed (authorizer + `query_only` + instruction budget + row/size caps) design that pushes query expressiveness into SQL instead of many typed tools; deliberate data-quality handling (accent/alias normalization, cross-file dedup, cup-final stage inference). Very golfed C — low idiomatic score (0.35).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
