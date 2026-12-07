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

## Run the MCP server

From this directory, with Elixir 1.18 or newer:

```sh
mix escript.build
./soccer
```

Configure a tool-capable MCP client to launch the executable over stdio. Use
absolute paths when the client starts in another directory. For example:

```json
{
  "mcpServers": {
    "brazilian-soccer": {
      "command": "/absolute/path/to/soccer",
      "args": ["/absolute/path/to/data/kaggle"]
    }
  }
}
```

The client’s LLM maps natural-language questions to the server’s tools and uses
their results to answer. The server loads the six local CSVs once per process
and needs no API key or network access. It negotiates the
[2025-11-25 MCP stdio protocol](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)
and earlier stdio revisions.

| Question | Tool and example arguments |
| --- | --- |
| What was the last Flamengo–Corinthians score? | `matches` with `{"team":"Flamengo","opponent":"Corinthians","scored":true,"limit":1}` |
| Show the Fla-Flu head-to-head record. | `head_to_head` with `{"team":"Flamengo","opponent":"Fluminense"}` |
| What was Corinthians’ home record in 2022? | `team_record` with `{"team":"Corinthians","competition":"Serie A","season":2022,"venue":"home"}` |
| Find the Copa do Brasil finals. | `matches` with `{"competition":"Copa do Brasil","stage":"final"}` |
| Who are the highest-rated Brazilian players? | `players` with `{"nationality":"Brazil","limit":10}` |
| Show the Santos roster and match record. | `club_profile` with `{"team":"Santos"}` |
| Who won Série A in 2019? | `standings` with `{"season":2019}` |
| Show the 2018 Libertadores knockout bracket. | `bracket` with `{"season":2018}` |
| How did goal averages change between 2018 and 2019? | `statistics` with `{"competition":"Serie A","seasons":[2018,2019]}` |
| Who had the best away record in 2022? | `rank_teams` with `{"competition":"Serie A","season":2022,"venue":"away","minimum_played":19}` |

Paginated tools return the full match count and a `next_offset` when more results
are available. Use `sources` for file names and row counts, or pass a match
filename as `source` to inspect its records directly.

Merged queries use the historical and dedicated competition files for fixture
identity and results where available. The extended file adds match statistics,
later fixtures and divisions. Missing scores stay visible as fixtures and are
excluded from calculations. Standings use the scores in the snapshot and flag
incomplete round-robin coverage. For example, the 2023 Série A file has 377
scored matches. Individual scorers and penalty-shootout scores are absent
from the CSVs. The FIFA snapshot has no players listed under Flamengo or São
Paulo and no entry named Gabriel Barbosa.

Run `mix test` for the real-data scenarios and MCP request/response checks.
