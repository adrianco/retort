# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/lib.rs | Knowledge store: loads six Kaggle CSVs, normalises team names/dates, de-duplicates matches, answers match/team/player/competition/aggregate queries | `fold`, `canonical_team`, `display_team`, `team_matches`, `parse_date`, `competition_matches`, `Match`, `Player`, `TeamStats`, `Store`, `Store::load_from_dir`, `Store::search_matches`, `Store::head_to_head`, `Store::team_stats`, `Store::standings`, `Store::search_players`, `Store::biggest_wins`, `Store::competition_stats`, `Store::dataset_info` |
| src/main.rs | MCP server: JSON-RPC 2.0 over newline-delimited stdio, dispatches 9 tools against the store | `main`, `handle`, `call_tool`, `tools_list`, `ask_text` |
| tests/integration.rs | BDD-style integration tests on a synthetic fixture plus the real datasets | 5 test functions (`bdd_match_queries`, `bdd_team_stats_and_standings`, `bdd_player_queries`, `real_data_loads_all_six_files`, `missing_files_are_tolerated`) |

(src/lib.rs additionally carries 3 `#[cfg(test)]` unit tests: `normalisation`, `dates`, `competition_filtering`.)
