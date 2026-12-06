# Brazilian Soccer MCP with spec and basic data sets

## Specification
brazilian-soccer-mcp-guide.md (identical to TASK.md)

## Implementation

A Model Context Protocol server written in Go (stdlib only, no external
dependencies) that answers natural-language-support queries about Brazilian
soccer by exposing the Kaggle datasets as MCP tools over JSON-RPC 2.0 /
stdio.

### Layout

    cmd/brazilian-soccer-mcp/   server entrypoint (loads data, serves stdio)
    internal/model/             Match / Player / stats data types
    internal/normalize/         team-name normalization (accents, state
                                suffixes, parentheticals, namesake states)
    internal/data/              CSV loaders for all six datasets
    internal/query/             query engine: match search, head-to-head,
                                team stats, standings, league stats,
                                biggest wins, player search
    internal/mcp/               MCP protocol server + 10 tool definitions
    integration/                end-to-end tests against the real data

### Tools exposed

- search_matches — by team, opponent, competition, season, date range, source
- head_to_head — all matches between two teams + aggregate record
- team_stats — W/D/L, goals for/against, win rate (home/away/all)
- standings — league table calculated from results (3 pts win, 1 draw)
- league_stats — goals per match averages, home/away win rates
- biggest_wins — largest victory margins
- search_players — by name, nationality, club, position, ratings
- get_player — player lookup by name
- list_teams / list_competitions — dataset inventory

### Data handling notes

- Team names are normalized (accents stripped, punctuation split, state
  suffixes like "-SP"/" - MG" kept as tokens) so "Palmeiras" matches
  "Palmeiras-SP", while namesakes in different states ("Atletico-MG" vs
  "Atletico-PR") never collide.
- Date formats handled: "2012-05-19 18:30:00", "2023-09-24", "29/03/2003".
- The FIFA header BOM, float goals ("1.0"), "NA" values and CRLF endings
  are all tolerated by the loaders.
- Brasileirao_Matches.csv (2012-2022) and novo_campeonato_brasileiro.csv
  (2003-2019) overlap for 2012-2019; pass the `source` argument to
  standings/league_stats/team_stats to pick one file and avoid
  double-counting.
- Top scorers are not derivable: none of the datasets names goal scorers.

### Run

    go build -o brazilian-soccer-mcp ./cmd/brazilian-soccer-mcp
    ./brazilian-soccer-mcp -data data/kaggle   # speaks MCP on stdin/stdout

Example session (one JSON-RPC message per line):

    {"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}
    {"jsonrpc":"2.0","id":2,"method":"tools/list"}
    {"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"standings","arguments":{"competition":"Brasileirao","season":2019,"source":"Brasileirao_Matches.csv"}}}

### Test

    go test ./...

Unit tests cover normalization, CSV loading (fixtures with the real
formats' quirks), the query engine and the MCP protocol layer;
integration/ runs BDD-style scenarios against the real datasets (2019
champion Flamengo with 90 points, Palmeiras 2019 record 21W-11D-6L,
Neymar overall 92, load time and query latency budgets).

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
