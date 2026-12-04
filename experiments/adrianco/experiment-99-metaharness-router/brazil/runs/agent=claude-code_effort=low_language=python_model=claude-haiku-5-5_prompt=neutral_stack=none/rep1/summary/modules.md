# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/soccer_mcp/__init__.py | Package marker + version | `__version__` |
| src/soccer_mcp/__main__.py | CLI entry: load data, serve over stdio | `main()` |
| src/soccer_mcp/server.py | MCP JSON-RPC 2.0 server over stdio; tool definitions + dispatch | `serve()`, `handle_message()`, `call_tool()`, `TOOLS`, `HANDLERS` |
| src/soccer_mcp/dataset.py | In-memory dataset + all query operations | `Dataset`, `TeamRecord`, `HeadToHead`, `StandingRow`, `UnknownEntityError` |
| src/soccer_mcp/loaders.py | CSV readers for the 6 Kaggle files → `Match`/`Player` records | `load_all()`, `Match`, `Player`, `select_primary_sources()`, `assign_team_ids()` |
| src/soccer_mcp/normalize.py | Team-name / competition / date / int normalisation | `normalize_key()`, `base_team_name()`, `parse_date()`, `canonical_competition()`, `COMPETITION_ALIASES` |
| src/soccer_mcp/nl.py | Rule-based natural-language front end mapping questions to queries | `ask()`, `find_teams()`, `find_competition()` |
| src/soccer_mcp/render.py | Plain-text formatters for query results | `format_matches()`, `format_team_record()`, `format_head_to_head()`, `format_standings()`, `format_season_stats()`, `format_ranking()`, `format_players()`, `format_clubs()` |
| tests/conftest.py | Shared fixtures (synthetic dataset) | fixtures |
| tests/test_dataset.py | Query-operation unit tests | 27 test functions |
| tests/test_loaders.py | CSV loader / dedup / id-assignment tests | 9 test functions |
| tests/test_nl.py | Natural-language routing tests | 16 test functions |
| tests/test_normalize.py | Normalisation helper tests | 7 test functions |
| tests/test_server.py | MCP JSON-RPC protocol + tool-call tests | 12 test functions |
| tests/test_real_data.py | Integration tests against the real CSVs | 5 test functions |
