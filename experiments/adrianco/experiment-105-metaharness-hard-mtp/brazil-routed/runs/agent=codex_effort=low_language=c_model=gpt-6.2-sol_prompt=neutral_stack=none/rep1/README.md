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

## Build and test

The server uses C11, POSIX stdio, cJSON and SQLite 3.33 or later with JSON
functions enabled. The Makefile finds both libraries through `pkg-config`.
Python 3 runs the end-to-end tests.

```sh
make
make test
```

Run `./soccer-mcp` from this directory, or pass an absolute path to the dataset
directory. The server imports all six files into an in-memory database on startup.
Add it to an MCP client's stdio server configuration using absolute paths.

```json
{
  "mcpServers": {
    "brazilian-soccer": {
      "command": "/path/to/repo/soccer-mcp",
      "args": ["/path/to/repo/data/kaggle"]
    }
  }
}
```

The host's language model interprets questions and calls the tools. The server
provides UTF-8 JSON-RPC over newline-delimited stdio.
[Model Context Protocol transport specification](https://modelcontextprotocol.io/specification/2025-06-18/basic/transports)

## Example questions

| Question | Tool and key arguments |
|---|---|
| When did Flamengo last play Corinthians, and what was the score? | `search_matches` with `team`, `opponent` and `limit=1` |
| Show Palmeiras away matches in 2023. | `search_matches` with `team`, `season=2023` and `side=away` |
| Show the 2018 Libertadores bracket. | `search_matches` with `competition=Libertadores`, `season=2018`, `stage=knockout`, `sort=earliest` and `limit=40` |
| What was Corinthians' 2022 home league record? | `team_stats` with `team`, `season=2022`, `side=home` and `competition=Serie A` |
| Which competitions has Palmeiras played in? | `team_stats` with `team` and `group_by=competition` |
| Who are the highest-rated Brazilian players? | `search_players` with `nationality=Brazil` |
| How many Brazilian players are at each Brazilian club in the FIFA snapshot? | `player_clubs` with `nationality=Brazil` and `domestic=true` |
| Who led the 2019 Série A table? | `standings` with `season=2019` |
| Which clubs finished in the bottom four in 2020? | `standings` with `season=2020`, `sort=bottom` and `limit=4` |
| How did scoring change between 2018 and 2019? | `match_statistics` with `competition=Serie A` and `group_by=season` |
| Show Grêmio's record and the club's FIFA roster. | `club_profile` with `team=Grêmio` |

List tools to see accepted filters. List queries default to 25 rows. Use
`limit` and `offset` to page through results. A row's `total` gives the total
number of matching rows before pagination.

### Coverage and interpretation

- Use `source` with the exact CSV filename to query a match file directly.
  Combined queries reconcile overlapping fixtures by normalized club names,
  competition, season and fixture dates or league pairings. They prefer known
  scores and preserve scheduled fixtures when scores are missing.
- Standings use recorded results, wins, goal difference and goals scored.
  Coverage counts help distinguish partial tables from full seasons. The 2023
  Série A file has 377 of 380 matches. The 2016 Chapecoense–Atlético Mineiro
  fixture is excluded from played-match totals. Official disciplinary
  adjustments and some tiebreakers are outside the CSV coverage.
- The FIFA 19 snapshot has no Flamengo or São Paulo FC roster entries and no
  entry named Gabriel Barbosa. Player skill ratings are available, but the
  match datasets have no goal-scorer events for individual scoring tables.
- Match results and brackets reflect the fixtures available in the files.
  The derby filter uses the traditional rivalries defined in `data.c`.
