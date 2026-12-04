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

The C11 server uses SQLite 3.35 or newer and json-c 0.15 or newer. Install their
development headers and `pkg-config`, then build with `make`. Run the integration
tests with `make test` using Python 3 on a POSIX system.

Configure a local MCP client to launch the server over stdio. Pass the absolute
CSV directory when the client starts the server from another working directory.

```json
{
  "mcpServers": {
    "brazilian-soccer": {
      "command": "/absolute/path/to/soccer-mcp",
      "args": ["/absolute/path/to/data/kaggle"]
    }
  }
}
```

With no argument, the server reads `data/kaggle` relative to its working directory.
It loads the files into an in-memory SQLite database at startup. The MCP client's
language model translates natural-language questions into calls. The server
returns JSON results as both MCP text and structured content. [MCP stdio specification](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)

| Tool | Example arguments |
| --- | --- |
| `search_matches` | `{"team":"Flamengo","opponent":"Fluminense","season":2023}` |
| `search_matches` | `{"competition":"Libertadores","season":2018,"order":"bracket","limit":100}` |
| `team_stats` | `{"team":"Corinthians","season":2022,"venue":"home","competition":"Serie A"}` |
| `standings` | `{"competition":"Brasileirão","season":2019}` |
| `match_statistics` | `{"competition":"Serie A","group_by":"season","date_from":"01/01/2018","date_to":"2019-12-31"}` |
| `search_players` | `{"nationality":"Brazil","club":"Grêmio","position":"forward"}` |
| `club_profile` | `{"team":"Grêmio","season":2022}` |
| `list_competitions` | `{"team":"Palmeiras"}` |
| `data_coverage` | `{}` |

List results default to 25 rows. Pass `next_offset` as `offset` to get the next page.
For rankings by win rate, set `min_matches` to the minimum sample size you want.

### Dataset interpretation

- Default queries reconcile overlapping fixtures using normalized club names.
  The dedicated Série A fixture list defines the 2012–2022 schedule, and other
  files can supply missing scores. Pass a CSV basename as `source` in
  `search_matches` to retrieve original observations and fields, including the
  extended file's shots, corners, and attacks.
- Standings derive points from recorded scores and flag incomplete seasons.
  The 2023 Série A file contains 377 of 380 fixtures. Calculations omit
  administrative points changes and use points, wins, goal difference and goals
  scored as ranking criteria. Brackets return recorded legs grouped by stage and
  club pair. Goals belong to teams because individual scorer events and penalty
  shootout tallies are absent from the data.
- FIFA clubs and ratings are a snapshot. The file has no Flamengo or São Paulo
  FC roster entries and no player listed as Gabriel Barbosa. Club profiles join
  the snapshot to the normalized club in the match data. Derby results use the
  rivalry pairs listed in `query.c`.
