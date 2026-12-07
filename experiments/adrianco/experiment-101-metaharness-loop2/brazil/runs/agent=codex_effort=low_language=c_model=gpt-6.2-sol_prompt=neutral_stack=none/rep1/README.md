# Brazilian Soccer MCP Server

A C server for querying the five bundled match datasets and the FIFA player snapshot. An MCP-capable LLM translates natural-language questions into the server's tools. The server runs locally over stdio and loads its data into an in-memory SQLite database. [MCP stdio transport](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)

## Build and test

Use a C11 compiler, Make, pkg-config, SQLite 3.33 or newer, and cJSON. The integration tests also require Python 3. On macOS the cJSON package is typically named `cjson`. On Debian-based systems the development packages are `libsqlite3-dev` and `libcjson-dev`.

```sh
make
make test
```

Register the binary as a local stdio MCP server in your client. Use absolute paths so the client can launch it from any working directory.

```json
{
  "mcpServers": {
    "brazilian-soccer": {
      "command": "/absolute/path/to/brazilian-soccer-mcp",
      "args": ["/absolute/path/to/data/kaggle"]
    }
  }
}
```

Running the binary from the project directory without an argument uses `data/kaggle`. The server needs no API key. The MCP host manages conversation context, including questions such as “What was the score?” after a match lookup.

## Query tools

| Tool | Example question | Example arguments |
| --- | --- | --- |
| `find_matches` | When did Flamengo last play Corinthians? | `{"team":"Flamengo","opponent":"Corinthians","limit":1}` |
| `find_matches` | Show the 2018 Libertadores bracket | `{"competition":"Libertadores","season":2018,"sort":"stage","limit":150}` |
| `team_stats` | What was Corinthians' home record in 2022? | `{"team":"Corinthians","competition":"Serie A","season":2022,"venue":"home"}` |
| `standings` | Who won the 2019 Brasileirão? | `{"season":2019}` |
| `competition_stats` | Compare the 2018 and 2019 Série A seasons | `{"competition":"Serie A","season":2018,"end_season":2019,"group_by":"season"}` |
| `find_players` | Who were the top-rated Brazilian players? | `{"nationality":"Brazil","limit":10}` |
| `team_profile` | Show Santos' 2019 record and its FIFA roster | `{"team":"Santos","season":2019}` |
| `data_sources` | Which files are loaded? | `{}` |

Results are JSON in MCP text content. List results include `rows` and pagination metadata. Pass `next_offset` as `offset` to continue. Match filters accept inclusive ISO or Brazilian dates, and common team aliases match across sources.

## How to interpret the data

- By default, the server reconciles overlapping fixtures by normalized club names, competition and season. It uses the oriented club pair for recent Série A fixtures and allows one day of date drift for other overlapping files. Match results retain source names and any available extended stats. Pass an exact CSV filename in `source` to query that match file directly.
- Standings are calculated from recorded scores. Coverage fields identify incomplete tables. For example, the 2023 Série A dataset provides 377 of 380 fixtures. Administrative points adjustments and official tiebreakers can affect the published standings.
- The data includes historical FIFA attributes and rosters. Some queried clubs, including Flamengo and São Paulo, have no entries in the supplied snapshot. Match scorelines provide team totals and no individual goalscorer records.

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
