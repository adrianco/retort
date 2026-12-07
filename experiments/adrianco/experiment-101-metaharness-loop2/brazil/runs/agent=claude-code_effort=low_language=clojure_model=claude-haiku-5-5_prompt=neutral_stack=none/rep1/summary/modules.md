# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/brazilian_soccer/core.clj | Entry point: loads datasets, serves MCP over stdio | `-main` |
| src/brazilian_soccer/data.clj | Loads/merges the six Kaggle CSVs, de-dupes, fills states | `load-db`, `build-matches`, `dedupe-matches`, `fill-states`, `load-players` |
| src/brazilian_soccer/normalize.clj | Team-name / date / number normalization | `parse-team`, `parse-date`, `parse-int`, `fold`, `strip-accents` |
| src/brazilian_soccer/query.clj | Pure match/team/standings/stats queries | `find-matches`, `team-record`, `head-to-head`, `standings`, `biggest-wins`, `match-statistics`, `venue-ranking`, `resolve-competition` |
| src/brazilian_soccer/players.clj | FIFA player queries + cross-file join | `search-players`, `club-summary`, `player-club-record` |
| src/brazilian_soccer/format.clj | Renders query results to plain-text answers | `matches-text`, `record-text`, `head-to-head-text`, `standings-text`, `biggest-wins-text`, `statistics-text`, `venue-ranking-text` |
| src/brazilian_soccer/mcp.clj | JSON-RPC 2.0 MCP server over stdio; 10 tool definitions | `serve`, `handle-message`, `handle-line`, `call-tool`, `tools` |
| test/brazilian_soccer/normalize_test.clj | Name/date/number normalization scenarios | 3 deftests |
| test/brazilian_soccer/data_test.clj | Dataset loading, dedupe, state-fill scenarios | 5 deftests |
| test/brazilian_soccer/query_test.clj | Match/team/standings/stats/player queries (fixture + real data) | 7 deftests |
| test/brazilian_soccer/mcp_test.clj | JSON-RPC handshake, tool discovery, tool answers, stdio | 6 deftests |
| test/brazilian_soccer/test_runner.clj | Runs all test namespaces, exits non-zero on failure | `-main` |
