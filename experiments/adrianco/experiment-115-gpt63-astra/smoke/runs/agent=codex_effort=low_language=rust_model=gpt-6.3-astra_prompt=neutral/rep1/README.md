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

## Running the Rust MCP server

Run `cargo build --release` and `cargo test` from this directory. Configure a stdio MCP client with the absolute path to the executable, for example

```json
{"mcpServers":{"soccer":{"command":"/absolute/path/to/target/release/soccer-mcp"}}}
```

Keep data/kaggle at its build-time location. The server reads newline-delimited JSON-RPC from stdin. The client's LLM interprets questions, calls tools, and formats answers. No API key or remote service is needed by the server. For a direct smoke test run

```sh
echo '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' | target/release/soccer-mcp
```

## Example questions for the client

| Question | Tool | Arguments |
|---|---|---|
| When did Flamengo last play Corinthians? | matches | `{"team":"Flamengo","opponent":"Corinthians","limit":1}` |
| What were the Fla-Flu scores? | matches | `{"team":"Flamengo","opponent":"Fluminense"}` |
| Who hosted Santos in 2019? | matches | `{"team":"Santos","venue":"away","season":2019}` |
| What derbies took place in 2023? | matches | `{"derbies":true,"season":2023}` |
| Which games had the biggest margins? | matches | `{"sort":"margin"}` |
| Which games were played in May 2018? | matches | `{"from":"01/05/2018","to":"2018-05-31"}` |
| What were the Copa do Brasil finals? | matches | `{"competition":"Copa do Brasil","stage":"final"}` |
| What was the 2018 Libertadores bracket? | matches | `{"competition":"Libertadores","season":2018,"limit":100}` |
| How many corners did Palmeiras earn? | matches | `{"source":"BR-Football-Dataset","team":"Palmeiras","details":true}` |
| Who won the 2019 league on points? | standings | `{"competition":"Serie A","season":2019}` |
| Who finished in the bottom four in 2020? | standings | `{"competition":"Serie A","season":2020,"offset":16}` |
| Who scored most in 2023 Série A? | statistics | `{"competition":"Serie A","season":2023,"rank_by":"goals"}` |
| Who had the highest away win rate? | statistics | `{"venue":"away","rank_by":"win_rate"}` |
| What was Corinthians' 2022 home record? | statistics | `{"team":"Corinthians","season":2022,"venue":"home"}` |
| How do Palmeiras fare against Santos? | statistics | `{"team":"Palmeiras","opponent":"Santos"}` |
| Which competitions did Palmeiras play in? | statistics | `{"team":"Palmeiras","group_by":"competition"}` |
| How has Grêmio performed over time? | statistics | `{"team":"Grêmio","group_by":"season","limit":100}` |
| How many goals per league game in 2018 versus 2019? | statistics | `{"competition":"Serie A","from":"2018-01-01","to":"2019-12-31","group_by":"season"}` |
| Who are the top Brazilian players? | players | `{"nationality":"Brazil"}` |
| What are Neymar's skills? | players | `{"name":"Neymar","details":true}` |
| Who plays forward for Santos? | players | `{"club":"Santos","position":"forward"}` |
| What are Santos' results and roster? | team_profile | `{"team":"Santos","group_by":"venue"}` |

Use offset and limit (default 20, maximum 100) to page through total results. For grouped statistics without a team filter, season and competition rows count both sides. Divide goals_for by half the played count for goals per fixture. Top-level averages always count fixtures once.

## Coverage and assumptions

Team keys link match opponents, competitions and FIFA clubs in memory. Matching folds accents and common aliases. Ambiguous clubs and spelling variants can still produce false or missed links. Derby membership uses a curated list. The default view combines domestic league A and cup fixtures by season and ordered teams, retaining the first available score in file order (historical, league, cup, Libertadores, extended). Other competitions also use date. Use source and details for original rows. Early 2021 extended results through March 7 are assigned to 2020. Cup finals use season-specific round numbers through 2020 and the last two chronological cup games per season thereafter.

Unscored matches appear in schedules only. Standings reflect available results, excluding administrative adjustments. The 2023 Série A feed has 377 games. The FIFA snapshot has no Flamengo roster and does not identify match scorers. See TASK.md for dataset credits and licenses.
