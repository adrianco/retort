# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| soccer.clj | MCP stdio JSON-RPC server: CSV loading, team/date normalization, match & player querying, standings, tool catalog | `-main`, `respond`, `call-tool`, `query`, `select-games`, `standings`, `roster`, `summary`, `catalog`, `matches`, `players` |
| soccer_test.clj | clojure.test suite driving the server through `respond`/`call-tool` | `coverage`, `fixtures`, `records`, `fifa`, `protocol`, `-main` |
| deps.edn | Clojure CLI deps (clojure 1.12, data.csv, data.json) | — |
| README.md | Data-source provenance and licenses | — |
| USAGE.md | How to run the server/tests and map NL questions to tool calls | — |
| data/kaggle/*.csv | Provided datasets (5 match files + fifa_data) — inputs, not source | — |
