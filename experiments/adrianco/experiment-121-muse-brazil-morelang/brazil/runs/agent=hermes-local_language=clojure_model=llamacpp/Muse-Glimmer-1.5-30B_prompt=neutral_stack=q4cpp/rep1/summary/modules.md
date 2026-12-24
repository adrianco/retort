# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/bsoccer/core.clj | CLI entry point; parses `--data-dir`, loads CSVs, serves MCP over stdio | `-main` |
| src/bsoccer/loader.clj | Reads all six Kaggle CSVs into unified match/player records | `load-all` |
| src/bsoccer/normalize.clj | Team-name normalization (accents, state suffix, aliases), int/date parsing | `team-key`, `display-name`, `strip-accents`, `parse-int`, `parse-date` |
| src/bsoccer/query.clj | Query engine: filtering, head-to-head, team stats, standings, player search, aggregates | `find-matches`, `head-to-head`, `team-stats`, `standings`, `search-players`, `top-players`, `biggest-wins`, `averages`, `latest-match`, `derby-matches`, `team-competitions` |
| src/bsoccer/mcp.clj | JSON-RPC 2.0 dispatch; registers 12 tools, delegates to query | `handle-request`, `call-tool`, `run-stdio!` |
| test/bsoccer/fixtures.clj | Builds a temp data dir of small fixture CSVs | `make-fixture-dir` |
| test/bsoccer/normalize_test.clj | Unit tests for normalization/parsing | 3 test functions |
| test/bsoccer/query_test.clj | Query engine tests incl. H2H regression + real-data invariants | 13 test functions |
| test/bsoccer/mcp_test.clj | JSON-RPC handshake / tools-list / tools-call tests | 4 test functions |
| test/bsoccer/test_runner.clj | Runs the three test namespaces, exits non-zero on failure | `-main` |
