# Architecture Summary — brazilian-soccer-mcp (cpp, claude-haiku-5-5, neutral)

> Produced inline; the `run-summary` skill was not invocable in this session.

## Overview

A self-contained C++17 MCP (Model Context Protocol) server that answers questions
about Brazilian soccer from local Kaggle CSV datasets. No external dependencies —
JSON and CSV parsing are hand-rolled. Communicates over stdin/stdout via JSON-RPC.

## Modules (src/)

| Module | Responsibility |
|--------|----------------|
| `main.cpp` | Entry point: resolves data dir (`$BRAZIL_SOCCER_DATA` → `./data/kaggle`), loads dataset, runs `McpServer` over stdin/stdout. |
| `json.{hpp,cpp}` | Minimal JSON value type + parser/serializer (`parse`, `dump`, object/array/number/string/bool/null). |
| `csv.{hpp,cpp}` | CSV reader handling quotes, embedded commas, BOM; reports missing columns. |
| `text_utils.{hpp,cpp}` | Unicode-fold/accent-strip, team-name normalization, date parsing (ISO + DD/MM/YYYY), number parsing. |
| `dataset.{hpp,cpp}` | Ingests the six Kaggle CSVs into normalized `Match`/`Player` records; dedup across overlapping files; competition canonicalization. |
| `queries.{hpp,cpp}` | Read-only query layer: `find_matches`, `team_record`, `standings`, `aggregate`, `find_players`; filtering, venue perspective, position groups. |
| `tools.{hpp,cpp}` | MCP tool catalogue (7 tools) with JSON schemas + handlers that format query results as text. |
| `mcp_server.{hpp,cpp}` | JSON-RPC/MCP dispatch: `initialize`, `ping`, `tools/list`, `tools/call`; error mapping. |

## Tool surface (MCP `tools/list`)

`search_matches`, `team_stats`, `compare_teams`, `competition_standings`,
`aggregate_stats`, `search_players`, `dataset_info`.

## Data flow

CSV files → `Dataset::load_directory` (parse, normalize, dedup) → in-memory
`Match`/`Player` vectors → `Queries` (pure read filters/aggregations) → `tools`
handlers (format) → `McpServer` (JSON-RPC envelope) → stdout.

## Tests (tests/)

Custom BDD harness (`bdd.hpp`, `SCENARIO`/`EXPECT_*`). ~38 scenarios across
`test_parsing`, `test_queries`, `test_tools`, `test_server`, `test_data_files`
covering JSON/CSV parsing, name resolution, match/team/player queries, standings,
aggregates, head-to-head, MCP protocol handshake and error handling, and real-data
sanity checks against the shipped CSVs.
