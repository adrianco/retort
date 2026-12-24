# Summary: clojure · llamacpp/Muse-Glimmer-1.5-30B · q4cpp · neutral · rep 1

- **Shape:** Clojure MCP server (JSON-RPC 2.0 over stdio) over six Kaggle CSVs, using `data.csv` + `cheshire` + `tools.cli`, with a pure query engine.
- **Structure:** 5 source modules + 5 test files (incl. fixtures + runner); 698 LOC total.
- **Interfaces:** 12 MCP tools (find_matches, head_to_head, team_stats, standings, search_players, top_players, biggest_wins, average_stats, latest_match, derby_matches, team_competitions, data_summary); CLI `-M:run`; no HTTP.
- **Notable:** Repair task — the previous attempt's head-to-head miscounted away wins; fixed with a symmetric `wins-for` helper. Clean separation of normalize/loader/query/mcp keeps `handle-request` and all query fns pure and unit-testable. 20 tests / 66 assertions pass, including synthetic H2H symmetry and real-data invariants.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
