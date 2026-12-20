# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| lib/server.ex | MCP server: JSON-RPC 2.0 stdio loop, tool schemas, dispatch | `Server.main/1`, `Server.handle/2`, `Server.tools/0` |
| lib/soccer.ex | Query engine: matches, standings, statistics, players; W/D/L table builder | `Soccer.query/3` |
| lib/data.ex | CSV loading, name/competition/date normalization, multi-source merge/dedup | `Data.load/1`, `Data.team/1`, `Data.competition/1`, `Data.fold/1` |
| test/soccer_test.exs | ExUnit suite exercising all query tools + MCP protocol | 8 test functions |
| test/test_helper.exs | ExUnit bootstrap | `ExUnit.start()` |
| mix.exs | Mix project + escript config | `Soccer.MixProject` |
