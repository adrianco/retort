# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.rs | Binary entry: load datasets, serve MCP over stdin/stdout | `main()` |
| src/lib.rs | Library crate root; module wiring + re-exports | `Dataset`, `handle_line` |
| src/rpc.rs | JSON-RPC 2.0 / MCP message handling (stdio) | `handle_line()`, `PROTOCOL_VERSION` |
| src/tools.rs | MCP tool catalogue, arg validation, text formatting | `tool_definitions()`, `call_tool()`, `TOOL_NAMES` |
| src/query.rs | Pure filtering + aggregation over a `Dataset` | `find_matches`, `team_stats`, `head_to_head`, `standings`, `league_stats`, `venue_ranking`, `find_players`, `MatchFilter`, `PlayerFilter`, `Record` |
| src/data.rs | Load six Kaggle CSVs into unified `Match`/`Player` model | `Dataset::load_from_dir()`, `canonical_competition()`, `Match`, `Player` |
| src/csv.rs | Minimal CSV table parser | `Table::parse`, `Table::value`, `Table::require` |
| src/date.rs | Multi-format date parsing/comparison | `Date::parse`, `Date::new` |
| src/team.rs | Team-name normalisation (fold accents, state suffix) | `parse_team`, `fold`, `team_matches`, `TeamRef` |
| src/json.rs | Std-only JSON parse + serialize | `parse`, `Json`, `Json::obj`/`str`/`as_str` |
| tests/protocol.rs | JSON-RPC/MCP protocol tests via `handle_line` | 8 test functions |
| tests/bdd_scenarios.rs | Given/When/Then tests against real `data/kaggle/` | 16 test functions |
