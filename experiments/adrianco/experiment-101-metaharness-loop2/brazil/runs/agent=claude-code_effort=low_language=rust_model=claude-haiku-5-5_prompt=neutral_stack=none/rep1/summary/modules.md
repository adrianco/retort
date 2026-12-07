# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.rs | Binary entry point: resolve data dir, load DB, serve MCP over stdio | `main()` |
| src/lib.rs | Crate root; module declarations and re-exports | `Database`, `TeamName`, `parse_team`, `fold` |
| src/mcp.rs | JSON-RPC 2.0 MCP server over newline-delimited stdio | `serve()`, `handle_line()`, `handle_message()`, `PROTOCOL_VERSION` |
| src/tools.rs | MCP tool catalogue: schemas, arg validation, dispatch | `definitions()`, `call()` |
| src/db.rs | In-memory dataset wrapper | `Database::load()`, `Database::from_parts()`, `matches()`, `players()`, `report()` |
| src/model.rs | Core domain types | `Match`, `Player`, `Outcome` |
| src/query_matches.rs | Match search, team records, head-to-head, standings, league stats | `find_matches()`, `team_record()`, `head_to_head()`, `standings()`, `league_stats()`, `biggest_wins()`, `MatchFilter`, `Venue`, `Tally` |
| src/query_players.rs | FIFA player search | `search_players()`, `PlayerFilter` |
| src/load.rs | CSV loaders for 5 match files + FIFA player file | `load_dir()`, `LoadReport`, `Loaded` |
| src/team.rs | Team-name parsing/normalisation (accents, state codes, aliases) | `parse_team()`, `fold()`, `TeamName` |
| src/date.rs | Lightweight date type + multi-format parser | `Date`, `Date::parse()` |
| src/data_dir.rs | Resolve data directory from CLI arg / env / default | `resolve()`, `DATA_DIR_ENV`, `DEFAULT_DATA_DIR` |
| src/render.rs | Human-readable text rendering of query results | `match_list()`, `team_record()`, `head_to_head()`, `standings()`, `league_stats()`, `player_list()` |
| tests/data_loading.rs | Dataset loading tests | 7 test functions |
| tests/match_queries.rs | Match/team/standings/stats query tests | 13 test functions |
| tests/player_queries.rs | Player search tests | 5 test functions |
| tests/mcp_protocol.rs | MCP JSON-RPC protocol tests | 18 test functions |
| tests/common/mod.rs | Shared test fixtures | sample `Database` builder |
