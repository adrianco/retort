# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.cpp | CLI entrypoint; serves MCP over stdio, or `--ask`/`--info`/`--data-dir` for local checks | `main()` |
| src/mcp_server.hpp / .cpp | JSON-RPC 2.0 MCP transport: `initialize`, `ping`, `tools/list`, `tools/call`, notifications | `McpServer`, `handle_message()`, `serve()` |
| src/tools.hpp / .cpp | Defines the 8 MCP tools and dispatches `tools/call` to the query layer; validates arguments | `tool_definitions()`, `call_tool()`, `ToolResult` |
| src/dataset.hpp / .cpp | Loads the 6 Kaggle CSVs, normalizes rows into `Match`/`Player`, dedups cross-file games | `load_dataset()`, `Dataset`, `Match`, `Player`, `competition_from_text()` |
| src/query.hpp / .cpp | Query + aggregation engine over the loaded dataset | `search_matches()`, `team_record()`, `head_to_head()`, `standings()`, `goal_stats()`, `biggest_wins()`, `venue_rankings()`, `search_players()`, `squads_by_nationality()` |
| src/report.hpp / .cpp | Formats query results into human-readable text | `format_matches()`, `format_team_record()`, `format_head_to_head()`, `format_standings()`, `format_goal_stats()`, `format_players()` |
| src/nl.hpp / .cpp | Natural-language question router for the `ask` tool | `answer_question()` |
| src/team.hpp / .cpp | Team-name normalization (state suffixes, full official names, accents) | `parse_team()`, `team_matches()`, `TeamRef` |
| src/text.hpp / .cpp | Text + parsing helpers | `fold()`, `trim()`, `squash()`, `parse_date()`, `parse_int()`, `parse_double()`, `Date` |
| src/csv.hpp / .cpp | RFC-4180-ish CSV parser (quotes, escapes, embedded newlines, BOM) | `parse_csv_records()`, `CsvTable` |
| src/json.hpp / .cpp | Self-contained JSON parser + serializer | `json::Value`, `json::parse()`, `dump()` |
| tests/test_main.cpp | 37 BDD scenarios across 9 features (fixtures + full-dataset smoke) | `main()` |
| tests/bdd.hpp | Minimal Given/When/Then harness with pass/fail accounting | `bdd::scenario()`, `EXPECT*` macros |

No external dependencies — JSON and CSV parsers are hand-written; build is pure CMake + C++17 standard library.
