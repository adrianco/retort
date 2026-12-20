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

## Rust MCP server

Run `cargo test` and `cargo build --release` here. Configure an MCP host with the absolute path to the resulting binary. Keep the CSVs in the build workspace. The server speaks newline-delimited JSON-RPC over stdio. The host LLM translates questions to the `soccer` tool and interprets its JSON text.

```json
{"mcpServers":{"soccer":{"command":"/absolute/path/to/target/release/soccer"}}}
```

Use `offset` and `limit` (default 20, maximum 200) to page each list. Matches are newest first unless ordered by margin. Records use the named team's perspective. Across all teams, grouping by season or competition counts each match once from the home side. Standings use points, wins, goal difference and goals scored. They omit disciplinary adjustments and further tie-breakers. Cup results include legs, without penalty shootouts or inferred winners. There are no individual goal events.

### Example questions and tool arguments

| Question | Arguments |
|---|---|
| When did Flamengo last play Corinthians? | `{"mode":"matches","team":"Flamengo","opponent":"Corinthians","played_only":true,"limit":1}` |
| How did Palmeiras fare against Santos? | `{"mode":"stats","team":"Palmeiras","opponent":"Santos"}` |
| What was Corinthians' home record in 2022? | `{"mode":"stats","team":"Corinthians","venue":"home","season":2022,"competition":"Serie A"}` |
| Which derbies were played in 2023? | `{"mode":"matches","season":2023,"derby":true}` |
| Which Copa do Brasil finals are recorded? | `{"mode":"matches","competition":"Copa do Brasil","stage":"final","limit":50}` |
| Who led the 2019 league? | `{"mode":"standings","competition":"Serie A","season":2019}` |
| Who finished bottom four in 2020? | `{"mode":"standings","competition":"Serie A","season":2020,"offset":16}` |
| What were the 2018 Libertadores knockout ties? | `{"mode":"matches","competition":"Libertadores","season":2018,"limit":30}` |
| Who scored most in 2023 Série A? | `{"mode":"stats","season":2023,"competition":"Serie A","sort":"goals"}` |
| Who won most often away over at least 50 games? | `{"mode":"stats","venue":"away","sort":"rate","min_games":50}` |
| What were the biggest wins? | `{"mode":"biggest_wins"}` |
| How many goals per match in Série A? | `{"mode":"stats","competition":"Serie A"}` |
| How did 2018 and 2019 compare? | `{"mode":"stats","seasons":[2018,2019],"group_by":"season"}` |
| Which competitions did Palmeiras play in? | `{"mode":"stats","team":"Palmeiras","group_by":"competition"}` |
| How did Grêmio compare home and away? | `{"mode":"stats","team":"Grêmio","group_by":"venue"}` |
| Who are the top Brazilian forwards? | `{"mode":"players","nationality":"Brazil","position":"forward"}` |
| What are Neymar's skills? | `{"mode":"players","name":"Neymar","details":true}` |
| Who plays for Liverpool? | `{"mode":"players","club":"Liverpool"}` |
| Show Cruzeiro's FIFA roster and match history. | `{"mode":"profile","team":"Cruzeiro"}` |
| Where were the March 2003 matches held? | `{"mode":"matches","source":"novo_campeonato_brasileiro","from":"2003-03-01","to":"2003-03-31","details":true}` |
| How many corners did Santos take? | `{"mode":"matches","source":"BR-Football-Dataset","team":"Santos","details":true}` |

### Coverage

The in-memory graph links players and fixtures by normalized club names. Aliases and traditional rivalries are curated and incomplete. FIFA is a snapshot with no Flamengo or São Paulo FC roster. Empty results mean no matching data. Série A 2023 has only 377 fixtures. Scores missing in every source are excluded from calculations.

For Série A and Copa do Brasil, merge on competition, season and ordered team pair to tolerate date differences. Other competitions also require matching dates. Prefer historical results, then dedicated tournament files, then extended data. This heuristic can miss aliases or combine repeated ties. Early 2021 extended results through March 7 count toward 2020. Cup final labels use round numbers through 2020 and the last two reversed fixtures for 2021–23. Use a specific source and details for original columns.
