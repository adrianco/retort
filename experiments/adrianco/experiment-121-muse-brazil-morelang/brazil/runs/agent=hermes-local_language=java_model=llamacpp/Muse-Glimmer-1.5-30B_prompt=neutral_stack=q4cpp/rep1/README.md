# Brazilian Soccer MCP Server (Java)

MCP server (JSON-RPC 2.0 over stdio, no runtime dependencies) that answers
natural-language questions about Brazilian soccer from the six Kaggle CSVs
in `data/kaggle/`. Built with Maven, Java 17+, JUnit 5 tests.

## Run

    mvn -q package -DskipTests
    java -cp target/classes com.brazil.mcp.Main [--data-dir data/kaggle]

Logs go to stderr; the MCP protocol runs on stdout (one JSON-RPC message
per line). Supported methods: `initialize`, `ping`, `tools/list`,
`tools/call`.

## Tools

- `search_matches` — by team/opponent, competition, season, date range
- `head_to_head` — record + match list between two teams
- `team_statistics` — W/D/L and goals, optionally by venue
- `competition_standings` — standings calculated from match results
- `biggest_wins` — largest-margin victories
- `player_search` — by name, nationality, club, position group, min overall
- `top_players` — highest-rated players, optionally by nationality/club
- `aggregate_statistics` — goals per match, home/away/draw rates
- `natural_language_query` — free-text questions (20-question suite in tests)
- `dataset_info` — loaded file counts, totals, competitions

## Implementation notes

- Team names are normalized across datasets: accents stripped, state
  suffixes (`Palmeiras-SP`, `América - MG`) removed, parenthetical country
  codes dropped, long formal names aliased, and `Atlético-MG` kept distinct
  from `Atlético-PR`.
- Dates are parsed in ISO and Brazilian (`dd/MM/yyyy`) formats.
- The Brasileirão, historical Brasileirão, and BR-Football files overlap:
  matches are de-duplicated on teams + score with dates within 2 days
  (the sources disagree by a day on some fixtures), keeping raw per-file
  counts for the dataset report. On the real data this yields 17,594
  deduplicated matches and 18,207 players, and the computed 2019
  Brasileirão table has Flamengo first with 90 points.

## Tests

    mvn test

23 tests: normalization, fixture-based query/standings/player tests,
a 20-question natural-language suite, MCP protocol tests, and integration
tests against the real `data/kaggle` CSVs.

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
