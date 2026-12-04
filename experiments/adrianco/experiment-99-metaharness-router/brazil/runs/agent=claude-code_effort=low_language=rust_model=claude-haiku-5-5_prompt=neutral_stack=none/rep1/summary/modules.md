# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/lib.rs | Crate root; declares modules and the shared `QueryError` type | `QueryError`, module decls |
| src/main.rs | Binary entry point; parses `--data-dir`, loads data, serves MCP on stdio | `main()`, `parse_data_dir()` |
| src/mcp.rs | JSON-RPC 2.0 MCP server over stdio (initialize/ping/tools/list/tools/call) | `Server`, `serve()`, `PROTOCOL_VERSION` |
| src/tools.rs | MCP tool schemas, argument validation, and text rendering of results | `definitions()`, `call()`, `TOOL_NAMES`, `is_tool()` |
| src/query.rs | In-memory query engine: match search, records, head-to-head, standings, stats, ranking, player search | `find_matches`, `team_record`, `head_to_head`, `standings`, `league_stats`, `rank_teams`, `search_players`, `club_summary` |
| src/data.rs | CSV loaders for the six Kaggle files, fixture de-duplication, in-memory `Dataset` | `Dataset`, `Match`, `Player`, `load_dir()`, `resolve_team()` |
| src/dates.rs | Multi-format date parsing (ISO, ISO+time, DD/MM/YYYY) and calendar-day math | `Date`, `Date::parse`, `day_number()` |
| src/teams.rs | Team-name normalisation (state suffixes, accents, aliases, ambiguous bases) | `parse_team()`, `fold_text()`, `TeamName` |
| tests/common/mod.rs | Shared test helpers (fixture/real data dirs, scope builders) | `fixtures_dir`, `real_data_dir`, `load_fixtures`, `serie_a` |
| tests/match_queries.rs | Integration tests for match search / records / h2h / standings / stats (17 tests) | 17 `#[test]` fns |
| tests/mcp_protocol.rs | JSON-RPC protocol behaviour tests (4 tests) | 4 `#[test]` fns |
| tests/player_queries.rs | Player search / filter tests (6 tests) | 6 `#[test]` fns |
| tests/real_data.rs | Scenarios against the real shipped `data/kaggle/` datasets (6 tests) | 6 `#[test]` fns |
| tests/team_names.rs | Team normalisation integration tests (6 tests) | 6 `#[test]` fns |

Unit tests also live inline in `src/`: data.rs (8), dates.rs (6), mcp.rs (8), teams.rs (7). Total across crate: 68 `#[test]` functions.
