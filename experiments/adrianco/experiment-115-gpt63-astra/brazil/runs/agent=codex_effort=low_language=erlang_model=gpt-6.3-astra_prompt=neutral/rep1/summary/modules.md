# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| soccer_data.erl | CSV loading, parsing, team/competition normalization, dedup/merge of overlapping match feeds | `load/0`, `norm/1`, `team/1`, `competition/1` |
| soccer.erl | Query engine over loaded data: match/records/summary/players/club queries, filtering, aggregation | `query/3` |
| soccer_mcp.erl | MCP JSON-RPC server: stdio loop, protocol methods, tool registry + input-schema validation | `start/0`, `handle/2` |
| soccer_tests.erl | EUnit suite — one generator with 9 scenario groups exercising all query tools | `soccer_test_/0` |
| Makefile | Build (`erlc -Werror`), run, and test targets incl. an end-to-end stdio smoke test | `all`, `test`, `run` |
