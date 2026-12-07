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

## Build and run

Requires Erlang/OTP 27 or newer and Make. The server uses OTP's JSON module and has no external dependencies.

```sh
make
make test
./run-mcp
```

Register the absolute path to `run-mcp` as a **stdio** MCP server in your LLM client. For example, in clients that use an `mcpServers` configuration:

```json
{
  "mcpServers": {
    "brazilian-soccer": {
      "command": "/absolute/path/to/run-mcp"
    }
  }
}
```

The launcher uses the bundled CSVs by default. An optional absolute directory argument selects another directory with the same six CSV filenames. The server loads the data at startup and reads newline-delimited JSON-RPC over stdin. The MCP client translates natural-language questions into tool calls and uses the returned JSON to compose answers. [MCP stdio transport](https://modelcontextprotocol.io/specification/2025-06-18/basic/transports)

## Tools

| Tool | Example question | Example arguments |
|---|---|---|
| `find_matches` | When did Flamengo last play Corinthians? | `{"team":"Flamengo","opponent":"Corinthians","limit":1}` |
| `team_stats` | What was Corinthians' home record in 2022? | `{"team":"Corinthians","venue":"home","competition":"Serie A","season":2022}` |
| `find_players` | Who are the highest-rated Brazilian players? | `{"nationality":"Brazil","limit":5}` |
| `standings` | Who led the 2019 Brasileirão? | `{"season":2019}` |
| `match_stats` | Which teams had the highest 2019 away win rates? | `{"competition":"Serie A","season":2019,"venue":"away","rank_by":"win_rate","min_matches":10}` |
| `club_profile` | Compare Santos's match history with its FIFA roster | `{"team":"Santos","season":2019}` |
| `dataset_info` | Which datasets were loaded? | `{}` |

Tool schemas are discoverable through `tools/list`. Paginated results include a total and a `next_offset` when more rows are available. Dates in results are ISO dates. Win rates are fractions from 0 to 1.

The merged view links teams across files through normalized names and aliases. It combines records for the same competition, season, teams and date, allowing a one-day date difference between records. Dedicated competition files take precedence, and supplemental rows can add missing scores, stadiums and extended statistics. In Serie A, an unscored fixture can also be linked to its completed rescheduled match using the home and away teams and season. Pass an exact CSV filename as `source` to inspect the records in that individual match file.

Tables are calculated using points, wins, goal difference and goals scored. Check `complete_round_robin` before treating a leader as champion. The extended dataset contains 377 scored Serie A fixtures for 2023. Player records are a FIFA snapshot, and some clubs in the match files have no players in that snapshot. The source files contain no individual match scorers or shootout results. Copa do Brasil finals are labeled using the source round numbers and, for later seasons, the final-leg dates in the extended file.
