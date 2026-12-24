# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| soccer/__init__.py | Package surface; exports store/model types | `SoccerStore`, `get_default_store`, `Match`, `Player`, `__version__` |
| soccer/__main__.py | `python -m soccer` entry | delegates to `cli.main` |
| soccer/cli.py | CLI: `serve` / `ask` / `tool` subcommands | `main()` |
| soccer/models.py | Frozen dataclasses for unified records | `Match`, `Player` (`.to_dict`, `.total_goals`, `.winner`) |
| soccer/normalize.py | Team-name / date / competition normalization | `team_key`, `team_matches`, `normalize_name`, `strip_accents`, `parse_date`, `parse_int`, `competition_matches` |
| soccer/loaders.py | CSV readers for the 6 Kaggle files + dedup | `load_all`, `load_brasileirao`, `load_players`, `_dedupe` |
| soccer/store.py | Query engine over matches/players | `SoccerStore` (search/stats/standings/head-to-head/players), `get_default_store` |
| soccer/tools.py | Formatting + natural-language `ask()` front door | `ask`, `format_match`, `format_head_to_head` |
| soccer/mcp_server.py | MCP stdio JSON-RPC server, 15 tool handlers | `serve`, `handle_request`, `call_tool`, `main`, `TOOLS` |
| tests/test_soccer.py | BDD Given/When/Then suite over real data | 27 test functions → 48 parametrized cases |
