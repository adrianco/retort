# Brazilian Soccer MCP Server

This read-only Elixir MCP server exposes Brazilian soccer fixtures, FIFA player records and statistics from the six CSV files in `data/kaggle`. An MCP-capable LLM translates natural-language questions into tool arguments and uses the returned data to answer.

## Build and test

Requires Elixir 1.18+ and Erlang/OTP 27+. There are no external Elixir dependencies or API keys.

```sh
mix test
mix escript.build
./soccer
```

The server reads one JSON-RPC message per line from stdin and writes responses to stdout. It supports the MCP stdio handshake from protocol versions 2024-11-05 through 2025-11-25. To run it from an MCP host, add a configuration entry like this using your checkout's absolute paths.

```json
{
  "mcpServers": {
    "brazilian-soccer": {
      "command": "/absolute/path/to/checkout/soccer",
      "env": {
        "SOCCER_DATA_DIR": "/absolute/path/to/checkout/data/kaggle"
      }
    }
  }
}
```

The host's PATH must include `escript`. If `SOCCER_DATA_DIR` is omitted, the server uses `data/kaggle` relative to its working directory.

## Example questions

| Question | Tool |
|---|---|
| When did Flamengo last play Corinthians, and what was the score? | `find_matches` with both clubs, completed fixtures and limit 1 |
| Show Flamengo vs Fluminense matches. | `find_matches` with both clubs |
| What matches did Palmeiras play in 2023? | `find_matches` with the club and season |
| Show São Paulo's home fixtures in April 2019. | `find_matches` with venue and inclusive dates |
| Show Flamengo's traditional derbies in 2023. | `find_matches` with the derby filter |
| Which games were Copa do Brasil finals? | `find_matches` with competition and stage |
| What is Corinthians' Série A home record in 2022? | `team_record` with season, competition and venue |
| How did Palmeiras perform in each competition in 2023? | `team_record` with club and season |
| Compare Palmeiras and Santos head-to-head. | `head_to_head` |
| Find Neymar's FIFA rating and skill attributes. | `find_players` with name |
| Who are the highest-rated Brazilian players? | `find_players` with nationality |
| Which forwards appear in Grêmio's FIFA roster? | `find_players` with club and position |
| Which Brazilian players are at Brazilian clubs in the snapshot? | `find_players` with nationality and domestic club filter |
| Show Grêmio's FIFA roster alongside its 2019 match record. | `club_profile` |
| Who won the 2019 Brasileirão? | `standings` with season |
| Which Série A teams finished in the 2020 relegation positions? | `standings` with season |
| Show the 2018 Libertadores knockout bracket. | `competition_results` with competition and season |
| What is the average number of goals per match in Série A? | `match_statistics` with competition |
| Compare the 2018 and 2019 seasons. | `match_statistics` and its season breakdown |
| What were the biggest wins in the match files? | `match_statistics` and its goal-margin ranking |
| Which teams had the best away win rate with at least 19 matches? | `rank_teams` with venue and minimum matches |
| Which team scored the most goals in the 2023 Série A records? | `rank_teams` with competition, season and goals-for metric |

## Dataset behavior

- Fixture queries use a combined view by default and return source filenames. Set `source` to inspect the records from an individual match file. For overlapping Série A seasons the dedicated schedule supplies fixture identity and takes precedence for overlapping scores, while the extended file supplies available missing scores and match statistics.
- Match records can have missing scores, times, dates or stages. Aggregates count only scored fixtures. The date and season filters are independent because postponed fixtures can cross calendar years.
- League standings use recorded results and report whether the league schedule is complete. The 2023 Série A table uses 377 available fixtures. Official adjustments and tie-breakers beyond the reported sorting criteria can affect official rankings.
- Knockout brackets group recorded legs with known stages. The data supplies neither penalty shootouts nor player-level scoring events. `top_scorers` reports that coverage limit.
- Player clubs and ratings reflect the FIFA snapshot. Some clubs and names from the task examples, including Flamengo's roster and the name Gabriel Barbosa, return zero results in the supplied file.
- Paged results include the total and next offset. Club and team summaries use all matching records.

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
