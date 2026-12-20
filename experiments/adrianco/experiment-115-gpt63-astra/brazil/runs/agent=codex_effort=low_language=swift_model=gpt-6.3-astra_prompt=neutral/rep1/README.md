# Brazilian Soccer MCP with spec and basic data sets

## Specification
brazilian-soccer-mcp-guide.md

## Data Sources
Kaggle data can't be downloaded without an account so these (freely available with attribution) data sets have been downloaded for use here:

https://www.kaggle.com/datasets/ricardomattos05/jogos-do-campeonato-brasileiro
- License: Attribution 4.0 International (CC BY 4.0)
- data/kaggle/Brasileirao_Matches.csv
- data/kaggle/Brazilian_Cup_Matches.csv
- data/kaggle/Libertadores_Matches.csv

https://www.kaggle.com/datasets/cuecacuela/brazilian-football-matches
- License: CC0: Public Domain
- data/kaggle/BR-Football-Dataset.csv

https://www.kaggle.com/datasets/macedojleo/campeonato-brasileiro-2003-a-2019
- License: World Bank - Attribution 4.0 International (CC BY 4.0)
- data/kaggle/novo_campeonato_brasileiro.csv

https://www.kaggle.com/datasets/youssefelbadry10/fifa-players-data
- License: Apache 2.0
- data/kaggle/fifa_data.csv

## Swift MCP server

Run `swift test` and `swift build -c release` from this directory. Register the executable with an MCP host using absolute paths in its configuration.

```json
{
  "mcpServers": {
    "soccer": {
      "command": "/path/to/repo/.build/release/Soccer",
      "args": ["/path/to/repo/data/kaggle"]
    }
  }
}
```

The host LLM translates questions into tool calls and retains follow-up context. The server speaks newline-delimited JSON-RPC over stdio and needs no API keys. For example, to find the latest Fla-Flu result, send this request after initialization.

```json
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"matches","arguments":{"team":"Flamengo","opponent":"Fluminense","limit":1}}}
```

- **matches** returns normalized club keys and original source fields. Use source to select a single CSV by basename without extension. The default view merges Serie A by season and ordered clubs, other games by competition, season, day and ordered clubs. Historical results take priority, then dedicated schedules, then extended scores. Date discrepancies and unrecognized aliases can leave duplicates. Derby coverage uses selected rival groups in Graph.swift. Cup finals use round 6 in 2012 and 8 through 2020. Later extended records lack round labels.
- **statistics** calculates three points per win and one per draw. Ties use wins, goal difference, goals scored and name. Filter by season and competition for a league table. Use groupBy for per-team splits. Compare whole seasons by calling once per season and reading homeSummary. Missing scores are excluded. Tables describe available results only, without disciplinary adjustments or official relegation rules. Serie A 2023 has 377 fixtures. Unknown dates use NA and unknown seasons use 0.
- **players** joins FIFA players to matches by normalized team. Use team for exact club identity or club for substring search. This snapshot omits some clubs and does not establish who played or scored in individual fixtures.

See TASK.md for dataset credits and licenses.
