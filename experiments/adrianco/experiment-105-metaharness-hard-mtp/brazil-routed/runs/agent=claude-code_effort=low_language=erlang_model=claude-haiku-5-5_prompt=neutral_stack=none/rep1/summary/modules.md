# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/brazil_soccer_mcp.erl | MCP server: JSON-RPC 2.0 over stdio (initialize/ping/tools/list/tools/call) | `main/1`, `handle_line/1` |
| src/brazil_soccer_tools.erl | Tool schemas, argument validation, plain-text rendering | `definitions/0`, `call/2` |
| src/brazil_soccer_query.erl | Query layer over the in-memory dataset | `find_matches/1`, `team_record/1`, `head_to_head/1`, `standings/1`, `stats_summary/1`, `search_players/1`, `team_profile/1` |
| src/brazil_soccer_data.erl | Loads 6 Kaggle CSVs into persistent_term; dedup + team-id normalisation | `load/1`, `default_dir/0`, `dataset/0` |
| src/brazil_soccer_names.erl | Team-name/competition normalisation, date and int parsing, accent folding | name/competition/date/int helpers |
| src/brazil_soccer_csv.erl | Minimal CSV reader → list of header-keyed maps | `read_maps/1` |
| src/brazil_soccer_mcp.app.src | OTP application resource file | (app metadata) |
| include/brazil_soccer.hrl | `#match{}` and `#player{}` record definitions | records |
| test/brazil_soccer_api_tests.erl | BDD-style integration tests over the real CSVs (match/team/competition/player/stats/protocol) | `api_test_/0` |
| test/brazil_soccer_names_tests.erl | Unit tests for name/date normalisation | 7 test fns |
| test/brazil_soccer_csv_tests.erl | Unit tests for the CSV reader | 4 test fns |
