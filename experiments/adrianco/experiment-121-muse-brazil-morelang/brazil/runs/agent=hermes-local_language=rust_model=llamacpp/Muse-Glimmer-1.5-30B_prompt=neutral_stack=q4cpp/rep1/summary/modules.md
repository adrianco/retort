# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/lib.rs | Crate root; declares modules and re-exports the public API | `pub use data::*, mcp::*, nl::*, query::*` |
| src/data.rs | Loads all 6 Kaggle CSVs; team-name canonicalisation, date parsing, in-tree CSV parser | `Store`, `Store::load`, `Match`, `Player`, `canonical_team`, `teams_match`, `parse_date`, `normalize_text`, `competition_matches`, `resolve_data_dir` |
| src/query.rs | Pure query engine over `Store`: match search, head-to-head, team/competition stats, standings, player search, formatters | `search_matches`, `head_to_head`, `team_stats`, `all_team_stats`, `standings`, `competition_stats`, `biggest_wins`, `search_players`, `MatchQuery`, `PlayerQuery`, `TeamStats`, `format_*` |
| src/nl.rs | Deterministic natural-language question router → query engine | `answer_query` |
| src/mcp.rs | MCP stdio JSON-RPC 2.0 transport; tool definitions + dispatch | `run`, `handle_request`, `call_tool`, `tools_list` |
| src/json.rs | In-tree JSON parser + serializer and argument accessors | `Value`, `parse_json`, `to_json`, `obj`, `arr`, `s`, `i`, `f`, `arg_str`/`arg_i64`/`arg_usize` |
| src/main.rs | Binary entry point: load datasets, run the stdio server | `main` |
| tests/integration.rs | BDD-style integration tests against the real datasets + a synthetic fixture | 14 `#[test]` functions |
